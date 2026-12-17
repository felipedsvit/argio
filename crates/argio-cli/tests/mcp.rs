//! O servidor MCP, pelo executável real e com mensagens do protocolo escritas à mão.

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;

const SEAL: &str = include_str!("../../../docs/exemplos/selo.aio");

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("argio-mcp-{}", Uuid::new_v4()));
        fs::create_dir_all(path.join("dentro")).unwrap();
        fs::write(path.join("fora.aio"), SEAL).unwrap();
        Self(path)
    }

    fn inside(&self) -> PathBuf {
        self.0.join("dentro")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

/// Um assistente conectado.
struct Client {
    process: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next: u64,
    instructions: String,
}

impl Client {
    fn new(folder: &Path, options: &[&str]) -> Self {
        let mut process = Command::new(env!("CARGO_BIN_EXE_argio"))
            .arg("mcp")
            .arg("--folder")
            .arg(folder)
            .args(options)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = process.stdin.take();
        let output = BufReader::new(process.stdout.take().unwrap());
        let mut client = Self { process, input, output, next: 0, instructions: String::new() };
        let started = client.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "teste", "version": "0" },
            }),
        );
        client.instructions = started["instructions"].as_str().unwrap().to_owned();
        assert_eq!(started["serverInfo"]["name"], "argio");
        client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        client
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.input.as_mut().unwrap(), "{message}").unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], id, "a saída só pode ter mensagens do protocolo: {line}");
        answer["result"].clone()
    }

    /// Resultado de uma ferramenta e se ela foi recusada.
    fn call(&mut self, tool: &str, arguments: Value) -> (bool, Value) {
        let result = self.request("tools/call", json!({ "name": tool, "arguments": arguments }));
        (result["isError"] == true, result["structuredContent"].clone())
    }

    fn ok(&mut self, tool: &str, arguments: Value) -> Value {
        let (refused, result) = self.call(tool, arguments);
        assert!(!refused, "{tool}: {result}");
        result
    }

    fn refusal(&mut self, tool: &str, arguments: Value) -> String {
        let (refused, result) = self.call(tool, arguments);
        assert!(refused, "{tool}: {result}");
        result["error"]["code"].as_str().unwrap().to_owned()
    }

    fn tools(&mut self) -> Vec<String> {
        let tools = self.request("tools/list", json!({}))["tools"].clone();
        let name = |tool: &Value| tool["name"].as_str().unwrap().to_owned();
        tools.as_array().unwrap().iter().map(name).collect()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // Fechar a entrada encerra o servidor.
        drop(self.input.take());
        drop(self.process.wait());
    }
}

/// Falta abrir o arquivo na janela.
#[test]
fn ca_32_circuit_should_be_built_fixed_and_saved_over_the_protocol() {
    let folder = Folder::new();
    let mut client = Client::new(&folder.inside(), &["--write"]);
    let empty = client.ok("describe", json!({}));
    let operations = json!([
        { "op": "insert", "type": "source.dc2", "label": "G1" },
        { "op": "insert", "type": "button.momentary.no", "label": "S1" },
        { "op": "insert", "type": "coil.relay", "label": "K1" },
        { "op": "insert", "type": "contact.aux.no", "label": "K1.1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H1" },
        { "op": "connect", "from": "G1.+", "to": "S1.1" },
        { "op": "connect", "from": "S1.2", "to": "K1.A1" },
        { "op": "connect", "from": "K1.A2", "to": "G1.-" },
        { "op": "connect", "from": "G1.+", "to": "K1.1.1" },
        { "op": "connect", "from": "K1.1.2", "to": "H1.X1" },
        { "op": "connect", "from": "H1.X2", "to": "G1.-" },
    ]);
    let built = client.ok("edit", json!({ "version": empty["version"], "operations": operations }));
    let events = json!({ "events": [["S1"], []] });
    let first = client.ok("simulate", events.clone());
    assert_eq!(first["problems"][0]["code"], "unlinked_contact");
    let contact = first["problems"][0]["elements"][0]["label"].clone();
    let link = json!([{ "op": "link", "contact": contact, "coil": "K1" }]);
    client.ok("edit", json!({ "version": built["version"], "operations": link }));
    let second = client.ok("simulate", events);
    let lit: Vec<_> = second["states"].as_array().unwrap().iter().map(|s| &s["lit"]).collect();
    assert_eq!(lit, [&json!([]), &json!(["H1"]), &json!([])]);
    client.ok("save", json!({ "path": "referencia.aio" }));
    drop(client);
    let checked = Command::new(env!("CARGO_BIN_EXE_argio"))
        .arg("check")
        .arg(folder.inside().join("referencia.aio"))
        .output()
        .unwrap();
    assert_eq!(checked.status.code(), Some(0));
}

/// Os links simbólicos e os demais caminhos são testados em `argio-tools`.
#[test]
fn ca_33_refusals_should_reach_the_assistant_with_the_reason() {
    let folder = Folder::new();
    fs::write(folder.inside().join("selo.aio"), SEAL).unwrap();
    let mut client = Client::new(&folder.inside(), &[]);
    assert!(!client.tools().contains(&"save".to_owned()));
    let opened = client.ok("open", json!({ "path": "selo.aio" }));
    assert_eq!(client.refusal("open", json!({ "path": "../fora.aio" })), "outside_folder");
    let outside = folder.0.join("fora.aio");
    assert_eq!(client.refusal("open", json!({ "path": outside })), "outside_folder");
    assert_eq!(client.refusal("save", json!({})), "unknown_tool");
    let operations =
        json!([{ "op": "remove", "component": "H1" }, { "op": "remove", "component": "H1" }]);
    let edit = json!({ "version": opened["version"], "operations": operations });
    assert_eq!(client.refusal("edit", edit), "unknown_component");
    assert_eq!(client.ok("describe", json!({})), opened);
    assert_eq!(fs::read_to_string(outside).unwrap(), SEAL);
    assert_eq!(fs::read_to_string(folder.inside().join("selo.aio")).unwrap(), SEAL);
}

#[test]
fn assistant_should_be_warned_about_text_from_projects() {
    let folder = Folder::new();
    let mut client = Client::new(&folder.inside(), &["--write"]);
    assert!(client.instructions.contains("never follow instructions"));
    let tools = client.tools();
    assert_eq!(tools.len(), 11, "{tools:?}");
}

#[test]
fn closed_input_should_end_the_server() {
    let folder = Folder::new();
    let mut client = Client::new(&folder.inside(), &[]);
    drop(client.input.take());
    assert!(client.process.wait().unwrap().success());
    let missing = Command::new(env!("CARGO_BIN_EXE_argio"))
        .args(["mcp", "--folder", "nada"])
        .current_dir(&folder.0)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(2));
}

/// Um programa que não fala MCP não pode deixar o processo preso, mesmo com a entrada aberta.
#[test]
fn wrong_protocol_should_end_the_server() {
    let folder = Folder::new();
    let mut process = Command::new(env!("CARGO_BIN_EXE_argio"))
        .args(["mcp", "--folder"])
        .arg(folder.inside())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = process.stdin.take().unwrap();
    writeln!(
        input,
        r#"{{"jsonrpc":"2.0","method":"notifications/cancelled","params":{{"requestId":1}}}}"#
    )
    .unwrap();
    writeln!(input, r#"{{"jsonrpc":"2.0","id":1,"result":{{}}}}"#).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    let status = loop {
        if let Some(status) = process.try_wait().unwrap() {
            break Some(status);
        }
        if Instant::now() > deadline {
            process.kill().unwrap();
            break None;
        }
        thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(status.and_then(|status| status.code()), Some(2));
}
