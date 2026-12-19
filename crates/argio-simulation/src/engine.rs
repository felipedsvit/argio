use crate::compiler::{Circuit, Driver, Effect, Motor, Switch};
use crate::network::{Nets, edges_between};
use crate::{Connection, Fault, Halt, Motion, Speed, Spin};
use argio_catalog::{ContactState, MotorKind, NEUTRAL};
use argio_domain::ComponentId;
use std::collections::{BTreeMap, BTreeSet};

/// Chaves fechadas, cargas ativas e o próximo estado das bobinas para uma configuração.
pub(crate) struct Evaluation {
    pub(crate) switches: Vec<bool>,
    pub(crate) loads: Vec<bool>,
    pub(crate) coils: Vec<bool>,
    pub(crate) motors: Vec<Motion>,
    /// A direção do campo de cada motor de passo, em oitavos de volta, ou `None` sem bobina
    /// energizada e nos outros motores.
    pub(crate) fields: Vec<Option<u8>>,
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
    let resistors: Vec<(u32, u32)> = circuit
        .loads
        .iter()
        .zip(&edges)
        .filter(|(load, _)| matches!(load.effect, Effect::Bank))
        .map(|(_, &edge)| edge)
        .collect();
    let wiring = Wiring { circuit, roots: &roots, enabled: &enabled, resistors };
    let motors =
        circuit.motors.iter().map(|motor| motion(&wiring, motor, &mut nets, &loads)).collect();
    let fields =
        circuit.motors.iter().map(|motor| field(&wiring, motor, &mut nets, &loads)).collect();
    Ok(Evaluation { switches, loads, coils: next, motors, fields })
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

/// O que o motor sabe do circuito para decidir como gira.
struct Wiring<'a> {
    circuit: &'a Circuit,
    roots: &'a [u32],
    enabled: &'a [bool],
    /// Os resistores e seus pontos, que fecham o rotor sem serem alimentados.
    resistors: Vec<(u32, u32)>,
}

impl Wiring<'_> {
    /// Se a rede está em algum condutor vivo, que não seja o PE.
    fn live(&self, root: u32) -> bool {
        (0..self.roots.len()).any(|at| {
            self.enabled[at] && !self.circuit.conductors[at].earth && self.roots[at] == root
        })
    }

    /// O condutor de fase da rede: o primeiro que não é neutro nem terra.
    fn phase(&self, root: u32) -> Option<usize> {
        (0..self.roots.len()).find(|&at| {
            let conductor = self.circuit.conductors[at];
            self.enabled[at]
                && !conductor.earth
                && conductor.name != NEUTRAL
                && self.roots[at] == root
        })
    }

    /// O condutor vivo da rede, neutro inclusive.
    fn conductor(&self, root: u32) -> Option<usize> {
        (0..self.roots.len()).find(|&at| {
            self.enabled[at] && !self.circuit.conductors[at].earth && self.roots[at] == root
        })
    }

    /// A rede do PE da alimentação, se houver.
    fn earth(&self) -> Option<u32> {
        let at = self.circuit.conductors.iter().position(|c| c.earth)?;
        Some(self.roots[at])
    }

    /// Se as redes estão ligadas, direto ou por resistores.
    fn joined(&self, nets: &[u32]) -> bool {
        let mut reached = vec![nets[0]];
        let mut grew = true;
        while grew {
            grew = false;
            for &(a, b) in &self.resistors {
                for (from, to) in [(a, b), (b, a)] {
                    if reached.contains(&from) && !reached.contains(&to) {
                        reached.push(to);
                        grew = true;
                    }
                }
            }
        }
        nets.iter().all(|net| reached.contains(net))
    }
}

/// Os três terminais de fase de um enrolamento: parados se nenhum está vivo, o sentido pela ordem
/// dos condutores, ou o defeito. Uma ordem par de condutores, como `L1`, `L2`, `L3` ou `L2`, `L3`,
/// `L1`, gira à direita, e uma ordem ímpar, à esquerda.
fn drive(wiring: &Wiring<'_>, lines: [u32; 3]) -> Option<Result<Spin, Fault>> {
    if !lines.iter().any(|&root| wiring.live(root)) {
        return None;
    }
    let phases = lines.map(|root| wiring.phase(root));
    let [Some(u), Some(v), Some(w)] = phases else {
        return Some(Err(Fault::MissingPhase));
    };
    if u == v || v == w || u == w {
        return Some(Err(Fault::RepeatedPhase));
    }
    let inversions = [(u, v), (v, w), (u, w)].iter().filter(|(a, b)| a > b).count();
    Some(Ok(if inversions % 2 == 0 { Spin::Right } else { Spin::Left }))
}

/// A direção do campo de um motor de passo, em oitavos de volta, ou `None` com as bobinas
/// desenergizadas. Cada bobina vale `-1`, `0` ou `1`, e as duas juntas dão oito direções:
/// `A` sozinha é `0`, `A` com `B` é `1`, `B` sozinha é `2`, e assim por diante.
///
/// No bipolar, a bobina vale `1` com o positivo em `A+` (ou `B+`) e `-1` no contrário. No unipolar,
/// as duas metades de uma bobina valem `1` e `-1`, e juntas se anulam.
fn field(wiring: &Wiring<'_>, motor: &Motor, nets: &mut Nets, loads: &[bool]) -> Option<u8> {
    let on = |index: usize| i8::from(loads[motor.coils[index]]);
    let (a, b) = match motor.kind {
        MotorKind::StepperBipolar => {
            let mut sign = |coil: usize, terminal: usize| {
                if !loads[motor.coils[coil]] {
                    return 0;
                }
                let root = nets.find(motor.nets[terminal]);
                let positive = wiring.enabled[0]
                    && wiring.roots[0] == root
                    && !wiring.circuit.conductors[0].earth;
                if positive { 1 } else { -1 }
            };
            (sign(0, 0), sign(1, 2))
        }
        MotorKind::StepperUnipolar => (on(0) - on(1), on(2) - on(3)),
        MotorKind::Single
        | MotorKind::Three
        | MotorKind::StarDelta
        | MotorKind::DirectPermanent
        | MotorKind::DirectSeparate
        | MotorKind::TwoSpeed
        | MotorKind::Dahlander
        | MotorKind::WoundRotor
        | MotorKind::ThreeAsSingle => return None,
    };
    match (a, b) {
        (1, 0) => Some(0),
        (1, 1) => Some(1),
        (0, 1) => Some(2),
        (-1, 1) => Some(3),
        (-1, 0) => Some(4),
        (-1, -1) => Some(5),
        (0, -1) => Some(6),
        (1, -1) => Some(7),
        _ => None,
    }
}

/// Como o motor está, a partir das redes depois dos contatos fechados.
fn motion(wiring: &Wiring<'_>, motor: &Motor, nets: &mut Nets, loads: &[bool]) -> Motion {
    let mut at = |index: usize| nets.find(motor.nets[index]);
    let mut stopped = Motion::STOPPED;
    // Sem PE na alimentação, o terminal PE do motor não tem a que se ligar.
    let last = at(motor.nets.len() - 1);
    let unearthed = wiring.earth().is_some_and(|earth| earth != last);
    let on = |load: Option<usize>| load.is_some_and(|load| loads[load]);
    let finish = |mut found: Motion| {
        if found.fault.is_none() && found.spin != Spin::Stopped && unearthed {
            found.fault = Some(Fault::Unearthed);
        }
        found
    };
    let fail = |fault: Fault| Motion { fault: Some(fault), ..Motion::STOPPED };
    match motor.kind {
        MotorKind::Single => {
            if on(motor.load) {
                stopped.spin = Spin::On;
            }
            finish(stopped)
        }
        // O motor de passo só se move quando a sessão compara a direção do campo com a anterior.
        MotorKind::StepperBipolar | MotorKind::StepperUnipolar => stopped,
        MotorKind::DirectPermanent | MotorKind::DirectSeparate => {
            // O sentido vem da polaridade em `A1`: no positivo, gira à direita. No de excitação
            // independente, inverter o campo também inverte o sentido.
            let mut positive = |index: usize| {
                let root = at(index);
                wiring.enabled[0] && wiring.roots[0] == root && !wiring.circuit.conductors[0].earth
            };
            if !on(motor.load) {
                return stopped;
            }
            if motor.kind == MotorKind::DirectSeparate && !on(motor.field) {
                return fail(Fault::MissingField);
            }
            let mut right = positive(0);
            if motor.kind == MotorKind::DirectSeparate {
                right = right == positive(2);
            }
            stopped.spin = if right { Spin::Right } else { Spin::Left };
            stopped
        }
        MotorKind::Three | MotorKind::StarDelta => {
            let lines = [at(0), at(1), at(2)];
            let spin = match drive(wiring, lines) {
                None => return stopped,
                Some(Err(fault)) => return fail(fault),
                Some(Ok(spin)) => spin,
            };
            if motor.kind == MotorKind::StarDelta {
                let more = [at(3), at(4), at(5)];
                let star =
                    more[0] == more[1] && more[1] == more[2] && wiring.phase(more[0]).is_none();
                let delta = lines[0] == more[2] && lines[1] == more[0] && lines[2] == more[1];
                stopped.connection = if star {
                    Some(Connection::Star)
                } else if delta {
                    Some(Connection::Delta)
                } else {
                    return fail(Fault::Winding);
                };
            }
            stopped.spin = spin;
            finish(stopped)
        }
        MotorKind::TwoSpeed | MotorKind::Dahlander => {
            let (low, high) =
                (drive(wiring, [at(0), at(1), at(2)]), drive(wiring, [at(3), at(4), at(5)]));
            let (fed, speed) = match (low, high) {
                (None, None) => return stopped,
                (Some(_), Some(_)) => return fail(Fault::BothWindings),
                (Some(found), None) => (found, Speed::Low),
                (None, Some(found)) => (found, Speed::High),
            };
            let spin = match fed {
                Ok(spin) => spin,
                Err(fault) => return fail(fault),
            };
            // Na alta do Dahlander, o outro enrolamento fecha a dupla estrela: os três terminais
            // ficam ligados entre si. Com fase neles, a baixa também estaria alimentada, e os
            // dois enrolamentos alimentados já foram recusados acima.
            if motor.kind == MotorKind::Dahlander && speed == Speed::High {
                let tied = at(0) == at(1) && at(1) == at(2);
                if !tied {
                    return fail(Fault::Winding);
                }
            }
            stopped.spin = spin;
            stopped.speed = Some(speed);
            finish(stopped)
        }
        MotorKind::WoundRotor => {
            let spin = match drive(wiring, [at(0), at(1), at(2)]) {
                None => return stopped,
                Some(Err(fault)) => return fail(fault),
                Some(Ok(spin)) => spin,
            };
            let rotor = [at(3), at(4), at(5)];
            if rotor.iter().any(|&root| wiring.live(root)) {
                return fail(Fault::Winding);
            }
            if !wiring.joined(&rotor) {
                return fail(Fault::RotorOpen);
            }
            let direct = rotor[0] == rotor[1] && rotor[1] == rotor[2];
            stopped.spin = spin;
            stopped.speed = Some(if direct { Speed::High } else { Speed::Low });
            finish(stopped)
        }
        MotorKind::ThreeAsSingle => {
            let [u, v, w] = [at(0), at(1), at(2)];
            if ![u, v, w].iter().any(|&root| wiring.live(root)) {
                return stopped;
            }
            let (Some(one), Some(other)) = (wiring.conductor(u), wiring.conductor(v)) else {
                return fail(Fault::MissingPhase);
            };
            if one == other {
                return fail(Fault::RepeatedPhase);
            }
            stopped.spin = if w == u {
                Spin::Right
            } else if w == v {
                Spin::Left
            } else {
                return fail(Fault::MissingCapacitor);
            };
            finish(stopped)
        }
    }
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
