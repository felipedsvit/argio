use crate::network::Nets;
use crate::{Blocker, Warning};
use argio_catalog::{CheckedDocument, ContactState, ElectricalRole};
use argio_domain::{ComponentId, Document, Endpoint, JunctionId, Label};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct Switch {
    pub(crate) id: ComponentId,
    pub(crate) nets: (u32, u32),
    pub(crate) rest: ContactState,
    pub(crate) driver: Driver,
}

pub(crate) enum Driver {
    /// O próprio botão.
    Button,
    /// Índice da bobina em [`Circuit::coils`].
    Coil(usize),
}

pub(crate) struct Load {
    pub(crate) id: ComponentId,
    pub(crate) nets: (u32, u32),
    /// Índice em [`Circuit::coils`], se for bobina.
    pub(crate) coil: Option<usize>,
}

/// Circuito executável, independente do documento de origem.
pub struct Circuit {
    pub(crate) nets: u32,
    pub(crate) poles: (u32, u32),
    pub(crate) switches: Vec<Switch>,
    pub(crate) loads: Vec<Load>,
    pub(crate) coils: Vec<ComponentId>,
    warnings: Vec<Warning>,
}

impl Circuit {
    /// Situações suspeitas que não impedem a simulação.
    #[must_use]
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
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
        .filter(|(.., role)| matches!(role, ElectricalRole::Coil { .. }))
        .enumerate()
        .map(|(i, (id, ..))| (id, i))
        .collect();
    let (mut poles, mut switches, mut loads) = (None, vec![], vec![]);
    for (id, component, role) in document.roles() {
        let [a, b] = role.terminals().map(|t| net_of[&(id, t)]);
        match role {
            ElectricalRole::Source { .. } => poles = Some((a, b)),
            ElectricalRole::Contact { rest, .. } => {
                if let Some(&coil) = component.coil.as_ref().and_then(|c| coils.get(c)) {
                    let driver = Driver::Coil(coil);
                    switches.push(Switch { id: id.clone(), nets: (a, b), rest, driver });
                }
            }
            ElectricalRole::Button { rest, .. } => {
                switches.push(Switch {
                    id: id.clone(),
                    nets: (a, b),
                    rest,
                    driver: Driver::Button,
                });
            }
            ElectricalRole::Coil { .. }
            | ElectricalRole::Lamp { .. }
            | ElectricalRole::Sounder { .. } => {
                loads.push(Load { id: id.clone(), nets: (a, b), coil: coils.get(id).copied() });
            }
        }
    }
    let Some(poles) = poles else { return Err(vec![Blocker::MissingSource]) };
    Ok(Circuit {
        nets,
        poles,
        switches,
        loads,
        coils: coils.into_keys().cloned().collect(),
        warnings: warnings(document.document()),
    })
}

fn blockers(document: &CheckedDocument) -> Vec<Blocker> {
    let mut found = Vec::new();
    let sources: Vec<_> = document
        .roles()
        .filter(|(.., role)| matches!(role, ElectricalRole::Source { .. }))
        .map(|(id, ..)| id.clone())
        .collect();
    match sources.len() {
        0 => found.push(Blocker::MissingSource),
        1 => {}
        _ => found.push(Blocker::MultipleSources(sources)),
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
        for terminal in role.terminals() {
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
        terminals.extend(role.terminals().into_iter().map(|t| (id, t)).zip(&mut nodes));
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
