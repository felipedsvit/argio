//! A regra do desenho: fios só na horizontal e na vertical, e nunca sobre componentes.

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

mod common;

use argio_app::editor::{Anchor, Edit, EditError, Editor, Selection};
use argio_catalog::check;
use argio_domain::{ComponentId, Document, Endpoint, Point, Rotation};
use argio_storage::read;
use common::{assert_readable, line, nets};
use uuid::Uuid;

const SEAL: &str = include_str!("../../../docs/exemplos/selo.aio");

type Open = Editor<fn() -> Uuid>;

fn open(text: &str) -> Open {
    Editor::new(check(read(text.as_bytes()).unwrap()).unwrap(), Uuid::new_v4)
}

fn cid(text: &str) -> ComponentId {
    text.try_into().unwrap()
}

fn point(x: i32, y: i32) -> Point {
    Point::new(x, y).unwrap()
}

fn terminal(component: &str, name: &str) -> Anchor {
    Anchor::Existing(Endpoint::Terminal(cid(component), name.try_into().unwrap()))
}

fn shift(component: &str, dx: i32, dy: i32) -> Edit {
    let selection = Selection { components: [cid(component)].into(), ..Selection::default() };
    Edit::Move { selection, dx, dy }
}

fn insert(kind: &str, label: &str, x: i32, y: i32) -> Edit {
    let (kind, label) = (kind.into(), label.try_into().unwrap());
    Edit::Insert { kind, label, at: point(x, y), rotation: Rotation::R0 }
}

fn document(editor: &Open) -> &Document {
    editor.document().document()
}

#[test]
fn example_should_follow_the_rule() {
    assert_readable(document(&open(SEAL)));
}

/// Leva cada componente a muitos lugares, inclusive sobre fios, dobras e junções de outras redes.
#[test]
fn ca_35_moved_component_should_never_leave_a_wire_slanted_or_over_a_symbol() {
    let original = open(SEAL);
    let before = nets(document(&original));
    let (mut accepted, mut occupied) = (0, 0);
    for id in document(&original).components().keys() {
        for (dx, dy) in (-15..=15).step_by(3).flat_map(|dx| (-14..=14).map(move |dy| (dx, dy))) {
            let mut editor = open(SEAL);
            match editor.edit(&shift(id.as_str(), dx, dy)) {
                Ok(_) => accepted += 1,
                Err(EditError::Occupied(_)) => {
                    occupied += 1;
                    assert_eq!(editor.document(), original.document());
                    continue;
                }
                Err(error) => panic!("{id} por {dx}, {dy}: {error:?}"),
            }
            assert_readable(document(&editor));
            assert_eq!(nets(document(&editor)), before, "{id} por {dx}, {dy}");
            editor.undo().unwrap();
            assert_eq!(editor.document(), original.document());
        }
    }
    assert!(accepted > 1_500 && occupied > 80, "{accepted} e {occupied}");
}

#[test]
fn ca_35_component_dropped_on_a_wire_should_push_it_aside() {
    let mut editor = open(SEAL);
    // Sobre o fio da lâmpada ao negativo e sobre a junção do negativo.
    for (label, x, y) in [("H2", 18, 24), ("H3", 10, 24)] {
        let before = nets(document(&editor));
        editor.edit(&insert("lamp.pilot", label, x, y)).unwrap();
        assert_readable(document(&editor));
        assert_eq!(nets(document(&editor)), before);
    }
}

#[test]
fn ca_35_component_over_another_should_be_refused() {
    let mut editor = open(SEAL);
    let before = editor.document().clone();
    for edit in [shift("k1", 16, 0), shift("k1", 0, -5), insert("lamp.pilot", "H2", 12, 10)] {
        assert!(matches!(editor.edit(&edit), Err(EditError::Occupied(_))), "{edit:?}");
        assert!(editor.preview(&edit).is_err());
    }
    assert_eq!(editor.document(), &before);
    assert!(!editor.can_undo());
}

/// Dois terminais no mesmo ponto pareceriam ligados. Um passo a mais já os separa.
#[test]
fn ca_35_terminals_of_two_components_should_not_share_a_point() {
    for (rotation, (x, y)) in [(Rotation::R0, (0, 4)), (Rotation::R90, (4, 0))] {
        let mut editor = open(SEAL);
        let mut insert = |label: &str, x, y| {
            let (kind, label) = ("lamp.pilot".into(), label.try_into().unwrap());
            editor.edit(&Edit::Insert { kind, label, at: point(x, y), rotation })
        };
        insert("H2", 60, 0).unwrap();
        assert!(matches!(insert("H3", 60 + x, y), Err(EditError::Occupied(_))), "{rotation:?}");
        insert("H3", 60 + x + x / 4, y + y / 4).unwrap();
    }
}

#[test]
fn ca_35_new_wire_should_go_around_what_is_between_its_ends() {
    let mut editor = open(SEAL);
    editor.edit(&insert("lamp.pilot", "H2", 40, 10)).unwrap();
    let id = document(&editor).components().iter().find(|(_, c)| c.label.as_str() == "H2");
    let id = id.unwrap().0.as_str().to_owned();
    // Em linha reta, o primeiro passaria sobre K1.1 e K1.2, e o segundo seria inclinado. O último
    // pede um traçado que corre sobre um símbolo.
    for (to, from, points) in [
        (terminal(&id, "X1"), terminal("s1", "1"), vec![]),
        (terminal(&id, "X2"), terminal("h1", "X2"), vec![]),
        (terminal("k1", "A1"), terminal("k1-lamp", "2"), vec![point(26, 18), point(10, 18)]),
    ] {
        let created = editor.edit(&Edit::Connect { from, to, points }).unwrap();
        assert_eq!((created.components.len(), created.junctions.len()), (0, 0));
        assert_readable(document(&editor));
    }
}

#[test]
fn chosen_path_should_be_kept_when_it_is_free() {
    let mut editor = open(SEAL);
    let bends = [(26, 13), (30, 13), (30, 15), (26, 15)];
    let wire = document(&editor).wires().keys().find(|id| id.as_str() == "w10").unwrap().clone();
    let points = bends.iter().map(|(x, y)| point(*x, *y)).collect();
    editor.edit(&Edit::Reshape { wire: wire.clone(), points }).unwrap();
    let drawn = line(document(&editor), &document(&editor).wires()[&wire]);
    assert_eq!(drawn[1..5], bends);
    // Passaria sobre a lâmpada.
    let points = vec![point(30, 12), point(30, 18), point(26, 18)];
    editor.edit(&Edit::Reshape { wire, points }).unwrap();
    assert_readable(document(&editor));
}

/// Um arquivo feito à mão pode ter fios inclinados e componentes sobrepostos. Ele abre, e só muda
/// o que é editado.
#[test]
fn drawing_already_out_of_the_rule_should_be_open_to_correction() {
    let mut text: serde_json::Value = serde_json::from_str(SEAL).unwrap();
    for wire in text["wires"].as_array_mut().unwrap() {
        wire["points"] = serde_json::json!([]);
    }
    text["components"][6]["x"] = 25.into();
    text["components"][6]["y"] = 11.into();
    let mut editor = open(&text.to_string());
    let before = editor.document().clone();
    editor.edit(&shift("s0", 1, 0)).unwrap();
    for (id, wire) in document(&editor).wires() {
        let touched = ["w02", "w04"].contains(&id.as_str());
        assert!(touched || before.document().wires()[id] == *wire, "{id}");
    }
    // H1 está sobre K1.1. Os dois juntos, ou só um, podem sair.
    let components = [cid("h1"), cid("k1-lamp")].into();
    let selection = Selection { components, ..Selection::default() };
    editor.edit(&Edit::Move { selection, dx: 2, dy: 0 }).unwrap();
    editor.edit(&shift("h1", 0, 10)).unwrap();
    let wires = document(&editor).wires().keys().cloned().collect();
    editor.edit(&Edit::Arrange(Selection { wires, ..Selection::default() })).unwrap();
    assert_readable(document(&editor));
}

#[test]
fn junction_should_not_be_left_over_another_net() {
    let mut editor = open(SEAL);
    let before = nets(document(&editor));
    for (id, dx, dy) in [("j-a", 0, -3), ("j-b", 16, -2), ("j-pos", 0, 24), ("j-neg", 0, -9)] {
        let junctions = [id.try_into().unwrap()].into();
        let selection = Selection { junctions, ..Selection::default() };
        editor.edit(&Edit::Move { selection, dx, dy }).unwrap();
        assert_readable(document(&editor));
        assert_eq!(nets(document(&editor)), before, "{id}");
        editor.undo().unwrap();
    }
}
