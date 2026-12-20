//! Operações de edição e histórico.

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

mod common;

use argio_app::editor::{Anchor, Edit, EditError, Editor, Selection, suggest_label};
use argio_catalog::{CatalogError, ChangeError, CheckedDocument, check, terminals};
use argio_domain::{
    Component, ComponentId, Document, DomainError, Endpoint, Junction, JunctionId, MAX_COORDINATE,
    MAX_WIRES, Point, Rotation, Wire, WireId,
};
use argio_storage::{read, write};
use common::{assert_readable, nets};
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

const SEAL: &str = include_str!("../../../docs/exemplos/selo.aio");

fn seal() -> CheckedDocument {
    check(read(SEAL.as_bytes()).unwrap()).unwrap()
}

fn editor(document: CheckedDocument) -> Editor<impl FnMut() -> Uuid> {
    let mut count = 0;
    Editor::new(document, move || {
        count += 1;
        Uuid::from_u128(count)
    })
}

fn cid(text: &str) -> ComponentId {
    text.try_into().unwrap()
}

fn jid(text: &str) -> JunctionId {
    text.try_into().unwrap()
}

fn wid(text: &str) -> WireId {
    text.try_into().unwrap()
}

fn point(x: i32, y: i32) -> Point {
    Point::new(x, y).unwrap()
}

fn junction(id: &str) -> Endpoint {
    Endpoint::Junction(jid(id))
}

fn component(id: &str) -> Selection {
    Selection { components: [cid(id)].into(), ..Selection::default() }
}

/// Um fio entre junções: identificador, início, fim e vértices.
type Line<'a> = (&'a str, &'a str, &'a str, &'a [(i32, i32)]);

/// Desenho só com junções e fios.
fn drawing(junctions: &[(&str, i32, i32)], wires: &[Line<'_>]) -> CheckedDocument {
    let junctions = junctions.iter().map(|&(id, x, y)| (jid(id), Junction { at: point(x, y) }));
    let wires = wires.iter().map(|&(id, from, to, points)| {
        let points = points.iter().map(|&(x, y)| point(x, y)).collect();
        (wid(id), Wire { from: junction(from), to: junction(to), points, conductor: None })
    });
    check(Document::new([], junctions, wires).unwrap()).unwrap()
}

/// Dois fios retos que se cruzam em (0, 0) sem se unir.
fn cross() -> CheckedDocument {
    drawing(
        &[("l", -5, 0), ("r", 5, 0), ("t", 0, -5), ("b", 0, 5)],
        &[("h", "l", "r", &[]), ("v", "t", "b", &[])],
    )
}

fn bytes(document: &CheckedDocument) -> Vec<u8> {
    write(document.document()).unwrap()
}

/// Vértices de cada fio, com as extremidades.
fn lines(document: &Document) -> BTreeMap<WireId, Vec<(i32, i32)>> {
    let position = |end: &Endpoint| match end {
        Endpoint::Junction(id) => {
            let at = document.junctions()[id].at;
            (at.x(), at.y())
        }
        Endpoint::Terminal(id, terminal) => {
            let mut all = terminals(&document.components()[id]);
            all.find(|(name, _)| *name == terminal.as_str()).unwrap().1
        }
    };
    let line = |wire: &Wire| {
        let points = wire.points.iter().map(|p| (p.x(), p.y()));
        [position(&wire.from)].into_iter().chain(points).chain([position(&wire.to)]).collect()
    };
    document.wires().iter().map(|(id, wire)| (id.clone(), line(wire))).collect()
}

fn is_orthogonal(line: &[(i32, i32)]) -> bool {
    line.windows(2).all(|pair| pair[0].0 == pair[1].0 || pair[0].1 == pair[1].1)
}

#[test]
fn inserted_component_should_have_a_new_id_and_a_free_label() {
    let mut editor = editor(seal());
    let kind = "coil.relay".into();
    let label = suggest_label(editor.document().document(), &kind).unwrap();
    assert_eq!(label.as_str(), "K2");
    let insert = |label| Edit::Insert {
        kind: "coil.relay".into(),
        label,
        at: point(40, 40),
        rotation: Rotation::R90,
    };
    let created = editor.edit(&insert(label.clone())).unwrap();
    let id = created.components.first().unwrap();
    assert_eq!(id.as_str(), "00000000-0000-0000-0000-000000000001");
    assert_eq!(editor.document().document().components()[id].label, label);
    let refused = editor.edit(&insert("K1".try_into().unwrap()));
    assert_eq!(refused, Err(EditError::LabelInUse(cid("k1"))));
}

#[test]
fn unknown_type_should_be_refused_by_the_catalog() {
    let mut editor = editor(seal());
    let label = "M1".try_into().unwrap();
    let insert =
        Edit::Insert { kind: "motor".into(), label, at: point(0, 0), rotation: Rotation::R0 };
    let error = editor.edit(&insert).unwrap_err();
    assert!(matches!(
        error,
        EditError::Refused(ChangeError::Catalog(CatalogError::UnknownType { .. }))
    ));
    assert!(!editor.can_undo());
    assert_eq!(suggest_label(editor.document().document(), &"motor".into()), None);
}

#[test]
fn renaming_should_refuse_only_labels_of_other_components() {
    let mut editor = editor(seal());
    let rename = |label: &str| Edit::Rename { id: cid("k1"), label: label.try_into().unwrap() };
    assert_eq!(editor.edit(&rename("H1")), Err(EditError::LabelInUse(cid("h1"))));
    editor.edit(&rename("K1")).unwrap();
    assert!(!editor.can_undo(), "o mesmo rótulo não é uma edição");
    editor.edit(&rename("k1")).unwrap();
    assert!(editor.can_undo());
}

#[test]
fn linking_should_accept_only_a_contact_and_a_coil() {
    let mut editor = editor(seal());
    let link = |contact: &str, coil: Option<&str>| Edit::Link {
        contact: cid(contact),
        coil: coil.map(cid),
    };
    editor.edit(&link("k1-lamp", None)).unwrap();
    editor.edit(&link("k1-lamp", Some("k1"))).unwrap();
    assert_eq!(**editor.document(), seal());
    for (contact, coil) in [("k1-lamp", "h1"), ("s1", "k1"), ("k1-lamp", "nada")] {
        let before = bytes(editor.document());
        assert!(editor.edit(&link(contact, Some(coil))).is_err(), "{contact} {coil}");
        assert_eq!(bytes(editor.document()), before);
    }
}

#[test]
fn removing_should_take_only_the_junctions_left_without_wires() {
    let document = drawing(
        &[("a", 0, 0), ("b", 5, 0), ("c", 9, 0), ("loose", 0, 9)],
        &[("w1", "a", "b", &[]), ("w2", "b", "c", &[])],
    );
    let mut editor = editor(document);
    editor
        .edit(&Edit::Remove(Selection { wires: [wid("w1")].into(), ..Selection::default() }))
        .unwrap();
    let left: Vec<_> =
        editor.document().document().junctions().keys().map(JunctionId::as_str).collect();
    assert_eq!(left, ["b", "c", "loose"]);
    let selection = Selection { junctions: [jid("b")].into(), ..Selection::default() };
    editor.edit(&Edit::Remove(selection)).unwrap();
    assert!(editor.document().document().wires().is_empty());
    let left: Vec<_> =
        editor.document().document().junctions().keys().map(JunctionId::as_str).collect();
    assert_eq!(left, ["loose"]);
}

#[test]
fn unknown_entities_should_be_refused() {
    let mut editor = editor(seal());
    let wires = Selection { wires: [wid("nada")].into(), ..Selection::default() };
    let junctions = Selection { junctions: [jid("nada")].into(), ..Selection::default() };
    assert_eq!(editor.edit(&Edit::Remove(wires)), Err(EditError::UnknownWire(wid("nada"))));
    assert_eq!(
        editor.edit(&Edit::Move { selection: junctions, dx: 1, dy: 0 }),
        Err(DomainError::UnknownJunction(jid("nada")).into())
    );
    assert_eq!(
        editor.edit(&Edit::Rotate([cid("nada")].into())),
        Err(DomainError::UnknownComponent(cid("nada")).into())
    );
}

#[test]
fn moving_everything_should_keep_the_shape_and_moving_out_should_move_nothing() {
    let mut editor = editor(cross());
    let before = lines(editor.document().document());
    let all = Selection {
        junctions: editor.document().document().junctions().keys().cloned().collect(),
        ..Selection::default()
    };
    editor.edit(&Edit::Move { selection: all.clone(), dx: 7, dy: -3 }).unwrap();
    for (id, line) in lines(editor.document().document()) {
        let moved: Vec<_> = before[&id].iter().map(|(x, y)| (x + 7, y - 3)).collect();
        assert_eq!(line, moved);
    }
    let saved = bytes(editor.document());
    for (dx, dy) in [(MAX_COORDINATE, 0), (i32::MAX, 0), (0, i32::MIN)] {
        let refused = editor.edit(&Edit::Move { selection: all.clone(), dx, dy });
        assert_eq!(refused, Err(DomainError::OutOfRange.into()));
        assert_eq!(bytes(editor.document()), saved);
    }
}

#[test]
fn component_at_the_edge_should_come_back() {
    let edge = Component {
        kind: "lamp.pilot".into(),
        label: "H1".try_into().unwrap(),
        at: point(0, MAX_COORDINATE),
        rotation: Rotation::R0,
        coil: None,
        color: None,
        delays: None,
        display: Default::default(),
        numbers: std::collections::BTreeMap::new(),
    };
    let wire = Wire {
        from: Endpoint::Terminal(cid("h"), "X2".try_into().unwrap()),
        to: junction("j"),
        points: vec![],
        conductor: None,
    };
    let junctions = [(jid("j"), Junction { at: point(0, 0) })];
    let document = Document::new([(cid("h"), edge)], junctions, [(wid("w"), wire)]).unwrap();
    let mut editor = editor(check(document).unwrap());
    editor.edit(&Edit::Move { selection: component("h"), dx: 4, dy: -10 }).unwrap();
    assert!(is_orthogonal(&lines(editor.document().document())[&wid("w")]));
}

#[test]
fn joining_should_split_every_wire_that_passes_through_the_point() {
    let mut editor = editor(cross());
    let created = editor.edit(&Edit::Join(point(0, 0))).unwrap();
    assert_eq!((created.junctions.len(), created.wires.len()), (1, 4));
    let document = editor.document().document();
    assert_eq!((document.junctions().len(), document.wires().len()), (5, 4));
    let middle = Endpoint::Junction(created.junctions.first().unwrap().clone());
    assert!(document.wires().values().all(|wire| wire.ends().contains(&&middle)));
    assert_eq!(editor.edit(&Edit::Join(point(0, 0))), Err(EditError::NothingToJoin));
    assert_eq!(editor.edit(&Edit::Join(point(9, 9))), Err(EditError::NothingToJoin));
    editor.undo().unwrap();
    assert_eq!(**editor.document(), cross());
}

#[test]
fn joining_one_wire_should_create_a_branch_and_keep_its_corners() {
    let document =
        drawing(&[("a", 0, 0), ("b", 8, 8)], &[("w", "a", "b", &[(4, 0), (4, 4), (8, 4)])]);
    for (at, expected) in [
        (point(4, 2), [vec![(0, 0), (4, 0), (4, 2)], vec![(4, 2), (4, 4), (8, 4), (8, 8)]]),
        (point(4, 4), [vec![(0, 0), (4, 0), (4, 4)], vec![(4, 4), (8, 4), (8, 8)]]),
    ] {
        let mut editor = editor(document.clone());
        editor.edit(&Edit::Join(at)).unwrap();
        let lines: Vec<_> = lines(editor.document().document()).into_values().collect();
        assert_eq!(lines, expected);
    }
}

#[test]
fn joining_should_use_the_junctions_already_at_the_point() {
    let document = drawing(
        &[("a", -5, 0), ("m1", 0, 0), ("m2", 0, 0), ("t", 0, -5), ("b", 0, 5), ("c", 9, 9)],
        &[
            ("w1", "a", "m1", &[]),
            ("w2", "m2", "c", &[(0, 9)]),
            ("w3", "m1", "m2", &[]),
            ("v", "t", "b", &[]),
        ],
    );
    let mut editor = editor(document);
    editor.edit(&Edit::Join(point(0, 0))).unwrap();
    let document = editor.document().document();
    assert!(document.junctions().contains_key(&jid("m1")));
    assert!(!document.junctions().contains_key(&jid("m2")));
    let joined = document.wires().values().filter(|w| w.ends().contains(&&junction("m1"))).count();
    assert_eq!((document.wires().len(), joined), (4, 4), "o fio entre as duas junções some");
}

#[test]
fn joining_over_a_terminal_should_be_refused() {
    let mut editor = editor(seal());
    // Terminal 1 de S1, em (10, 8).
    assert_eq!(editor.edit(&Edit::Join(point(10, 8))), Err(EditError::OnTerminal(cid("s1"))));
}

#[test]
fn passing_over_another_wire_should_not_join() {
    let mut editor = editor(cross());
    let reshape = Edit::Reshape { wire: wid("h"), points: vec![point(-5, 3), point(5, 3)] };
    let created = editor.edit(&reshape).unwrap();
    assert_eq!(created, Selection::default());
    let document = editor.document().document();
    assert_eq!((document.junctions().len(), document.wires().len()), (4, 2));
    let unknown = Edit::Reshape { wire: wid("nada"), points: vec![] };
    assert_eq!(editor.edit(&unknown), Err(EditError::UnknownWire(wid("nada"))));
}

#[test]
fn new_wire_should_join_where_it_ends_but_not_where_it_crosses() {
    let mut editor = editor(cross());
    // Cruza o fio vertical em (0, 3), começa no horizontal e termina em um lugar vazio.
    let connect = Edit::Connect {
        from: Anchor::At(point(-3, 0)),
        to: Anchor::At(point(4, 3)),
        points: vec![point(-3, 2), point(-3, 3), point(1, 3)],
    };
    let created = editor.edit(&connect).unwrap();
    assert_eq!((created.junctions.len(), created.wires.len()), (2, 3));
    let document = editor.document().document();
    assert!(document.wires().contains_key(&wid("v")), "o fio cruzado continua inteiro");
    assert!(!document.wires().contains_key(&wid("h")));
    let drawn = lines(document).into_values().find(|line| line.contains(&(4, 3))).unwrap();
    assert_eq!(drawn, [(-3, 0), (-3, 3), (4, 3)], "vértices no meio de uma reta são retirados");
    editor.undo().unwrap();
    assert_eq!(**editor.document(), cross());
}

#[test]
fn wire_should_need_two_different_ends_that_exist() {
    let mut editor = editor(cross());
    let connect = |from: Anchor, to: Anchor| Edit::Connect { from, to, points: vec![] };
    let same = connect(Anchor::At(point(5, 0)), Anchor::Existing(junction("r")));
    assert_eq!(editor.edit(&same), Err(EditError::SameEnd));
    let unknown = connect(Anchor::Existing(junction("l")), Anchor::Existing(junction("nada")));
    assert!(editor.edit(&unknown).is_err());
    assert_eq!(**editor.document(), cross());
}

#[test]
fn ca_28_edit_over_the_limit_should_change_nothing() {
    let junctions = [("l", -5, 0), ("r", 5, 0), ("t", 0, -5), ("b", 0, 5)]
        .map(|(id, x, y)| (jid(id), Junction { at: point(x, y) }));
    let wires = (0..MAX_WIRES - 1).map(|i| {
        let (from, to) = if i == 0 { ("t", "b") } else { ("l", "r") };
        // Só os dois primeiros passam pelo ponto (0, 0).
        let points = if i < 2 { vec![] } else { vec![point(-5, -9), point(5, -9)] };
        (
            wid(&format!("w{i}")),
            Wire { from: junction(from), to: junction(to), points, conductor: None },
        )
    });
    let document = check(Document::new([], junctions, wires).unwrap()).unwrap();
    let mut editor = editor(document.clone());
    let error = editor.edit(&Edit::Join(point(0, 0))).unwrap_err();
    let limit = DomainError::LimitExceeded { what: "wires", max: MAX_WIRES };
    assert_eq!(error, limit.into());
    assert_eq!(**editor.document(), document);
    assert!(!editor.can_undo());
}

#[test]
fn preview_should_match_the_edit_without_applying_it() {
    let mut editor = editor(seal());
    let edit = Edit::Move { selection: component("k1"), dx: 2, dy: 5 };
    let change = editor.preview(&edit).unwrap();
    assert_eq!(**editor.document(), seal());
    assert!(!editor.can_undo());
    let mut expected = seal();
    expected.apply(&change).unwrap();
    editor.edit(&edit).unwrap();
    assert_eq!(**editor.document(), expected);
}

#[test]
fn revision_should_return_with_the_state_and_never_repeat() {
    let mut editor = editor(seal());
    let step = |dx| Edit::Move { selection: component("k1"), dx, dy: 0 };
    let opened = editor.revision();
    editor.edit(&step(1)).unwrap();
    let first = editor.revision();
    editor.edit(&step(1)).unwrap();
    let second = editor.revision();
    editor.undo().unwrap();
    assert_eq!(editor.revision(), first);
    editor.redo().unwrap();
    assert_eq!(editor.revision(), second);
    editor.undo().unwrap();
    editor.undo().unwrap();
    assert_eq!(editor.revision(), opened);
    editor.edit(&step(2)).unwrap();
    assert!(![opened, first, second].contains(&editor.revision()));
    assert!(!editor.can_redo(), "uma edição nova descarta o que havia para refazer");
}

#[test]
fn history_should_keep_the_last_two_hundred_edits() {
    let mut editor = editor(seal());
    for step in 0..205 {
        let dx = if step % 2 == 0 { 1 } else { -1 };
        editor.edit(&Edit::Move { selection: component("k1"), dx, dy: 0 }).unwrap();
    }
    let mut undone = 0;
    while editor.undo().unwrap() {
        undone += 1;
    }
    assert_eq!(undone, 200);
    assert_eq!(editor.document().document().components()[&cid("k1")].at, point(11, 18));
}

#[test]
fn copy_being_saved_should_not_follow_later_edits() {
    let mut editor = editor(seal());
    let saving = Arc::clone(editor.document());
    editor.edit(&Edit::Remove(component("k1"))).unwrap();
    assert_eq!(*saving, seal());
}

/// Gerador xorshift com semente fixa.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(limit).unwrap()).unwrap()
    }

    fn offset(&mut self) -> i32 {
        i32::try_from(self.below(9)).unwrap() - 4
    }

    fn pick<T: Clone>(&mut self, items: impl ExactSizeIterator<Item = T>) -> Option<T> {
        let count = items.len();
        if count == 0 { None } else { items.into_iter().nth(self.below(count)) }
    }

    fn point(&mut self, document: &Document) -> Point {
        let all = lines(document);
        let line = self.pick(all.values()).cloned().unwrap_or_else(|| vec![(0, 0), (0, 0)]);
        let index = self.below(line.len() - 1);
        let (a, b) = (line[index], line[index + 1]);
        point(i32::midpoint(a.0, b.0), i32::midpoint(a.1, b.1))
    }

    fn selection(&mut self, document: &Document) -> Selection {
        Selection {
            components: self.pick(document.components().keys().cloned()).into_iter().collect(),
            junctions: self.pick(document.junctions().keys().cloned()).into_iter().collect(),
            wires: Default::default(),
        }
    }

    fn edit(&mut self, document: &Document) -> Edit {
        let selection = self.selection(document);
        match self.below(12) {
            0 => {
                let kinds = argio_catalog::definitions();
                let kind = kinds[self.below(kinds.len())].key.into();
                let label = suggest_label(document, &kind).unwrap();
                let at = point(self.offset() * 5, self.offset() * 5);
                Edit::Insert { kind, label, at, rotation: Rotation::R0 }
            }
            1 => Edit::Remove(selection),
            2 => Edit::Rotate(selection.components),
            10 => Edit::Arrange(selection),
            11 => Edit::Disconnect(
                self.pick(document.components().keys().cloned()).unwrap_or(cid("k1")),
                ["1", "2", "A1"][self.below(3)].try_into().unwrap(),
            ),
            3 => Edit::Join(self.point(document)),
            4 | 5 => Edit::Connect {
                from: Anchor::At(self.point(document)),
                to: Anchor::At(point(self.offset() * 4, self.offset() * 4)),
                points: vec![],
            },
            6 => Edit::Link {
                contact: self.pick(document.components().keys().cloned()).unwrap_or(cid("k1")),
                coil: self.pick(document.components().keys().cloned()),
            },
            _ => Edit::Move { selection, dx: self.offset(), dy: self.offset() },
        }
    }
}

/// Muitas sequências de edições ao acaso, com semente fixa.
#[test]
fn any_sequence_of_edits_should_be_reversible() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let (mut accepted, mut refused) = (0, 0);
    for _ in 0..40 {
        let mut editor = editor(seal());
        let mut states = vec![(bytes(editor.document()), editor.revision())];
        for _ in 0..40 {
            let edit = random.edit(editor.document().document());
            let before = nets(editor.document().document());
            let moves = matches!(
                edit,
                Edit::Move { .. } | Edit::Rotate(_) | Edit::Arrange(_) | Edit::Insert { .. }
            );
            if editor.edit(&edit).is_err() {
                refused += 1;
                assert_eq!(bytes(editor.document()), states.last().unwrap().0, "{edit:?}");
                continue;
            }
            if editor.revision() == states.last().unwrap().1 {
                continue;
            }
            accepted += 1;
            states.push((bytes(editor.document()), editor.revision()));
            assert_readable(editor.document().document());
            if moves {
                assert_eq!(nets(editor.document().document()), before, "{edit:?}");
            }
        }
        let check = |editor: &Editor<_>, (bytes_then, revision): &(Vec<u8>, _)| {
            assert_eq!(bytes(editor.document()), *bytes_then);
            assert_eq!(editor.revision(), *revision);
        };
        for state in states.iter().rev().skip(1) {
            assert!(editor.undo().unwrap());
            check(&editor, state);
        }
        assert!(!editor.undo().unwrap());
        for state in states.iter().skip(1) {
            assert!(editor.redo().unwrap());
            check(&editor, state);
        }
        assert!(!editor.redo().unwrap());
    }
    assert!(accepted > 700 && refused > 100, "amostra fraca: {accepted} e {refused}");
}
