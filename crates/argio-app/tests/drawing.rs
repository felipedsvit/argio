//! A regra do desenho: fios só na horizontal e na vertical, e nunca sobre componentes.

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

mod common;
#[path = "common/reference.rs"]
mod reference;

use argio_app::editor::{Anchor, Edit, EditError, Editor, Selection};
use argio_app::{Action, Origin, Project};
use argio_catalog::check;
use argio_domain::{Change, ComponentId, Document, Endpoint, Point, Replace, Rotation};
use argio_storage::read;
use common::{assert_readable, groups, line, nets};
use reference::{START, reference};
use serde_json::{Value, json};
use std::collections::BTreeSet;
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

/// Insere uma lâmpada e devolve um terminal dela.
fn place(editor: &mut Open, label: &str, x: i32, y: i32, name: &str) -> Anchor {
    editor.edit(&insert("lamp.pilot", label, x, y)).unwrap();
    let mut components = document(editor).components().iter();
    let (id, _) = components.find(|(_, found)| found.label.as_str() == label).unwrap();
    terminal(id.as_str(), name)
}

/// Liga os dois, sem escolher o caminho, e devolve a linha desenhada.
fn connect(editor: &mut Open, from: &Anchor, to: &Anchor) -> Vec<(i32, i32)> {
    let before = document(editor).clone();
    editor.edit(&Edit::Connect { from: from.clone(), to: to.clone(), points: vec![] }).unwrap();
    let mut wires = document(editor).wires().iter();
    let (_, wire) = wires.find(|(id, _)| !before.wires().contains_key(*id)).unwrap();
    line(document(editor), wire)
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

fn lamp(id: &str, x: i32, y: i32, rotation: i32) -> Value {
    json!({
        "id": id, "type": "lamp.pilot", "label": id, "x": x, "y": y, "rotation": rotation,
        "params": {},
    })
}

/// Um fio, `w`, que sai de uma ponta solta cercada por paredes, passa por cima de `wall` e chega a
/// `h1`. Ele não tem outro caminho.
fn cornered(others: &[Value], junction: &Value, wires: &[Value]) -> String {
    let around = [(-3, -4, 0), (0, -4, 0), (3, -4, 0), (-3, 5, 0), (0, 5, 0), (3, 5, 0)]
        .into_iter()
        .chain([(-6, -1, 90), (-6, 2, 90), (6, 2, 90)]);
    let walls = around.enumerate().map(|(n, (x, y, turn))| lamp(&format!("p{n}"), x, y, turn));
    let ends = [lamp("wall", 6, -1, 90), lamp("h1", 30, 2, 0)];
    let components: Vec<_> = walls.chain(ends).chain(others.iter().cloned()).collect();
    let cornered = json!({
        "id": "w", "from": { "junction": "j" }, "to": { "component": "h1", "terminal": "X1" },
        "points": [],
    });
    let wires: Vec<_> = [cornered].iter().chain(wires).cloned().collect();
    json!({
        "format": "aio", "version": 1, "components": components,
        "junctions": [{ "id": "j", "x": 0, "y": 0 }, junction], "wires": wires,
    })
    .to_string()
}

/// Um fio sem caminho livre, que já passava sobre um componente, pode continuar como está. Isso não
/// autoriza a edição a criar outra irregularidade nele.
#[test]
fn wire_already_out_of_the_rule_should_not_get_worse() {
    let text = cornered(
        &[lamp("a", 40, -12, 0), lamp("b", 40, 12, 0)],
        &json!({ "id": "k", "x": 40, "y": 0 }),
        &[
            json!({
                "id": "w1", "from": { "component": "a", "terminal": "X2" },
                "to": { "junction": "k" }, "points": [],
            }),
            json!({
                "id": "w2", "from": { "junction": "k" },
                "to": { "component": "b", "terminal": "X1" }, "points": [],
            }),
        ],
    );
    let before = open(&text).document().clone();
    let moves = (-8..=16).step_by(2).flat_map(|dx| (-14..=14).map(move |dy| shift("h1", dx, dy)));
    let inserts = (10..=28).step_by(3).flat_map(|x| (-3..=3).map(move |y| (x, y)));
    let inserts = inserts.map(|(x, y)| insert("lamp.pilot", "H3", x, y));
    let (mut accepted, mut refused) = (0, 0);
    for edit in moves.chain(inserts) {
        let mut editor = open(&text);
        match editor.edit(&edit) {
            Ok(_) => accepted += 1,
            Err(EditError::NoRoute(..)) => {
                refused += 1;
                assert_eq!(editor.document(), &before);
                continue;
            }
            Err(EditError::Occupied(_)) => continue,
            Err(error) => panic!("{edit:?}: {error:?}"),
        }
        // Sem o componente que já estava no caminho, não sobra nada fora da regra.
        let mut rest = document(&editor).clone();
        let wall = rest.components()[&cid("wall")].clone();
        let removed = Replace { id: cid("wall"), before: Some(wall), after: None };
        rest.apply(&Change { components: vec![removed], ..Change::default() }).unwrap();
        assert_readable(&rest);
    }
    assert!(accepted > 100 && refused > 20, "{accepted} e {refused}");
}

/// Uma ponta solta ou um fio de outra rede também contam, cada um sozinho.
#[test]
fn wire_already_out_of_the_rule_should_not_reach_another_net() {
    let loose = cornered(&[], &json!({ "id": "k", "x": 36, "y": 0 }), &[]);
    // Este fio corre por `y = 0` entre 33 e 36, longe das próprias pontas.
    let parallel = cornered(
        &[lamp("a", 33, -12, 0), lamp("b", 36, 12, 0)],
        &json!({ "id": "k", "x": 0, "y": 40 }),
        &[json!({
            "id": "w1", "from": { "component": "a", "terminal": "X2" },
            "to": { "component": "b", "terminal": "X1" },
            "points": [{ "x": 33, "y": 0 }, { "x": 36, "y": 0 }],
        })],
    );
    for text in [loose, parallel] {
        let before = open(&text).document().clone();
        // Até aqui o fio só se estende, e continua com a irregularidade que já tinha.
        assert!(open(&text).edit(&shift("h1", -4, 0)).is_ok());
        let mut editor = open(&text);
        let refused = editor.edit(&shift("h1", 14, 0));
        assert!(matches!(refused, Err(EditError::NoRoute(..))), "{refused:?}");
        assert_eq!(editor.document(), &before);
    }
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

/// Uma dobra sobre o fio de outra rede pareceria uma ligação.
#[test]
fn corner_on_a_wire_of_another_net_should_be_redrawn() {
    let original = open(SEAL);
    let groups = groups(document(&original));
    let mut tried = 0;
    for (id, wire) in document(&original).wires() {
        let mine = line(document(&original), wire);
        let (start, end) = (mine[0], mine[mine.len() - 1]);
        for other in document(&original).wires().values() {
            if groups[&other.from] == groups[&wire.from] {
                continue;
            }
            for pair in line(document(&original), other).windows(2) {
                let corner =
                    (i32::midpoint(pair[0].0, pair[1].0), i32::midpoint(pair[0].1, pair[1].1));
                let bends = [(corner.0, start.1), corner, (end.0, corner.1)];
                let points = bends.iter().map(|(x, y)| point(*x, *y)).collect();
                let mut editor = open(SEAL);
                editor.edit(&Edit::Reshape { wire: id.clone(), points }).unwrap();
                assert_readable(document(&editor));
                tried += 1;
            }
        }
    }
    assert!(tried > 100, "{tried}");
}

/// O rótulo fica à direita do símbolo. Entre caminhos iguais, vale o que não passa sobre ele.
#[test]
fn redrawn_wire_should_leave_labels_readable() {
    for (above, below) in [(4, 6), (6, 4)] {
        let mut editor = open(SEAL);
        place(&mut editor, "H7", 80, 0, "X1");
        let from = place(&mut editor, "H8", 80 + above, -10, "X2");
        let to = place(&mut editor, "H9", 80 + below, 10, "X1");
        let line = connect(&mut editor, &from, &to);
        let over = line.windows(2).any(|pair| {
            let (x, low, high) = (pair[0].0, pair[0].1.min(pair[1].1), pair[0].1.max(pair[1].1));
            x == 84 && low <= 1 && high >= -1
        });
        assert!(!over, "{above}, {below}: {line:?}");
    }
}

/// Uma parede de componentes chega à beira da área em que o caminho é procurado primeiro. O último
/// só tem um terminal dentro dela.
#[test]
fn component_at_the_edge_of_the_search_should_not_be_crossed() {
    let mut editor = open(SEAL);
    let (from, to) =
        (place(&mut editor, "H7", 80, 0, "X1"), place(&mut editor, "H8", 100, 0, "X1"));
    for (number, y) in [9, 4, -1, -6, -11, -16].into_iter().enumerate() {
        place(&mut editor, &format!("W{number}"), 90, y, "X1");
    }
    connect(&mut editor, &from, &to);
    assert_readable(document(&editor));
}

/// Uma parede longa com uma só passagem, e nela a junção que une os dois lados.
#[test]
fn covering_the_only_way_through_should_be_refused() {
    let mut editor = open(SEAL);
    let (from, to) =
        (place(&mut editor, "H7", 80, 0, "X1"), place(&mut editor, "H8", 100, 0, "X1"));
    for number in (-12..=12).filter(|number| *number != 0) {
        place(&mut editor, &format!("W{}", number + 12), 90, number * 5 - 1, "X1");
    }
    assert_eq!(connect(&mut editor, &from, &to), [(80, -2), (100, -2)]);
    editor.edit(&Edit::Join(point(90, -2))).unwrap();
    let before = editor.document().clone();
    let refused = editor.edit(&insert("lamp.pilot", "H9", 90, -1));
    assert!(matches!(refused, Err(EditError::NoRoute(..))), "{refused:?}");
    assert_eq!(editor.document(), &before);
}

/// Pouco espaço, muitos componentes: o fio passa rente aos símbolos ou não tem por onde passar. Os
/// identificadores são aleatórios, e o mesmo pedido precisa dar o mesmo desenho.
#[test]
fn crowded_drawing_should_stay_readable_and_not_depend_on_identifiers() {
    let mut hidden = 0;
    for seed in 1..=60 {
        let lines = crowd(seed);
        assert_eq!(lines, crowd(seed), "{seed}");
        hidden += shared(&lines);
    }
    // Dois fios da mesma rede podem correr juntos, mas não se vê que são dois. O traçado evita isso
    // quando pode. Sem esse cuidado, seriam mais de 200 casas por desenho.
    assert!(hidden < 60 * 120, "{hidden}");
}

/// Quantas casas têm mais de um fio na mesma direção.
fn shared(lines: &[Vec<(i32, i32)>]) -> usize {
    let (mut seen, mut shared) = (BTreeSet::new(), 0);
    for pair in lines.iter().flat_map(|line| line.windows(2)) {
        let (a, b) = (pair[0], pair[1]);
        for x in a.0.min(b.0)..=a.0.max(b.0) {
            for y in a.1.min(b.1)..=a.1.max(b.1) {
                shared += usize::from(!seen.insert((x, y, a.0 == b.0)));
            }
        }
    }
    shared
}

/// Sessenta edições ao acaso. Devolve os fios.
fn crowd(seed: u64) -> Vec<Vec<(i32, i32)>> {
    let mut random = seed.wrapping_mul(88_172_645_463_325_252);
    let mut below = |limit: i32| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        i32::try_from(random % u64::try_from(limit).unwrap()).unwrap()
    };
    let mut editor = Editor::new(check(Document::default()).unwrap(), Uuid::new_v4 as fn() -> Uuid);
    for step in 0..60 {
        let components = document(&editor).components().iter();
        let mut known: Vec<_> = components
            .map(|(id, c)| (c.label.as_str().to_owned(), id.as_str().to_owned()))
            .collect();
        known.sort();
        let count = i32::try_from(known.len()).unwrap();
        let mut pick = || known[usize::try_from(below(count)).unwrap()].1.clone();
        let edit = if count < 2 {
            insert("lamp.pilot", &format!("H{}", 10 + step), below(26), below(18))
        } else {
            let (one, other) = (pick(), pick());
            match below(5) {
                0 | 1 => {
                    let mut end = || if below(2) == 0 { "X1" } else { "X2" };
                    let (from, to) = (terminal(&one, end()), terminal(&other, end()));
                    Edit::Connect { from, to, points: vec![] }
                }
                2 | 3 => shift(&one, below(13) - 6, below(13) - 6),
                _ => insert("lamp.pilot", &format!("H{}", 10 + step), below(26), below(18)),
            }
        };
        let before = editor.document().clone();
        if editor.edit(&edit).is_err() {
            assert_eq!(editor.document(), &before);
        }
        assert_readable(document(&editor));
    }
    let mut lines: Vec<_> =
        document(&editor).wires().values().map(|wire| line(document(&editor), wire)).collect();
    lines.sort();
    lines
}

/// Se o projeto de referência não for o que o PRD descreve, as medidas não valem.
#[test]
fn reference_project_should_have_the_size_and_rules_asked_for() {
    let bytes = reference();
    assert_eq!(bytes, reference(), "o projeto é sempre o mesmo");
    let drawn = read(&bytes).unwrap();
    assert_eq!((drawn.components().len(), drawn.wires().len()), (500, 1_000));
    assert_readable(&drawn);
    let checked = check(drawn).unwrap();
    let start = checked.document().components().iter();
    let mut start = start.filter(|(_, component)| component.label.as_str() == START);
    let start = start.next().unwrap().0.clone();
    let mut project = Project::new(checked, Uuid::new_v4);
    project.perform(&Action::Start).unwrap();
    let before = project.simulation().unwrap().active().count();
    project.perform(&Action::Press(start, Origin::Pointer)).unwrap();
    let after = project.simulation().unwrap().active().count();
    assert!(after.abs_diff(before) > 5, "o acionamento precisa se propagar: {before} e {after}");
}
