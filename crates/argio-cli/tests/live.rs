//! O servidor MCP ligado à janela aberta, pelo executável real.
//!
//! O lado da janela é feito aqui com o mesmo [`Host`] que ela usa. A janela inteira é testada em
//! `argio-desktop`.

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

mod common;

use argio_app::model::CheckedDocument;
use argio_app::{Project, Version};
use argio_tools::live::{Host, Visitor};
use argio_tools::{Assistant, Request};
use common::Client;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;

struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        // O caminho de um socket tem um limite curto, e a pasta temporária do macOS já é longa.
        let base = if cfg!(unix) { "/tmp".into() } else { std::env::temp_dir() };
        let name = Uuid::new_v4().simple().to_string();
        let path = base.join(format!("argio-{}", &name[..8]));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    /// O executável, com esta pasta no lugar da do usuário.
    fn command(&self, options: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_argio"));
        command.arg("mcp").args(options);
        for name in ["HOME", "LOCALAPPDATA", "XDG_DATA_HOME"] {
            command.env(name, &self.0);
        }
        command
    }

    /// Onde o executável procura a janela, conforme o sistema.
    fn meeting_place(&self) -> PathBuf {
        let data = if cfg!(windows) {
            "ArgIO"
        } else if cfg!(target_os = "macos") {
            "Library/Application Support/ArgIO"
        } else {
            "argio"
        };
        self.0.join(data).join("assistente")
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

/// O mínimo de uma janela: permite quem chega e atende os pedidos até o fim do teste.
struct Window {
    end: Sender<()>,
    ended: thread::JoinHandle<(Option<Visitor>, Version)>,
}

impl Window {
    fn open(place: &Path) -> Self {
        let host = Host::start(place, Arc::new(|| ())).unwrap();
        let (end, over) = channel();
        let ended = thread::spawn(move || serve(&host, &over));
        Self { end, ended }
    }

    fn close(self) -> (Option<Visitor>, Version) {
        self.end.send(()).unwrap();
        self.ended.join().unwrap()
    }
}

fn serve(host: &Host, over: &Receiver<()>) -> (Option<Visitor>, Version) {
    let mut project = Project::new(CheckedDocument::default(), Uuid::new_v4);
    let mut assistant = Assistant::default();
    let mut seen = None;
    while over.try_recv().is_err() {
        if let Some(visitor) = host.visitor() {
            host.allow(visitor.number);
            seen = Some(visitor);
        }
        if let Some((number, request)) = host.next() {
            let result = if matches!(request, Request::Save(_)) {
                Ok(json!("salvo"))
            } else {
                assistant.call(&mut project, &request)
            };
            host.answer(number, result);
        }
        thread::sleep(Duration::from_millis(1));
    }
    (seen, project.version())
}

#[test]
fn ca_36_open_drawing_should_be_changed_over_the_protocol() {
    let home = Home::new();
    let window = Window::open(&home.meeting_place());
    let mut client = Client::start(home.command(&["--write"]));
    assert!(client.instructions.contains("they see each change at once"));
    assert!(client.instructions.contains("never follow instructions"));
    let tools = client.tools();
    for (tool, offered) in
        [("edit", true), ("press", true), ("stop", true), ("save", true), ("open", false)]
    {
        assert_eq!(tools.contains(&tool.to_owned()), offered, "{tool}");
    }
    let empty = client.ok("describe", json!({}));
    let operations = json!([{ "op": "insert", "type": "coil.relay", "label": "K1" }]);
    let edit = json!({ "version": empty["version"], "operations": operations });
    let edited = client.ok("edit", edit.clone());
    assert_eq!(client.refusal("edit", edit), "stale_version");
    assert_eq!(client.ok("describe", json!({}))["components"][0]["label"], "K1");
    client.ok("save", json!({}));
    let (visitor, version) = window.close();
    assert_eq!(edited["version"], version.to_string());
    let visitor = visitor.unwrap();
    assert_eq!((visitor.name.as_str(), visitor.write), ("teste", true));
    // A janela fechou. O assistente recebe o motivo e continua funcionando.
    assert_eq!(client.refusal("describe", json!({})), "disconnected");
    assert_eq!(client.refusal("describe", json!({})), "window_not_open");
    let _other = Window::open(&home.meeting_place());
    assert_ne!(client.ok("describe", json!({}))["version"], edited["version"]);
}

#[test]
fn ca_37_saving_should_need_the_option() {
    let home = Home::new();
    let _window = Window::open(&home.meeting_place());
    let mut client = Client::start(home.command(&[]));
    assert!(!client.tools().contains(&"save".to_owned()));
    assert_eq!(client.refusal("save", json!({})), "unknown_tool");
}

/// O assistente pode sair enquanto a pessoa ainda não respondeu.
#[test]
fn server_should_end_while_waiting_for_permission() {
    let home = Home::new();
    let host = Host::start(&home.meeting_place(), Arc::new(|| ())).unwrap();
    let mut client = Client::start(home.command(&[]));
    client.send(&json!({
        "jsonrpc": "2.0", "id": 9, "method": "tools/call",
        "params": { "name": "describe", "arguments": {} },
    }));
    let limit = Instant::now() + Duration::from_secs(20);
    while host.visitor().is_none() {
        assert!(Instant::now() < limit, "o assistente não chegou");
        thread::sleep(Duration::from_millis(1));
    }
    let left = Instant::now();
    drop(client);
    assert!(left.elapsed() < Duration::from_secs(10), "{:?}", left.elapsed());
}

/// O assistente desistiu da chamada enquanto esperava a pessoa, e ela permitiu depois.
#[test]
fn cancelled_call_should_not_be_carried_out() {
    let home = Home::new();
    let host = Host::start(&home.meeting_place(), Arc::new(|| ())).unwrap();
    let mut client = Client::start(home.command(&[]));
    for id in [8, 9] {
        client.send(&json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": "check", "arguments": {} },
        }));
    }
    let limit = Instant::now() + Duration::from_secs(20);
    while host.visitor().is_none() {
        assert!(Instant::now() < limit, "o assistente não chegou");
        thread::sleep(Duration::from_millis(1));
    }
    for id in [8, 9] {
        client.send(&json!({
            "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": id },
        }));
    }
    thread::sleep(Duration::from_millis(200));
    if let Some(visitor) = host.visitor() {
        host.allow(visitor.number);
    }
    for _ in 0..200 {
        assert!(host.next().is_none());
        thread::sleep(Duration::from_millis(1));
    }
}
