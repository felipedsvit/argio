//! Conferência do desenho, usada por mais de um arquivo de teste.

use argio_catalog::terminals;
use argio_domain::{ComponentId, Document, Endpoint, Wire};
use std::collections::{BTreeMap, BTreeSet};

pub type Xy = (i32, i32);
/// Terminais ligados entre si, cada um como `rótulo.terminal`.
pub type Nets = BTreeSet<BTreeSet<String>>;

fn name(document: &Document, end: &Endpoint) -> Option<String> {
    match end {
        Endpoint::Terminal(id, terminal) => {
            Some(format!("{}.{}", document.components()[id].label.as_str(), terminal.as_str()))
        }
        Endpoint::Junction(_) => None,
    }
}

/// Grupo elétrico de cada extremidade de fio.
pub fn groups(document: &Document) -> BTreeMap<Endpoint, usize> {
    let mut of: BTreeMap<Endpoint, usize> = BTreeMap::new();
    for (number, wire) in document.wires().values().enumerate() {
        let near: Vec<_> = wire.ends().iter().filter_map(|end| of.get(*end).copied()).collect();
        of.values_mut().filter(|group| near.contains(group)).for_each(|group| *group = number);
        of.extend(wire.ends().into_iter().map(|end| (end.clone(), number)));
    }
    of
}

/// Redes com dois terminais ou mais.
pub fn nets(document: &Document) -> Nets {
    let mut nets: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    for (end, group) in groups(document) {
        nets.entry(group).or_default().extend(name(document, &end));
    }
    nets.into_values().filter(|net| net.len() > 1).collect()
}

fn position(document: &Document, end: &Endpoint) -> Xy {
    match end {
        Endpoint::Junction(id) => {
            let at = document.junctions()[id].at;
            (at.x(), at.y())
        }
        Endpoint::Terminal(id, terminal) => {
            let mut all = terminals(&document.components()[id]);
            all.find(|(name, _)| *name == terminal.as_str()).unwrap().1
        }
    }
}

pub fn line(document: &Document, wire: &Wire) -> Vec<Xy> {
    let points = wire.points.iter().map(|point| (point.x(), point.y()));
    let (from, to) = (position(document, &wire.from), position(document, &wire.to));
    [from].into_iter().chain(points).chain([to]).collect()
}

/// Confere que o desenho mostra as mesmas ligações do documento: nada se sobrepõe, nenhum fio de
/// uma rede toca outra rede, e nenhum passa por cima de um símbolo.
pub fn assert_readable(document: &Document) {
    let groups = groups(document);
    let (mut straight, mut nodes) = (BTreeMap::new(), BTreeMap::new());
    let own = |component: &ComponentId, name: &str| {
        groups.get(&Endpoint::Terminal(component.clone(), name.try_into().unwrap())).copied()
    };
    let mut bodies = BTreeMap::new();
    for (id, component) in document.components() {
        for (x, y) in (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y))) {
            let at = (component.at.x() + x, component.at.y() + y);
            assert_eq!(bodies.insert(at, id), None, "símbolos sobrepostos em {at:?}");
        }
        for (name, at) in terminals(component) {
            nodes.insert(at, own(id, name));
        }
    }
    for wire in document.wires().values() {
        let group = groups.get(&wire.from).copied();
        let line = line(document, wire);
        for at in &line {
            assert_eq!(*nodes.entry(*at).or_insert(group), group, "redes unidas em {at:?}");
        }
        for pair in line.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            assert!(a.0 == b.0 || a.1 == b.1, "trecho inclinado: {line:?}");
            for x in a.0.min(b.0)..=a.0.max(b.0) {
                for y in a.1.min(b.1)..=a.1.max(b.1) {
                    assert!(!bodies.contains_key(&(x, y)), "fio sobre um símbolo: {line:?}");
                    let other = *straight.entry((x, y, a.0 == b.0)).or_insert(group);
                    assert_eq!(other, group, "fios sobrepostos em {:?}", (x, y));
                }
            }
        }
    }
    for ((x, y, _), group) in &straight {
        let node = nodes.get(&(*x, *y)).unwrap_or(group);
        assert_eq!(node, group, "fio sobre a ligação de outra rede em {:?}", (x, y));
    }
}
