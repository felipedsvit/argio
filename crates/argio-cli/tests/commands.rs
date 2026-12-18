//! Os comandos, pelo executável real.

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use uuid::Uuid;

const SEAL: &str = include_str!("../../../docs/exemplos/selo.aio");
const OVERLOAD: &str = include_str!("../../../fuzz/seeds/aio-v9.aio");
const CABLES: &str = include_str!("../../../fuzz/seeds/aio-v9-cables.aio");

/// Pasta temporária com o circuito de selo, apagada ao fim do teste.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("argio-cli-{}", Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        fs::write(path.join("selo.aio"), SEAL).unwrap();
        Self(path)
    }

    fn run(&self, arguments: &[&str], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_argio"))
            .args(arguments)
            .current_dir(&self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // O comando pode recusar o pedido antes de ler a entrada.
        drop(child.stdin.take().unwrap().write_all(input.as_bytes()));
        child.wait_with_output().unwrap()
    }

    /// Código de saída e JSON.
    fn json(&self, arguments: &[&str], input: &str) -> (i32, Value) {
        let output = self.run(&[arguments, &["--json"]].concat(), input);
        let text = String::from_utf8_lossy(&output.stdout);
        let value = serde_json::from_str(&text).unwrap_or_else(|_| json!(text));
        (output.status.code().unwrap(), value)
    }

    fn names(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.0).unwrap();
        let mut names: Vec<_> =
            entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort_unstable();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

#[test]
fn ca_59_overload_should_report_the_tripped_auxiliary_path() {
    let folder = Folder::new();
    fs::write(folder.0.join("termico.aio"), OVERLOAD).unwrap();
    let (exit, result) = folder.json(&["simulate", "termico.aio", "Q1:tripped", "-"], "");
    assert_eq!(exit, 0, "{result}");
    let states = result["states"].as_array().unwrap();
    assert_eq!(states[0]["closed"], json!(["Q1.1-2", "Q1.3-4", "Q1.5-6", "Q1.95-96"]));
    assert_eq!(states[1]["closed"], json!(["Q1.97-98"]));
    assert_eq!(states[1]["tripped"], json!(["Q1"]));
    assert_eq!(states[1]["lit"], json!(["H5"]));
    assert_eq!(states[2], states[0]);
}

#[test]
fn ca_60_internal_connections_should_be_reported_by_catalog_and_describe() {
    let folder = Folder::new();
    fs::write(folder.0.join("cabos.aio"), CABLES).unwrap();
    let (exit, result) = folder.json(&["describe", "cabos.aio"], "");
    assert_eq!(exit, 0, "{result}");
    let expected = json!([["A1", "B1"], ["A2", "B2"]]);
    let parts = result["components"].as_array().unwrap();
    for (part, kind) in parts.iter().skip(2).zip([
        "cable.multicore.2",
        "cable.multicore.entry.2",
        "connector.in.2",
        "connector.out.2",
    ]) {
        assert_eq!(part["type"], kind);
        assert_eq!(part["internal_connections"], expected);
    }
    let x1 = json!(["G1.+", "X1.A1"]);
    assert!(result["nets"].as_array().unwrap().contains(&x1));
    let (exit, result) = folder.json(&["catalog"], "");
    assert_eq!(exit, 0);
    let kinds = result.as_array().unwrap();
    let cable = kinds.iter().find(|k| k["type"] == "cable.multicore.2").unwrap();
    assert_eq!(cable["internal_connections"], expected);
    let (exit, result) = folder.json(&["simulate", "cabos.aio"], "");
    assert_eq!(exit, 0, "{result}");
    assert_eq!(result["states"][0]["lit"], json!(["H1"]));
}

#[test]
fn ca_30_simulation_should_be_repeatable_in_json() {
    let folder = Folder::new();
    let arguments = ["simulate", "selo.aio", "S1", "-", "S0", "--json"];
    let first = folder.run(&arguments, "");
    assert_eq!(first.status.code(), Some(0));
    let result: Value = serde_json::from_slice(&first.stdout).unwrap();
    let states = result["states"].as_array().unwrap();
    let seen: Vec<_> = states.iter().map(|s| (&s["energized"], &s["lit"])).collect();
    let (on, off) = ((&json!(["K1"]), &json!(["H1"])), (&json!([]), &json!([])));
    assert_eq!(seen, [off, on, on, off]);
    assert_eq!(folder.run(&arguments, "").stdout, first.stdout);
    assert_eq!(folder.names(), ["selo.aio"]);
}

#[test]
fn ca_31_exit_code_should_separate_circuit_problems_from_failures() {
    let folder = Folder::new();
    let operations = json!([{ "op": "remove", "component": "K1" }]).to_string();
    fs::copy(folder.0.join("selo.aio"), folder.0.join("sem-k1.aio")).unwrap();
    let (code, changed) = folder.json(&["edit", "sem-k1.aio", "--ops", "-"], &operations);
    assert_eq!((code, &changed["ready"]), (0, &json!(false)));
    // S1 em paralelo com a fonte: o curto só aparece ao pressioná-lo.
    let short = json!([
        { "op": "insert", "type": "source.dc2", "label": "G1" },
        { "op": "insert", "type": "button.momentary.no", "label": "S1" },
        { "op": "connect", "from": "G1.+", "to": "S1.1" },
        { "op": "connect", "from": "S1.2", "to": "G1.-" },
    ]);
    let (code, _) =
        folder.json(&["edit", "curto.aio", "--create", "--ops", "-"], &short.to_string());
    assert_eq!(code, 0);
    fs::write(folder.0.join("ruim.aio"), &SEAL[..SEAL.len() / 2]).unwrap();
    let contents = || -> Vec<_> {
        folder.names().iter().map(|name| fs::read(folder.0.join(name)).unwrap()).collect()
    };
    let before = contents();

    let (code, report) = folder.json(&["check", "sem-k1.aio"], "");
    assert_eq!((code, &report["ready"]), (1, &json!(false)));
    let problems = report["problems"].as_array().unwrap();
    let unlinked: Vec<_> = problems
        .iter()
        .filter(|problem| problem["code"] == "unlinked_contact")
        .map(|problem| problem["elements"][0]["label"].as_str().unwrap())
        .collect();
    assert_eq!(unlinked, ["K1.1", "K1.2"]);

    let (code, result) = folder.json(&["simulate", "curto.aio", "S1", "-"], "");
    assert_eq!((code, result["states"].as_array().unwrap().len()), (1, 1));
    assert_eq!(result["problems"][0]["code"], "short_circuit");
    assert_eq!(result["problems"][0]["elements"][0]["label"], "S1");

    let (code, result) = folder.json(&["check", "ruim.aio"], "");
    assert_eq!((code, &result["error"]["code"]), (2, &json!("damaged_file")));
    let (code, result) = folder.json(&["check", "nada.aio"], "");
    assert_eq!((code, &result["error"]["code"]), (2, &json!("unreadable_file")));
    assert_eq!(contents(), before);
}

/// Os polos avulsos passam pelo arranjo automático, e as cargas novas saem em listas próprias.
#[test]
fn ca_55_single_poles_should_supply_the_resistor_and_the_emitter_in_json() {
    let folder = Folder::new();
    let operations = json!([
        { "op": "insert", "type": "source.dc.plus", "label": "P1" },
        { "op": "insert", "type": "source.dc.plus", "label": "P2" },
        { "op": "insert", "type": "source.dc.minus", "label": "N1" },
        { "op": "insert", "type": "button.momentary.no", "label": "S1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H1" },
        { "op": "insert", "type": "power.resistor.i", "label": "R1" },
        { "op": "insert", "type": "detector.photo.emitter", "label": "B1" },
        { "op": "connect", "from": "P1.+", "to": "S1.1" },
        { "op": "connect", "from": "S1.2", "to": "H1.X1" },
        { "op": "connect", "from": "H1.X2", "to": "N1.-" },
        { "op": "connect", "from": "P2.+", "to": "R1.1" },
        { "op": "connect", "from": "R1.2", "to": "N1.-" },
        { "op": "connect", "from": "P2.+", "to": "B1.BN" },
        { "op": "connect", "from": "B1.BU", "to": "N1.-" },
    ]);
    let arguments = ["edit", "polos.aio", "--create", "--ops", "-"];
    let (code, changed) = folder.json(&arguments, &operations.to_string());
    assert_eq!((code, &changed["ready"]), (0, &json!(true)), "{changed}");
    let (code, result) = folder.json(&["simulate", "polos.aio", "S1"], "");
    assert_eq!(code, 0, "{result}");
    let states = result["states"].as_array().unwrap();
    assert_eq!(
        (&states[0]["conducting"], &states[0]["emitting"]),
        (&json!(["R1"]), &json!(["B1"]))
    );
    assert_eq!((&states[0]["lit"], &states[1]["lit"]), (&json!([]), &json!(["H1"])));
    assert!(states[0].get("tripped").is_none(), "lista vazia omitida");
    let output = folder.run(&["simulate", "polos.aio", "S1"], "");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("conducting R1") && text.contains("emitting   B1"), "{text}");
}

/// Um contator de três polos, montado e organizado pela linha de comando, com os caminhos
/// fechados listados um a um.
#[test]
fn ca_57_contactor_poles_should_be_listed_path_by_path() {
    let folder = Folder::new();
    let operations = json!([
        { "op": "insert", "type": "source.dc2", "label": "G1" },
        { "op": "insert", "type": "button.momentary.no", "label": "S1" },
        { "op": "insert", "type": "coil.relay", "label": "K1" },
        { "op": "insert", "type": "contactor.iii", "label": "K1.1", "coil": "K1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H2" },
        { "op": "insert", "type": "lamp.pilot", "label": "H3" },
        { "op": "connect", "from": "G1.+", "to": "S1.1" },
        { "op": "connect", "from": "S1.2", "to": "K1.A1" },
        { "op": "connect", "from": "K1.A2", "to": "G1.-" },
        { "op": "connect", "from": "G1.+", "to": "K1.1.1" },
        { "op": "connect", "from": "G1.+", "to": "K1.1.3" },
        { "op": "connect", "from": "G1.+", "to": "K1.1.5" },
        { "op": "connect", "from": "K1.1.2", "to": "H1.X1" },
        { "op": "connect", "from": "K1.1.4", "to": "H2.X1" },
        { "op": "connect", "from": "K1.1.6", "to": "H3.X1" },
        { "op": "connect", "from": "H1.X2", "to": "G1.-" },
        { "op": "connect", "from": "H2.X2", "to": "G1.-" },
        { "op": "connect", "from": "H3.X2", "to": "G1.-" },
    ]);
    let arguments = ["edit", "contator.aio", "--create", "--ops", "-"];
    let (code, changed) = folder.json(&arguments, &operations.to_string());
    assert_eq!((code, &changed["ready"]), (0, &json!(true)), "{changed}");
    let (code, result) = folder.json(&["simulate", "contator.aio", "S1"], "");
    assert_eq!(code, 0, "{result}");
    let states = result["states"].as_array().unwrap();
    assert_eq!(states[0]["lit"], json!([]));
    assert_eq!(states[1]["lit"], json!(["H1", "H2", "H3"]));
    assert_eq!(states[1]["closed"], json!(["K1.1.1-2", "K1.1.3-4", "K1.1.5-6", "S1"]));
    let (code, kinds) = folder.json(&["catalog"], "");
    assert_eq!(code, 0);
    let kind = kinds.as_array().unwrap().iter().find(|kind| kind["type"] == "button.momentary.co");
    let kind = kind.unwrap();
    assert_eq!((&kind["terminals"], &kind["rest"]), (&json!(["11", "12", "14"]), &json!("mixed")));
}

/// CA-58, parte da linha de comando: cor e condutor entram pelo `edit`, aparecem no `describe` e no
/// `catalog`, e um valor que o catálogo não tem é recusado sem tocar no arquivo.
#[test]
fn ca_58_color_and_conductor_should_be_edited_and_listed_from_the_command_line() {
    let folder = Folder::new();
    let operations = json!([
        { "op": "insert", "type": "source.dc2", "label": "G1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H1", "color": "green" },
        { "op": "connect", "from": "G1.+", "to": "H1.X1", "conductor": "plus" },
        { "op": "connect", "from": "H1.X2", "to": "G1.-", "conductor": "minus" },
    ]);
    let arguments = ["edit", "cores.aio", "--create", "--ops", "-"];
    let (code, changed) = folder.json(&arguments, &operations.to_string());
    assert_eq!((code, &changed["ready"]), (0, &json!(true)), "{changed}");

    let (code, described) = folder.json(&["describe", "cores.aio"], "");
    assert_eq!(code, 0);
    let lamp = described["components"].as_array().unwrap().iter().find(|c| c["label"] == "H1");
    assert_eq!(lamp.unwrap()["color"], "green");
    assert_eq!(described["conductors"][0]["conductor"], "minus");
    assert_eq!(described["conductors"][1]["terminals"], json!(["G1.+", "H1.X1"]));
    let text = String::from_utf8(folder.run(&["describe", "cores.aio"], "").stdout).unwrap();
    assert!(text.contains("color green") && text.contains("Conductors"), "{text}");

    let (_, kinds) = folder.json(&["catalog"], "");
    let kinds = kinds.as_array().unwrap();
    let lamp = kinds.iter().find(|kind| kind["type"] == "lamp.pilot").unwrap();
    assert_eq!(lamp["colors"], json!(["red", "green", "amber"]));
    let coil = kinds.iter().find(|kind| kind["type"] == "coil.relay").unwrap();
    assert!(coil.get("colors").is_none());
    let text = String::from_utf8(folder.run(&["catalog"], "").stdout).unwrap();
    assert!(text.contains("colors red, green, amber"), "{text}");

    let before = fs::read(folder.0.join("cores.aio")).unwrap();
    for (operation, code) in [
        (r#"{"op":"color","component":"H1","color":"purple"}"#, "unknown_color"),
        (r#"{"op":"color","component":"G1","color":"red"}"#, "unknown_color"),
        (r#"{"op":"conductor","terminal":"H1.X1","conductor":"copper"}"#, "unknown_conductor"),
    ] {
        let (exit, result) =
            folder.json(&["edit", "cores.aio", "--ops", "-"], &format!("[{operation}]"));
        assert_eq!((exit, &result["error"]["code"]), (2, &json!(code)), "{operation}");
    }
    assert_eq!(fs::read(folder.0.join("cores.aio")).unwrap(), before);
}

/// `Q1:tripped` dispara a proteção, e o evento seguinte sem ela a rearma ainda aberta.
#[test]
fn ca_56_breaker_should_be_tripped_from_the_command_line() {
    let folder = Folder::new();
    let operations = json!([
        { "op": "insert", "type": "source.dc2", "label": "G1" },
        { "op": "insert", "type": "protection.mcb.i", "label": "Q1" },
        { "op": "insert", "type": "button.momentary.no", "label": "S1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H1" },
        { "op": "connect", "from": "G1.+", "to": "Q1.1" },
        { "op": "connect", "from": "Q1.2", "to": "S1.1" },
        { "op": "connect", "from": "S1.2", "to": "H1.X1" },
        { "op": "connect", "from": "H1.X2", "to": "G1.-" },
    ]);
    let arguments = ["edit", "disjuntor.aio", "--create", "--ops", "-"];
    let (code, _) = folder.json(&arguments, &operations.to_string());
    assert_eq!(code, 0);

    let events = ["Q1,S1", "S1,Q1:tripped", "S1", "Q1,S1"];
    let (code, result) = folder.json(&[&["simulate", "disjuntor.aio"], &events[..]].concat(), "");
    assert_eq!(code, 0, "{result}");
    let states = result["states"].as_array().unwrap();
    let lit: Vec<_> = states.iter().map(|state| state["lit"].clone()).collect();
    let none = json!([]);
    assert_eq!(lit, [none.clone(), json!(["H1"]), none.clone(), none.clone(), json!(["H1"])]);
    let tripped: Vec<_> = states.iter().map(|state| state.get("tripped").is_some()).collect();
    assert_eq!(tripped, [false, false, true, false, false]);
    assert_eq!(states[2]["tripped"], json!(["Q1"]));

    let output = folder.run(&["simulate", "disjuntor.aio", "Q1,S1", "S1,Q1:tripped"], "");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("tripped    Q1"), "{text}");

    // Um botão que não admite disparo é um problema do circuito, com o código próprio.
    let (code, result) = folder.json(&["simulate", "disjuntor.aio", "S1:tripped"], "");
    assert_eq!((code, &result["problems"][0]["code"]), (1, &json!("cannot_trip")));
    // Uma lâmpada não é botão, e isso é recusa do pedido.
    let (code, result) = folder.json(&["simulate", "disjuntor.aio", "H1:tripped"], "");
    assert_eq!((code, &result["error"]["code"]), (2, &json!("not_a_button")));
}

#[test]
fn refused_edit_should_leave_the_file_unchanged() {
    let folder = Folder::new();
    for (operations, code) in [
        (
            r#"[{"op":"rename","component":"H1","label":"H2"},{"op":"remove","component":"X"}]"#,
            "unknown_component",
        ),
        (r#"[{"op":"rename"}]"#, "invalid_arguments"),
        ("{", "invalid_arguments"),
    ] {
        let (exit, result) = folder.json(&["edit", "selo.aio", "--ops", "-"], operations);
        assert_eq!((exit, &result["error"]["code"]), (2, &json!(code)));
    }
    let (exit, result) = folder.json(&["edit", "selo.aio", "--create", "--ops", "-"], "[]");
    assert_eq!((exit, &result["error"]["code"]), (2, &json!("file_exists")));
    assert_eq!(fs::read_to_string(folder.0.join("selo.aio")).unwrap(), SEAL);
    assert_eq!(folder.names(), ["selo.aio"]);
}

#[test]
fn edit_should_save_and_keep_the_previous_version() {
    let folder = Folder::new();
    fs::write(folder.0.join("ops.json"), r#"[{"op":"rename","component":"H1","label":"H7"}]"#)
        .unwrap();
    let output = folder.run(&["edit", "selo.aio", "--ops", "ops.json"], "");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "Saved. Ready to simulate\n");
    let (_, described) = folder.json(&["describe", "selo.aio"], "");
    assert!(described["unconnected"].as_array().unwrap().is_empty());
    assert!(described.to_string().contains("H7.X1"), "{described}");
    assert_eq!(fs::read_to_string(folder.0.join("selo.aio.bak")).unwrap(), SEAL);
}

#[test]
fn text_should_explain_problems_and_usage_errors() {
    let folder = Folder::new();
    let output = folder.run(&["simulate", "selo.aio", "K1"], "");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let text = String::from_utf8(output.stderr).unwrap();
    assert_eq!(text, "not_a_button: only buttons can be pressed [K1]\n");
    assert_eq!(folder.run(&["explode"], "").status.code(), Some(2));
    let catalog = folder.run(&["catalog"], "");
    assert!(String::from_utf8(catalog.stdout).unwrap().contains("coil.relay"));
}

#[test]
fn ca_61_simulate_from_the_command_line_should_let_time_pass_before_each_event() {
    let folder = Folder::new();
    let operations = json!([
        { "op": "insert", "type": "source.dc2", "label": "G1" },
        { "op": "insert", "type": "button.momentary.no", "label": "S1" },
        { "op": "insert", "type": "coil.relay", "label": "K1" },
        { "op": "insert", "type": "contact.timed_on.no", "label": "C1", "coil": "K1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H1" },
        { "op": "connect", "from": "G1.+", "to": "S1.1" },
        { "op": "connect", "from": "S1.2", "to": "K1.A1" },
        { "op": "connect", "from": "K1.A2", "to": "G1.-" },
        { "op": "connect", "from": "G1.+", "to": "C1.1" },
        { "op": "connect", "from": "C1.2", "to": "H1.X1" },
        { "op": "connect", "from": "H1.X2", "to": "G1.-" },
        { "op": "delay", "component": "K1", "on_ms": 1500, "off_ms": 0 },
    ]);
    let (code, changed) =
        folder.json(&["edit", "atraso.aio", "--create", "--ops", "-"], &operations.to_string());
    assert_eq!((code, &changed["ready"]), (0, &json!(true)), "{changed}");

    // S1 aperto em 0, e de novo em 1499 e 1500 ms: a lâmpada acende só no último.
    let (code, simulated) = folder.json(&["simulate", "atraso.aio", "S1", "+1499 S1", "+1 S1"], "");
    assert_eq!(code, 0, "{simulated}");
    let states = simulated["states"].as_array().unwrap();
    assert_eq!(states.len(), 4);
    assert_eq!(states[2]["at_ms"], 1499);
    assert_eq!(states[3]["at_ms"], 1500);
    assert_eq!(states[2]["lit"], json!([]));
    assert_eq!(states[3]["lit"], json!(["H1"]));

    // `+1500` sozinho espera com os botões como estavam: a lâmpada acende sem soltar S1.
    let (_, waited) = folder.json(&["simulate", "atraso.aio", "S1", "+1500"], "");
    assert_eq!(waited["states"][2]["lit"], json!(["H1"]));

    // Um número que não é de milissegundos é recusado.
    let (code, refused) = folder.json(&["simulate", "atraso.aio", "+dez S1"], "");
    assert_ne!(code, 0, "{refused}");
}
