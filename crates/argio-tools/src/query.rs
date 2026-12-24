use crate::Problem;
use crate::reference::{self, Names};
use argio_app::editor::connections;
use argio_app::model::{
    CheckedDocument, ComponentId, ContactState, ElectricalRole, Endpoint, Path, TypeKey,
    definitions, find, variations,
};
use argio_app::{Action, ActionError, Connection, Fault, Project, Simulation, Speed, Spin};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// Um tipo de componente.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Kind {
    /// Chave usada ao inserir.
    #[serde(rename = "type")]
    pub key: &'static str,
    /// `source`, `contact`, `button`, `block`, `through`, `coil`, `lamp`, `sounder`, `resistor` ou
    /// `emitter`.
    pub role: &'static str,
    /// Terminais. Todos precisam estar ligados para simular. Uma `source` de um terminal só é um
    /// polo avulso: todos os de mesmo nome são o mesmo ponto da fonte.
    pub terminals: Vec<&'static str>,
    /// Posição sem acionamento, para contatos e botões: `open`, `closed` ou `mixed`, se os
    /// caminhos do componente tiverem posições diferentes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rest: Option<&'static str>,
    /// Cores que o tipo admite, além da padrão. Ausente se o tipo não tem cor.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<&'static str>,
    /// Pares de terminais ligados dentro do componente, um por via permanente.
    #[serde(skip_serializing_if = "slice_is_empty")]
    pub internal_connections: &'static [[&'static str; 2]],
    /// Os tipos em que a operação `retype` troca este, por aspecto: `contact`, `output` ou
    /// `poles`. Ausente se o tipo não tem variações.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub variations: BTreeMap<&'static str, Vec<&'static str>>,
    /// Campos de exibição permitidos e suas unidades.
    pub display_fields: BTreeMap<&'static str, &'static [&'static str]>,
}

fn slice_is_empty<T>(slice: &&[T]) -> bool {
    slice.is_empty()
}

/// Os tipos de componente disponíveis.
#[must_use]
pub fn catalog() -> Vec<Kind> {
    let kind = |role: ElectricalRole| match role {
        ElectricalRole::Source { .. }
        | ElectricalRole::Mains { .. }
        | ElectricalRole::Pole { .. } => "source",
        ElectricalRole::Contact { .. } => "contact",
        ElectricalRole::Button { .. } => "button",
        ElectricalRole::Block { .. } => "block",
        ElectricalRole::Through { .. } => "through",
        ElectricalRole::Coil { .. }
        | ElectricalRole::Latch { .. }
        | ElectricalRole::Impulse { .. } => "coil",
        ElectricalRole::Relay { .. } => "relay",
        ElectricalRole::Counter { .. } => "signal",
        ElectricalRole::Motor { .. } => "motor",
        ElectricalRole::Lamp { .. } => "lamp",
        ElectricalRole::Sounder { .. } => "sounder",
        ElectricalRole::Resistor { .. } | ElectricalRole::ResistorBank { .. } => "resistor",
        ElectricalRole::Transformer { .. } => "transformer",
        ElectricalRole::Brake { .. } => "brake",
        ElectricalRole::Emitter { .. } => "emitter",
        ElectricalRole::Solenoid { .. } => "solenoid",
        ElectricalRole::Diode { .. } => "diode",
        ElectricalRole::Starter { .. } => "starter",
        ElectricalRole::Converter { .. } => "converter",
    };
    definitions()
        .iter()
        .map(|definition| {
            let role = kind(definition.role);
            let paths = definition.role.paths();
            let rest = paths.first().map(|first| {
                let same = paths.iter().all(|path| path.rest == first.rest);
                match (same, first.rest) {
                    (false, _) => "mixed",
                    (true, ContactState::Open) => "open",
                    (true, ContactState::Closed) => "closed",
                }
            });
            let terminals = definition.role.terminals().collect();
            let colors = definition.role.colors().to_vec();
            let internal_connections = definition.role.internal_connections();
            let variations = variations(&TypeKey::from(definition.key))
                .into_iter()
                .map(|variation| {
                    let others = variation.options.iter().map(|choice| choice.kind);
                    (variation.axis.name(), others.filter(|key| *key != definition.key).collect())
                })
                .collect();
            Kind {
                key: definition.key,
                role,
                terminals,
                rest,
                colors,
                internal_connections,
                variations,
                display_fields: argio_app::model::DisplayField::ALL
                    .into_iter()
                    .filter(|field| definition.accepts_display(*field))
                    .map(|field| (field.key(), field.units()))
                    .collect(),
            }
        })
        .collect()
}

/// Um componente do esquema.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Component {
    /// Rótulo.
    pub label: String,
    /// Identificador, que não muda quando o rótulo é trocado.
    pub id: String,
    /// Tipo.
    #[serde(rename = "type")]
    pub kind: String,
    /// Bobina que comanda o contato.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coil: Option<String>,
    /// Cor escolhida. Ausente é a padrão do tipo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Atrasos do relé, em milissegundos. Ausente quando o tipo não tem atraso definido.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delays: Option<Delays>,
    /// Número de exibição de cada terminal renomeado, por nome do catálogo. Só muda o texto
    /// mostrado: as ferramentas seguem citando o terminal pelo nome do catálogo. Ausente sem
    /// nenhum.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub numbers: BTreeMap<String, String>,
    /// Metadados de exibição.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub display: BTreeMap<&'static str, String>,
    /// Posição da origem, se pedida.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[i32; 2]>,
    /// Rotação em graus, se pedida.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<u16>,
    /// Pares de terminais ligados dentro do componente, um por via permanente.
    #[serde(skip_serializing_if = "slice_is_empty")]
    pub internal_connections: &'static [[&'static str; 2]],
}

/// Atrasos de uma bobina temporizadora, em milissegundos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Delays {
    /// Para energizar.
    pub on_ms: u32,
    /// Para desenergizar.
    pub off_ms: u32,
}

/// Terminais ligados entre si, cada um como `K1.A1`.
pub type Net = Vec<String>;

/// Fios que não são comuns, com o tipo de condutor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Conductor {
    /// Um dos tipos de `CONDUCTORS`, como `phase`.
    pub conductor: String,
    /// Terminais nas pontas dos fios desse tipo, cada um como `K1.A1`.
    pub terminals: Vec<String>,
}

/// O esquema, sem o traçado dos fios.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Description {
    /// Componentes, em ordem de rótulo.
    pub components: Vec<Component>,
    /// Ligações, com dois terminais ou mais.
    pub nets: Vec<Net>,
    /// Terminais sem nenhuma ligação.
    pub unconnected: Vec<String>,
    /// Fios com tipo de condutor, por tipo. Ausente se todos são comuns.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conductors: Vec<Conductor>,
}

/// Descreve os componentes e as ligações. `layout` acrescenta as posições.
#[must_use]
pub fn describe(document: &CheckedDocument, layout: bool) -> Description {
    let document = document.document();
    let names = Names::new(document);
    let mut components: Vec<_> = document
        .components()
        .iter()
        .map(|(id, component)| Component {
            label: component.label.as_str().to_owned(),
            id: id.as_str().to_owned(),
            kind: component.kind.as_str().to_owned(),
            coil: component.coil.as_ref().map(|coil| names.of(coil)),
            color: component.color.as_ref().map(|color| color.as_str().to_owned()),
            delays: component.delays.map(|d| Delays { on_ms: d.on_ms(), off_ms: d.off_ms() }),
            display: component
                .display
                .iter()
                .map(|(field, value)| (field.key(), value.to_owned()))
                .collect(),
            numbers: component
                .numbers
                .iter()
                .map(|(terminal, number)| {
                    (terminal.as_str().to_owned(), number.as_str().to_owned())
                })
                .collect(),
            at: layout.then(|| [component.at.x(), component.at.y()]),
            rotation: layout.then(|| component.rotation.degrees()),
            internal_connections: find(&component.kind)
                .map_or(&[], |definition| definition.role.internal_connections()),
        })
        .collect();
    components.sort_by(|a, b| (&a.label, &a.id).cmp(&(&b.label, &b.id)));
    let mut nets: Vec<Net> = connections(document)
        .into_iter()
        .map(|ends| {
            let name = |(id, terminal): &(ComponentId, _)| format!("{}.{terminal}", names.of(id));
            let mut net: Net = ends.iter().map(name).collect();
            net.sort_unstable();
            net
        })
        .collect();
    nets.sort_unstable();
    let (nets, loose): (Vec<_>, Vec<_>) = nets.into_iter().partition(|net| net.len() > 1);
    let mut marked: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for wire in document.wires().values() {
        let Some(conductor) = &wire.conductor else { continue };
        let ends = marked.entry(conductor.as_str()).or_default();
        for end in wire.ends() {
            if let Endpoint::Terminal(id, terminal) = end {
                ends.insert(format!("{}.{terminal}", names.of(id)));
            }
        }
    }
    let conductors = marked
        .into_iter()
        .map(|(conductor, ends)| Conductor {
            conductor: conductor.to_owned(),
            terminals: ends.into_iter().collect(),
        })
        .collect();
    Description { components, nets, unconnected: loose.into_iter().flatten().collect(), conductors }
}

/// Resultado da verificação.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Report {
    /// Se o esquema pode ser simulado.
    pub ready: bool,
    /// O que impede a simulação.
    pub problems: Vec<Problem>,
    /// O que parece errado, mas não impede.
    pub warnings: Vec<Problem>,
}

/// Verifica a estrutura e o estado de repouso, como ao iniciar a simulação.
#[must_use]
pub fn check(document: &CheckedDocument) -> Report {
    let simulated = run(document, &[]);
    Report {
        ready: simulated.problems.is_empty(),
        problems: simulated.problems,
        warnings: simulated.warnings,
    }
}

/// Estado estável após um evento. As listas trazem rótulos.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct State {
    /// Botões pressionados.
    pub pressed: Vec<String>,
    /// Bobinas, transformadores e freios energizados, e conversores e partidas com saída.
    pub energized: Vec<String>,
    /// Bobinas biestáveis ligadas, que seguem ligadas até o par de desligar ser energizado. Omitida
    /// se vazia.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub latched: Vec<String>,
    /// Contadores de pulsos e seu valor, por rótulo. Omitido se vazio.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub counts: BTreeMap<String, u32>,
    /// Motores de passo e a posição de cada um, em meios-passos a partir da partida: positiva no
    /// sentido de `right`. Omitido se vazio.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub positions: BTreeMap<String, i32>,
    /// Motores que giram, por rótulo, com o sentido. Omitido se vazio.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub running: BTreeMap<String, Running>,
    /// Motores com defeito, por rótulo: `missing_phase`, `repeated_phase`, `winding` ou
    /// `unearthed`. Omitido se vazio.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub faults: BTreeMap<String, &'static str>,
    /// Lâmpadas acesas.
    pub lit: Vec<String>,
    /// Sirenes e cigarras tocando.
    pub sounding: Vec<String>,
    /// Resistores com corrente. Omitida se vazia.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conducting: Vec<String>,
    /// Emissores fotoelétricos alimentados. Omitida se vazia.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub emitting: Vec<String>,
    /// Proteções disparadas e ainda não rearmadas. Omitida se vazia.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tripped: Vec<String>,
    /// Contatos e botões fechados. Em um componente com mais de um caminho, cada caminho fechado
    /// aparece como `rótulo.terminal-terminal`, como `Q1.1-2`.
    pub closed: Vec<String>,
    /// Milissegundos desde o início da simulação. Omitido quando zero.
    #[serde(skip_serializing_if = "is_zero")]
    pub at_ms: u64,
}

/// Um motor que gira.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Running {
    /// `right` ou `left`, pela ordem das fases, ou `on` em um motor monofásico. Em um motor de
    /// passo, o sentido do último passo, e só no estado em que ele andou.
    pub turning: &'static str,
    /// `star` ou `delta`, em um motor de seis terminais. Omitida nos demais.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connection: Option<&'static str>,
    /// `low` ou `high`, em um motor que tem mais de uma velocidade. Omitida nos demais.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<&'static str>,
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

impl State {
    pub(crate) fn of(document: &CheckedDocument, simulation: &Simulation) -> Self {
        let names = Names::new(document.document());
        let list = |ids: &mut dyn Iterator<Item = &ComponentId>| {
            let mut list: Vec<_> = ids.map(|id| names.of(id)).collect();
            list.sort_unstable();
            list
        };
        let components = document.document().components();
        let role =
            |id: &ComponentId| components.get(id).and_then(|c| find(&c.kind)).map(|d| d.role);
        let is_coil = |id: &&ComponentId| {
            matches!(
                role(id),
                Some(
                    ElectricalRole::Coil { .. }
                        | ElectricalRole::Latch { .. }
                        | ElectricalRole::Impulse { .. }
                        | ElectricalRole::Relay { .. }
                        | ElectricalRole::Transformer { .. }
                        | ElectricalRole::Brake { .. }
                        | ElectricalRole::Solenoid { .. }
                        | ElectricalRole::Starter { .. }
                        | ElectricalRole::Converter { .. }
                )
            )
        };
        let is_lamp = |id: &&ComponentId| matches!(role(id), Some(ElectricalRole::Lamp { .. }));
        let is_sounder =
            |id: &&ComponentId| matches!(role(id), Some(ElectricalRole::Sounder { .. }));
        let is_emitter =
            |id: &&ComponentId| matches!(role(id), Some(ElectricalRole::Emitter { .. }));
        Self {
            at_ms: simulation.elapsed_ms(),
            pressed: list(&mut simulation.pressed().iter()),
            energized: list(&mut simulation.active().filter(is_coil)),
            latched: list(&mut simulation.latched()),
            counts: simulation.counts().map(|(id, count)| (names.of(id), count)).collect(),
            positions: simulation
                .motors()
                .filter_map(|(id, motion)| Some((names.of(id), motion.steps?)))
                .collect(),
            running: simulation
                .motors()
                .filter_map(|(id, motion)| {
                    let turning = match motion.spin {
                        Spin::Stopped => return None,
                        Spin::Right => "right",
                        Spin::Left => "left",
                        Spin::On => "on",
                    };
                    let connection = motion.connection.map(|found| match found {
                        Connection::Star => "star",
                        Connection::Delta => "delta",
                    });
                    let speed = motion.speed.map(|found| match found {
                        Speed::Low => "low",
                        Speed::High => "high",
                    });
                    Some((names.of(id), Running { turning, connection, speed }))
                })
                .collect(),
            faults: simulation
                .motors()
                .filter_map(|(id, motion)| {
                    let fault = match motion.fault? {
                        Fault::MissingPhase => "missing_phase",
                        Fault::RepeatedPhase => "repeated_phase",
                        Fault::Winding => "winding",
                        Fault::Unearthed => "unearthed",
                        Fault::MissingField => "missing_field",
                        Fault::BothWindings => "both_windings",
                        Fault::RotorOpen => "rotor_open",
                        Fault::MissingCapacitor => "missing_capacitor",
                        Fault::WrongCurrent => "wrong_current",
                    };
                    Some((names.of(id), fault))
                })
                .collect(),
            lit: list(&mut simulation.active().filter(is_lamp)),
            sounding: list(&mut simulation.active().filter(is_sounder)),
            conducting: {
                let mut found: Vec<String> = simulation
                    .active_parts()
                    .filter_map(|(id, part)| match role(id)? {
                        ElectricalRole::Resistor { .. } => Some(names.of(id)),
                        ElectricalRole::ResistorBank { elements, .. } => {
                            let [a, b] = elements.get(part)?;
                            Some(format!("{}.{a}-{b}", names.of(id)))
                        }
                        ElectricalRole::Source { .. }
                        | ElectricalRole::Mains { .. }
                        | ElectricalRole::Pole { .. }
                        | ElectricalRole::Contact { .. }
                        | ElectricalRole::Button { .. }
                        | ElectricalRole::Block { .. }
                        | ElectricalRole::Through { .. }
                        | ElectricalRole::Coil { .. }
                        | ElectricalRole::Latch { .. }
                        | ElectricalRole::Impulse { .. }
                        | ElectricalRole::Relay { .. }
                        | ElectricalRole::Counter { .. }
                        | ElectricalRole::Motor { .. }
                        | ElectricalRole::Transformer { .. }
                        | ElectricalRole::Brake { .. }
                        | ElectricalRole::Sounder { .. }
                        | ElectricalRole::Lamp { .. }
                        | ElectricalRole::Solenoid { .. }
                        | ElectricalRole::Diode { .. }
                        | ElectricalRole::Starter { .. }
                        | ElectricalRole::Converter { .. }
                        | ElectricalRole::Emitter { .. } => None,
                    })
                    .collect();
                found.sort_unstable();
                found
            },
            emitting: list(&mut simulation.active().filter(is_emitter)),
            tripped: list(&mut simulation.tripped().iter()),
            closed: {
                let mut closed: Vec<_> = simulation
                    .closed()
                    .map(|(id, path)| {
                        let paths = role(id).map_or(&[][..], |role| role.paths());
                        match paths.get(path) {
                            Some(Path { ends: [a, b], .. }) if paths.len() > 1 => {
                                format!("{}.{a}-{b}", names.of(id))
                            }
                            _ => names.of(id),
                        }
                    })
                    .collect();
                closed.sort_unstable();
                closed
            },
        }
    }
}

/// Resultado de uma simulação.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Simulated {
    /// O repouso e o estado após cada evento que estabilizou.
    pub states: Vec<State>,
    /// O que impediu ou encerrou a simulação.
    pub problems: Vec<Problem>,
    /// O que parece errado, mas não impede.
    pub warnings: Vec<Problem>,
}

/// O que a pessoa faz em um momento da simulação.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moment {
    /// Rótulos de TODOS os botões acionados naquele momento.
    pub held: Vec<String>,
    /// Rótulos de TODAS as proteções disparadas naquele momento.
    pub tripped: Vec<String>,
    /// Milissegundos que passam antes da mudança, com os botões e disparos anteriores.
    pub wait_ms: u64,
}

/// Simula a partir do repouso. Cada momento lista todos os botões acionados e todas as proteções
/// disparadas.
///
/// # Errors
///
/// [`Problem`] se um momento citar algo que não existe, não é um botão ou não admite disparo.
pub fn simulate(document: &CheckedDocument, moments: &[Moment]) -> Result<Simulated, Problem> {
    let moments = moments
        .iter()
        .map(|moment| {
            let (held, tripped) =
                (buttons(document, &moment.held)?, buttons(document, &moment.tripped)?);
            Ok((moment.wait_ms, held, tripped))
        })
        .collect::<Result<Vec<_>, Problem>>()?;
    Ok(run(document, &moments))
}

/// Converte rótulos em botões do documento.
pub(crate) fn buttons(
    document: &CheckedDocument,
    labels: &[String],
) -> Result<BTreeSet<ComponentId>, Problem> {
    let document = document.document();
    let button = |text: &String| {
        let id = reference::component(document, text)?;
        let found = document.components().get(&id).and_then(|c| find(&c.kind));
        match found.map(|found| found.role) {
            Some(ElectricalRole::Button { .. }) => Ok(id),
            _ => Err(Problem::action(document, &ActionError::NotAButton(id))),
        }
    };
    labels.iter().map(button).collect()
}

/// Executa em um projeto à parte, para não afetar a simulação que o usuário estiver vendo.
fn run(
    document: &CheckedDocument,
    moments: &[(u64, BTreeSet<ComponentId>, BTreeSet<ComponentId>)],
) -> Simulated {
    let mut project = Project::new(document.clone(), Uuid::nil);
    let mut result = Simulated { states: vec![], problems: vec![], warnings: vec![] };
    // Um aviso por motor com defeito, mesmo que dure vários momentos.
    let mut faulty = BTreeMap::new();
    // Cada momento é um passo: a espera e depois os botões. Um estado por passo.
    let steps = std::iter::once(vec![Action::Start]).chain(moments.iter().map(
        |(wait, pressed, tripped)| {
            let hold = Action::Hold { pressed: pressed.clone(), tripped: tripped.clone() };
            if *wait > 0 { vec![Action::Wait(*wait), hold] } else { vec![hold] }
        },
    ));
    for actions in steps {
        for action in &actions {
            if let Err(error) = project.perform(action) {
                result.problems = problems(document, &error);
                return result;
            }
        }
        if let Some(simulation) = project.simulation() {
            result.states.push(State::of(document, simulation));
            let defects = simulation.motors().filter_map(|(id, motion)| Some((id, motion.fault?)));
            for (id, fault) in defects {
                faulty
                    .entry(id.clone())
                    .or_insert_with(|| Problem::motor(document.document(), id, fault));
            }
            result.warnings = simulation
                .warnings()
                .iter()
                .map(|warning| Problem::warning(document.document(), warning))
                .chain(faulty.values().cloned())
                .collect();
        }
    }
    result
}

/// Explica uma ação recusada: um problema por impedimento, ou o próprio erro.
#[must_use]
pub fn problems(document: &CheckedDocument, error: &ActionError) -> Vec<Problem> {
    let document = document.document();
    if let ActionError::Blocked(blockers) = error {
        blockers.iter().map(|blocker| Problem::blocker(document, blocker)).collect()
    } else {
        vec![Problem::action(document, error)]
    }
}
