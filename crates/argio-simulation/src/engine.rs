use crate::compiler::{Circuit, Driver, Effect, Motor, Switch};
use crate::network::{Nets, edges_between};
use crate::{Connection, Fault, Halt, Motion, Spin};
use argio_catalog::{ContactState, MotorKind, NEUTRAL};
use argio_domain::ComponentId;
use std::collections::{BTreeMap, BTreeSet};

/// Chaves fechadas, cargas ativas e o próximo estado das bobinas para uma configuração.
pub(crate) struct Evaluation {
    pub(crate) switches: Vec<bool>,
    pub(crate) loads: Vec<bool>,
    pub(crate) coils: Vec<bool>,
    pub(crate) motors: Vec<Motion>,
}

/// Avalia uma configuração (ADR-004, passo 3), sem alterar o estado anterior das bobinas. `timed`
/// é o estado de saída de cada contato temporizado.
pub(crate) fn evaluate(
    circuit: &Circuit,
    pressed: &BTreeSet<ComponentId>,
    tripped: &BTreeSet<ComponentId>,
    coils: &[bool],
    timed: &[bool],
) -> Result<Evaluation, Halt> {
    let is_closed = |switch: &Switch| {
        let acted = match switch.driver {
            Driver::Button => pressed.contains(&switch.id),
            Driver::Trip => tripped.contains(&switch.id),
            Driver::Coil(coil) => coils[coil],
            Driver::Timed(timer) => timed[timer],
        };
        match switch.rest {
            ContactState::Open => acted,
            ContactState::Closed => !acted,
        }
    };
    let switches: Vec<_> = circuit.switches.iter().map(is_closed).collect();
    let closed = || circuit.switches.iter().zip(&switches).filter(|(_, on)| **on).map(|(s, _)| s);
    let mut nets = Nets::new(circuit.nets);
    for switch in closed() {
        nets.union(switch.nets.0, switch.nets.1);
    }
    let roots: Vec<u32> = circuit.conductors.iter().map(|c| nets.find(c.net)).collect();
    let edges: Vec<_> =
        circuit.loads.iter().map(|l| (nets.find(l.nets.0), nets.find(l.nets.1))).collect();
    // O secundário de um transformador só existe com o primário alimentado. Começa desligado e
    // liga aos poucos, até nada mudar: um transformador no secundário de outro entra na rodada
    // seguinte.
    let mut enabled: Vec<bool> = circuit.conductors.iter().map(|c| c.gate.is_none()).collect();
    let mut loads = powered(circuit, &roots, &enabled, &edges);
    loop {
        let next: Vec<bool> =
            circuit.conductors.iter().map(|c| c.gate.is_none_or(|gate| loads[gate])).collect();
        if next == enabled {
            break;
        }
        enabled = next;
        loads = powered(circuit, &roots, &enabled, &edges);
    }
    // Um condutor junto do PE é curto com a terra, e vale mesmo se outros condutores vivos
    // também estiverem na rede. Só depois vêm dois condutores vivos juntos, sem o PE. Dois
    // sistemas na mesma rede, como o secundário ligado à fonte, também são curto.
    let clash = |earth: bool| {
        let pairs = (0..roots.len()).flat_map(|a| (a + 1..roots.len()).map(move |b| (a, b)));
        let mut found = pairs.filter(|&(a, b)| {
            let (one, other) = (circuit.conductors[a], circuit.conductors[b]);
            enabled[a] && enabled[b] && roots[a] == roots[b] && (one.earth || other.earth) == earth
        });
        found.next()
    };
    if let Some((a, b)) = clash(true) {
        return Err(Halt::EarthShort(short_path(circuit, closed(), (a, b))));
    }
    if let Some((a, b)) = clash(false) {
        return Err(Halt::Short(short_path(circuit, closed(), (a, b))));
    }
    let live: Vec<(u32, usize)> = (0..roots.len())
        .filter(|&at| enabled[at] && !circuit.conductors[at].earth)
        .map(|at| (roots[at], circuit.conductors[at].system))
        .collect();
    star_banks(circuit, &edges, &live, &mut loads);
    // Uma carga no caminho entre dois condutores vivos, sem estar ligada direto a eles, está em
    // série. Os demais condutores têm potencial fixo e não formam caminho entre os dois.
    let mut on_path = vec![false; edges.len()];
    for (index, &(from, system)) in live.iter().enumerate() {
        for &(to, other_system) in &live[index + 1..] {
            if system != other_system {
                continue;
            }
            let others: Vec<u32> =
                roots.iter().copied().filter(|&root| root != from && root != to).collect();
            let kept: Vec<usize> = (0..edges.len())
                .filter(|&e| !others.contains(&edges[e].0) && !others.contains(&edges[e].1))
                .collect();
            let among: Vec<_> = kept.iter().map(|&e| edges[e]).collect();
            for (&e, found) in kept.iter().zip(edges_between(circuit.nets, &among, from, to)) {
                on_path[e] |= found;
            }
        }
    }
    let series: Vec<_> = circuit
        .loads
        .iter()
        .zip(loads.iter().zip(on_path))
        .filter(|&(_, (&active, on_path))| on_path && !active)
        .map(|(load, _)| load.id.clone())
        .collect();
    if !series.is_empty() {
        return Err(Halt::Series(series));
    }
    // Uma bobina de relé segue a própria carga. Uma biestável só muda com as suas duas cargas:
    // ligar com o par de ligar, desligar com o de desligar, e desligar vence se os dois.
    let mut next = coils.to_vec();
    let (mut set, mut reset) = (vec![false; coils.len()], vec![false; coils.len()]);
    for (load, &active) in circuit.loads.iter().zip(&loads) {
        match load.effect {
            Effect::Relay(coil) => next[coil] = active,
            Effect::Set(coil) => set[coil] |= active,
            Effect::Reset(coil) => reset[coil] |= active,
            Effect::Lamp | Effect::Spin | Effect::Bank | Effect::Count(_) | Effect::Clear(_) => {}
        }
    }
    for ((state, set), reset) in next.iter_mut().zip(&set).zip(&reset) {
        if *reset {
            *state = false;
        } else if *set {
            *state = true;
        }
    }
    let motors = circuit
        .motors
        .iter()
        .map(|motor| motion(circuit, motor, &mut nets, &enabled, &loads))
        .collect();
    Ok(Evaluation { switches, loads, coils: next, motors })
}

/// Quais cargas estão alimentadas: as de dois condutores vivos distintos do mesmo sistema.
fn powered(circuit: &Circuit, roots: &[u32], enabled: &[bool], edges: &[(u32, u32)]) -> Vec<bool> {
    let systems = |root: u32| -> Vec<usize> {
        (0..roots.len())
            .filter(|&at| enabled[at] && !circuit.conductors[at].earth && roots[at] == root)
            .map(|at| circuit.conductors[at].system)
            .collect()
    };
    edges
        .iter()
        .map(|&(a, b)| {
            let (one, other) = (systems(a), systems(b));
            a != b && one.iter().any(|system| other.contains(system))
        })
        .collect()
}

/// Os resistores de um banco ligados em estrela, com o ponto comum flutuando, conduzem quando ao
/// menos dois deles chegam a condutores vivos diferentes: a corrente passa por um e volta pelo
/// outro.
fn star_banks(circuit: &Circuit, edges: &[(u32, u32)], live: &[(u32, usize)], loads: &mut [bool]) {
    let is_live = |root: u32| live.iter().any(|&(live, _)| live == root);
    let mut members: Vec<(usize, u32, u32)> = vec![];
    for (at, load) in circuit.loads.iter().enumerate() {
        if !matches!(load.effect, Effect::Bank) {
            continue;
        }
        let (a, b) = edges[at];
        match (is_live(a), is_live(b)) {
            (true, false) => members.push((at, b, a)),
            (false, true) => members.push((at, a, b)),
            (true, true) | (false, false) => {}
        }
    }
    let mut groups: BTreeMap<(&ComponentId, u32), Vec<(usize, u32)>> = BTreeMap::new();
    for (at, center, end) in members {
        groups.entry((&circuit.loads[at].id, center)).or_default().push((at, end));
    }
    for group in groups.values() {
        let ends: BTreeSet<u32> = group.iter().map(|&(_, end)| end).collect();
        if ends.len() >= 2 {
            for &(at, _) in group {
                loads[at] = true;
            }
        }
    }
}

/// Como o motor está, a partir das redes depois dos contatos fechados.
///
/// A ordem das fases em `U1`, `V1` e `W1` dá o sentido: uma ordem par de condutores, como `L1`,
/// `L2`, `L3` ou `L2`, `L3`, `L1`, gira à direita, e uma ordem ímpar, à esquerda.
fn motion(
    circuit: &Circuit,
    motor: &Motor,
    nets: &mut Nets,
    enabled: &[bool],
    loads: &[bool],
) -> Motion {
    let roots: Vec<u32> = circuit.conductors.iter().map(|c| nets.find(c.net)).collect();
    let terminal = |nets: &mut Nets, at: usize| nets.find(motor.nets[at]);
    let live = |root: u32| {
        (0..roots.len()).any(|at| enabled[at] && !circuit.conductors[at].earth && roots[at] == root)
    };
    // O condutor de fase da rede: o primeiro que não é neutro nem terra.
    let phase = |root: u32| {
        (0..roots.len()).find(|&at| {
            let conductor = circuit.conductors[at];
            enabled[at] && !conductor.earth && conductor.name != NEUTRAL && roots[at] == root
        })
    };
    let earth = circuit.conductors.iter().zip(&roots).find(|(c, _)| c.earth).map(|(_, &r)| r);
    // Sem PE na alimentação, o terminal PE do motor não tem a que se ligar.
    let unearthed = |nets: &mut Nets| {
        let last = terminal(nets, motor.nets.len() - 1);
        earth.is_some_and(|earth| earth != last)
    };
    let mut motion = Motion::STOPPED;
    match motor.kind {
        MotorKind::Single => {
            if motor.load.is_some_and(|load| loads[load]) {
                motion.spin = Spin::On;
                motion.fault = unearthed(nets).then_some(Fault::Unearthed);
            }
        }
        MotorKind::DirectPermanent | MotorKind::DirectSeparate => {
            // O sentido vem da polaridade em `A1`: no positivo, gira à direita. No de excitação
            // independente, inverter o campo também inverte o sentido.
            let turning = |load: Option<usize>| load.is_some_and(|load| loads[load]);
            let positive = |nets: &mut Nets, at: usize| {
                let root = terminal(nets, at);
                circuit
                    .conductors
                    .first()
                    .is_some_and(|c| enabled[0] && roots[0] == root && !c.earth)
            };
            if !turning(motor.load) {
                return motion;
            }
            if motor.kind == MotorKind::DirectSeparate && !turning(motor.field) {
                motion.fault = Some(Fault::MissingField);
                return motion;
            }
            let mut right = positive(nets, 0);
            if motor.kind == MotorKind::DirectSeparate {
                right = right == positive(nets, 2);
            }
            motion.spin = if right { Spin::Right } else { Spin::Left };
        }
        MotorKind::Three | MotorKind::StarDelta => {
            let lines: Vec<u32> = (0..3).map(|at| terminal(nets, at)).collect();
            if !lines.iter().any(|&root| live(root)) {
                return motion;
            }
            let phases: Vec<Option<usize>> = lines.iter().map(|&root| phase(root)).collect();
            let [Some(u), Some(v), Some(w)] = phases[..] else {
                motion.fault = Some(Fault::MissingPhase);
                return motion;
            };
            if u == v || v == w || u == w {
                motion.fault = Some(Fault::RepeatedPhase);
                return motion;
            }
            if motor.kind == MotorKind::StarDelta {
                let more: Vec<u32> = (3..6).map(|at| terminal(nets, at)).collect();
                let star = more[0] == more[1] && more[1] == more[2] && phase(more[0]).is_none();
                let delta = lines[0] == more[2] && lines[1] == more[0] && lines[2] == more[1];
                motion.connection = if star {
                    Some(Connection::Star)
                } else if delta {
                    Some(Connection::Delta)
                } else {
                    motion.fault = Some(Fault::Winding);
                    return motion;
                };
            }
            let inversions = [(u, v), (v, w), (u, w)].iter().filter(|(a, b)| a > b).count();
            motion.spin = if inversions % 2 == 0 { Spin::Right } else { Spin::Left };
            motion.fault = unearthed(nets).then_some(Fault::Unearthed);
        }
    }
    motion
}

fn short_path<'a>(
    circuit: &Circuit,
    closed: impl Iterator<Item = &'a Switch>,
    (one, other): (usize, usize),
) -> Vec<ComponentId> {
    let (from, to) = (circuit.conductors[one].net, circuit.conductors[other].net);
    if from == to {
        return Vec::new();
    }
    let closed: Vec<_> = closed.collect();
    let edges: Vec<_> = closed.iter().map(|s| s.nets).collect();
    let on_path = edges_between(circuit.nets, &edges, from, to);
    let found: BTreeSet<_> =
        closed.iter().zip(on_path).filter(|(_, on)| *on).map(|(s, _)| s.id.clone()).collect();
    found.into_iter().collect()
}
