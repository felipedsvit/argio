//! Posição e traçado automáticos, e edições em lote.

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

use argio_app::editor::{Anchor, Batch, Edit, EditError, Editor, Selection};
use argio_catalog::{CheckedDocument, check, terminals};
use argio_domain::{
    Component, ComponentId, Document, DomainError, Endpoint, MAX_COORDINATE, Point, Rotation, Wire,
};
use argio_storage::read;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

const SEAL: &str = include_str!("../../../docs/exemplos/selo.aio");

const NO: &str = "contact.aux.no";
const NC: &str = "contact.aux.nc";
const PUSH: &str = "button.momentary.no";
const STOP: &str = "button.momentary.nc";
const COIL: &str = "coil.relay";
const LAMP: &str = "lamp.pilot";
const SOURCE: Part<'_> = ("G1", "source.dc2");

type Part<'a> = (&'a str, &'a str);
type Xy = (i32, i32);
type Open = Editor<fn() -> Uuid>;
/// Terminais ligados entre si, cada um como `rótulo.terminal`.
type Nets = BTreeSet<BTreeSet<String>>;

const REVERSING: ([Part<'_>; 14], [&str; 9]) = (
    [
        SOURCE,
        ("S0", STOP),
        ("S1", PUSH),
        ("S2", PUSH),
        ("K1", COIL),
        ("K2", COIL),
        ("K1.1", NO),
        ("K1.2", NC),
        ("K1.3", NO),
        ("K2.1", NO),
        ("K2.2", NC),
        ("K2.3", NO),
        ("H1", LAMP),
        ("H2", LAMP),
    ],
    [
        "G1.+ S0.1 K1.3.1 K2.3.1",
        "S0.2 S1.1 K1.1.1 S2.1 K2.1.1",
        "S1.2 K1.1.2 K2.2.1",
        "S2.2 K2.1.2 K1.2.1",
        "K2.2.2 K1.A1",
        "K1.2.2 K2.A1",
        "K1.3.2 H1.X1",
        "K2.3.2 H2.X1",
        "G1.- K1.A2 K2.A2 H1.X2 H2.X2",
    ],
);

fn empty() -> Open {
    Editor::new(check(Document::new([], [], []).unwrap()).unwrap(), Uuid::new_v4)
}

fn seal() -> Open {
    Editor::new(check(read(SEAL.as_bytes()).unwrap()).unwrap(), Uuid::new_v4)
}

fn id_of(document: &Document, label: &str) -> ComponentId {
    let mut found = document.components().iter().filter(|(_, c)| c.label.as_str() == label);
    found.next().unwrap().0.clone()
}

fn end(document: &Document, text: &str) -> Endpoint {
    let (label, terminal) = text.rsplit_once('.').unwrap();
    Endpoint::Terminal(id_of(document, label), terminal.try_into().unwrap())
}

/// Insere, liga e organiza, como faz quem não conhece posições.
fn add<F: FnMut() -> Uuid>(
    batch: &mut Batch<'_, F>,
    parts: &[Part<'_>],
    nets: &[impl AsRef<str>],
) -> Result<(), EditError> {
    let mut new = Selection::default();
    for (label, kind) in parts {
        let (kind, label) = ((*kind).into(), (*label).try_into().unwrap());
        let (at, rotation) = (Point::new(0, 0).unwrap(), Rotation::R0);
        new.components.extend(batch.edit(&Edit::Insert { kind, label, at, rotation })?.components);
    }
    for net in nets {
        let ends: Vec<_> = net.as_ref().split(' ').collect();
        for pair in ends.windows(2) {
            let document = batch.document().document();
            let [from, to] = [pair[0], pair[1]].map(|text| Anchor::Existing(end(document, text)));
            new.wires.extend(batch.edit(&Edit::Connect { from, to, points: vec![] })?.wires);
        }
    }
    batch.edit(&Edit::Arrange(new)).map(drop)
}

fn build(parts: &[Part<'_>], nets: &[impl AsRef<str>]) -> Open {
    let mut editor = empty();
    editor.batch(|batch| add(batch, parts, nets)).unwrap();
    editor
}

fn name(document: &Document, end: &Endpoint) -> Option<String> {
    match end {
        Endpoint::Terminal(id, terminal) => {
            Some(format!("{}.{}", document.components()[id].label.as_str(), terminal.as_str()))
        }
        Endpoint::Junction(_) => None,
    }
}

/// Grupo elétrico de cada extremidade de fio.
fn groups(document: &Document) -> BTreeMap<Endpoint, usize> {
    let mut of: BTreeMap<Endpoint, usize> = BTreeMap::new();
    for (number, wire) in document.wires().values().enumerate() {
        let near: Vec<_> = wire.ends().iter().filter_map(|end| of.get(*end).copied()).collect();
        of.values_mut().filter(|group| near.contains(group)).for_each(|group| *group = number);
        of.extend(wire.ends().into_iter().map(|end| (end.clone(), number)));
    }
    of
}

/// Redes com dois terminais ou mais.
fn nets(document: &Document) -> Nets {
    let mut nets: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    for (end, group) in groups(document) {
        nets.entry(group).or_default().extend(name(document, &end));
    }
    nets.into_values().filter(|net| net.len() > 1).collect()
}

fn expected(nets: &[impl AsRef<str>]) -> Nets {
    nets.iter().map(|net| net.as_ref().split(' ').map(str::to_owned).collect()).collect()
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

fn line(document: &Document, wire: &Wire) -> Vec<Xy> {
    let points = wire.points.iter().map(|point| (point.x(), point.y()));
    let (from, to) = (position(document, &wire.from), position(document, &wire.to));
    [from].into_iter().chain(points).chain([to]).collect()
}

/// Confere que o desenho mostra as mesmas ligações do documento: nada se sobrepõe, nenhum fio de
/// uma rede toca outra rede, e nenhum passa por cima de um símbolo.
fn assert_readable(document: &Document) {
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

/// Posição de cada componente, por rótulo.
fn positions(document: &Document) -> BTreeMap<String, (i32, i32, u16)> {
    let at = |c: &Component| (c.at.x(), c.at.y(), c.rotation.degrees());
    document.components().values().map(|c| (c.label.as_str().to_owned(), at(c))).collect()
}

#[test]
fn ca_34_circuit_without_positions_should_become_a_readable_drawing() {
    let (parts, connections) = REVERSING;
    let editor = build(&parts, &connections);
    let document = editor.document().document();
    assert_eq!(nets(document), expected(&connections));
    assert_readable(document);
    let at = positions(document);
    let row = |label: &str| at[label].1;
    assert!(row("S0") < row("S1") && row("S1") < row("K2.2") && row("K2.2") < row("K1"));
    for load in ["K2", "H1", "H2"] {
        assert_eq!(row(load), row("K1"), "as cargas ficam na mesma linha");
    }
    assert_eq!(at["S1"].0, at["K1"].0, "o ramo desce em uma coluna");
}

#[test]
fn same_request_should_give_the_same_drawing() {
    let (parts, connections) = REVERSING;
    let drawing = |editor: &Open| {
        let document = editor.document().document();
        let lines: BTreeSet<_> = document.wires().values().map(|w| line(document, w)).collect();
        (positions(document), lines)
    };
    let first = drawing(&build(&parts, &connections));
    for _ in 0..20 {
        assert_eq!(drawing(&build(&parts, &connections)), first);
    }
    let mut reversed = parts;
    reversed.reverse();
    assert_eq!(drawing(&build(&reversed, &connections)), first);
}

#[test]
fn ca_34_new_component_should_stay_close_without_moving_the_others() {
    let mut editor = seal();
    let before = editor.document().document().clone();
    editor.batch(|batch| add(batch, &[("S2", PUSH)], &["S2.1 S1.1", "S2.2 S1.2"])).unwrap();
    let document = editor.document().document();
    for (id, component) in before.components() {
        assert_eq!(&document.components()[id], component);
    }
    let (s1, s2) = (positions(document)["S1"], positions(document)["S2"]);
    assert!((s1.0 - s2.0).abs() + (s1.1 - s2.1).abs() <= 30, "{s1:?} e {s2:?}");
    let group = groups(document);
    for terminal in ["1", "2"] {
        let of = |label: &str| group[&end(document, &format!("{label}.{terminal}"))];
        assert_eq!(of("S1"), of("S2"));
    }
    editor.undo().unwrap();
    assert_eq!(editor.document().document(), &before, "o lote é uma única etapa");
    assert!(!editor.can_undo());
}

#[test]
fn arranging_everything_should_keep_the_connections() {
    let mut editor = seal();
    let before = nets(editor.document().document());
    let components = editor.document().document().components().keys().cloned().collect();
    editor.edit(&Edit::Arrange(Selection { components, ..Selection::default() })).unwrap();
    let document = editor.document().document();
    assert_eq!(nets(document), before);
    assert_readable(document);
}

#[test]
fn disconnecting_should_keep_the_rest_of_the_net() {
    let connections = ["G1.+ S1.1 S2.1 H1.X1", "S1.2 S2.2 H1.X2", "G1.- H1.X2"];
    let mut editor = build(&[SOURCE, ("S1", PUSH), ("S2", PUSH), ("H1", LAMP)], &connections);
    let Endpoint::Terminal(id, terminal) = end(editor.document().document(), "S1.1") else {
        unreachable!()
    };
    editor.edit(&Edit::Disconnect(id.clone(), terminal)).unwrap();
    let document = editor.document().document();
    let wanted = ["G1.+ S2.1 H1.X1", "G1.- S1.2 S2.2 H1.X2"];
    assert_eq!(nets(document), expected(&wanted));
    assert_readable(document);
    let unknown = Edit::Disconnect(id, "9".try_into().unwrap());
    assert!(editor.edit(&unknown).is_err());
}

#[test]
fn component_should_not_be_placed_over_the_drawing() {
    let (parts, connections) = REVERSING;
    let mut editor = build(&parts, &connections);
    for number in 3..30 {
        let label = format!("S{number}");
        let near = [format!("S1.1 {label}.1"), format!("S1.2 {label}.2")];
        editor.batch(|batch| add(batch, &[(&label, PUSH)], &near)).unwrap();
        assert_readable(editor.document().document());
    }
}

#[test]
fn loose_end_left_by_the_user_should_stay_where_it_is() {
    let mut editor = build(&[("S1", PUSH)], &[""; 0]);
    let at = Point::new(30, 9).unwrap();
    let from = Anchor::Existing(end(editor.document().document(), "S1.2"));
    editor.edit(&Edit::Connect { from, to: Anchor::At(at), points: vec![] }).unwrap();
    let s1 = id_of(editor.document().document(), "S1");
    editor
        .edit(&Edit::Arrange(Selection { components: [s1].into(), ..Selection::default() }))
        .unwrap();
    let document = editor.document().document();
    assert_eq!((document.junctions().len(), document.wires().len()), (1, 1));
    assert_eq!(document.junctions().values().next().unwrap().at, at);
    assert_readable(document);
}

#[test]
fn unwired_components_should_not_overlap() {
    let labels: Vec<_> = (1..=20).map(|n| format!("S{n}")).collect();
    let parts: Vec<_> = labels.iter().map(|label| (label.as_str(), PUSH)).collect();
    let mut editor = build(&parts, &[""; 0]);
    editor.batch(|batch| add(batch, &[("H1", LAMP), SOURCE], &[""; 0])).unwrap();
    assert_eq!(editor.document().document().components().len(), 22);
    assert_readable(editor.document().document());
}

#[test]
fn drawing_at_the_edge_should_still_connect() {
    let mut editor = empty();
    let insert = |label: &str, x, y| Edit::Insert {
        kind: PUSH.into(),
        label: label.try_into().unwrap(),
        at: Point::new(x, y).unwrap(),
        rotation: Rotation::R0,
    };
    editor.edit(&insert("S1", MAX_COORDINATE, MAX_COORDINATE)).unwrap();
    editor.edit(&insert("S2", -MAX_COORDINATE, -MAX_COORDINATE)).unwrap();
    let connections = ["S1.2 S2.1", "S1.1 S3.1"];
    let result = editor.batch(|batch| add(batch, &[("S3", PUSH)], &connections));
    assert_eq!(result, Ok(()));
    assert_eq!(nets(editor.document().document()), expected(&connections));
}

#[test]
fn failed_batch_should_change_nothing() {
    let mut editor = seal();
    let before = editor.document().clone();
    let revision = editor.revision();
    let result = editor.batch(|batch| {
        add(batch, &[("S7", PUSH)], &["S7.1 S1.1"])?;
        assert_eq!(batch.document().document().components().len(), 8);
        add(batch, &[("S7", PUSH)], &[""; 0])
    });
    assert!(matches!(result, Err(EditError::LabelInUse(_))));
    assert_eq!(editor.document(), &before);
    assert_eq!((editor.revision(), editor.can_undo()), (revision, false));
    let nothing = editor.batch(|_| Ok::<_, DomainError>(()));
    assert_eq!((nothing, editor.can_undo()), (Ok(()), false));
}

/// Circuitos ao acaso, com semente fixa: as ligações pedidas são as do desenho.
#[test]
fn any_circuit_should_be_drawn_with_its_own_connections() {
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    let mut below = |limit: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % u64::try_from(limit).unwrap()).unwrap()
    };
    let kinds = [PUSH, STOP, COIL, LAMP, NO, NC];
    for round in 0..60 {
        let count = 2 + below(14);
        let labels: Vec<_> = (0..count).map(|n| format!("X{n}")).collect();
        let mut parts: Vec<Part<'_>> = vec![SOURCE];
        parts.extend(labels.iter().map(|label| (label.as_str(), kinds[below(kinds.len())])));
        let mut nodes: Vec<Vec<String>> = vec![vec![]; 2 + below(count)];
        nodes[0].push("G1.+".to_owned());
        nodes[1].push("G1.-".to_owned());
        for (label, kind) in &parts[1..] {
            let names: CheckedDocument =
                build(&[(label, kind)], &[""; 0]).document().as_ref().clone();
            let component = names.document().components().values().next().unwrap();
            for (terminal, _) in terminals(component) {
                let node = below(nodes.len());
                nodes[node].push(format!("{label}.{terminal}"));
            }
        }
        let wanted: Vec<_> =
            nodes.iter().filter(|net| net.len() > 1).map(|net| net.join(" ")).collect();
        let half = wanted.len() / 2;
        let mut editor = build(&parts, &wanted[..half]);
        assert_eq!(nets(editor.document().document()), expected(&wanted[..half]), "{round}");
        assert_readable(editor.document().document());
        editor.batch(|batch| add(batch, &[], &wanted[half..])).unwrap();
        assert_eq!(nets(editor.document().document()), expected(&wanted), "{round}");
        assert_readable(editor.document().document());
    }
}
