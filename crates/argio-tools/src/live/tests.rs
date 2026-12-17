//! Os dois lados da conversa, pelo socket real. Os limites de espera são menores que os de uso.

use super::address::Address;
use super::{Call, GiveUp, Guest, Hello, Host, Message, PROTOCOL, read_line, write_line};
use crate::Request;
use interprocess::local_socket::prelude::*;
use serde_json::{Value, json};
use std::fs;
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use uuid::Uuid;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        // O caminho de um socket tem um limite curto, e a pasta temporária do macOS já é longa.
        let name = Uuid::new_v4().simple().to_string();
        Self(std::env::temp_dir().join(format!("argio-{}", &name[..8])))
    }

    fn host(&self) -> Host {
        Host::start(&self.0, Arc::new(|| ())).unwrap()
    }

    fn guest(&self) -> Guest {
        Guest::new(&self.0, false)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn until<T>(mut found: impl FnMut() -> Option<T>) -> T {
    let limit = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(found) = found() {
            return found;
        }
        assert!(Instant::now() < limit, "nada aconteceu no tempo esperado");
        thread::sleep(Duration::from_millis(1));
    }
}

type Answer = Result<Value, Value>;

/// Faz um pedido em outra thread, como outro processo faria.
fn ask(mut guest: Guest, tool: &'static str) -> JoinHandle<(Guest, Answer)> {
    thread::spawn(move || {
        let answer = guest.call("teste", tool, json!({}), &GiveUp::default());
        (guest, answer)
    })
}

/// Permite o visitante e responde ao primeiro pedido dele.
fn welcome(host: &Host, guest: Guest) -> Guest {
    let asked = ask(guest, "check");
    host.allow(until(|| host.visitor()).number);
    let (number, request) = until(|| host.next());
    assert_eq!(request, Request::Check);
    host.answer(number, Ok(json!("feito")));
    let (guest, answer) = asked.join().unwrap();
    assert_eq!(answer, Ok(json!("feito")));
    guest
}

fn code(answer: &Answer) -> &str {
    answer.as_ref().unwrap_err()["code"].as_str().unwrap()
}

#[test]
fn nothing_should_reach_the_window_before_permission() {
    let folder = Folder::new();
    let host = folder.host();
    let (guest, answer) = ask(folder.guest(), "check").join().unwrap();
    assert_eq!(code(&answer), "waiting_for_permission");
    let visitor = host.visitor().unwrap();
    assert!(!visitor.allowed && !visitor.write);
    assert!(host.next().is_none());
    // A mesma conexão continua valendo, sem uma segunda pergunta.
    let _guest = welcome(&host, guest);
    assert_eq!(host.visitor().unwrap().number, visitor.number);
}

#[test]
fn refused_assistant_should_not_ask_again_until_the_person_allows() {
    let folder = Folder::new();
    let host = folder.host();
    let asked = ask(folder.guest(), "check");
    until(|| host.visitor());
    host.set_accepting(false);
    let (guest, answer) = asked.join().unwrap();
    assert_eq!(code(&answer), "disconnected");
    let (guest, answer) = ask(guest, "check").join().unwrap();
    assert_eq!(code(&answer), "not_accepting");
    assert!(host.visitor().is_none());
    host.set_accepting(true);
    welcome(&host, guest);
}

#[test]
fn disconnecting_should_end_a_request_in_progress() {
    let folder = Folder::new();
    let host = folder.host();
    let guest = welcome(&host, folder.guest());
    let asked = ask(guest, "describe");
    let (number, _) = until(|| host.next());
    host.set_accepting(false);
    assert_eq!(code(&asked.join().unwrap().1), "disconnected");
    // A resposta atrasada não chega a quem vier depois.
    host.set_accepting(true);
    host.answer(number, Ok(json!("atrasada")));
    welcome(&host, folder.guest());
}

/// A pessoa respondeu ao pedido de quem já saiu, e outro assistente entrou no lugar dele.
#[test]
fn late_decision_should_not_reach_the_next_assistant() {
    let folder = Folder::new();
    let host = folder.host();
    let first = welcome(&host, folder.guest());
    let gone = host.visitor().unwrap().number;
    drop(first);
    until(|| host.visitor().is_none().then_some(()));
    let asked = ask(folder.guest(), "check");
    let number = until(|| host.visitor()).number;
    host.allow(gone);
    assert!(!host.visitor().unwrap().allowed);
    host.allow(number);
    until(|| host.next());
    host.answer(gone, Ok(json!("atrasada")));
    // Tempo para a resposta errada chegar, se ela tivesse sido aceita.
    thread::sleep(Duration::from_millis(50));
    assert!(!asked.is_finished());
    host.answer(number, Ok(json!("certa")));
    assert_eq!(asked.join().unwrap().1, Ok(json!("certa")));
}

#[test]
fn second_assistant_should_wait_for_the_first_to_leave() {
    let folder = Folder::new();
    let host = folder.host();
    let first = welcome(&host, folder.guest());
    let (second, answer) = ask(folder.guest(), "check").join().unwrap();
    assert_eq!(code(&answer), "another_assistant");
    drop(first);
    until(|| host.visitor().is_none().then_some(()));
    welcome(&host, second);
}

#[test]
fn request_given_up_should_not_be_carried_out_later() {
    let folder = Folder::new();
    let host = folder.host();
    let guest = welcome(&host, folder.guest());
    let (guest, answer) = ask(guest, "check").join().unwrap();
    assert_eq!(code(&answer), "window_not_responding");
    assert!(host.next().is_none());
    welcome_again(&host, guest);
}

/// Desistir retira o pedido, antes e depois da permissão, sem perder a conexão.
#[test]
fn cancelled_request_should_be_withdrawn() {
    let folder = Folder::new();
    let host = folder.host();
    let ask = |mut guest: Guest, give_up: &GiveUp| {
        let give_up = give_up.clone();
        thread::spawn(move || {
            let started = Instant::now();
            let answer = guest.call("teste", "check", json!({}), &give_up);
            (guest, answer, started.elapsed())
        })
    };
    // Desistir antes de pedir também vale.
    let give_up = GiveUp::default();
    give_up.now();
    let (guest, answer, _) = ask(folder.guest(), &give_up).join().unwrap();
    assert_eq!(code(&answer), "window_not_responding");
    let number = host.visitor().unwrap().number;

    let give_up = GiveUp::default();
    let asked = ask(guest, &give_up);
    thread::sleep(Duration::from_millis(50));
    give_up.now();
    let (guest, answer, elapsed) = asked.join().unwrap();
    assert_eq!(code(&answer), "window_not_responding");
    assert!(elapsed < Duration::from_millis(800), "não esperou o limite: {elapsed:?}");
    host.allow(number);
    assert!(host.next().is_none());

    let give_up = GiveUp::default();
    let asked = ask(guest, &give_up);
    // Há um pedido à espera da janela, que está ocupada.
    thread::sleep(Duration::from_millis(50));
    give_up.now();
    let (guest, answer, _) = asked.join().unwrap();
    assert_eq!(code(&answer), "window_not_responding");
    assert!(host.next().is_none());

    // Uma desistência atrasada não alcança o pedido seguinte, e quem já tem permissão a mantém.
    give_up.now();
    assert_eq!(host.visitor().unwrap().number, number);
    welcome_again(&host, guest);
}

/// O que a janela já começou a fazer vai até o fim, e o assistente recebe o resultado.
#[test]
fn request_already_started_should_not_be_withdrawn() {
    let folder = Folder::new();
    let host = folder.host();
    let mut guest = welcome(&host, folder.guest());
    let give_up = GiveUp::default();
    let given = give_up.clone();
    let asked = thread::spawn(move || guest.call("teste", "check", json!({}), &given));
    let (number, _) = until(|| host.next());
    give_up.now();
    thread::sleep(Duration::from_millis(50));
    assert!(!asked.is_finished());
    host.answer(number, Ok(json!("feito")));
    assert_eq!(asked.join().unwrap(), Ok(json!("feito")));
}

/// O programa do assistente saiu antes de a pessoa responder.
#[test]
fn request_of_who_left_should_not_be_carried_out() {
    let folder = Folder::new();
    let host = folder.host();
    let mut stream = raw(&folder.0);
    let hello = Hello { protocol: PROTOCOL, name: "teste".to_owned(), write: false };
    write_line(stream.get_mut(), &hello).unwrap();
    let call = Call { number: 1, tool: "check".to_owned(), arguments: json!({}) };
    write_line(stream.get_mut(), &Message::Call(call)).unwrap();
    let number = until(|| host.visitor()).number;
    drop(stream);
    // Tempo para a saída ser percebida.
    thread::sleep(Duration::from_millis(50));
    host.allow(number);
    thread::sleep(Duration::from_millis(50));
    assert!(host.next().is_none());
    assert!(host.visitor().is_none());
}

/// Quem já tem permissão não a pede de novo.
fn welcome_again(host: &Host, guest: Guest) {
    let asked = ask(guest, "check");
    let (number, _) = until(|| host.next());
    host.answer(number, Ok(Value::Null));
    assert_eq!(asked.join().unwrap().1, Ok(Value::Null));
}

#[test]
fn only_offered_tools_should_reach_the_window() {
    let folder = Folder::new();
    let host = folder.host();
    let mut guest = welcome(&host, folder.guest());
    for tool in ["save", "open", "new", "list", "format"] {
        assert_eq!(
            code(&guest.call("teste", tool, json!({}), &GiveUp::default())),
            "unknown_tool",
            "{tool}"
        );
    }
    assert_eq!(
        code(&guest.call("teste", "check", json!({ "x": 1 }), &GiveUp::default())),
        "invalid_arguments"
    );
    assert!(host.next().is_none());
    drop(guest);
    until(|| host.visitor().is_none().then_some(()));
    let asked = ask(Guest::new(&folder.0, true), "save");
    let visitor = until(|| host.visitor());
    assert!(visitor.write);
    host.allow(visitor.number);
    assert!(matches!(until(|| host.next()).1, Request::Save(_)));
    drop(host);
    assert_eq!(code(&asked.join().unwrap().1), "disconnected");
}

#[test]
fn closed_window_should_be_reported() {
    let folder = Folder::new();
    assert_eq!(
        code(&folder.guest().call("teste", "check", json!({}), &GiveUp::default())),
        "window_not_open"
    );
    let guest = {
        let host = folder.host();
        welcome(&host, folder.guest())
    };
    // O endereço anunciado já não existe.
    assert_eq!(
        code(&folder.guest().call("teste", "check", json!({}), &GiveUp::default())),
        "window_not_open"
    );
    let (guest, answer) = ask(guest, "check").join().unwrap();
    assert_eq!(code(&answer), "disconnected");
    let host = folder.host();
    welcome(&host, guest);
}

#[test]
fn assistant_should_find_the_last_window_used() {
    let folder = Folder::new();
    let (first, second) = (folder.host(), folder.host());
    drop(welcome(&second, folder.guest()));
    first.announce();
    // O anúncio é feito em outra thread, então a primeira tentativa pode achar a outra janela.
    until(|| {
        until(|| (first.visitor().is_none() && second.visitor().is_none()).then_some(()));
        let asked = ask(folder.guest(), "check");
        let at_first = until(|| {
            let found = first.visitor().map(|_| true);
            found.or_else(|| second.visitor().map(|_| false))
        });
        drop(asked.join().unwrap());
        at_first.then_some(())
    });
}

#[test]
fn forged_address_should_not_lead_out_of_the_folder() {
    let folder = Folder::new();
    let host = folder.host();
    for forged in ["", "../../outro", "0123456789abcdeg", "0123456789abcdef0", "/tmp/0123456789a"] {
        fs::write(folder.0.join("janela"), forged).unwrap();
        assert!(Address::current(&folder.0).is_err(), "{forged}");
    }
    drop(host);
}

#[test]
fn name_should_be_shown_without_characters_that_disguise_it() {
    let folder = Folder::new();
    let host = folder.host();
    for (name, shown) in [
        ("claude-code", "claude-code"),
        ("a\u{202e}b\nc\u{200b}", "abc"),
        ("  \t ", "?"),
        ("Assistente de João", "Assistente de João"),
    ] {
        let name = name.to_owned();
        let mut guest = folder.guest();
        let asked =
            thread::spawn(move || drop(guest.call(&name, "check", json!({}), &GiveUp::default())));
        assert_eq!(until(|| host.visitor()).name, shown);
        asked.join().unwrap();
        until(|| host.visitor().is_none().then_some(()));
    }
    let long = "x".repeat(1_000);
    let asked = thread::spawn({
        let mut guest = folder.guest();
        move || drop(guest.call(&long, "check", json!({}), &GiveUp::default()))
    });
    assert_eq!(until(|| host.visitor()).name.len(), 40);
    asked.join().unwrap();
}

/// Uma conexão sem o programa `argio`, com mensagens escritas à mão.
fn raw(folder: &Path) -> BufReader<LocalSocketStream> {
    BufReader::new(Address::current(folder).unwrap().connect().unwrap())
}

#[test]
fn unknown_conversation_should_be_refused() {
    let folder = Folder::new();
    let host = folder.host();
    let mut other_version = raw(&folder.0);
    let hello = Hello { protocol: PROTOCOL + 1, name: "novo".to_owned(), write: true };
    write_line(other_version.get_mut(), &hello).unwrap();
    let mut garbage = raw(&folder.0);
    garbage.get_mut().write_all(b"GET / HTTP/1.1\r\n").unwrap();
    for mut stream in [other_version, garbage] {
        stream.get_mut().write_all(b"{}\n").unwrap();
        let reply = read_line(&mut stream).unwrap().unwrap();
        let reply: Value = serde_json::from_slice(&reply).unwrap();
        assert_eq!(reply["closed"]["code"], "incompatible_window");
        assert_eq!(read_line(&mut stream).unwrap(), None);
    }
    assert!(host.visitor().is_none());
}

#[cfg(unix)]
#[test]
fn folder_should_belong_to_the_user_only() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new();
    fs::create_dir(&folder.0).unwrap();
    fs::set_permissions(&folder.0, fs::Permissions::from_mode(0o777)).unwrap();
    let _host = folder.host();
    assert_eq!(fs::metadata(&folder.0).unwrap().permissions().mode() & 0o777, 0o700);
}

#[cfg(unix)]
#[test]
fn only_sockets_of_ended_windows_should_be_removed() {
    use std::os::unix::net::UnixListener;
    let folder = Folder::new();
    let open = folder.host();
    let abandoned = folder.0.join("0123456789abcdef.sock");
    drop(UnixListener::bind(&abandoned).unwrap());
    assert!(abandoned.exists());
    let second = folder.host();
    assert!(!abandoned.exists());
    drop(second);
    open.announce();
    welcome(
        &open,
        until(|| {
            let guest = folder.guest();
            Address::current(&folder.0).ok()?.connect().ok().map(|_| guest)
        }),
    );
}
