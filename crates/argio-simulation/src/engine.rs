use crate::compiler::{Circuit, Conductor, Driver, Effect, Feed, Motor, Switch};
use crate::network::{Nets, edges_between};
use crate::{Connection, Fault, Halt, Motion, Speed, Spin};
use argio_catalog::{ContactState, MotorKind, NEUTRAL, Polarity};
use argio_domain::ComponentId;
use std::collections::{BTreeMap, BTreeSet};

/// Chaves fechadas, cargas ativas e o próximo estado das bobinas para uma configuração.
pub(crate) struct Evaluation {
    pub(crate) switches: Vec<bool>,
    pub(crate) loads: Vec<bool>,
    pub(crate) coils: Vec<bool>,
    /// Se a bobina de cada relé de impulsos está energizada, na posição em [`Circuit::coils`].
    pub(crate) pulses: Vec<bool>,
    pub(crate) motors: Vec<Motion>,
    /// A direção do campo de cada motor de passo, em oitavos de volta, ou `None` sem bobina
    /// energizada e nos outros motores.
    pub(crate) fields: Vec<Option<u8>>,
    /// Se a saída de cada conversor existe, em [`Circuit::converters`].
    pub(crate) outputs: Vec<bool>,
}

/// Um condutor vivo em uma rede. O mesmo condutor aparece em mais de uma quando passa por diodos.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Point {
    root: u32,
    /// O condutor, em [`Circuit::conductors`].
    at: usize,
}

/// Onde cada condutor chega, com os contatos na posição atual.
struct Potentials<'a> {
    circuit: &'a Circuit,
    points: Vec<Point>,
    /// Quantos dos primeiros pontos são os dos próprios condutores, sem passar por diodo.
    wired: usize,
    /// Os diodos que conduzem, em [`Circuit::diodes`].
    conducting: Vec<usize>,
}

impl<'a> Potentials<'a> {
    /// Os condutores ligados chegam às suas redes, e os de corrente contínua passam pelos diodos: o
    /// positivo do anodo para o catodo, e o negativo no sentido contrário.
    fn new(circuit: &'a Circuit, roots: &[u32], enabled: &[bool], diodes: &[(u32, u32)]) -> Self {
        let mut points: Vec<_> = (0..roots.len())
            .filter(|&at| enabled[at])
            .map(|at| Point { root: roots[at], at })
            .collect();
        let wired = points.len();
        let mut conducting = vec![];
        let mut next = 0;
        // Cada ponto novo é visitado uma vez, e um condutor só chega uma vez a cada rede.
        while let Some(&Point { root, at }) = points.get(next) {
            next += 1;
            for (index, &(anode, cathode)) in diodes.iter().enumerate() {
                let to = match circuit.conductors[at].polarity {
                    Some(Polarity::Positive) if root == anode => cathode,
                    Some(Polarity::Negative) if root == cathode => anode,
                    _ => continue,
                };
                conducting.push(index);
                let point = Point { root: to, at };
                if !points.contains(&point) {
                    points.push(point);
                }
            }
        }
        Self { circuit, points, wired, conducting }
    }

    fn conductor(&self, point: Point) -> Conductor {
        self.circuit.conductors[point.at]
    }

    /// Os condutores vivos de uma rede, sem o PE.
    fn live_at(&self, root: u32) -> impl Iterator<Item = Point> + Clone + '_ {
        let here = self.points.iter().copied().filter(move |point| point.root == root);
        here.filter(|&point| !self.conductor(point).earth)
    }

    fn live(&self, root: u32) -> bool {
        self.live_at(root).next().is_some()
    }

    /// Como uma carga entre as duas redes é alimentada: por dois condutores vivos distintos do mesmo
    /// sistema. Devolve se a corrente é contínua, ou `None` se não é alimentada.
    fn fed(&self, (a, b): (u32, u32)) -> Option<bool> {
        if a == b {
            return None;
        }
        self.live_at(a).find_map(|one| {
            let system = self.conductor(one).system;
            let mut others = self.live_at(b);
            let same =
                |&other: &Point| other.at != one.at && self.conductor(other).system == system;
            others.find(same).map(|_| self.conductor(one).polarity.is_some())
        })
    }

    /// O condutor de fase da rede: o primeiro que não é neutro, nem terra, nem de corrente contínua.
    fn phase(&self, root: u32) -> Option<usize> {
        let mut here = self.live_at(root);
        let is_phase = |&point: &Point| {
            let conductor = self.conductor(point);
            conductor.name != NEUTRAL && conductor.polarity.is_none()
        };
        here.find(is_phase).map(|point| point.at)
    }

    /// Se a rede está no positivo de uma alimentação de corrente contínua.
    fn positive(&self, root: u32) -> bool {
        let mut here = self.live_at(root);
        here.any(|point| self.conductor(point).polarity == Some(Polarity::Positive))
    }

    /// As três fases de um enrolamento ou de uma entrada: nenhuma, se nada chega às redes, os três
    /// condutores, ou o defeito.
    fn phases(&self, lines: [u32; 3]) -> Option<Result<[usize; 3], Fault>> {
        if !lines.iter().any(|&root| self.live(root)) {
            return None;
        }
        let [Some(u), Some(v), Some(w)] = lines.map(|root| self.phase(root)) else {
            return Some(Err(Fault::MissingPhase));
        };
        let system = |at: usize| self.circuit.conductors[at].system;
        Some(if u == v || v == w || u == w {
            Err(Fault::RepeatedPhase)
        } else if system(u) != system(v) || system(v) != system(w) {
            // Fases de alimentações isoladas não fecham o circuito.
            Err(Fault::MissingPhase)
        } else {
            Ok([u, v, w])
        })
    }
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
    let diodes: Vec<_> =
        circuit.diodes.iter().map(|d| (nets.find(d.anode), nets.find(d.cathode))).collect();
    let phases: Vec<Option<[u32; 3]>> = circuit
        .conductors
        .iter()
        .map(|conductor| match conductor.gate?.feed {
            Feed::Load(_) => None,
            Feed::Phases(lines) => Some(lines.map(|net| nets.find(net))),
        })
        .collect();
    // O secundário de um transformador só existe com o primário alimentado, e a saída de um
    // conversor, com a entrada. Começam desligados e ligam aos poucos, até nada mudar: um
    // transformador no secundário de outro entra na rodada seguinte. Os comandos dos variadores são
    // do estado anterior, como as bobinas, e por isso não há como ligar e desligar aqui.
    let mut enabled: Vec<bool> = circuit.conductors.iter().map(|c| c.gate.is_none()).collect();
    let mut potentials = Potentials::new(circuit, &roots, &enabled, &diodes);
    loop {
        let is_on = |(conductor, lines): (&Conductor, &Option<[u32; 3]>)| {
            let Some(gate) = conductor.gate else { return true };
            let fed = match (gate.feed, lines) {
                (Feed::Load(load), _) => potentials.fed(edges[load]) == Some(false),
                (Feed::Phases(_), Some(lines)) => {
                    matches!(potentials.phases(*lines), Some(Ok(_)))
                }
                (Feed::Phases(_), None) => false,
            };
            let turn = gate.inverted.is_none_or(|wanted| {
                let order = lines.and_then(|lines| potentials.phases(lines));
                matches!(order, Some(Ok(order)) if is_inverted(order) == wanted)
            });
            fed && turn && gate.command.is_none_or(|(on, off)| coils[on] && !coils[off])
        };
        let next: Vec<bool> = circuit.conductors.iter().zip(&phases).map(is_on).collect();
        if next == enabled {
            break;
        }
        enabled = next;
        potentials = Potentials::new(circuit, &roots, &enabled, &diodes);
    }
    let mut loads: Vec<bool> = edges.iter().map(|&edge| potentials.fed(edge).is_some()).collect();
    check_shorts(&potentials, || closed())?;
    star_banks(&potentials, &edges, &mut loads);
    let series = series(&potentials, &roots, &edges, &diodes, &loads);
    if !series.is_empty() {
        return Err(Halt::Series(series));
    }
    // Uma bobina de relé segue a própria carga. Uma biestável só muda com as suas duas cargas:
    // ligar com o par de ligar, desligar com o de desligar, e desligar vence se os dois.
    let mut next = coils.to_vec();
    let (mut set, mut reset) = (vec![false; coils.len()], vec![false; coils.len()]);
    let mut pulses = vec![false; coils.len()];
    for (load, &active) in circuit.loads.iter().zip(&loads) {
        match load.effect {
            Effect::Relay(coil) | Effect::Command(coil) => next[coil] = active,
            Effect::Set(coil) => set[coil] |= active,
            Effect::Reset(coil) => reset[coil] |= active,
            Effect::Toggle(coil) => pulses[coil] |= active,
            Effect::Lamp
            | Effect::Spin
            | Effect::Bank
            | Effect::Input
            | Effect::Count(_)
            | Effect::Clear(_) => {}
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
    let earth = circuit.conductors.iter().position(|conductor| conductor.earth);
    let wiring = Wiring { potentials: &potentials, earth: earth.map(|at| roots[at]), resistors };
    let motors =
        circuit.motors.iter().map(|motor| motion(&wiring, motor, &mut nets, &edges)).collect();
    let fields =
        circuit.motors.iter().map(|motor| field(&wiring, motor, &mut nets, &edges)).collect();
    let outputs = circuit
        .converters
        .iter()
        .map(|converter| {
            let mut own = circuit.conductors.iter().zip(&enabled);
            own.any(|(conductor, on)| *on && conductor.system == converter.system)
        })
        .collect();
    Ok(Evaluation { switches, loads, coils: next, pulses, motors, fields, outputs })
}

/// Recusa dois condutores vivos na mesma rede.
///
/// Um condutor junto do PE é curto com a terra, e vale mesmo se outros condutores vivos também
/// estiverem na rede. Só depois vêm dois condutores vivos juntos, sem o PE. Dois sistemas na mesma
/// rede, como o secundário ligado à fonte, também são curto. Através de um diodo, só há curto com o
/// outro polo da mesma alimentação ou com o PE: dois positivos podem alimentar o mesmo ponto.
fn check_shorts<'a, I: Iterator<Item = &'a Switch>>(
    potentials: &Potentials<'_>,
    closed: impl Fn() -> I,
) -> Result<(), Halt> {
    let points = &potentials.points;
    let clash = |earth: bool| {
        let pairs = (0..points.len()).flat_map(|a| (a + 1..points.len()).map(move |b| (a, b)));
        let mut found = pairs.filter(|&(a, b)| {
            let (one, other) = (potentials.conductor(points[a]), potentials.conductor(points[b]));
            let wired = a.max(b) < potentials.wired;
            points[a].root == points[b].root
                && points[a].at != points[b].at
                && (one.earth || other.earth) == earth
                && (earth || wired || one.system == other.system)
        });
        found.next().map(|(a, b)| (points[a].at, points[b].at))
    };
    if let Some(ends) = clash(true) {
        return Err(Halt::EarthShort(short_path(potentials, closed(), ends)));
    }
    if let Some(ends) = clash(false) {
        return Err(Halt::Short(short_path(potentials, closed(), ends)));
    }
    Ok(())
}

/// As cargas em série, que o modelo não calcula: no caminho entre dois condutores vivos da mesma
/// alimentação, sem estar ligadas direto a eles. Os demais condutores têm potencial fixo e não
/// formam caminho entre os dois.
fn series(
    potentials: &Potentials<'_>,
    roots: &[u32],
    edges: &[(u32, u32)],
    diodes: &[(u32, u32)],
    loads: &[bool],
) -> Vec<ComponentId> {
    let circuit = potentials.circuit;
    let points: Vec<Point> =
        potentials.points.iter().copied().filter(|&p| !potentials.conductor(p).earth).collect();
    let fixed: BTreeSet<u32> =
        roots.iter().copied().chain(points.iter().map(|point| point.root)).collect();
    let edges_and_diodes: Vec<_> =
        edges.iter().copied().chain(between_loads(potentials, &fixed, edges, diodes)).collect();
    let mut on_path = vec![false; edges_and_diodes.len()];
    for (index, from) in points.iter().enumerate() {
        for to in &points[index + 1..] {
            let same_system =
                potentials.conductor(*from).system == potentials.conductor(*to).system;
            if !same_system || from.at == to.at || from.root == to.root {
                continue;
            }
            let other = |root: u32| fixed.contains(&root) && root != from.root && root != to.root;
            let kept: Vec<usize> = (0..edges_and_diodes.len())
                .filter(|&e| !other(edges_and_diodes[e].0) && !other(edges_and_diodes[e].1))
                .collect();
            let among: Vec<_> = kept.iter().map(|&e| edges_and_diodes[e]).collect();
            let found = edges_between(circuit.nets, &among, from.root, to.root);
            for (&e, found) in kept.iter().zip(found) {
                on_path[e] |= found;
            }
        }
    }
    let stuck = circuit.loads.iter().zip(loads.iter().zip(on_path));
    stuck.filter(|&(_, (&on, on_path))| on_path && !on).map(|(load, _)| load.id.clone()).collect()
}

/// Os diodos entre duas cargas, por onde passaria corrente: o positivo chega ao anodo por uma, e o
/// negativo ao catodo por outra.
fn between_loads(
    potentials: &Potentials<'_>,
    fixed: &BTreeSet<u32>,
    edges: &[(u32, u32)],
    diodes: &[(u32, u32)],
) -> Vec<(u32, u32)> {
    let reach = |sign: Polarity, system: usize| {
        let start = potentials.points.iter().filter(|&&point| {
            let conductor = potentials.conductor(point);
            conductor.polarity == Some(sign) && conductor.system == system
        });
        let mut reached: Vec<u32> = start.map(|point| point.root).collect();
        let mut next = 0;
        while let Some(&root) = reached.get(next) {
            next += 1;
            let through = edges.iter().flat_map(|&(a, b)| [(a, b), (b, a)]);
            let forward = diodes.iter().map(|&(anode, cathode)| match sign {
                Polarity::Positive => (anode, cathode),
                Polarity::Negative => (cathode, anode),
            });
            for (_, to) in through.chain(forward).filter(|&(from, _)| from == root) {
                if !fixed.contains(&to) && !reached.contains(&to) {
                    reached.push(to);
                }
            }
        }
        reached
    };
    if diodes.is_empty() {
        return vec![];
    }
    let systems: BTreeSet<usize> = potentials
        .points
        .iter()
        .map(|&point| potentials.conductor(point))
        .filter(|conductor| conductor.polarity.is_some())
        .map(|conductor| conductor.system)
        .collect();
    let mut found = vec![];
    for system in systems {
        let (plus, minus) = (reach(Polarity::Positive, system), reach(Polarity::Negative, system));
        let passes = |&&(anode, cathode): &&(u32, u32)| {
            let free = !fixed.contains(&anode) && !fixed.contains(&cathode);
            free && plus.contains(&anode) && minus.contains(&cathode)
        };
        found.extend(diodes.iter().filter(passes).copied());
    }
    found
}

/// Os resistores de um banco ligados em estrela, com o ponto comum flutuando, conduzem quando ao
/// menos dois deles chegam a condutores vivos diferentes: a corrente passa por um e volta pelo
/// outro.
fn star_banks(potentials: &Potentials<'_>, edges: &[(u32, u32)], loads: &mut [bool]) {
    let circuit = potentials.circuit;
    let mut groups: BTreeMap<(&ComponentId, u32), Vec<(usize, usize)>> = BTreeMap::new();
    for (index, load) in circuit.loads.iter().enumerate() {
        if !matches!(load.effect, Effect::Bank) {
            continue;
        }
        let (a, b) = edges[index];
        let conductor = |root: u32| potentials.live_at(root).next().map(|point| point.at);
        let (center, end) = match (conductor(a), conductor(b)) {
            (Some(end), None) => (b, end),
            (None, Some(end)) => (a, end),
            (Some(_), Some(_)) | (None, None) => continue,
        };
        groups.entry((&load.id, center)).or_default().push((index, end));
    }
    for group in groups.values() {
        let ends: BTreeSet<usize> = group.iter().map(|&(_, end)| end).collect();
        if ends.len() >= 2 {
            for &(index, _) in group {
                loads[index] = true;
            }
        }
    }
}

/// O que o motor sabe do circuito para decidir como gira.
struct Wiring<'a> {
    potentials: &'a Potentials<'a>,
    /// A rede do PE da alimentação, se houver.
    earth: Option<u32>,
    /// Os resistores e seus pontos, que fecham o rotor sem serem alimentados.
    resistors: Vec<(u32, u32)>,
}

impl Wiring<'_> {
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
    Some(
        wiring
            .potentials
            .phases(lines)?
            .map(|order| if is_inverted(order) { Spin::Left } else { Spin::Right }),
    )
}

/// Se a ordem de três fases é inversa: um número ímpar de trocas em relação à dos condutores.
fn is_inverted([u, v, w]: [usize; 3]) -> bool {
    [(u, v), (v, w), (u, w)].iter().filter(|(a, b)| a > b).count() % 2 == 1
}

/// A direção do campo de um motor de passo, em oitavos de volta, ou `None` com as bobinas
/// desenergizadas. Cada bobina vale `-1`, `0` ou `1`, e as duas juntas dão oito direções:
/// `A` sozinha é `0`, `A` com `B` é `1`, `B` sozinha é `2`, e assim por diante.
///
/// No bipolar, a bobina vale `1` com o positivo em `A+` (ou `B+`) e `-1` no contrário. No unipolar,
/// as duas metades de uma bobina valem `1` e `-1`, e juntas se anulam.
fn field(wiring: &Wiring<'_>, motor: &Motor, nets: &mut Nets, edges: &[(u32, u32)]) -> Option<u8> {
    let fed = |index: usize| wiring.potentials.fed(edges[motor.coils[index]]) == Some(true);
    let on = |index: usize| i8::from(fed(index));
    let (a, b) = match motor.kind {
        MotorKind::StepperBipolar => {
            let mut sign = |coil: usize, terminal: usize| {
                if !fed(coil) {
                    return 0;
                }
                let root = nets.find(motor.nets[terminal]);
                if wiring.potentials.positive(root) { 1 } else { -1 }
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
fn motion(wiring: &Wiring<'_>, motor: &Motor, nets: &mut Nets, edges: &[(u32, u32)]) -> Motion {
    let potentials = wiring.potentials;
    let mut at = |index: usize| nets.find(motor.nets[index]);
    let mut stopped = Motion::STOPPED;
    // Sem PE na alimentação, o terminal PE do motor não tem a que se ligar.
    let last = at(motor.nets.len() - 1);
    let unearthed = wiring.earth.is_some_and(|earth| earth != last);
    let fed = |load: Option<usize>| load.and_then(|load| potentials.fed(edges[load]));
    let finish = |mut found: Motion| {
        if found.fault.is_none() && found.spin != Spin::Stopped && unearthed {
            found.fault = Some(Fault::Unearthed);
        }
        found
    };
    let fail = |fault: Fault| Motion { fault: Some(fault), ..Motion::STOPPED };
    match motor.kind {
        MotorKind::Single => {
            match fed(motor.load) {
                Some(true) => return fail(Fault::WrongCurrent),
                Some(false) => stopped.spin = Spin::On,
                None => {}
            }
            finish(stopped)
        }
        // O motor de passo só se move quando a sessão compara a direção do campo com a anterior.
        MotorKind::StepperBipolar | MotorKind::StepperUnipolar => {
            let alternating = motor.coils.iter().any(|&coil| fed(Some(coil)) == Some(false));
            if alternating { fail(Fault::WrongCurrent) } else { stopped }
        }
        MotorKind::DirectPermanent | MotorKind::DirectSeparate => {
            // O sentido vem da polaridade em `A1`: no positivo, gira à direita. No de excitação
            // independente, inverter o campo também inverte o sentido.
            let (armature, winding) = (fed(motor.load), fed(motor.field));
            if armature == Some(false) || winding == Some(false) {
                return fail(Fault::WrongCurrent);
            }
            if armature.is_none() {
                return stopped;
            }
            if motor.kind == MotorKind::DirectSeparate && winding.is_none() {
                return fail(Fault::MissingField);
            }
            let mut positive = |index: usize| potentials.positive(at(index));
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
                    more[0] == more[1] && more[1] == more[2] && potentials.phase(more[0]).is_none();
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
            if rotor.iter().any(|&root| potentials.live(root)) {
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
            if ![u, v, w].iter().any(|&root| potentials.live(root)) {
                return stopped;
            }
            if !potentials.live(u) || !potentials.live(v) {
                return fail(Fault::MissingPhase);
            }
            match potentials.fed((u, v)) {
                Some(true) => return fail(Fault::WrongCurrent),
                Some(false) => {}
                None if u == v => return fail(Fault::RepeatedPhase),
                None => return fail(Fault::MissingPhase),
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
    potentials: &Potentials<'_>,
    closed: impl Iterator<Item = &'a Switch>,
    (one, other): (usize, usize),
) -> Vec<ComponentId> {
    let circuit = potentials.circuit;
    let (from, to) = (circuit.conductors[one].net, circuit.conductors[other].net);
    if from == to {
        return Vec::new();
    }
    let switches = closed.map(|switch| (&switch.id, switch.nets));
    let conducting = potentials.conducting.iter().map(|&index| &circuit.diodes[index]);
    let diodes = conducting.map(|diode| (&diode.id, (diode.anode, diode.cathode)));
    let parts: Vec<_> = switches.chain(diodes).collect();
    let edges: Vec<_> = parts.iter().map(|(_, nets)| *nets).collect();
    let on_path = edges_between(circuit.nets, &edges, from, to);
    let found: BTreeSet<_> =
        parts.iter().zip(on_path).filter(|(_, on)| *on).map(|((id, _), _)| (*id).clone()).collect();
    found.into_iter().collect()
}
