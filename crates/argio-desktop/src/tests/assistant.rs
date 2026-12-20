//! Um assistente de IA no projeto aberto, pelo mesmo caminho que o `argio mcp` usa.

use super::disk::TestDisk;
use super::{COMMAND, Screen, labels, window};
use crate::canvas::Canvas;
use crate::window::{Ask, Next};
use argio_app::workspace::COPY_INTERVAL;
use argio_tools::Desk;
use argio_tools::live::{GiveUp, Guest, Host};
use eframe::egui::{Event, Key, Modifiers, pos2};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};
use std::fs;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

type Answer = Result<Value, Value>;

/// O assistente, do lado de fora da janela.
pub(super) struct Outside {
    /// `None` enquanto um pedido está em andamento.
    guest: Option<Guest>,
    name: &'static str,
}

impl Outside {
    fn new(screen: &Screen, write: bool) -> Self {
        Self::named("claude-code", screen, write)
    }

    pub(super) fn named(name: &'static str, screen: &Screen, write: bool) -> Self {
        Self { guest: Some(Guest::new(&screen.path("encontro"), write)), name }
    }

    /// Faz um pedido enquanto a janela continua funcionando. `meanwhile` é chamada a cada quadro.
    pub(super) fn call_while(
        &mut self,
        screen: &mut Screen,
        tool: &'static str,
        arguments: Value,
        mut meanwhile: impl FnMut(&mut Screen),
    ) -> Answer {
        let (mut guest, name) = (self.guest.take().unwrap(), self.name);
        let asked = thread::spawn(move || {
            let answer = guest.call(name, tool, arguments, &GiveUp::default());
            (guest, answer)
        });
        let limit = Instant::now() + Duration::from_secs(20);
        while !asked.is_finished() {
            assert!(Instant::now() < limit, "o pedido não foi respondido");
            screen.harness.run();
            meanwhile(screen);
            thread::sleep(Duration::from_millis(1));
        }
        screen.harness.run();
        let (guest, answer) = asked.join().unwrap();
        self.guest = Some(guest);
        answer
    }

    pub(super) fn call(
        &mut self,
        screen: &mut Screen,
        tool: &'static str,
        arguments: Value,
    ) -> Answer {
        self.call_while(screen, tool, arguments, |_| ())
    }

    fn refusal(&mut self, screen: &mut Screen, tool: &'static str, arguments: Value) -> String {
        let problem = self.call(screen, tool, arguments).unwrap_err();
        problem["code"].as_str().unwrap().to_owned()
    }

    fn version(&mut self, screen: &mut Screen) -> Value {
        self.call(screen, "describe", json!({})).unwrap()["version"].clone()
    }

    fn edit(&mut self, screen: &mut Screen, operations: &Value) -> Answer {
        let version = self.version(screen);
        self.call(screen, "edit", json!({ "version": version, "operations": operations }))
    }
}

/// Responde ao pedido de permissão quando ele aparecer.
fn choose(name: &'static str) -> impl FnMut(&mut Screen) {
    let mut chosen = false;
    move |screen| {
        if !chosen && screen.shows("claude-code") {
            // Os botões só valem depois de um instante.
            screen.harness.run_steps(8);
            screen.press(name);
            chosen = true;
        }
    }
}

/// Uma janela com um assistente já permitido.
fn connected(mut screen: Screen, write: bool) -> (Screen, Outside) {
    screen.welcome_assistants();
    let mut outside = Outside::new(&screen, write);
    let answer = outside.call_while(&mut screen, "check", json!({}), choose("Permitir"));
    assert!(answer.is_ok(), "{answer:?}");
    (screen, outside)
}

fn circuit() -> Value {
    json!([
        { "op": "insert", "type": "source.dc2", "label": "G1" },
        { "op": "insert", "type": "button.momentary.no", "label": "S1" },
        { "op": "insert", "type": "button.momentary.nc", "label": "S0" },
        { "op": "insert", "type": "coil.relay", "label": "K1" },
        { "op": "insert", "type": "contact.aux.no", "label": "K1.1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H1" },
        { "op": "link", "contact": "K1.1", "coil": "K1" },
        { "op": "connect", "from": "G1.+", "to": "S0.1" },
        { "op": "connect", "from": "S0.2", "to": "S1.1" },
        { "op": "connect", "from": "S0.2", "to": "K1.1.1" },
        { "op": "connect", "from": "S1.2", "to": "K1.A1" },
        { "op": "connect", "from": "K1.1.2", "to": "K1.A1" },
        { "op": "connect", "from": "K1.A1", "to": "H1.X1" },
        { "op": "connect", "from": "K1.A2", "to": "G1.-" },
        { "op": "connect", "from": "H1.X2", "to": "G1.-" },
    ])
}

/// O que falta ao teste de mesmo número de `argio-cli`: abrir na janela o arquivo do assistente.
#[test]
fn ca_32_file_saved_by_an_assistant_should_open_and_run_in_the_window() {
    let mut screen = Screen::empty();
    let mut desk = Desk::new(&screen.folder, true).unwrap();
    let version = desk.call("describe", json!({})).unwrap()["version"].clone();
    desk.call("edit", json!({ "version": version, "operations": circuit() })).unwrap();
    desk.call("save", json!({ "path": "referencia.aio" })).unwrap();

    let path = screen.path("referencia.aio");
    screen.open(path);
    assert!(!screen.pending() && screen.shows("Pronto para simular"));
    screen.press("Simular");
    let start = screen.symbol("S1");
    screen.down(start);
    assert_eq!(screen.active(), labels(&["H1", "K1"]));
    screen.up(start);
    assert_eq!(screen.active(), labels(&["H1", "K1"]));
    let stop = screen.symbol("S0");
    screen.down(stop);
    assert_eq!(screen.active(), labels(&[]));
}

#[test]
fn ca_36_assistant_should_build_and_operate_the_circuit_in_the_open_window() {
    let (mut screen, mut outside) = connected(Screen::empty(), false);
    assert!(screen.shows("Assistente conectado: claude-code"));
    outside.edit(&mut screen, &circuit()).unwrap();
    assert_eq!(screen.document().components().len(), 6);
    assert!(screen.pending() && screen.shows("Pronto para simular"));
    // O que foi desenhado está visível.
    for label in ["G1", "S1", "S0", "K1", "K1.1", "H1"] {
        assert!(screen.harness.state().canvas().area().contains(screen.symbol(label)), "{label}");
    }

    let hold = |buttons: &[&str]| json!({ "buttons": buttons });
    outside.call(&mut screen, "press", hold(&["S1"])).unwrap();
    assert_eq!(screen.active(), labels(&["H1", "K1"]));
    outside.call(&mut screen, "press", hold(&[])).unwrap();
    assert_eq!(screen.active(), labels(&["H1", "K1"]));
    outside.call(&mut screen, "press", hold(&["S0"])).unwrap();
    assert_eq!(screen.active(), labels(&[]));
    outside.call(&mut screen, "stop", json!({})).unwrap();
    assert_eq!(screen.active(), None);

    // O pedido inteiro é uma etapa do histórico da pessoa.
    screen.key(COMMAND, Key::Z);
    assert!(screen.document().components().is_empty());
    screen.key(COMMAND.plus(Modifiers::SHIFT), Key::Z);
    assert_eq!(screen.document().components().len(), 6);
}

/// O assistente dispara o disjuntor na janela aberta, e a pessoa vê o texto e o estado.
#[test]
fn ca_56_assistant_should_trip_a_breaker_in_the_open_window() {
    let (mut screen, mut outside) = connected(Screen::empty(), false);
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
    outside.edit(&mut screen, &operations).unwrap();
    let hold =
        |buttons: &[&str], tripped: &[&str]| json!({ "buttons": buttons, "tripped": tripped });
    outside.call(&mut screen, "press", hold(&["Q1", "S1"], &[])).unwrap();
    assert_eq!(screen.active(), labels(&["H1"]));
    let answer = outside.call(&mut screen, "press", hold(&["S1"], &["Q1"])).unwrap();
    assert_eq!(answer["state"]["tripped"], json!(["Q1"]));
    assert_eq!(screen.active(), labels(&[]));
    assert!(screen.shows("disparado"));
    outside.call(&mut screen, "press", hold(&["S1"], &[])).unwrap();
    assert!(!screen.shows("disparado"));
    assert_eq!(screen.active(), labels(&[]));
    outside.call(&mut screen, "press", hold(&["Q1", "S1"], &[])).unwrap();
    assert_eq!(screen.active(), labels(&["H1"]));
    // Um botão comum não dispara: o pedido não muda o que a pessoa vê.
    let answer = outside.call(&mut screen, "press", hold(&["Q1"], &["S1"])).unwrap();
    assert_eq!(answer["problems"][0]["code"], "cannot_trip");
    assert_eq!(screen.active(), labels(&["H1"]));
}

#[test]
fn ca_37_nothing_should_happen_without_permission() {
    let mut screen = Screen::seal();
    screen.welcome_assistants();
    let before = screen.document().clone();
    let mut outside = Outside::new(&screen, true);
    let answer = outside.call_while(&mut screen, "describe", json!({}), |screen| {
        if screen.shows("claude-code") {
            assert!(screen.shows("ver, alterar e salvar"));
        }
        choose("Recusar")(screen);
    });
    assert_eq!(answer.unwrap_err()["code"], "disconnected");
    assert!(!screen.shows("claude-code"));
    assert_eq!(outside.refusal(&mut screen, "describe", json!({})), "not_accepting");
    assert!(!screen.shows("claude-code"));
    assert_eq!(screen.document(), &before);

    // Só a pessoa volta a aceitar.
    screen.press("Assistente");
    screen.press("Aceitar assistentes");
    screen.key(Modifiers::NONE, Key::Escape);
    let answer = outside.call_while(&mut screen, "describe", json!({}), choose("Permitir"));
    assert!(answer.is_ok(), "{answer:?}");
}

/// O pedido não tira o foco de onde a pessoa está, e `F6` chega a ele.
#[test]
fn ca_37_permission_should_be_given_with_the_keyboard() {
    let mut screen = Screen::seal();
    screen.welcome_assistants();
    let focused = |screen: &Screen, name: &str| {
        screen.harness.query_all_by_label(name).any(|node| node.is_focused())
    };
    let mut outside = Outside::new(&screen, false);
    let mut answered = false;
    let answer = outside.call_while(&mut screen, "check", json!({}), |screen| {
        if answered || !screen.shows("claude-code") {
            return;
        }
        let canvas = Canvas::id();
        assert!(screen.harness.ctx.memory(|memory| memory.has_focus(canvas)));
        screen.harness.run_steps(8);
        for _ in 0..6 {
            if focused(screen, "Permitir") || focused(screen, "Recusar") {
                break;
            }
            screen.key(Modifiers::NONE, Key::F6);
        }
        while !focused(screen, "Permitir") {
            assert!(focused(screen, "Recusar"));
            screen.key(Modifiers::NONE, Key::Tab);
        }
        screen.key(Modifiers::NONE, Key::Enter);
        answered = true;
    });
    assert!(answered && answer.is_ok(), "{answer:?}");
    assert!(screen.shows("Assistente conectado: claude-code"));

    // Um fio começado pelo teclado é algo pela metade, como o começado pelo mouse.
    screen.key(Modifiers::NONE, Key::Tab);
    screen.key(Modifiers::NONE, Key::Tab);
    screen.key(Modifiers::NONE, Key::W);
    assert_busy(&mut screen, &mut outside);
    screen.key(Modifiers::NONE, Key::Escape);
    let version = outside.version(&mut screen);
    let remove =
        json!({ "version": version, "operations": [{ "op": "remove", "component": "H1" }] });
    assert!(outside.call(&mut screen, "edit", remove).is_ok());
}

/// Um clique que já estava a caminho quando o pedido apareceu não autoriza ninguém.
#[test]
fn ca_37_permission_should_not_be_given_by_a_click_in_transit() {
    let mut screen = Screen::empty();
    screen.welcome_assistants();
    let mut outside = Outside::new(&screen, false);
    let mut clicked = false;
    let mut later = choose("Permitir");
    let answer = outside.call_while(&mut screen, "check", json!({}), |screen| {
        if clicked {
            later(screen);
        } else if screen.shows("claude-code") {
            clicked = true;
            screen.press("Permitir");
            assert!(!screen.shows("Assistente conectado"));
        }
    });
    assert!(clicked && answer.is_ok(), "{answer:?}");
}

#[test]
fn ca_37_disconnected_assistant_should_stop_at_once() {
    let (mut screen, mut outside) = connected(Screen::seal(), false);
    let version = outside.version(&mut screen);
    let before = screen.document().clone();
    screen.press("Desconectar");
    assert!(!screen.shows("Assistente conectado"));
    let remove =
        json!({ "version": version, "operations": [{ "op": "remove", "component": "H1" }] });
    assert_eq!(outside.refusal(&mut screen, "edit", remove), "disconnected");
    assert_eq!(outside.refusal(&mut screen, "describe", json!({})), "not_accepting");
    assert_eq!(screen.document(), &before);
}

#[test]
fn ca_38_assistant_should_not_overwrite_what_the_person_did() {
    let (mut screen, mut outside) = connected(Screen::seal(), false);
    let version = outside.version(&mut screen);
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    screen.key(Modifiers::NONE, Key::ArrowRight);
    let mine = screen.document().clone();
    let operations = json!([{ "op": "rename", "component": "H1", "label": "H9" }]);
    let old = json!({ "version": version, "operations": operations });
    assert_eq!(outside.refusal(&mut screen, "edit", old), "stale_version");
    let version = outside.version(&mut screen);
    assert_eq!(outside.refusal(&mut screen, "undo", json!({ "version": version })), "not_yours");
    assert_eq!(screen.document(), &mine);
    // Depois de ler de novo, o pedido é aceito, e a mudança da pessoa continua lá.
    outside.edit(&mut screen, &operations).unwrap();
    assert_eq!(screen.find("H9").at, mine.components()[&"h1".try_into().unwrap()].at);
}

#[test]
fn ca_38_assistant_should_wait_while_the_person_is_in_the_middle_of_something() {
    let (mut screen, mut outside) = connected(Screen::seal(), false);
    let operations = json!([{ "op": "rename", "component": "H1", "label": "H9" }]);
    let version = outside.version(&mut screen);
    let edit = json!({ "version": version, "operations": operations });
    let before = screen.document().clone();

    // Arraste.
    let coil = screen.symbol("K1");
    screen.down(coil);
    screen.harness.event(Event::PointerMoved(coil + eframe::egui::vec2(60.0, 0.0)));
    screen.harness.run();
    assert_eq!(outside.refusal(&mut screen, "edit", edit.clone()), "user_busy");
    assert!(outside.call(&mut screen, "describe", json!({})).is_ok());
    screen.key(Modifiers::NONE, Key::Escape);
    screen.up(coil);

    // Fio começado.
    screen.key(Modifiers::NONE, Key::W);
    let lamp = screen.find("H1").at;
    let start = screen.at(lamp.x(), lamp.y() - 2);
    screen.click(start);
    assert_eq!(outside.refusal(&mut screen, "edit", edit.clone()), "user_busy");
    screen.key(Modifiers::NONE, Key::Escape);

    // Rótulo pela metade.
    screen.click(coil);
    screen.type_label("K7");
    assert_eq!(outside.refusal(&mut screen, "edit", edit.clone()), "user_busy");
    screen.key(Modifiers::NONE, Key::Escape);

    assert_eq!(screen.document(), &before);
    outside.call(&mut screen, "edit", edit.clone()).unwrap();
    screen.key(COMMAND, Key::W);
    assert!(screen.shows("Salvar as alterações?"));
    let version = outside.version(&mut screen);
    let again = json!({ "version": version, "operations": operations });
    assert_eq!(outside.refusal(&mut screen, "edit", again), "user_busy");
}

/// Um pedido recusado porque a pessoa está no meio de algo, sem mudar o desenho.
fn assert_busy(screen: &mut Screen, outside: &mut Outside) {
    let before = screen.document().clone();
    let version = outside.version(screen);
    let operations = json!([{ "op": "rename", "component": "K1", "label": "K8" }]);
    let edit = json!({ "version": version, "operations": operations });
    assert_eq!(outside.refusal(screen, "edit", edit), "user_busy");
    assert_eq!(screen.document(), &before);
}

#[test]
fn ca_38_assistant_should_wait_while_a_project_opens() {
    let (mut screen, mut outside) = connected(Screen::seal(), false);
    let other = screen.path("outro.aio");
    fs::write(&other, super::SEAL).unwrap();
    screen.disk.hold();
    screen.harness.state_mut().picked(&Ask::Open, Some(other.clone()));
    assert_busy(&mut screen, &mut outside);
    screen.disk.release();
    screen.settle();
    // A edição recusada não cancelou a abertura.
    assert_eq!(screen.harness.state().project().file().unwrap().path, other);
    outside
        .edit(&mut screen, &json!([{ "op": "rename", "component": "K1", "label": "K8" }]))
        .unwrap();
}

#[test]
fn ca_38_assistant_should_wait_while_the_window_closes() {
    let (mut screen, mut outside) = connected(Screen::seal(), false);
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    screen.key(Modifiers::NONE, Key::ArrowRight);
    screen.disk.hold();
    screen.key(COMMAND, Key::S);
    screen.harness.state_mut().request(Next::Close);
    screen.harness.run();
    screen.press("Não salvar");
    assert!(screen.harness.state().is_closing() && !screen.shows("Salvar as alterações?"));
    assert_busy(&mut screen, &mut outside);
}

#[test]
fn ca_38_assistant_should_wait_for_the_decision_about_recovery() {
    let mut screen = Screen::seal();
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    screen.key(Modifiers::NONE, Key::ArrowRight);
    screen.harness.state_mut().pass(COPY_INTERVAL);
    screen.settle();
    let elsewhere = screen.path("outra");
    fs::create_dir(&elsewhere).unwrap();
    screen.harness = window(&elsewhere, TestDisk::default());

    // O assistente já está conectado quando a busca pelas cópias termina.
    screen.disk.hold();
    screen.harness = window(&screen.folder, screen.disk.clone());
    let (mut screen, mut outside) = connected(screen, false);
    screen.disk.release();
    screen.settle();
    assert!(screen.shows("Recuperar trabalho não salvo?"));
    let version = outside.version(&mut screen);
    let insert = json!([{ "op": "insert", "type": "lamp.pilot" }]);
    let edit = json!({ "version": version, "operations": insert });
    assert_eq!(outside.refusal(&mut screen, "edit", edit.clone()), "user_busy");
    assert!(screen.document().components().is_empty());
    screen.press("Decidir depois");
    outside.call(&mut screen, "edit", edit).unwrap();
}

#[test]
fn ca_38_simulation_of_the_person_should_not_be_touched() {
    let (mut screen, mut outside) = connected(Screen::seal(), false);
    screen.press("Simular");
    let press = json!({ "buttons": ["S1"] });
    assert_eq!(outside.refusal(&mut screen, "press", press.clone()), "simulation_in_use");
    assert_eq!(outside.refusal(&mut screen, "stop", json!({})), "simulation_in_use");
    let edit = outside.edit(&mut screen, &json!([{ "op": "remove", "component": "H1" }]));
    assert_eq!(edit.unwrap_err()["code"], "simulation_running");
    assert_eq!(screen.active(), labels(&[]));
    screen.press("Parar");
    // A que o assistente iniciou pode ser parada pela pessoa.
    outside.call(&mut screen, "press", press).unwrap();
    assert_eq!(screen.active(), labels(&["H1", "K1"]));
    screen.press("Parar");
    assert_eq!(screen.active(), None);
    assert_eq!(outside.refusal(&mut screen, "stop", json!({})), "simulation_not_running");
}

#[test]
fn ca_39_assistant_should_save_only_with_permission_and_only_the_open_file() {
    let (mut screen, mut outside) = connected(Screen::seal(), true);
    let path = screen.path("selo.aio");
    outside
        .edit(&mut screen, &json!([{ "op": "rename", "component": "H1", "label": "H9" }]))
        .unwrap();
    let elsewhere = json!({ "path": "outro.aio" });
    assert_eq!(outside.refusal(&mut screen, "save", elsewhere), "path_not_allowed");
    assert_eq!(super::SEAL, fs::read_to_string(&path).unwrap());
    let saved = outside.call(&mut screen, "save", json!({})).unwrap();
    assert_eq!(saved["saved"], "selo.aio");
    assert!(!screen.pending());
    assert!(fs::read_to_string(&path).unwrap().contains("H9"));

    // Outro programa mudou o arquivo: o assistente recebe o motivo, e a pessoa decide.
    fs::write(&path, super::SEAL).unwrap();
    outside
        .edit(&mut screen, &json!([{ "op": "rename", "component": "H9", "label": "H2" }]))
        .unwrap();
    let refused = outside.refusal(&mut screen, "save", json!({}));
    assert_eq!(refused, "changed_outside");
    assert!(screen.shows("Substituir o arquivo?") && screen.pending());
    assert_eq!(fs::read_to_string(&path).unwrap(), super::SEAL);
}

/// A confirmação é da pessoa, na janela. O assistente não pode dá-la por ela.
#[test]
fn ca_39_assistant_should_not_confirm_the_replacement() {
    let (mut screen, mut outside) = connected(Screen::seal(), true);
    let path = screen.path("selo.aio");
    outside
        .edit(&mut screen, &json!([{ "op": "rename", "component": "H1", "label": "H9" }]))
        .unwrap();
    let other = super::SEAL.replacen("\"K1\"", "\"K7\"", 1);
    fs::write(&path, &other).unwrap();
    let refused = outside.call(&mut screen, "save", json!({ "replace": true })).unwrap_err();
    assert_eq!(refused["code"], "changed_outside");
    assert!(refused["message"].as_str().unwrap().contains("only the person can decide"));
    assert_eq!(fs::read_to_string(&path).unwrap(), other);
    assert!(screen.shows("Substituir o arquivo?") && screen.pending());
    screen.press("Substituir");
    screen.settle();
    assert!(fs::read_to_string(&path).unwrap().contains("H9") && !screen.pending());
}

#[test]
fn ca_39_assistant_should_not_save_during_another_save() {
    let (mut screen, mut outside) = connected(Screen::seal(), true);
    let path = screen.path("selo.aio");
    outside
        .edit(&mut screen, &json!([{ "op": "rename", "component": "H1", "label": "H9" }]))
        .unwrap();
    screen.disk.hold();
    screen.key(COMMAND, Key::S);
    assert_eq!(outside.refusal(&mut screen, "save", json!({})), "user_busy");
    assert_eq!(fs::read_to_string(&path).unwrap(), super::SEAL);
    screen.disk.release();
    screen.settle();
    assert!(!screen.pending() && screen.shows("Salvo."));
    assert!(fs::read_to_string(&path).unwrap().contains("H9"));
    assert_eq!(outside.call(&mut screen, "save", json!({})).unwrap()["saved"], "selo.aio");
}

#[test]
fn ca_39_project_never_saved_should_need_the_person() {
    let (mut screen, mut outside) = connected(Screen::empty(), true);
    outside.edit(&mut screen, &circuit()).unwrap();
    assert_eq!(outside.refusal(&mut screen, "save", json!({})), "no_path");
    assert!(screen.pending());
    let mut reader = connected(Screen::empty(), false);
    assert_eq!(reader.1.refusal(&mut reader.0, "save", json!({})), "unknown_tool");
}

/// Com duas janelas abertas, o assistente entra na que a pessoa usou por último.
#[test]
fn window_that_gains_the_focus_should_be_the_one_found() {
    let mut first = Screen::seal();
    first.welcome_assistants();
    let place = first.path("encontro");
    let mut second = Screen::empty();
    second.harness.state_mut().welcome(Host::start(&place, Arc::new(|| ())).unwrap());
    second.harness.run();
    let current = || fs::read_to_string(place.join("janela")).unwrap();
    let before = current();

    first.harness.input_mut().viewports.values_mut().next().unwrap().focused = Some(true);
    first.harness.run();
    let limit = Instant::now() + Duration::from_secs(20);
    while current() == before {
        assert!(Instant::now() < limit, "a janela em uso não foi anunciada");
        thread::sleep(Duration::from_millis(1));
    }
    let mut outside = Outside::new(&first, false);
    let answer = outside.call_while(&mut first, "describe", json!({}), choose("Permitir"));
    assert_eq!(answer.unwrap()["components"].as_array().unwrap().len(), 7);
}

/// O primeiro sai e o segundo entra entre dois quadros. A pessoa ainda não leu o segundo nome.
#[cfg(unix)]
#[test]
fn ca_37_each_assistant_should_wait_for_its_own_time_to_be_read() {
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    use std::sync::{Mutex, mpsc};
    let mut screen = Screen::empty();
    let place = screen.path("encontro");
    let (sender, changed) = mpsc::channel();
    let sender = Mutex::new(sender);
    let notify = Arc::new(move || sender.lock().unwrap().send(()).unwrap_or_default());
    screen.harness.state_mut().welcome(Host::start(&place, notify).unwrap());
    // Sem passar pelo `Guest`, que espera a resposta, o programa pode sair a qualquer momento.
    let enter = |name: &str| {
        let id = fs::read_to_string(place.join("janela")).unwrap();
        let mut stream = UnixStream::connect(place.join(format!("{id}.sock"))).unwrap();
        writeln!(stream, "{}", json!({ "protocol": 2, "name": name, "write": false })).unwrap();
        changed.recv_timeout(Duration::from_secs(20)).unwrap();
        stream
    };
    let first = enter("primeiro");
    screen.harness.run_steps(8);
    assert!(screen.shows("primeiro"));
    drop(first);
    changed.recv_timeout(Duration::from_secs(20)).unwrap();
    let _second = enter("segundo");
    screen.harness.step();
    assert!(screen.shows("segundo") && !screen.shows("primeiro"));
    screen.press("Permitir");
    assert!(!screen.shows("Assistente conectado"));
    screen.harness.run_steps(8);
    screen.press("Permitir");
    assert!(screen.shows("Assistente conectado: segundo"));
}

/// Cada assistente só desfaz o que ele mesmo fez.
#[test]
fn next_assistant_should_not_inherit_the_changes_of_the_previous() {
    let (mut screen, mut first) = connected(Screen::seal(), false);
    let rename = json!([{ "op": "rename", "component": "H1", "label": "H9" }]);
    let version = first.edit(&mut screen, &rename).unwrap()["version"].clone();
    drop(first);
    let limit = Instant::now() + Duration::from_secs(20);
    while screen.shows("Assistente conectado") {
        assert!(Instant::now() < limit, "a saída não foi percebida");
        screen.harness.run();
    }
    let mut second = Outside::new(&screen, false);
    let answer =
        second.call_while(&mut screen, "undo", json!({ "version": version }), choose("Permitir"));
    assert_eq!(answer.unwrap_err()["code"], "not_yours");
}

/// O diálogo do sistema para escolher um arquivo também é da pessoa.
#[test]
fn ca_38_assistant_should_wait_while_the_person_chooses_a_file() {
    let (mut screen, mut outside) = connected(Screen::seal(), false);
    screen.key(COMMAND, Key::O);
    assert_busy(&mut screen, &mut outside);
    let ask = screen.harness.state_mut().next_ask().unwrap();
    assert_busy(&mut screen, &mut outside);
    // Um segundo pedido não abre outro diálogo.
    screen.key(COMMAND, Key::O);
    assert_eq!(screen.harness.state_mut().next_ask(), None);
    screen.harness.state_mut().picked(&ask, None);
    let rename = json!([{ "op": "rename", "component": "H1", "label": "H9" }]);
    outside.edit(&mut screen, &rename).unwrap();
}

/// Quem está olhando um detalhe não perde o lugar.
#[test]
fn view_should_only_follow_who_was_seeing_everything() {
    let (mut screen, mut outside) = connected(Screen::seal(), false);
    let far = json!([{ "op": "insert", "type": "lamp.pilot", "label": "H2", "at": [200, 10] }]);
    let place = screen.symbol("K1");
    screen.harness.event(Event::PointerMoved(pos2(500.0, 300.0)));
    screen.harness.event(Event::Zoom(3.0));
    screen.harness.run();
    let zoomed = screen.symbol("K1");
    assert_ne!(zoomed, place);
    let version = outside.edit(&mut screen, &far).unwrap()["version"].clone();
    assert_eq!(screen.symbol("K1"), zoomed);
    outside.call(&mut screen, "undo", json!({ "version": version })).unwrap();
    screen.press("Ver tudo");
    outside.edit(&mut screen, &far).unwrap();
    assert!(screen.harness.state().canvas().area().contains(screen.symbol("H2")));
    assert!(screen.harness.state().canvas().area().contains(screen.symbol("K1")));
}

#[test]
fn ca_84_assistant_should_stay_with_the_authorized_tab() {
    let (mut screen, mut outside) = connected(Screen::seal(), false);
    let version = outside.version(&mut screen);
    screen.key(COMMAND, Key::N);
    assert!(screen.document().components().is_empty());
    assert_eq!(outside.version(&mut screen), version);
    outside
        .edit(&mut screen, &json!([{ "op": "rename", "component": "H1", "label": "H9" }]))
        .unwrap();
    assert!(screen.document().components().is_empty());
    screen.key(Modifiers::CTRL, Key::Tab);
    assert_eq!(screen.find("H9").label.as_str(), "H9");
}
