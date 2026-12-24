use crate::network::Nets;
use crate::{Blocker, Warning};
use argio_catalog::{
    Actuator, CheckedDocument, ContactState, DRIVE_COMMANDS, EARTH, ElectricalRole, MotorKind,
    Output, Polarity, Timing,
};
use argio_domain::{ComponentId, Document, Endpoint, JunctionId, Label};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct Switch {
    pub(crate) id: ComponentId,
    /// Posição do caminho entre os do componente.
    pub(crate) path: usize,
    pub(crate) nets: (u32, u32),
    pub(crate) rest: ContactState,
    pub(crate) driver: Driver,
}

#[derive(Clone, Copy)]
pub(crate) enum Driver {
    /// O próprio botão.
    Button,
    /// O disparo manual, com rearme independente dos botões pressionados.
    Trip,
    /// Índice da bobina em [`Circuit::coils`].
    Coil(usize),
    /// Índice do temporizador em [`Circuit::timers`], que muda com atraso.
    Timed(usize),
}

/// Um contato temporizado: a bobina que o comanda e os atrasos, em milissegundos, para cada
/// sentido. Zero quando o contato não atrasa naquele sentido.
pub(crate) struct Timer {
    pub(crate) coil: usize,
    pub(crate) on: u64,
    pub(crate) off: u64,
}

/// O que uma carga faz com o circuito, além de estar acesa.
#[derive(Clone, Copy)]
pub(crate) enum Effect {
    /// Só acende, como uma lâmpada ou um resistor.
    Lamp,
    /// Bobina de relé, em [`Circuit::coils`]: vale enquanto a carga estiver alimentada.
    Relay(usize),
    /// Liga a bobina biestável de mesmo índice.
    Set(usize),
    /// Desliga a bobina biestável de mesmo índice.
    Reset(usize),
    /// Bobina de relé de impulsos, em [`Circuit::coils`]: cada energização troca o estado.
    Toggle(usize),
    /// Entrada de contagem, em [`Circuit::counters`].
    Count(usize),
    /// Entrada que zera, em [`Circuit::counters`].
    Clear(usize),
    /// Motor monofásico: só gira, e quem diz como é [`Motor`].
    Spin,
    /// Entrada de um conversor: consome, e quem aparece é a saída.
    Input,
    /// Comando de um variador, em [`Circuit::coils`].
    Command(usize),
    /// Elemento de um banco de resistores: pode conduzir pelo ponto comum de uma estrela.
    Bank,
}

/// Um motor, com a rede de cada terminal na ordem do catálogo.
pub(crate) struct Motor {
    pub(crate) id: ComponentId,
    pub(crate) kind: MotorKind,
    pub(crate) nets: Vec<u32>,
    /// A carga do par `U1`-`U2` de um monofásico, ou da armadura de um de corrente contínua.
    pub(crate) load: Option<usize>,
    /// A carga do campo, em um motor de excitação independente.
    pub(crate) field: Option<usize>,
    /// As cargas das bobinas de um motor de passo: as duas bobinas de um bipolar, ou as quatro
    /// metades de um unipolar, na ordem `A`, `B` ou `A1`, `A2`, `B1`, `B2`.
    pub(crate) coils: Vec<usize>,
}

pub(crate) struct Load {
    pub(crate) id: ComponentId,
    pub(crate) nets: (u32, u32),
    pub(crate) effect: Effect,
    /// Posição da carga entre as do componente: o elemento de um banco, ou o par de uma bobina
    /// biestável ou de um contador.
    pub(crate) part: usize,
}

/// Um ponto de alimentação: o positivo ou o negativo de corrente contínua, ou um condutor de
/// corrente alternada. Uma carga só é alimentada entre dois condutores distintos que não sejam o
/// de proteção.
#[derive(Clone, Copy)]
pub(crate) struct Conductor {
    /// O nome: `+` e `-` em corrente contínua, ou o do terminal da alimentação.
    pub(crate) name: &'static str,
    pub(crate) net: u32,
    /// Se é o condutor de proteção (PE), que nunca alimenta uma carga.
    pub(crate) earth: bool,
    /// O sinal, em corrente contínua. `None` em corrente alternada.
    pub(crate) polarity: Option<Polarity>,
    /// O que precisa ocorrer para o condutor existir, no secundário de um transformador e na saída
    /// de um conversor.
    pub(crate) gate: Option<Gate>,
    /// A alimentação a que pertence: zero para a fonte, e uma por secundário. Uma carga só é
    /// alimentada entre condutores do mesmo sistema.
    pub(crate) system: usize,
}

/// O que liga os condutores que não são da fonte.
#[derive(Clone, Copy)]
pub(crate) struct Gate {
    pub(crate) feed: Feed,
    /// As bobinas de comando de um variador: a que precisa estar ligada e a que precisa estar
    /// desligada.
    pub(crate) command: Option<(usize, usize)>,
    /// Se o condutor só existe com as fases da entrada em uma sequência: a direta ou a inversa. É
    /// como um transformador trifásico repassa o sentido de giro.
    pub(crate) inverted: Option<bool>,
}

/// A entrada que alimenta um transformador ou conversor, sempre em corrente alternada.
#[derive(Clone, Copy)]
pub(crate) enum Feed {
    /// A carga entre dois condutores.
    Load(usize),
    /// As redes das três fases, que precisam ser distintas.
    Phases([u32; 3]),
}

/// Um conversor e os seus condutores.
pub(crate) struct Converter {
    pub(crate) id: ComponentId,
    /// A alimentação que ele cria, como em [`Conductor::system`].
    pub(crate) system: usize,
}

/// Um diodo, do anodo para o catodo.
pub(crate) struct Diode {
    pub(crate) id: ComponentId,
    pub(crate) anode: u32,
    pub(crate) cathode: u32,
}

/// Circuito executável, independente do documento de origem.
pub struct Circuit {
    pub(crate) nets: u32,
    /// Os condutores da alimentação, em ordem de nome, ou o positivo e o negativo.
    pub(crate) conductors: Vec<Conductor>,
    pub(crate) switches: Vec<Switch>,
    pub(crate) loads: Vec<Load>,
    /// Bobinas de relé, biestáveis e de impulsos, em ordem de identificador, e depois os comandos
    /// dos relés com contato, das partidas eletrônicas e dos variadores.
    pub(crate) coils: Vec<ComponentId>,
    /// Se cada bobina de [`Circuit::coils`] guarda o estado: a biestável e a de impulsos.
    pub(crate) latching: Vec<bool>,
    pub(crate) counters: Vec<ComponentId>,
    /// Os motores, em ordem de identificador.
    pub(crate) motors: Vec<Motor>,
    pub(crate) timers: Vec<Timer>,
    pub(crate) converters: Vec<Converter>,
    pub(crate) diodes: Vec<Diode>,
    warnings: Vec<Warning>,
}

impl Circuit {
    /// Situações suspeitas que não impedem a simulação.
    #[must_use]
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// Se o papel é o de uma bobina que comanda contatos vinculados.
fn is_coil(role: ElectricalRole) -> bool {
    matches!(
        role,
        ElectricalRole::Coil { .. } | ElectricalRole::Latch { .. } | ElectricalRole::Impulse { .. }
    )
}

/// Prepara o circuito ou devolve todos os impedimentos encontrados.
///
/// # Errors
///
/// Um ou mais [`Blocker`], sempre na mesma ordem para o mesmo documento.
pub fn compile(document: &CheckedDocument) -> Result<Circuit, Vec<Blocker>> {
    let blockers = blockers(document);
    if !blockers.is_empty() {
        return Err(blockers);
    }
    let (nets, net_of) = nets(document);
    let coils: BTreeMap<&ComponentId, usize> = document
        .roles()
        .filter(|(.., role)| is_coil(*role))
        .enumerate()
        .map(|(i, (id, ..))| (id, i))
        .collect();
    let mut latching: Vec<bool> = document
        .roles()
        .filter(|(.., role)| is_coil(*role))
        .map(|(.., role)| {
            matches!(role, ElectricalRole::Latch { .. } | ElectricalRole::Impulse { .. })
        })
        .collect();
    let counters: Vec<ComponentId> = document
        .roles()
        .filter(|(.., role)| matches!(role, ElectricalRole::Counter { .. }))
        .map(|(id, ..)| id.clone())
        .collect();
    let (mut positive, mut negative, mut switches, mut loads) = (None, None, vec![], vec![]);
    let mut timers = vec![];
    let mut motors = vec![];
    let mut commands: Vec<ComponentId> = vec![];
    let mut derived: Vec<Conductor> = vec![];
    let (mut converters, mut diodes, mut systems) = (vec![], vec![], 1usize..);
    let mut mains: BTreeMap<&'static str, u32> = BTreeMap::new();
    for (id, component, role) in document.roles() {
        let mut ends = role.terminals().map(|t| net_of[&(id, t)]);
        let (a, b) = (ends.next().unwrap_or_default(), ends.next().unwrap_or_default());
        let pair = |[one, other]: [&str; 2]| (net_of[&(id, one)], net_of[&(id, other)]);
        match role {
            ElectricalRole::Source { .. } => (positive, negative) = (Some(a), Some(b)),
            ElectricalRole::Mains { .. } => {
                for terminal in role.terminals() {
                    mains.entry(terminal).or_insert(net_of[&(id, terminal)]);
                }
            }
            ElectricalRole::Pole { polarity: Polarity::Positive, .. } => positive = Some(a),
            ElectricalRole::Pole { polarity: Polarity::Negative, .. } => negative = Some(a),
            ElectricalRole::Button { actuator, .. } => {
                let driver = if actuator.trips_only() { Driver::Trip } else { Driver::Button };
                paths(&mut switches, (id, role), &net_of, driver);
                // Em um seletor, o segundo contato é o da posição de disparo.
                if actuator == Actuator::Selector
                    && let Some(second) = switches.last_mut()
                {
                    second.driver = Driver::Trip;
                }
            }
            ElectricalRole::Contact { timing, .. } => {
                if let Some(target) = component.coil.as_ref()
                    && let Some(&coil) = coils.get(target)
                {
                    let driver = if timing == Timing::Instant {
                        Driver::Coil(coil)
                    } else {
                        let delays =
                            document.document().components().get(target).and_then(|c| c.delays);
                        let (on, off) = delays
                            .map_or((0, 0), |d| (u64::from(d.on_ms()), u64::from(d.off_ms())));
                        timers.push(Timer {
                            coil,
                            on: if timing.on_energize() { on } else { 0 },
                            off: if timing.on_deenergize() { off } else { 0 },
                        });
                        Driver::Timed(timers.len() - 1)
                    };
                    paths(&mut switches, (id, role), &net_of, driver);
                }
            }
            ElectricalRole::Block { .. } | ElectricalRole::Through { .. } => {}
            ElectricalRole::Coil { .. } => {
                let effect = Effect::Relay(coils.get(id).copied().unwrap_or_default());
                loads.push(Load { id: id.clone(), nets: (a, b), effect, part: 0 });
            }
            ElectricalRole::Impulse { .. } => {
                let effect = Effect::Toggle(coils.get(id).copied().unwrap_or_default());
                loads.push(Load { id: id.clone(), nets: (a, b), effect, part: 0 });
            }
            ElectricalRole::Latch { set, reset, .. } => {
                let coil = coils.get(id).copied().unwrap_or_default();
                loads.push(Load {
                    id: id.clone(),
                    nets: pair(set),
                    effect: Effect::Set(coil),
                    part: 0,
                });
                loads.push(Load {
                    id: id.clone(),
                    nets: pair(reset),
                    effect: Effect::Reset(coil),
                    part: 0,
                });
            }
            ElectricalRole::Counter { count, clear, .. } => {
                let counter = counters.iter().position(|found| found == id).unwrap_or_default();
                loads.push(Load {
                    id: id.clone(),
                    nets: pair(count),
                    effect: Effect::Count(counter),
                    part: 0,
                });
                loads.push(Load {
                    id: id.clone(),
                    nets: pair(clear),
                    effect: Effect::Clear(counter),
                    part: 1,
                });
            }
            ElectricalRole::Motor { kind, .. } => {
                let one_load = matches!(
                    kind,
                    MotorKind::Single | MotorKind::DirectPermanent | MotorKind::DirectSeparate
                );
                let load = one_load.then(|| {
                    let spin = Effect::Spin;
                    loads.push(Load { id: id.clone(), nets: (a, b), effect: spin, part: 0 });
                    loads.len() - 1
                });
                let field = (kind == MotorKind::DirectSeparate).then(|| {
                    let nets = pair(["F1", "F2"]);
                    loads.push(Load { id: id.clone(), nets, effect: Effect::Spin, part: 1 });
                    loads.len() - 1
                });
                let windings: &[[&str; 2]] = match kind {
                    MotorKind::StepperBipolar => &[["A+", "A-"], ["B+", "B-"]],
                    MotorKind::StepperUnipolar => {
                        &[["AC", "A1"], ["AC", "A2"], ["BC", "B1"], ["BC", "B2"]]
                    }
                    MotorKind::Single
                    | MotorKind::Three
                    | MotorKind::StarDelta
                    | MotorKind::DirectPermanent
                    | MotorKind::DirectSeparate
                    | MotorKind::TwoSpeed
                    | MotorKind::Dahlander
                    | MotorKind::WoundRotor
                    | MotorKind::ThreeAsSingle => &[],
                };
                let coils = windings
                    .iter()
                    .enumerate()
                    .map(|(part, names)| {
                        loads.push(Load {
                            id: id.clone(),
                            nets: pair(*names),
                            effect: Effect::Spin,
                            part,
                        });
                        loads.len() - 1
                    })
                    .collect();
                let nets = role.terminals().map(|t| net_of[&(id, t)]).collect();
                motors.push(Motor { id: id.clone(), kind, nets, load, field, coils });
            }
            ElectricalRole::Lamp { .. }
            | ElectricalRole::Sounder { .. }
            | ElectricalRole::Brake { .. }
            | ElectricalRole::Solenoid { .. }
            | ElectricalRole::Emitter { .. } => {
                loads.push(Load { id: id.clone(), nets: (a, b), effect: Effect::Lamp, part: 0 });
            }
            ElectricalRole::Resistor { .. } => {
                loads.push(Load { id: id.clone(), nets: (a, b), effect: Effect::Bank, part: 0 });
            }
            ElectricalRole::Transformer { .. } if role.terminals().count() == 6 => {
                let at = |name| net_of[&(id, name)];
                let feed = Feed::Phases(["1", "2", "3"].map(at));
                let system = systems.next().unwrap_or_default();
                converters.push(Converter { id: id.clone(), system });
                // As duas sequências, e só a da entrada existe.
                for inverted in [false, true] {
                    let gate = Gate { feed, command: None, inverted: Some(inverted) };
                    let output = Output::Three(["4", "5", "6"]);
                    derived.extend(outputs(output, system, gate, inverted, at));
                }
            }
            ElectricalRole::Transformer { .. } => {
                // O primário é uma carga, e o secundário só existe enquanto ela estiver alimentada.
                loads.push(Load { id: id.clone(), nets: (a, b), effect: Effect::Lamp, part: 0 });
                let feed = Feed::Load(loads.len() - 1);
                let gate = Some(Gate { feed, command: None, inverted: None });
                let system = systems.next().unwrap_or_default();
                derived.extend(["B1", "B2"].map(|name| Conductor {
                    name,
                    net: net_of[&(id, name)],
                    earth: false,
                    polarity: None,
                    gate,
                    system,
                }));
            }
            ElectricalRole::Diode { .. } => {
                diodes.push(Diode { id: id.clone(), anode: a, cathode: b });
            }
            ElectricalRole::Starter { run, .. } | ElectricalRole::Relay { coil: run, .. } => {
                let coil = coils.len() + commands.len();
                commands.push(id.clone());
                let effect = Effect::Relay(coil);
                loads.push(Load { id: id.clone(), nets: pair(run), effect, part: 0 });
                paths(&mut switches, (id, role), &net_of, Driver::Coil(coil));
            }
            ElectricalRole::Converter { input, output, commanded, .. } => {
                let at = |name| net_of[&(id, name)];
                let feed = if let [one, two, three] = *input {
                    Feed::Phases([at(one), at(two), at(three)])
                } else {
                    loads.push(Load {
                        id: id.clone(),
                        nets: (a, b),
                        effect: Effect::Input,
                        part: 0,
                    });
                    Feed::Load(loads.len() - 1)
                };
                let system = systems.next().unwrap_or_default();
                converters.push(Converter { id: id.clone(), system });
                if commanded {
                    let first = coils.len() + commands.len();
                    let [forward, reverse, common] = DRIVE_COMMANDS;
                    for (index, name) in [forward, reverse].into_iter().enumerate() {
                        commands.push(id.clone());
                        let effect = Effect::Command(first + index);
                        let nets = pair([name, common]);
                        loads.push(Load { id: id.clone(), nets, effect, part: index + 1 });
                    }
                    let gate = |on, off| Gate {
                        feed,
                        command: Some((first + on, first + off)),
                        inverted: None,
                    };
                    derived.extend(outputs(output, system, gate(0, 1), false, at));
                    derived.extend(outputs(output, system, gate(1, 0), true, at));
                } else {
                    derived.extend(outputs(
                        output,
                        system,
                        Gate { feed, command: None, inverted: None },
                        false,
                        at,
                    ));
                }
            }
            ElectricalRole::ResistorBank { elements, .. } => {
                for (part, element) in elements.iter().enumerate() {
                    loads.push(Load {
                        id: id.clone(),
                        nets: pair(*element),
                        effect: Effect::Bank,
                        part,
                    });
                }
            }
        }
    }
    let conductors: Vec<Conductor> = if mains.is_empty() {
        let Some((positive, negative)) = positive.zip(negative) else {
            return Err(vec![Blocker::MissingSource]);
        };
        [("+", positive, Polarity::Positive), ("-", negative, Polarity::Negative)]
            .map(|(name, net, polarity)| Conductor {
                name,
                net,
                earth: false,
                polarity: Some(polarity),
                gate: None,
                system: 0,
            })
            .to_vec()
    } else {
        mains
            .iter()
            .map(|(&name, &net)| Conductor {
                name,
                net,
                earth: name == EARTH,
                polarity: None,
                gate: None,
                system: 0,
            })
            .collect()
    };
    let mut conductors = conductors;
    conductors.extend(derived);
    latching.resize(coils.len() + commands.len(), false);
    let mut warnings = warnings(document.document());
    let earthed: BTreeSet<&ComponentId> = loads
        .iter()
        .filter(|load| {
            [load.nets.0, load.nets.1]
                .iter()
                .any(|net| conductors.iter().any(|c| c.earth && c.net == *net))
        })
        .map(|load| &load.id)
        .collect();
    warnings.extend(earthed.into_iter().map(|id| Warning::EarthLoad(id.clone())));
    if conductors.iter().all(|conductor| conductor.polarity.is_none()) {
        warnings.extend(diodes.iter().map(|diode| Warning::DiodeWithoutDirect(diode.id.clone())));
    }
    Ok(Circuit {
        nets,
        conductors,
        switches,
        loads,
        coils: coils.into_keys().cloned().chain(commands).collect(),
        latching,
        counters,
        motors,
        timers,
        converters,
        diodes,
        warnings,
    })
}

/// Os condutores da saída de um conversor. No sentido contrário, a corrente contínua troca de sinal
/// e as três fases trocam as duas primeiras de lugar.
fn outputs(
    output: Output,
    system: usize,
    gate: Gate,
    reversed: bool,
    at: impl Fn(&'static str) -> u32,
) -> Vec<Conductor> {
    let one = |name, net, polarity| Conductor {
        name,
        net,
        earth: false,
        polarity,
        gate: Some(gate),
        system,
    };
    match output {
        Output::Direct([positive, negative]) => {
            let ends = if reversed { [negative, positive] } else { [positive, negative] };
            vec![
                one(ends[0], at(ends[0]), Some(Polarity::Positive)),
                one(ends[1], at(ends[1]), Some(Polarity::Negative)),
            ]
        }
        Output::Three([u, v, w]) => {
            let ends = if reversed { [v, u, w] } else { [u, v, w] };
            ends.map(|name| one(name, at(name), None)).to_vec()
        }
    }
}

/// Um interruptor por caminho do componente, todos com o mesmo acionamento.
fn paths(
    switches: &mut Vec<Switch>,
    (id, role): (&ComponentId, ElectricalRole),
    net_of: &NetOf<'_>,
    driver: Driver,
) {
    for (path, found) in role.paths().iter().enumerate() {
        let [one, other] = found.ends.map(|end| net_of[&(id, end)]);
        let (id, nets, rest) = (id.clone(), (one, other), found.rest);
        switches.push(Switch { id, path, nets, rest, driver });
    }
}

fn blockers(document: &CheckedDocument) -> Vec<Blocker> {
    let mut found = Vec::new();
    // Uma fonte de dois polos, ou polos avulsos dos dois sinais, mas não as duas formas.
    let (mut sources, mut signs) = (0, [false; 2]);
    let (mut alternating, mut live) = (Vec::new(), BTreeSet::new());
    // Motores de corrente contínua, que não se misturam com a corrente alternada.
    let mut direct: Vec<ComponentId> = Vec::new();
    let mut rectified = false;
    let supplies: Vec<_> = document
        .roles()
        .filter(|(id, _, role)| match role {
            ElectricalRole::Source { .. } => {
                sources += 1;
                true
            }
            ElectricalRole::Pole { polarity, .. } => {
                signs[usize::from(*polarity == Polarity::Negative)] = true;
                true
            }
            ElectricalRole::Motor { kind, .. } if !kind.alternating() => {
                direct.push((*id).clone());
                false
            }
            ElectricalRole::Converter { output, .. } => {
                alternating.push((*id).clone());
                rectified |= matches!(output, Output::Direct(_));
                false
            }
            ElectricalRole::Motor { .. }
            | ElectricalRole::Transformer { .. }
            | ElectricalRole::Starter { .. } => {
                alternating.push((*id).clone());
                false
            }
            ElectricalRole::Mains { .. } => {
                alternating.push((*id).clone());
                live.extend(role.terminals().filter(|&name| name != EARTH));
                false
            }
            ElectricalRole::Contact { .. }
            | ElectricalRole::Button { .. }
            | ElectricalRole::Block { .. }
            | ElectricalRole::Through { .. }
            | ElectricalRole::Coil { .. }
            | ElectricalRole::Latch { .. }
            | ElectricalRole::Impulse { .. }
            | ElectricalRole::Relay { .. }
            | ElectricalRole::Counter { .. }
            | ElectricalRole::ResistorBank { .. }
            | ElectricalRole::Brake { .. }
            | ElectricalRole::Lamp { .. }
            | ElectricalRole::Sounder { .. }
            | ElectricalRole::Resistor { .. }
            | ElectricalRole::Solenoid { .. }
            | ElectricalRole::Diode { .. }
            | ElectricalRole::Emitter { .. } => false,
        })
        .map(|(id, ..)| id.clone())
        .collect();
    // A saída de um retificador ou de uma fonte alimenta motores de corrente contínua.
    if rectified {
        direct.clear();
    }
    if !alternating.is_empty() {
        if supplies.is_empty() && direct.is_empty() {
            if live.len() < 2 {
                found.push(Blocker::MissingSource);
            }
        } else {
            let mut both = supplies;
            both.extend(alternating);
            both.extend(direct);
            both.sort();
            found.push(Blocker::MixedSupplies(both));
        }
    } else if sources == 0 && signs != [true; 2] {
        found.push(Blocker::MissingSource);
    } else if supplies.len() > 1 && sources > 0 {
        found.push(Blocker::MultipleSources(supplies));
    }
    let mut labels: BTreeMap<&Label, Vec<ComponentId>> = BTreeMap::new();
    for (id, component) in document.document().components() {
        labels.entry(&component.label).or_default().push(id.clone());
    }
    found.extend(
        labels
            .into_iter()
            .filter(|(_, ids)| ids.len() > 1)
            .map(|(label, ids)| Blocker::DuplicateLabel(label.clone(), ids)),
    );
    let wired: BTreeSet<(&ComponentId, &str)> = document
        .document()
        .wires()
        .values()
        .flat_map(|w| w.ends())
        .filter_map(|end| match end {
            Endpoint::Terminal(id, terminal) => Some((id, terminal.as_str())),
            Endpoint::Junction(_) => None,
        })
        .collect();
    for (id, component, role) in document.roles() {
        // Um condutor de alimentação sem fio é válido: a fonte oferece, e ninguém precisa usar.
        for terminal in role.terminals().filter(|&name| !role.is_optional(name)) {
            if !wired.contains(&(id, terminal)) {
                found.push(Blocker::LooseTerminal(id.clone(), terminal));
            }
        }
        if matches!(role, ElectricalRole::Contact { .. }) && component.coil.is_none() {
            found.push(Blocker::UnlinkedContact(id.clone()));
        }
    }
    found
}

fn warnings(document: &Document) -> Vec<Warning> {
    let mut degree: BTreeMap<&JunctionId, usize> =
        document.junctions().keys().map(|id| (id, 0)).collect();
    for end in document.wires().values().flat_map(|w| w.ends()) {
        if let Endpoint::Junction(id) = end {
            *degree.entry(id).or_default() += 1;
        }
    }
    degree
        .into_iter()
        .filter(|&(_, wires)| wires < 2)
        .map(|(id, _)| Warning::LooseJunction(id.clone()))
        .collect()
}

type NetOf<'a> = BTreeMap<(&'a ComponentId, &'static str), u32>;

/// Agrupa os terminais unidos por fios e junções. Os índices das redes são consecutivos.
fn nets(document: &CheckedDocument) -> (u32, NetOf<'_>) {
    let mut terminals: BTreeMap<(&ComponentId, &str), u32> = BTreeMap::new();
    let mut junctions: BTreeMap<&JunctionId, u32> = BTreeMap::new();
    let mut nodes = 0..;
    for (id, _, role) in document.roles() {
        terminals.extend(role.terminals().map(|t| (id, t)).zip(&mut nodes));
    }
    junctions.extend(document.document().junctions().keys().zip(&mut nodes));
    let mut sets = Nets::new(nodes.start);
    let node = |end: &Endpoint| match end {
        Endpoint::Terminal(id, terminal) => terminals[&(id, terminal.as_str())],
        Endpoint::Junction(id) => junctions[id],
    };
    for wire in document.document().wires().values() {
        sets.union(node(&wire.from), node(&wire.to));
    }
    // Todos os terminais de um borne são o mesmo ponto.
    for (id, _, role) in document.roles() {
        if matches!(role, ElectricalRole::Block { .. }) {
            let mut ends = role.terminals().map(|t| terminals[&(id, t)]);
            if let Some(first) = ends.next() {
                ends.for_each(|other| sets.union(first, other));
            }
        }
        for &[a, b] in role.internal_connections() {
            sets.union(terminals[&(id, a)], terminals[&(id, b)]);
        }
    }
    // Os polos avulsos de mesmo sinal são o mesmo ponto da fonte.
    let mut first: [Option<u32>; 2] = [None, None];
    for (id, _, role) in document.roles() {
        if let ElectricalRole::Pole { terminal, polarity } = role {
            let at = terminals[&(id, terminal)];
            match &mut first[usize::from(polarity == Polarity::Negative)] {
                Some(other) => sets.union(*other, at),
                empty @ None => *empty = Some(at),
            }
        }
    }
    // Os terminais de alimentação de mesmo nome são o mesmo condutor, de qualquer fonte.
    let mut named: BTreeMap<&str, u32> = BTreeMap::new();
    for (id, _, role) in document.roles() {
        if matches!(role, ElectricalRole::Mains { .. }) {
            for terminal in role.terminals() {
                let at = terminals[&(id, terminal)];
                match named.entry(terminal) {
                    std::collections::btree_map::Entry::Occupied(other) => {
                        sets.union(*other.get(), at);
                    }
                    std::collections::btree_map::Entry::Vacant(empty) => {
                        empty.insert(at);
                    }
                }
            }
        }
    }
    let mut dense: BTreeMap<u32, u32> = BTreeMap::new();
    let mut count = 0;
    let mut net_of = NetOf::new();
    for (id, _, role) in document.roles() {
        for terminal in role.terminals() {
            let root = sets.find(terminals[&(id, terminal)]);
            let net = *dense.entry(root).or_insert_with(|| {
                count += 1;
                count - 1
            });
            net_of.insert((id, terminal), net);
        }
    }
    (count, net_of)
}
