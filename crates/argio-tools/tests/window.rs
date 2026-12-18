//! O uso por um assistente sobre o projeto aberto na janela, dividido com uma pessoa.

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

use argio_app::editor::Edit;
use argio_app::files;
use argio_app::model::{Document, Endpoint, Wire, terminals};
use argio_app::{Action, Project};
use argio_tools::{Assistant, Problem, Request, Scope};
use serde_json::{Value, json};
use std::path::Path;
use uuid::Uuid;

type Open = Project<fn() -> Uuid>;

fn seal() -> Open {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/exemplos/selo.aio");
    let (document, file) = files::open(&path).unwrap();
    Project::from_file(document, file, Uuid::new_v4)
}

fn call(
    assistant: &mut Assistant,
    project: &mut Open,
    tool: &str,
    arguments: Value,
) -> Result<Value, Problem> {
    let request = Request::parse(Scope::Window { write: false }, tool, arguments)?;
    assistant.call(project, &request)
}

fn rename(label: &str) -> Action {
    Action::Edit(Edit::Rename { id: "k1".try_into().unwrap(), label: label.try_into().unwrap() })
}

#[test]
fn assistant_should_not_undo_what_the_person_did() {
    let (mut project, mut assistant) = (seal(), Assistant::default());
    let operations = json!([{ "op": "rename", "component": "H1", "label": "H2" }]);
    let version = project.version().to_string();
    let edit = json!({ "version": version, "operations": operations });
    let changed = call(&mut assistant, &mut project, "edit", edit).unwrap();
    project.perform(&rename("K5")).unwrap();
    let undo = json!({ "version": changed["version"] });
    let stale = call(&mut assistant, &mut project, "undo", undo).unwrap_err();
    assert_eq!(stale.code.as_str(), "stale_version");
    let undo = json!({ "version": project.version().to_string() });
    let refused = call(&mut assistant, &mut project, "undo", undo).unwrap_err();
    assert_eq!(refused.code.as_str(), "not_yours");
    project.perform(&Action::Undo).unwrap();
    let undo = json!({ "version": project.version().to_string() });
    call(&mut assistant, &mut project, "undo", undo).unwrap();
    assert_eq!(project.version().to_string(), version);
}

/// Refazer só vale para o que o assistente desfez, e não para o que a pessoa desfez no mesmo ponto.
#[test]
fn assistant_should_not_redo_what_the_person_undid() {
    let (mut project, mut assistant) = (seal(), Assistant::default());
    let start = project.version().to_string();
    let operations = json!([{ "op": "rename", "component": "H1", "label": "H2" }]);
    let edit = json!({ "version": start, "operations": operations });
    let changed = call(&mut assistant, &mut project, "edit", edit).unwrap();
    call(&mut assistant, &mut project, "undo", json!({ "version": changed["version"] })).unwrap();
    project.perform(&rename("K5")).unwrap();
    project.perform(&Action::Undo).unwrap();
    assert_eq!(project.version().to_string(), start);
    let redo = json!({ "version": start });
    let refused = call(&mut assistant, &mut project, "redo", redo.clone()).unwrap_err();
    assert_eq!(refused.code.as_str(), "nothing_to_redo");

    // Nem para o próprio trabalho, se foi a pessoa que o desfez por último.
    let edit = json!({ "version": start, "operations": operations });
    let changed = call(&mut assistant, &mut project, "edit", edit).unwrap();
    call(&mut assistant, &mut project, "undo", json!({ "version": changed["version"] })).unwrap();
    call(&mut assistant, &mut project, "redo", redo.clone()).unwrap();
    project.perform(&Action::Undo).unwrap();
    let refused = call(&mut assistant, &mut project, "redo", redo).unwrap_err();
    assert_eq!(refused.code.as_str(), "nothing_to_redo");
    assert_eq!(project.version().to_string(), start);
}

/// A contagem das simulações recomeça em cada projeto.
#[test]
fn simulation_of_another_project_should_not_be_taken_for_the_own() {
    let mut assistant = Assistant::default();
    let press = json!({ "buttons": ["S1"] });
    let mut first = seal();
    call(&mut assistant, &mut first, "press", press.clone()).unwrap();
    let mut second = seal();
    second.perform(&Action::Start).unwrap();
    for (tool, arguments) in [("press", press), ("stop", json!({}))] {
        let refused = call(&mut assistant, &mut second, tool, arguments).unwrap_err();
        assert_eq!(refused.code.as_str(), "simulation_in_use", "{tool}");
    }
}

#[test]
fn visible_simulation_should_belong_to_who_started_it() {
    let (mut project, mut assistant) = (seal(), Assistant::default());
    let press = |buttons: Value| json!({ "buttons": buttons });
    let result = call(&mut assistant, &mut project, "press", press(json!(["S1"]))).unwrap();
    assert_eq!(result["state"]["lit"], json!(["H1"]));
    assert!(project.simulation().is_some(), "a pessoa vê a simulação");
    let version = project.version().to_string();
    let edit = json!({ "version": version, "operations": [{ "op": "rotate", "component": "K1" }] });
    let refused = call(&mut assistant, &mut project, "edit", edit).unwrap_err();
    assert_eq!(refused.code.as_str(), "simulation_running");
    let result = call(&mut assistant, &mut project, "press", press(json!([]))).unwrap();
    assert_eq!(result["state"]["energized"], json!(["K1"]), "o selo mantém K1");
    call(&mut assistant, &mut project, "stop", json!({})).unwrap();
    assert!(project.simulation().is_none());
    let stopped = call(&mut assistant, &mut project, "stop", json!({})).unwrap_err();
    assert_eq!(stopped.code.as_str(), "simulation_not_running");

    project.perform(&Action::Start).unwrap();
    for (tool, arguments) in [("press", press(json!(["S1"]))), ("stop", json!({}))] {
        let refused = call(&mut assistant, &mut project, tool, arguments).unwrap_err();
        assert_eq!(refused.code.as_str(), "simulation_in_use", "{tool}");
    }
    let simulate = json!({ "events": [["S1"]] });
    let result = call(&mut assistant, &mut project, "simulate", simulate).unwrap();
    assert_eq!(result["states"][1]["lit"], json!(["H1"]), "simular à parte continua possível");
    assert!(project.simulation().unwrap().pressed().is_empty());
}

#[test]
fn button_that_ends_the_simulation_should_be_explained() {
    let (mut project, mut assistant) = (seal(), Assistant::default());
    let unlinked = Action::Edit(Edit::Link { contact: "k1-lamp".try_into().unwrap(), coil: None });
    project.perform(&unlinked).unwrap();
    let press = json!({ "buttons": ["S1"] });
    let result = call(&mut assistant, &mut project, "press", press).unwrap();
    assert_eq!(result["running"], false);
    assert_eq!(result["problems"][0]["code"], "unlinked_contact");
    let wrong = call(&mut assistant, &mut project, "press", json!({ "buttons": ["K1"] }));
    assert_eq!(wrong.unwrap_err().code.as_str(), "not_a_button");
}

#[test]
fn file_tools_should_not_reach_the_window() {
    for tool in ["open", "new", "list", "save"] {
        let parsed = Request::parse(Scope::Window { write: false }, tool, json!({}));
        assert_eq!(parsed.unwrap_err().code.as_str(), "unknown_tool", "{tool}");
    }
}

/// Fios inclinados ou que passam sobre um símbolo.
fn bad_wires(document: &Document) -> usize {
    let position = |end: &Endpoint| match end {
        Endpoint::Junction(id) => {
            (document.junctions()[id].at.x(), document.junctions()[id].at.y())
        }
        Endpoint::Terminal(id, name) => {
            let found = terminals(&document.components()[id]);
            let at = found.filter(|(key, _)| name.as_str() == *key).map(|(_, at)| at).next();
            at.unwrap()
        }
    };
    let over = |(ax, ay): (i32, i32), (bx, by): (i32, i32)| {
        document.components().values().any(|component| {
            let (x, y) = (component.at.x(), component.at.y());
            ax.min(bx) <= x + 1 && ax.max(bx) > x - 2 && ay.min(by) <= y + 1 && ay.max(by) > y - 2
        })
    };
    let bad = |wire: &&Wire| {
        let bends = wire.points.iter().map(|point| (point.x(), point.y()));
        let line: Vec<_> =
            [position(&wire.from)].into_iter().chain(bends).chain([position(&wire.to)]).collect();
        line.windows(2).any(|pair| {
            let (a, b) = (pair[0], pair[1]);
            (a.0 != b.0 && a.1 != b.1) || over(a, b)
        })
    };
    document.wires().values().filter(bad).count()
}

/// Só mover deixaria os fios com as dobras antigas, passando sobre símbolos.
#[test]
fn wires_of_moved_components_should_be_drawn_again() {
    let around = |at: [i32; 2]| json!([{ "op": "move", "component": "K1", "at": at }]);
    let turn = json!({ "op": "rotate", "component": "K1" });
    for operations in [around([-12, 30]), around([60, -20]), json!([turn, turn])] {
        let (mut project, mut assistant) = (seal(), Assistant::default());
        for operations in [json!([{ "op": "arrange" }]), operations] {
            let version = project.version().to_string();
            let edit = json!({ "version": version, "operations": operations });
            call(&mut assistant, &mut project, "edit", edit).unwrap();
            let document = project.editor().document().document();
            assert_eq!(bad_wires(document), 0, "{operations}");
        }
    }
}

/// O disparo indicado pela pessoa aparece para o assistente, até ser rearmado (CA-56).
#[test]
fn ca_56_tripped_protection_should_be_listed_for_the_assistant() {
    let (mut project, mut assistant) = (seal(), Assistant::default());
    let operations = json!([
        { "op": "insert", "type": "protection.mcb.i", "label": "Q1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H2" },
        { "op": "connect", "from": "G1.+", "to": "Q1.1" },
        { "op": "connect", "from": "Q1.2", "to": "H2.X1" },
        { "op": "connect", "from": "H2.X2", "to": "G1.-" },
    ]);
    let edit = json!({ "version": project.version().to_string(), "operations": operations });
    call(&mut assistant, &mut project, "edit", edit).unwrap();
    let document = project.editor().document().document();
    let found = document.components().iter().find(|(_, c)| c.label.as_str() == "Q1");
    let breaker = found.unwrap().0.clone();
    project.perform(&Action::Start).unwrap();
    project.perform(&Action::ToggleLock(breaker.clone())).unwrap();
    project.perform(&Action::Trip(breaker.clone())).unwrap();
    let described = call(&mut assistant, &mut project, "describe", json!({})).unwrap();
    assert_eq!(described["simulation"]["tripped"], json!(["Q1"]));
    assert_eq!(described["simulation"]["lit"], json!([]));
    project.perform(&Action::ToggleLock(breaker)).unwrap();
    let described = call(&mut assistant, &mut project, "describe", json!({})).unwrap();
    assert!(described["simulation"].get("tripped").is_none(), "{described}");
}
