//! Cenários de aceite e uso da janela, sem tela.

mod assistant;
mod contrast;
mod disk;
mod keyboard;
mod languages;
mod layout;
mod log;
mod options;
mod print;
mod reader;

use crate::canvas::{Canvas, Tool};
use crate::i18n::Choice;
use crate::window::{Ask, Window};
use argio_app::files::{self, PREFERENCES};
use argio_app::model::{Component, Document};
use argio_app::workspace::{COPY_INTERVAL, Workspace};
use argio_tools::Desk;
use argio_tools::live::Host;
use disk::TestDisk;
use eframe::egui::{
    Event, Key, Modifiers, PointerButton, Pos2, Shape, Vec2, ViewportCommand, pos2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

const SEAL: &str = include_str!("../../../docs/exemplos/selo.aio");
const COMMAND: Modifiers = Modifiers::COMMAND;

struct Screen {
    harness: Harness<'static, Window<TestDisk>>,
    folder: PathBuf,
    disk: TestDisk,
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.disk.release();
        drop(fs::remove_dir_all(&self.folder));
    }
}

/// Uma janela nova sobre a pasta, em um sistema em português.
fn window(folder: &Path, disk: TestDisk) -> Harness<'static, Window<TestDisk>> {
    window_in(Some("pt-BR"), folder, disk)
}

/// Uma janela nova em um sistema com outro idioma. Nenhum teste depende do idioma do computador.
fn window_in(
    system: Option<&str>,
    folder: &Path,
    disk: TestDisk,
) -> Harness<'static, Window<TestDisk>> {
    let preferences = folder.join(PREFERENCES);
    let language = Choice::new(system, &files::preferences(&preferences));
    let recovery = folder.join("recuperacao");
    let (workspace, failure) =
        Workspace::new(disk, Some(&recovery), Instant::now(), Arc::new(|| ()));
    assert!(failure.is_none());
    let show = |ui: &mut eframe::egui::Ui, window: &mut Window<TestDisk>| {
        window.advance(ui.ctx());
        window.show(ui);
    };
    let mut harness = Harness::builder()
        .with_size(Vec2::new(1100.0, 720.0))
        // A resposta da gravação pode reabrir um diálogo durante a transição de janela.
        .with_max_steps(8)
        .build_ui_state(show, Window::new(workspace, None, None, language, Some(preferences)));
    crate::theme::apply(&harness.ctx);
    harness.run();
    harness
}

impl Screen {
    /// Uma janela com um projeto vazio.
    fn empty() -> Self {
        // O caminho de um socket tem um limite curto, e a pasta temporária do macOS já é longa.
        let base = if cfg!(unix) { "/tmp".into() } else { std::env::temp_dir() };
        let folder = base.join(format!("argio-window-{}", Uuid::new_v4()));
        fs::create_dir(&folder).unwrap();
        // A janela guarda o caminho canônico, que difere em macOS e Windows.
        let folder = folder.canonicalize().unwrap();
        let disk = TestDisk::default();
        Self { harness: window(&folder, disk.clone()), folder, disk }
    }

    /// Uma janela com o circuito de selo, aberto do disco.
    fn seal() -> Self {
        let mut screen = Self::empty();
        let path = screen.path("selo.aio");
        fs::write(&path, SEAL).unwrap();
        screen.open(path);
        screen
    }

    /// Uma janela com o exercício de disparo do relé térmico.
    fn overload() -> Self {
        let mut screen = Self::empty();
        let path = screen.path("termico.aio");
        let example = include_str!("../../../fuzz/seeds/aio-v9.aio");
        fs::write(&path, example).unwrap();
        screen.open(path);
        screen
    }

    /// Uma janela com a alimentação de corrente alternada, a tomada e o limitador de sobretensão.
    fn mains() -> Self {
        let mut screen = Self::empty();
        let path = screen.path("alternada.aio");
        fs::write(&path, include_str!("../../../fuzz/seeds/aio-v12-mains.aio")).unwrap();
        screen.open(path);
        screen
    }

    /// Uma janela com a partida direta de três motores: trifásico, estrela-triângulo e monofásico.
    fn motors() -> Self {
        let mut screen = Self::empty();
        let path = screen.path("motores.aio");
        fs::write(&path, include_str!("../../../fuzz/seeds/aio-v13-motors.aio")).unwrap();
        screen.open(path);
        screen
    }

    /// Uma janela com transformador, autotransformador, banco de resistores e um motor.
    fn transformers() -> Self {
        let mut screen = Self::empty();
        let path = screen.path("transformadores.aio");
        fs::write(&path, include_str!("../../../fuzz/seeds/aio-v14-transformers.aio")).unwrap();
        screen.open(path);
        screen
    }

    /// Uma janela com dois motores de corrente contínua e um freio.
    fn dc_motors() -> Self {
        let mut screen = Self::empty();
        let path = screen.path("motores-cc.aio");
        fs::write(&path, include_str!("../../../fuzz/seeds/aio-v15-dc-motors.aio")).unwrap();
        screen.open(path);
        screen
    }

    /// Uma janela com fontes, partida eletrônica, variadores, diodo e eletroválvula.
    fn converters() -> Self {
        let mut screen = Self::empty();
        let path = screen.path("conversores.aio");
        fs::write(&path, include_str!("../../../fuzz/seeds/aio-v22-converters.aio")).unwrap();
        screen.open(path);
        screen
    }

    /// Uma janela com os dois motores de passo.
    fn steppers() -> Self {
        let mut screen = Self::empty();
        let path = screen.path("passos.aio");
        fs::write(&path, include_str!("../../../fuzz/seeds/aio-v17-steppers.aio")).unwrap();
        screen.open(path);
        screen
    }

    /// Uma janela com motores de duas velocidades, Dahlander, rotor bobinado e monofásico.
    fn speeds() -> Self {
        let mut screen = Self::empty();
        let path = screen.path("velocidades.aio");
        fs::write(&path, include_str!("../../../fuzz/seeds/aio-v16-speeds.aio")).unwrap();
        screen.open(path);
        screen
    }

    /// A partir daqui, a janela pode ser encontrada por assistentes.
    fn welcome_assistants(&mut self) {
        let host = Host::start(&self.path("encontro"), Arc::new(|| ())).unwrap();
        self.harness.state_mut().welcome(host);
    }

    /// Volta o foco para a área de desenho, sem clicar em nada dela.
    fn focus_drawing(&mut self) {
        self.harness.ctx.memory_mut(|memory| memory.request_focus(Canvas::id()));
        self.harness.run();
    }

    /// Digita um rótulo, sem sair do campo.
    fn type_label(&mut self, text: &str) {
        self.harness.get_by_label("Rótulo").click();
        self.harness.run();
        self.key(COMMAND, Key::A);
        self.harness.event(Event::Text(text.to_owned()));
        self.harness.run();
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    fn open(&mut self, path: PathBuf) {
        self.harness.state_mut().picked(&Ask::Open, Some(path));
        self.settle();
    }

    /// Espera a thread de entrada e saída.
    fn settle(&mut self) {
        let limit = Instant::now() + Duration::from_secs(20);
        self.harness.run();
        while !self.harness.state().is_idle() {
            assert!(Instant::now() < limit, "a entrada e saída não terminou");
            std::thread::sleep(Duration::from_millis(2));
            self.harness.run();
        }
        self.harness.run();
    }

    fn document(&self) -> &Document {
        self.harness.state().document()
    }

    fn find(&self, label: &str) -> &Component {
        let mut components = self.document().components().values();
        components.find(|component| component.label.as_str() == label).unwrap()
    }

    /// Onde um ponto do desenho está na tela.
    fn at(&self, x: i32, y: i32) -> Pos2 {
        self.harness.state().canvas().screen((x, y))
    }

    /// Onde está o símbolo de um componente.
    fn symbol(&self, label: &str) -> Pos2 {
        let at = self.find(label).at;
        self.at(at.x(), at.y())
    }

    fn button(&mut self, pos: Pos2, pressed: bool, modifiers: Modifiers) {
        self.harness.event(Event::PointerMoved(pos));
        let button = PointerButton::Primary;
        self.harness.event(Event::PointerButton { pos, button, pressed, modifiers });
        self.harness.run();
    }

    fn down(&mut self, pos: Pos2) {
        self.button(pos, true, Modifiers::NONE);
    }

    fn up(&mut self, pos: Pos2) {
        self.button(pos, false, Modifiers::NONE);
    }

    fn click(&mut self, pos: Pos2) {
        self.down(pos);
        self.up(pos);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.down(from);
        self.harness.event(Event::PointerMoved(from + (to - from) / 2.0));
        self.harness.run();
        self.up(to);
    }

    fn key(&mut self, modifiers: Modifiers, key: Key) {
        self.harness.key_press_modifiers(modifiers, key);
        self.harness.run();
    }

    /// Clica em um comando da janela.
    fn press(&mut self, label: &str) {
        let texts = self.harness.state().texts();
        let mut types = argio_app::model::definitions().iter();
        if types.any(|definition| texts.kind(definition.key) == label) {
            return self.press_type(label);
        }
        let nodes = self
            .harness
            .get_all_by_label(label)
            .filter(|node| node.accesskit_node().bounding_box().is_some());
        let first = nodes.min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()));
        first.unwrap().click();
        self.harness.run();
    }

    /// Clica em um tipo na faixa ou, se ele não estiver nela, na biblioteca.
    fn press_type(&mut self, name: &str) {
        // O nome também aparece nas propriedades, como texto.
        let role = eframe::egui::accesskit::Role::Button;
        if self.harness.query_all_by_role_and_label(role, name).next().is_none() {
            self.search(name);
        }
        let found =
            self.harness.query_all_by_role_and_label(role, name).next().map(|it| it.click());
        if found.is_none() {
            // Na menor janela, a lista rola e o tipo pode não estar à vista.
            self.key(Modifiers::NONE, Key::Enter);
        }
        self.harness.run();
    }

    /// Procura um tipo na biblioteca, pelo nome.
    fn search(&mut self, name: &str) {
        let texts = self.harness.state().texts();
        if self.harness.query_all_by_label(texts.search_symbol()).next().is_none() {
            self.press(texts.library());
        }
        self.press(texts.search_symbol());
        self.key(COMMAND, Key::A);
        self.harness.event(Event::Text(name.to_owned()));
        self.harness.run();
    }

    /// Abre uma das listas de escolhas do painel de propriedades, pelo nome.
    fn open_named_choice(&mut self, name: &str) {
        let role = eframe::egui::accesskit::Role::ComboBox;
        self.harness.get_by_role_and_label(role, name).click();
        self.harness.run();
    }

    /// Abre a lista de escolhas do painel de propriedades, que tem só uma.
    fn open_choice(&mut self) {
        self.harness.get_by_role(eframe::egui::accesskit::Role::ComboBox).click();
        self.harness.run();
    }

    fn shows(&self, text: &str) -> bool {
        self.harness.query_all_by_label_contains(text).next().is_some()
    }

    /// Rótulos do que está ligado na simulação, ou `None` se ela não estiver em andamento.
    fn active(&self) -> Option<Vec<String>> {
        let window = self.harness.state();
        let simulation = window.project().simulation()?;
        let components = self.document().components();
        let mut labels: Vec<_> =
            simulation.active().map(|id| components[id].label.as_str().to_owned()).collect();
        labels.sort();
        Some(labels)
    }

    fn pending(&self) -> bool {
        self.harness.state().project().has_unsaved_changes()
    }
}

/// O que foi desenhado em uma posição da tela, sem as cores: pontos cheios e a espessura das linhas
/// que passam por ela. A grade não conta.
fn drawn_at(screen: &Screen, at: Pos2) -> (usize, Vec<f32>) {
    let near = |other: Pos2| other.distance(at) < 0.5;
    let (mut dots, mut lines) = (0, vec![]);
    for clipped in &screen.harness.output().shapes {
        if let Shape::Circle(circle) = &clipped.shape
            && near(circle.center)
            && circle.stroke.is_empty()
        {
            dots += 1;
        }
        if let Shape::Path(path) = &clipped.shape {
            for pair in path.points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if (a.distance(at) + b.distance(at) - a.distance(b)).abs() < 0.1 {
                    lines.push(path.stroke.width);
                }
            }
        }
    }
    (dots, lines)
}

/// Se o texto está na área de desenho.
fn written(screen: &Screen, text: &str) -> bool {
    let mut shapes = screen.harness.output().shapes.iter();
    shapes.any(|found| matches!(&found.shape, Shape::Text(shape) if shape.galley.text() == text))
}

/// Se o componente está cercado pela moldura grossa que aponta um problema.
fn framed(screen: &Screen, label: &str) -> bool {
    let at = screen.symbol(label);
    let mut shapes = screen.harness.output().shapes.iter();
    shapes.any(|found| {
        let Shape::Rect(frame) = &found.shape else { return false };
        frame.stroke.width > 2.5 && frame.rect.contains(at) && frame.rect.width() < 150.0
    })
}

/// Confere as formas, e não a legibilidade, que depende de olhar a tela.
#[test]
fn ca_25_states_should_differ_in_shape_and_not_only_in_color() {
    let mut screen = Screen::seal();
    screen.press("Simular");
    let (contact, coil, lamp) = (screen.symbol("K1.1"), screen.symbol("K1"), screen.symbol("H1"));
    assert_eq!(drawn_at(&screen, contact), (0, vec![]), "a lâmina aberta fica ao lado");
    let rest = [coil, lamp].map(|at| drawn_at(&screen, at).1.len());
    assert!(!written(&screen, "ligada") && !written(&screen, "acesa"));
    let start = screen.symbol("S1");
    screen.click(start);
    let (_, closed) = drawn_at(&screen, contact);
    let wire = screen.document().components()[&"h1".try_into().unwrap()].at;
    let (_, wires) = drawn_at(&screen, screen.at(wire.x(), wire.y() - 2));
    assert!(closed.iter().all(|blade| wires.iter().all(|wire| *blade > wire * 1.5)));
    assert_eq!(closed.len(), 1);
    // A bobina ganha uma diagonal, e a lâmpada, raios. Os dois também têm texto.
    assert!(drawn_at(&screen, coil).1.len() > rest[0]);
    assert!(written(&screen, "ligada") && written(&screen, "acesa"));
}

#[test]
fn wires_joined_at_a_terminal_should_show_a_dot() {
    let mut screen = exercise();
    // Dois fios chegam ao botão, e um só, à fonte.
    let (joined, alone) = (screen.at(8, 2), screen.at(0, 6));
    screen.harness.event(Event::PointerGone);
    screen.harness.run();
    assert_eq!(drawn_at(&screen, joined).0, 1);
    assert_eq!(drawn_at(&screen, alone).0, 0);
}

fn labels(names: &[&str]) -> Option<Vec<String>> {
    Some(names.iter().map(|name| (*name).to_owned()).collect())
}

/// Monta o exercício de referência com o mouse, sem associar o contato à bobina.
fn exercise() -> Screen {
    let mut screen = Screen::empty();
    let parts = [
        ("Fonte CC", 0, 8),
        ("Botão NA", 8, 4),
        ("Bobina de relé", 8, 12),
        ("Contato NA", 16, 4),
        ("Lâmpada piloto", 16, 12),
    ];
    for (name, x, y) in parts {
        screen.press(name);
        let at = screen.at(x, y);
        screen.click(at);
    }
    let wires = [
        ((0, 6), (8, 2)),
        ((8, 2), (16, 2)),
        ((8, 6), (8, 10)),
        ((16, 6), (16, 10)),
        ((0, 10), (8, 14)),
        ((8, 14), (16, 14)),
    ];
    for (from, to) in wires {
        let (from, to) = (screen.at(from.0, from.1), screen.at(to.0, to.1));
        screen.drag(from, to);
    }
    screen
}

#[test]
fn ca_01_reference_exercise_should_be_built_with_the_mouse() {
    let mut screen = exercise();
    assert_eq!((screen.document().components().len(), screen.document().wires().len()), (5, 6));
    screen.press("Simular");
    assert_eq!(screen.active(), None);
    assert!(screen.shows("C1: Contato sem bobina"));

    let contact = screen.symbol("C1");
    screen.click(contact);
    screen.open_named_choice("Bobina");
    screen.press("K1");
    screen.key(Modifiers::NONE, Key::F5);
    assert_eq!(screen.active(), labels(&[]));
    let button = screen.symbol("S1");
    screen.down(button);
    assert_eq!(screen.active(), labels(&["H1", "K1"]));
    screen.up(button);
    assert_eq!(screen.active(), labels(&[]));
    screen.key(Modifiers::SHIFT, Key::F5);
    assert_eq!(screen.active(), None);
}

/// Arrasta um tipo da biblioteca e o solta no desenho. Fora dele, nada é inserido.
#[test]
fn ca_87_type_should_be_dragged_from_the_library_to_the_drawing() {
    let mut screen = Screen::empty();
    screen.press("Biblioteca");
    let cell = |screen: &Screen| {
        // Na faixa, o mesmo tipo está mais à esquerda.
        let role = eframe::egui::accesskit::Role::Button;
        let nodes = screen.harness.query_all_by_role_and_label(role, "Alimentação L");
        nodes.map(|node| node.rect().center()).max_by(|a, b| a.x.total_cmp(&b.x)).unwrap()
    };
    let (from, to) = (cell(&screen), screen.at(4, 6));
    screen.drag(from, to);
    let inserted = screen.document().components().values().next().unwrap();
    assert_eq!((inserted.kind.as_str(), inserted.at.x(), inserted.at.y()), ("source.ac.l", 4, 6));
    screen.drag(from, from + Vec2::new(0.0, 90.0));
    assert_eq!(screen.document().components().len(), 1);
    assert_eq!(screen.harness.state().canvas().tool, crate::canvas::Tool::Select);
}

#[test]
fn ca_87_panels_should_open_and_close_and_the_scale_should_change() {
    let mut screen = Screen::seal();
    for (button, inside) in [("Painel lateral", "Biblioteca"), ("Linha de comando", "Comando:")] {
        assert!(screen.harness.query_all_by_label(inside).next().is_some());
        let press = |screen: &mut Screen| {
            let role = eframe::egui::accesskit::Role::Button;
            screen.harness.get_by_role_and_label(role, button).click();
            screen.harness.run();
        };
        press(&mut screen);
        assert!(screen.harness.query_all_by_label(inside).next().is_none(), "{button}");
        press(&mut screen);
        assert!(screen.harness.query_all_by_label(inside).next().is_some(), "{button}");
    }
    let before = screen.harness.state().canvas().magnification();
    screen.press("Ampliar");
    assert!(screen.harness.state().canvas().magnification() > before);
    screen.harness.get_by_label_contains("Voltar a 100%").click();
    screen.harness.run();
    assert!((screen.harness.state().canvas().magnification() - 1.0).abs() < 0.001);
    screen.press("Enquadrar o desenho");
    let window = screen.harness.state();
    assert!(window.canvas().shows_all(window.document()));
}

#[test]
fn ca_02_seal_should_hold_until_the_stop_button() {
    let mut screen = Screen::seal();
    screen.press("Simular");
    let (start, stop) = (screen.symbol("S1"), screen.symbol("S0"));
    screen.click(start);
    assert_eq!(screen.active(), labels(&["H1", "K1"]));
    screen.click(stop);
    assert_eq!(screen.active(), labels(&[]));
    assert!(!screen.pending());
}

#[test]
fn ca_03_crossing_should_only_join_with_a_junction() {
    let mut screen = Screen::empty();
    for (x, y) in [(0, 6), (16, 6), (8, 0), (8, 12)] {
        screen.press("Lâmpada piloto");
        let at = screen.at(x, y);
        screen.click(at);
    }
    for points in [[(0, 4), (16, 4)], [(8, 2), (8, 10)]] {
        let [from, to] = points.map(|(x, y)| screen.at(x, y));
        screen.press("Fio (W)");
        screen.click(from);
        screen.click(to);
    }
    let before = screen.document().clone();
    assert_eq!((before.wires().len(), before.junctions().len()), (2, 0));
    let dots = |screen: &mut Screen| {
        screen.harness.event(Event::PointerGone);
        screen.harness.run();
        drawn_at(screen, screen.at(8, 4)).0
    };
    assert_eq!(dots(&mut screen), 0, "o cruzamento não pode parecer uma ligação");

    let canvas = screen.at(20, 14);
    screen.click(canvas);
    screen.key(Modifiers::NONE, Key::J);
    let crossing = screen.at(8, 4);
    screen.click(crossing);
    assert_eq!((screen.document().wires().len(), screen.document().junctions().len()), (4, 1));
    assert_eq!(dots(&mut screen), 1);
    screen.key(COMMAND, Key::Z);
    assert_eq!(screen.document(), &before);
    assert_eq!(dots(&mut screen), 0);
}

#[test]
fn ca_04_removed_coil_should_point_out_its_contacts() {
    let mut screen = Screen::seal();
    let before = screen.document().clone();
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::Delete);
    screen.key(Modifiers::NONE, Key::F5);
    assert_eq!(screen.active(), None);
    assert!(screen.shows("K1.1: Contato sem bobina") && screen.shows("K1.2: Contato sem bobina"));
    assert!(framed(&screen, "K1.1") && framed(&screen, "K1.2") && !framed(&screen, "S1"));
    assert!(written(&screen, "sem bobina"));
    screen.key(COMMAND, Key::Z);
    assert_eq!(screen.document(), &before);
    assert!(!written(&screen, "sem bobina"));
    screen.key(Modifiers::NONE, Key::F5);
    assert_eq!(screen.active(), labels(&[]));
}

#[test]
fn ca_06_damaged_file_should_keep_the_open_project() {
    let mut screen = Screen::seal();
    let before = screen.document().clone();
    let damaged = screen.path("ruim.aio");
    fs::write(&damaged, "{").unwrap();
    screen.open(damaged);
    assert!(screen.shows("O arquivo está danificado"));
    assert_eq!(screen.document(), &before);
    screen.press("Fechar");
    assert!(!screen.shows("O arquivo está danificado"));
}

#[test]
fn ca_08_short_circuit_should_stop_the_simulation_and_explain() {
    let mut screen = Screen::empty();
    for (name, x, y) in [("Fonte CC", 0, 6), ("Botão NA", 8, 6)] {
        screen.press(name);
        let at = screen.at(x, y);
        screen.click(at);
    }
    for (from, to) in [((0, 4), (8, 4)), ((0, 8), (8, 8))] {
        let (from, to) = (screen.at(from.0, from.1), screen.at(to.0, to.1));
        screen.drag(from, to);
    }
    screen.key(Modifiers::NONE, Key::F5);
    assert_eq!(screen.active(), labels(&[]));
    let button = screen.symbol("S1");
    screen.down(button);
    assert_eq!(screen.active(), None);
    assert!(screen.shows("Curto entre os polos da fonte"));
    screen.up(button);
    screen.click(button);
    screen.key(Modifiers::NONE, Key::Delete);
    assert_eq!(screen.document().components().len(), 1);
    assert!(!screen.shows("Curto entre os polos da fonte"));
}

#[test]
fn ca_09_lost_focus_should_release_only_the_unlocked_button() {
    let mut screen = Screen::seal();
    screen.press("Simular");
    let (start, stop) = (screen.symbol("S1"), screen.symbol("S0"));
    screen.button(stop, true, Modifiers::SHIFT);
    screen.button(stop, false, Modifiers::SHIFT);
    screen.down(start);
    let pressed = |screen: &Screen| {
        let window = screen.harness.state();
        window.project().simulation().unwrap().pressed().len()
    };
    assert_eq!(pressed(&screen), 2);
    screen.harness.event(Event::WindowFocused(false));
    screen.harness.run();
    assert_eq!(pressed(&screen), 1);
    assert_eq!(screen.active(), labels(&[]));
}

#[test]
fn ca_10_race_between_relays_should_be_mentioned() {
    let mut screen = Screen::empty();
    let mut desk = Desk::new(&screen.folder, true).unwrap();
    let version = desk.call("describe", json!({})).unwrap()["version"].clone();
    let operations = json!([
        { "op": "insert", "type": "source.dc2", "label": "G1" },
        { "op": "insert", "type": "button.momentary.no", "label": "S1" },
        { "op": "insert", "type": "coil.relay", "label": "K1" },
        { "op": "insert", "type": "coil.relay", "label": "K2" },
        { "op": "insert", "type": "contact.aux.nc", "label": "K1.1", "coil": "K1" },
        { "op": "insert", "type": "contact.aux.nc", "label": "K2.1", "coil": "K2" },
        { "op": "connect", "from": "G1.+", "to": "S1.1" },
        { "op": "connect", "from": "S1.2", "to": "K2.1.1" },
        { "op": "connect", "from": "S1.2", "to": "K1.1.1" },
        { "op": "connect", "from": "K2.1.2", "to": "K1.A1" },
        { "op": "connect", "from": "K1.1.2", "to": "K2.A1" },
        { "op": "connect", "from": "K1.A2", "to": "G1.-" },
        { "op": "connect", "from": "K2.A2", "to": "G1.-" },
    ]);
    desk.call("edit", json!({ "version": version, "operations": operations })).unwrap();
    desk.call("save", json!({ "path": "corrida.aio" })).unwrap();
    let path = screen.path("corrida.aio");
    screen.open(path);
    screen.press("Simular");
    assert_eq!(screen.active(), labels(&[]));
    let button = screen.symbol("S1");
    screen.down(button);
    assert_eq!(screen.active(), None);
    assert!(screen.shows("K1, K2: Sem estado estável") && screen.shows("corrida entre os relés"));
    assert!(framed(&screen, "K1") && framed(&screen, "K2") && !framed(&screen, "S1"));
}

/// Uma fonte, o interruptor S1 e a lâmpada H1.
fn switch_circuit() -> Screen {
    circuit_with("switch.maintained.no")
}

/// Uma fonte, um comando S1 do tipo dado e a lâmpada H1.
fn circuit_with(kind: &str) -> Screen {
    let mut screen = Screen::empty();
    let mut desk = Desk::new(&screen.folder, true).unwrap();
    let version = desk.call("describe", json!({})).unwrap()["version"].clone();
    let operations = json!([
        { "op": "insert", "type": "source.dc2", "label": "G1" },
        { "op": "insert", "type": kind, "label": "S1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H1" },
        { "op": "connect", "from": "G1.+", "to": "S1.1" },
        { "op": "connect", "from": "S1.2", "to": "H1.X1" },
        { "op": "connect", "from": "H1.X2", "to": "G1.-" },
    ]);
    desk.call("edit", json!({ "version": version, "operations": operations })).unwrap();
    desk.call("save", json!({ "path": "chave.aio" })).unwrap();
    let path = screen.path("chave.aio");
    screen.open(path);
    screen
}

#[test]
fn ca_94_only_a_turning_motor_should_ask_for_new_frames() {
    let mut screen = Screen::motors();
    let waiting = |screen: &Screen| {
        let output = screen.harness.output();
        output.viewport_output[&eframe::egui::ViewportId::ROOT].repaint_delay
    };
    let animation = std::time::Duration::from_millis(50);
    assert!(waiting(&screen) > animation, "{:?}", waiting(&screen));
    // Na partida, o motor monofásico M3 já gira.
    screen.press("Simular");
    assert!(waiting(&screen) <= animation, "{:?}", waiting(&screen));
    screen.press("Parar");
    assert!(waiting(&screen) > animation, "{:?}", waiting(&screen));
}

#[test]
fn ca_51_switch_should_stay_after_the_pointer_is_released() {
    let mut screen = switch_circuit();
    screen.press("Simular");
    let switch = screen.symbol("S1");
    screen.down(switch);
    screen.up(switch);
    assert_eq!(screen.active(), labels(&["H1"]));
    screen.click(switch);
    assert_eq!(screen.active(), labels(&[]));
}

#[test]
fn ca_52_blown_fuse_should_be_shown_and_restored_with_the_same_click() {
    let mut screen = circuit_with("protection.fuse.i");
    screen.press("Simular");
    assert_eq!(screen.active(), labels(&["H1"]));
    let fuse = screen.symbol("S1");
    screen.click(fuse);
    assert_eq!(screen.active(), labels(&[]));
    assert!(screen.shows("queimado"));
    screen.click(fuse);
    assert_eq!(screen.active(), labels(&["H1"]));
    assert!(!screen.shows("queimado"));
}

#[test]
fn ca_53_detector_should_be_marked_as_detected_and_restored_with_the_same_click() {
    let mut screen = circuit_with("detector.inductive.2w.no");
    screen.press("Simular");
    assert_eq!(screen.active(), labels(&[]));
    let detector = screen.symbol("S1");
    screen.click(detector);
    assert_eq!(screen.active(), labels(&["H1"]));
    assert!(screen.shows("detectado"));
    assert!(!screen.shows("não detectado"));
    screen.click(detector);
    assert_eq!(screen.active(), labels(&[]));
    assert!(screen.shows("não detectado"));
}

/// A borda do acionamento, na ponta do desenho, também aciona o comando.
#[test]
fn ca_53_edge_of_the_actuator_should_operate_the_control() {
    for (kind, edge) in [
        ("switch.maintained.no", 1.8),
        ("button.mushroom.no", 2.0),
        ("switch.limit.no", 2.0),
        ("detector.pressure.no", 2.5),
        ("detector.magnetic.2w.no", 1.9),
    ] {
        let mut screen = circuit_with(kind);
        screen.press("Simular");
        let unit = screen.at(1, 0).x - screen.at(0, 0).x;
        let center = screen.symbol("S1");
        let tip = Pos2::new(center.x - edge * unit, center.y);
        screen.click(tip);
        assert_eq!(screen.active(), labels(&["H1"]), "{kind}");
    }
}

#[test]
fn ca_54_properties_should_tell_where_the_symbol_comes_from() {
    let mut screen = Screen::seal();
    let coil = screen.symbol("K1");
    screen.click(coil);
    for text in [
        "Em revisão",
        "Identificador: coil.relay",
        "Norma: IEC 60617",
        "Referência anterior: 07-15-01",
        "Identificador oficial: pendente",
    ] {
        assert!(screen.shows(text), "{text}");
    }
    drop(screen);

    let mut screen = circuit_with("detector.inductive.2w.no");
    let detector = screen.symbol("S1");
    screen.click(detector);
    assert!(screen.shows("Rascunho, sem referência"));
    assert!(screen.shows("Referência anterior: nenhuma"));
}

/// Dois polos `+` e um `-` alimentam um botão com lâmpada, um resistor e um emissor.
fn single_poles() -> Screen {
    let mut screen = Screen::empty();
    let mut desk = Desk::new(&screen.folder, true).unwrap();
    let version = desk.call("describe", json!({})).unwrap()["version"].clone();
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
    desk.call("edit", json!({ "version": version, "operations": operations })).unwrap();
    desk.call("save", json!({ "path": "polos.aio" })).unwrap();
    let path = screen.path("polos.aio");
    screen.open(path);
    screen
}

#[test]
fn ca_55_single_poles_should_supply_the_resistor_and_the_emitter() {
    let mut screen = single_poles();
    screen.press("Simular");
    assert_eq!(screen.active(), labels(&["B1", "R1"]));
    assert!(screen.shows("com corrente") && screen.shows("emitindo"));
    let button = screen.symbol("S1");
    screen.down(button);
    assert_eq!(screen.active(), labels(&["B1", "H1", "R1"]));
}

/// Um botão comutado leva a alimentação de H1, em repouso, a H2, pressionado.
fn changeover() -> Screen {
    let mut screen = Screen::empty();
    let mut desk = Desk::new(&screen.folder, true).unwrap();
    let version = desk.call("describe", json!({})).unwrap()["version"].clone();
    let operations = json!([
        { "op": "insert", "type": "source.dc2", "label": "G1" },
        { "op": "insert", "type": "button.momentary.co", "label": "S1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H2" },
        { "op": "connect", "from": "G1.+", "to": "S1.11" },
        { "op": "connect", "from": "S1.12", "to": "H1.X1" },
        { "op": "connect", "from": "S1.14", "to": "H2.X1" },
        { "op": "connect", "from": "H1.X2", "to": "G1.-" },
        { "op": "connect", "from": "H2.X2", "to": "G1.-" },
    ]);
    desk.call("edit", json!({ "version": version, "operations": operations })).unwrap();
    desk.call("save", json!({ "path": "comutado.aio" })).unwrap();
    let path = screen.path("comutado.aio");
    screen.open(path);
    screen
}

/// Uma fonte com três sinalizadores, o segundo e o terceiro com cor, e fios positivo e negativo.
fn colored() -> Screen {
    let mut screen = Screen::empty();
    let mut desk = Desk::new(&screen.folder, true).unwrap();
    let version = desk.call("describe", json!({})).unwrap()["version"].clone();
    let operations = json!([
        { "op": "insert", "type": "source.dc2", "label": "G1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H2", "color": "green" },
        { "op": "insert", "type": "lamp.pilot", "label": "H3", "color": "red" },
        { "op": "connect", "from": "G1.+", "to": "H1.X1", "conductor": "plus" },
        { "op": "connect", "from": "G1.+", "to": "H2.X1" },
        { "op": "connect", "from": "G1.+", "to": "H3.X1" },
        { "op": "connect", "from": "H1.X2", "to": "G1.-", "conductor": "minus" },
        { "op": "connect", "from": "H2.X2", "to": "G1.-" },
        { "op": "connect", "from": "H3.X2", "to": "G1.-" },
    ]);
    desk.call("edit", json!({ "version": version, "operations": operations })).unwrap();
    desk.call("save", json!({ "path": "cores.aio" })).unwrap();
    let path = screen.path("cores.aio");
    screen.open(path);
    screen
}

/// CA-58, parte da janela: o painel escolhe a cor de um sinalizador e o condutor de um fio, cada
/// escolha é uma etapa do histórico, e as duas se desfazem.
#[test]
fn ca_58_panel_should_choose_the_color_of_a_lamp_and_the_conductor_of_a_wire() {
    let mut screen = colored();
    assert_eq!(screen.find("H1").color, None);
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    assert!(screen.shows("Cor"));
    screen.open_choice();
    screen.press("âmbar");
    assert_eq!(screen.find("H1").color.as_ref().map(|color| color.as_str()), Some("amber"));
    assert!(screen.pending());
    screen.key(COMMAND, Key::Z);
    assert_eq!(screen.find("H1").color, None);

    // Um componente sem cor no catálogo não oferece a escolha.
    let source = screen.symbol("G1");
    screen.click(source);
    assert!(!screen.shows("Cor"));

    // O fio ligado ao polo negativo de H2 é comum, e a escolha vale só para ele.
    let wire = screen
        .document()
        .wires()
        .iter()
        .find(|(_, wire)| wire.conductor.is_none())
        .map(|(id, wire)| (id.clone(), crate::view::line(screen.document(), wire)))
        .unwrap();
    let (id, line) = wire;
    let (from, to) = (line[0], line[1]);
    let step = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
    let on_wire = screen.at(from.0 + step.0, from.1 + step.1);
    screen.click(on_wire);
    assert_eq!(screen.harness.state().canvas().selection.wires.len(), 1);
    assert!(screen.shows("Condutor"));
    screen.open_choice();
    screen.press("neutro");
    let chosen = screen.document().wires()[&id].conductor.as_ref().map(|found| found.as_str());
    assert_eq!(chosen, Some("neutral"));
    screen.key(COMMAND, Key::Z);
    assert_eq!(screen.document().wires()[&id].conductor, None);
}

#[test]
fn ca_57_changeover_button_should_swap_the_lamps() {
    let mut screen = changeover();
    screen.press("Simular");
    assert_eq!(screen.active(), labels(&["H1"]));
    let button = screen.symbol("S1");
    screen.down(button);
    assert_eq!(screen.active(), labels(&["H2"]));
    assert!(screen.shows("acionado"));
    screen.up(button);
    assert_eq!(screen.active(), labels(&["H1"]));
}

/// Shift+clique dispara; o acionamento seguinte rearma ainda aberto, e o outro liga.
#[test]
fn ca_56_protection_should_trip_with_shift_click_and_reset_open() {
    for (kind, word) in
        [("protection.mcb.i", "disparado"), ("protection.fuse_disconnector.i", "queimado")]
    {
        let mut screen = circuit_with(kind);
        screen.press("Simular");
        let device = screen.symbol("S1");
        screen.click(device);
        assert_eq!(screen.active(), labels(&["H1"]), "{kind}");
        screen.button(device, true, Modifiers::SHIFT);
        screen.button(device, false, Modifiers::SHIFT);
        assert_eq!(screen.active(), labels(&[]), "{kind} disparado");
        assert!(screen.shows(word), "{kind}");
        screen.click(device);
        assert_eq!(screen.active(), labels(&[]), "{kind} rearmado continua aberto");
        assert!(!screen.shows(word), "{kind}");
        screen.click(device);
        assert_eq!(screen.active(), labels(&["H1"]), "{kind} ligado de novo");
    }
}

#[test]
fn ca_59_overload_should_trip_and_reset_with_the_pointer() {
    let mut screen = Screen::overload();
    screen.press("Simular");
    assert_eq!(screen.active(), labels(&["H1", "H2", "H3", "H4"]));
    let device = screen.symbol("Q1");
    screen.button(device, true, Modifiers::SHIFT);
    screen.button(device, false, Modifiers::SHIFT);
    assert_eq!(screen.active(), labels(&["H5"]));
    assert!(screen.shows("disparado"));
    screen.click(device);
    assert_eq!(screen.active(), labels(&["H1", "H2", "H3", "H4"]));
    assert!(!screen.shows("disparado"));
}

/// A lâmpada acende entre L e N, e o limitador, quando a sobretensão é indicada com Shift+clique,
/// leva a fase ao PE: a simulação termina com a explicação em vez de continuar.
#[test]
fn ca_66_surge_protector_should_end_the_simulation_with_an_earth_short() {
    let mut screen = Screen::mains();
    screen.press("Simular");
    assert_eq!(screen.active(), labels(&[]));
    let button = screen.symbol("S1");
    screen.down(button);
    assert_eq!(screen.active(), labels(&["H1"]));
    screen.up(button);
    let device = screen.symbol("Q1");
    screen.button(device, true, Modifiers::SHIFT);
    screen.button(device, false, Modifiers::SHIFT);
    assert_eq!(screen.active(), None);
    assert!(screen.shows("Curto com a terra"));
}

#[test]
fn ca_12_copy_should_be_offered_after_a_crash() {
    let mut screen = Screen::seal();
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::ArrowDown);
    let changed = screen.document().clone();
    screen.harness.state_mut().pass(COPY_INTERVAL);
    screen.settle();

    // A cópia de uma janela que ainda está aberta não é oferecida.
    let other = window(&screen.folder, TestDisk::default());
    assert!(other.query_by_label("Recuperar").is_none());
    drop(other);

    // Encerra a primeira janela sem passar pelo fechamento normal.
    let other = screen.path("outra");
    fs::create_dir(&other).unwrap();
    screen.harness = window(&other, TestDisk::default());
    screen.harness = window(&screen.folder, TestDisk::default());
    assert!(screen.shows("selo.aio"));
    screen.press("Recuperar");
    assert_eq!(screen.document(), &changed);
    assert!(screen.pending());
    assert_eq!(fs::read_to_string(screen.path("selo.aio")).unwrap(), SEAL);
}

/// A janela é a mesma no Windows e no macOS, mas aqui só o sistema atual é exercitado.
#[test]
fn ca_17_buttons_should_return_together_when_focus_is_lost() {
    let mut screen = Screen::seal();
    let (start, stop) = (screen.symbol("S1"), screen.symbol("S0"));
    screen.click(stop);
    screen.press("Simular");
    screen.down(start);
    screen.harness.key_down(Key::Space);
    screen.harness.run();
    assert_eq!(screen.active(), labels(&[]));
    screen.harness.event(Event::WindowFocused(false));
    screen.harness.run();
    assert_eq!(screen.active(), labels(&[]));
}

#[test]
fn ca_19_letters_typed_in_the_label_should_only_be_text() {
    let mut screen = Screen::seal();
    let before = screen.document().clone();
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.harness.get_by_label("Rótulo").click();
    screen.harness.run();
    for (key, text) in [(Key::R, "r"), (Key::W, "w"), (Key::J, "j")] {
        screen.harness.key_down(key);
        screen.harness.event(Event::Text(text.to_owned()));
        screen.harness.key_up(key);
        screen.harness.run();
    }
    assert_eq!(screen.document(), &before);
    // Desfazer vale para o texto enquanto o campo está em uso.
    screen.key(Modifiers::NONE, Key::Enter);
    let renamed = screen.document().components().values();
    let mut renamed = renamed.filter(|component| component.label.as_str().contains("rwj"));
    assert!(renamed.next().is_some());
}

#[test]
fn ca_20_edit_made_while_saving_should_stay_pending() {
    let mut screen = Screen::seal();
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::ArrowDown);
    screen.disk.hold();
    screen.key(COMMAND, Key::S);
    assert!(screen.shows("Salvando…"));
    let before = screen.document().clone();
    screen.key(Modifiers::NONE, Key::ArrowDown);
    assert_ne!(screen.document(), &before);
    screen.disk.release();
    screen.settle();
    assert!(screen.shows("Salvo.") && screen.pending());
    screen.key(COMMAND, Key::S);
    screen.settle();
    assert!(!screen.pending());
}

#[test]
fn ca_22_file_changed_outside_should_only_be_replaced_on_request() {
    let mut screen = Screen::seal();
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::ArrowDown);
    let path = screen.path("selo.aio");
    fs::write(&path, "de outro programa").unwrap();

    screen.key(COMMAND, Key::S);
    screen.settle();
    assert!(screen.shows("Outro programa alterou o arquivo"));
    assert_eq!(fs::read_to_string(&path).unwrap(), "de outro programa");
    screen.press("Cancelar");
    assert!(screen.pending());
    assert_eq!(fs::read_to_string(&path).unwrap(), "de outro programa");

    screen.key(COMMAND, Key::S);
    screen.settle();
    screen.press("Substituir");
    screen.settle();
    assert!(!screen.pending());
    assert_eq!(files::open(&path).unwrap().0.document(), screen.document());
}

#[test]
fn ca_23_button_held_by_the_keyboard_should_survive_a_click() {
    let mut screen = Screen::seal();
    let start = screen.symbol("S1");
    screen.click(start);
    screen.key(Modifiers::NONE, Key::F5);
    let pressed = |screen: &Screen| {
        let window = screen.harness.state();
        window.project().simulation().unwrap().pressed().len()
    };
    screen.harness.key_down(Key::Space);
    screen.harness.run();
    screen.click(start);
    assert_eq!(pressed(&screen), 1);
    screen.harness.key_up(Key::Space);
    screen.harness.run();
    assert_eq!(pressed(&screen), 0);
}

#[test]
fn ca_24_drag_rotation_and_rename_should_take_three_steps() {
    let mut screen = Screen::seal();
    let before = screen.document().clone();
    let coil = screen.symbol("K1");
    let to = screen.at(13, 19);
    screen.drag(coil, to);
    assert_eq!((screen.find("K1").at.x(), screen.find("K1").at.y()), (13, 19));
    screen.key(Modifiers::NONE, Key::R);
    assert_eq!(screen.find("K1").rotation.degrees(), 90);
    let field = screen.harness.get_by_label("Rótulo");
    field.focus();
    screen.harness.run();
    screen.key(COMMAND, Key::A);
    screen.harness.event(Event::Text("K9".to_owned()));
    screen.harness.run();
    // Sair do campo com um clique em outro componente também aplica o rótulo.
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    assert_eq!(screen.find("K9").at.x(), 13);
    for _ in 0..3 {
        assert!(screen.pending());
        screen.key(COMMAND, Key::Z);
    }
    assert_eq!(screen.document(), &before);
    assert!(!screen.pending());
    for _ in 0..3 {
        screen.key(COMMAND.plus(Modifiers::SHIFT), Key::Z);
    }
    assert_eq!(screen.find("K9").rotation.degrees(), 90);
}

#[test]
fn ca_26_each_mistake_should_have_its_own_message() {
    let mut screen = Screen::empty();
    let canvas = screen.at(5, 5);
    screen.click(canvas);
    screen.key(Modifiers::NONE, Key::F5);
    assert!(screen.shows("O esquema não tem fonte"));
    for x in [0, 8] {
        screen.press("Fonte CC");
        let at = screen.at(x, 6);
        screen.click(at);
    }
    screen.key(Modifiers::NONE, Key::F5);
    assert!(screen.shows("G1, G2: O esquema só pode ter uma fonte"));
    assert!(screen.shows("G1.+: Terminal sem ligação"));
    assert!(framed(&screen, "G1") && framed(&screen, "G2"));
}

#[test]
fn closing_with_changes_should_ask_first() {
    let mut screen = exercise();
    let close = |screen: &mut Screen| {
        let viewport = screen.harness.input_mut().viewports.values_mut().next().unwrap();
        viewport.events.push(eframe::egui::ViewportEvent::Close);
        screen.harness.step();
        let commands = screen.harness.output().viewport_output.values().flat_map(|v| &v.commands);
        assert!(commands.into_iter().any(|command| *command == ViewportCommand::CancelClose));
        for viewport in screen.harness.input_mut().viewports.values_mut() {
            viewport.events.clear();
        }
        screen.harness.run();
    };
    close(&mut screen);
    assert!(screen.shows("Salvar as alterações?"));
    screen.press("Cancelar");
    assert!(!screen.harness.state().is_closing());

    // Salvar um projeto sem arquivo pede o nome, e a janela só fecha depois de gravar.
    close(&mut screen);
    screen.press("Salvar");
    let ask = screen.harness.state_mut().next_ask().unwrap();
    assert_eq!(ask, Ask::Save("sem título.aio".to_owned()));
    assert!(!screen.harness.state().is_closing());
    let path = screen.path("novo");
    screen.harness.state_mut().picked(&ask, Some(path));
    screen.settle();
    assert!(screen.harness.state().is_closing());
    let saved = files::open(&screen.path("novo.aio")).unwrap().0;
    assert_eq!(saved.document().components().len(), 5);
}

#[test]
fn ca_27_lost_save_should_be_reported_and_repeated() {
    let mut screen = Screen::seal();
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::ArrowDown);
    screen.disk.break_once();
    screen.key(COMMAND, Key::S);
    screen.settle();
    assert!(screen.shows("A gravação parou de forma inesperada"));
    assert!(screen.pending());
    let path = screen.path("selo.aio");
    assert_eq!(fs::read_to_string(&path).unwrap(), SEAL);
    screen.press("Fechar");
    screen.key(COMMAND, Key::S);
    screen.settle();
    assert!(!screen.pending() && screen.shows("Salvo."));
    assert_eq!(files::open(&path).unwrap().0.document(), screen.document());
}

/// O nome com a extensão acrescentada não passou pela confirmação do sistema.
#[test]
fn completed_name_should_not_replace_a_file_without_asking() {
    let mut screen = exercise();
    let path = screen.path("novo.aio");
    fs::write(&path, SEAL).unwrap();
    let typed = screen.path("novo");
    screen.harness.state_mut().picked(&Ask::Save(String::new()), Some(typed));
    screen.settle();
    assert!(screen.shows("Substituir o arquivo?"));
    assert_eq!(fs::read_to_string(&path).unwrap(), SEAL);
    screen.press("Substituir");
    screen.settle();
    assert_eq!(files::open(&path).unwrap().0.document(), screen.document());
}

#[test]
fn undo_in_a_text_field_should_not_undo_the_drawing() {
    let mut screen = Screen::seal();
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::ArrowDown);
    let moved = screen.document().clone();
    screen.type_label("K7");
    screen.key(COMMAND, Key::Z);
    assert_eq!(screen.document(), &moved);
    screen.key(Modifiers::NONE, Key::Escape);
    let empty = screen.at(8, 0);
    screen.click(empty);
    screen.key(COMMAND, Key::Z);
    assert_ne!(screen.document(), &moved);
}

/// Onde o rótulo está, se estiver na área de desenho.
fn label_at(screen: &Screen, text: &str) -> Option<Pos2> {
    let area = screen.harness.state().canvas().area();
    let shapes = screen.harness.output().shapes.iter();
    let mut texts = shapes.filter_map(|found| {
        let Shape::Text(shape) = &found.shape else { return None };
        (shape.galley.text() == text && area.contains(shape.pos)).then_some(shape.pos)
    });
    texts.next()
}

#[test]
fn drag_should_show_where_the_component_will_be() {
    let mut screen = Screen::seal();
    let lamp = screen.symbol("H1");
    let unit = screen.at(1, 0).x - screen.at(0, 0).x;
    let start = label_at(&screen, "H1").unwrap();
    let before = screen.document().clone();
    screen.down(lamp);
    for steps in [-2.0, -5.0, -3.0] {
        screen.harness.event(Event::PointerMoved(lamp + Vec2::new(steps * unit, 0.0)));
        screen.harness.run();
        let moved = label_at(&screen, "H1").unwrap() - start;
        assert!((moved.x - steps * unit).abs() < 1.0 && moved.y.abs() < 1.0, "{steps}: {moved:?}");
    }
    // Soltar fora da área também move, então a prévia vai junto.
    let outside = screen.harness.state().canvas().area().right() + 20.0;
    screen.harness.event(Event::PointerMoved(pos2(outside, lamp.y)));
    screen.harness.run();
    assert_eq!(label_at(&screen, "H1"), None);
    assert_eq!(screen.document(), &before);

    // O ponteiro some da janela: o gesto termina sem mudar nada.
    screen.harness.event(Event::PointerGone);
    screen.harness.run();
    assert!(label_at(&screen, "H1").unwrap().distance(start) < 0.1);
    screen.up(lamp + Vec2::new(8.0 * unit, 0.0));
    assert_eq!(screen.document(), &before);
}

/// A mão raramente está parada ao clicar. Com o desenho pequeno, o tremor já alcança outra casa, e
/// o fio ganharia uma dobra que ninguém pediu.
#[test]
fn shaky_click_should_draw_the_same_wire() {
    let drawn = [0.0, 5.0].map(|shake| {
        let mut screen = Screen::seal();
        screen.harness.event(Event::PointerMoved(pos2(500.0, 300.0)));
        screen.harness.event(Event::Zoom(0.2));
        screen.harness.run();
        let (from, to) = (screen.find("S1").at, screen.find("H1").at);
        let start = screen.at(from.x(), from.y() + 2);
        let end = screen.at(to.x(), to.y() - 2);
        screen.key(Modifiers::NONE, Key::W);
        screen.down(start);
        screen.up(start - Vec2::new(shake, 0.0));
        assert!(matches!(screen.harness.state().canvas().tool, Tool::Wire(Some(_))));
        let known = screen.document().wires().clone();
        screen.click(end);
        let mut wires = screen.document().wires().iter();
        wires.find(|(id, _)| !known.contains_key(*id)).unwrap().1.points.clone()
    });
    assert_eq!(drawn[0], drawn[1]);
}

/// O sistema repete a tecla enquanto ela está pressionada.
#[test]
fn repeated_key_should_lock_the_button_once() {
    let mut screen = Screen::seal();
    let start = screen.symbol("S1");
    screen.click(start);
    screen.press("Simular");
    screen.harness.get_by_label("Simulando");
    screen.focus_drawing();
    for repeat in [false, true, true, true] {
        screen.harness.event(Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: Modifiers::SHIFT,
        });
        screen.harness.run();
        assert_eq!(screen.active(), labels(&["H1", "K1"]));
        let window = screen.harness.state();
        assert_eq!(window.project().simulation().unwrap().locked().len(), 1, "{repeat}");
    }
}

#[test]
fn ca_84_new_project_should_keep_the_changed_tab_and_close_only_when_asked() {
    let mut screen = exercise();
    let changed = screen.document().clone();
    screen.key(COMMAND, Key::N);
    assert_eq!(screen.document(), &Document::default());
    screen.key(Modifiers::CTRL, Key::Tab);
    assert_eq!(screen.document(), &changed);
    screen.key(COMMAND, Key::W);
    screen.key(Modifiers::NONE, Key::Escape);
    assert_eq!(screen.document(), &changed);
    screen.key(COMMAND, Key::W);
    screen.press("Não salvar");
    assert_eq!(screen.document(), &Document::default());
    assert!(!screen.pending());
}

#[test]
fn dialog_should_keep_the_drawing_out_of_reach() {
    let mut screen = exercise();
    let before = screen.document().clone();
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(COMMAND, Key::W);
    screen.key(Modifiers::NONE, Key::Delete);
    screen.key(COMMAND, Key::Z);
    let corner = pos2(250.0, 130.0);
    screen.down(corner);
    screen.up(corner);
    assert_eq!(screen.document(), &before);
}

#[test]
fn wheel_should_zoom_around_the_pointer() {
    let mut screen = Screen::seal();
    let lamp = screen.symbol("H1");
    let other = screen.symbol("G1");
    screen.harness.event(Event::PointerMoved(lamp));
    screen.harness.event(Event::Zoom(1.5));
    screen.harness.run();
    assert!(screen.symbol("H1").distance(lamp) < 0.5);
    assert!(screen.symbol("G1").distance(lamp) > other.distance(lamp) * 1.4);
}

#[test]
fn drag_over_an_empty_area_should_select_what_is_inside() {
    let mut screen = Screen::seal();
    let (from, to) = (screen.at(22, 7), screen.at(30, 21));
    screen.drag(from, to);
    let selection = &screen.harness.state().canvas().selection;
    assert_eq!(selection.components.len(), 2);
    assert!(screen.shows("Componentes: 2"));
}

/// Nenhum fio inclinado.
fn assert_straight(document: &Document) {
    for wire in document.wires().values() {
        let line = crate::view::line(document, wire);
        let straight = |pair: &[(i32, i32)]| pair[0].0 == pair[1].0 || pair[0].1 == pair[1].1;
        assert!(line.windows(2).all(straight), "{line:?}");
    }
}

#[test]
fn ca_35_component_dropped_over_another_should_return() {
    let mut screen = Screen::seal();
    let before = screen.document().clone();
    let (coil, lamp) = (screen.symbol("K1"), screen.symbol("H1"));
    screen.drag(coil, lamp);
    assert_eq!(screen.document(), &before);
    assert!(screen.shows("Já há um componente neste lugar"));
    let free = screen.at(4, 12);
    screen.drag(screen.symbol("K1"), free);
    assert_eq!((screen.find("K1").at.x(), screen.find("K1").at.y()), (4, 12));
    assert_straight(screen.document());
}

#[test]
fn ca_35_wire_drawn_with_corners_should_keep_them() {
    let mut screen = Screen::empty();
    for (x, y) in [(0, 6), (20, 6)] {
        screen.press("Lâmpada piloto");
        let at = screen.at(x, y);
        screen.click(at);
    }
    let [from, corner, to] = [(0, 8), (10, 12), (20, 8)].map(|(x, y)| screen.at(x, y));
    screen.click(from);
    println!(
        "T {:?} {:?} {from:?} {:?}",
        screen.harness.state().canvas().tool,
        screen.document().components().values().map(|c| c.at).collect::<Vec<_>>(),
        screen.at(0, 8)
    );
    screen.click(corner);
    assert_eq!(screen.document().wires().len(), 0, "o fio ainda está em andamento");
    screen.click(to);
    assert_eq!(screen.document().wires().len(), 1);
    let wire = screen.document().wires().values().next().unwrap();
    let line = crate::view::line(screen.document(), wire);
    let passes =
        |pair: &[(i32, i32)]| pair[0].1 == 12 && pair[1].1 == 12 && pair[0].0.min(pair[1].0) <= 10;
    assert!(line.windows(2).any(passes), "{line:?}");
    assert_straight(screen.document());

    // `Esc` abandona um fio. Dois cliques no mesmo lugar vazio o terminam ali.
    let (start, end) = (screen.at(20, 4), screen.at(26, 0));
    screen.click(start);
    screen.key(Modifiers::NONE, Key::Escape);
    screen.click(end);
    assert_eq!(screen.document().wires().len(), 1);
    screen.click(start);
    screen.click(end);
    screen.click(end);
    assert_eq!((screen.document().wires().len(), screen.document().junctions().len()), (2, 1));
}

#[test]
fn whole_selection_should_move_as_one_step() {
    let mut screen = Screen::seal();
    let (from, to) = (screen.at(-3, -2), screen.at(29, 26));
    screen.drag(from, to);
    let coil = screen.symbol("K1");
    let aside = screen.at(13, 18);
    screen.drag(coil, aside);
    assert_eq!(screen.find("G1").at.x(), 3);
    assert_straight(screen.document());
    screen.key(COMMAND, Key::Z);
    assert!(!screen.pending());
}

/// A gravação de um projeto falha depois de a pessoa já ter passado para outro.
#[test]
fn late_failure_should_not_offer_to_replace_the_file_with_another_project() {
    let mut screen = Screen::seal();
    let path = screen.path("selo.aio");
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    screen.key(Modifiers::NONE, Key::ArrowRight);
    let external = SEAL.replacen("\"H1\"", "\"H9\"", 1);
    fs::write(&path, &external).unwrap();
    screen.disk.hold();
    screen.key(COMMAND, Key::S);
    screen.key(COMMAND, Key::N);
    assert!(screen.document().components().is_empty());
    screen.disk.release();
    screen.settle();
    assert!(!screen.shows("Substituir o arquivo?"));
    assert!(screen.shows("selo.aio"), "a falha continua sendo contada");
    screen.key(Modifiers::CTRL, Key::Tab);
    assert!(screen.shows("Substituir o arquivo?"));
    screen.press("Cancelar");
    assert_eq!(fs::read_to_string(&path).unwrap(), external);
}

/// A pergunta já estava na tela quando outro arquivo, pedido antes, terminou de abrir.
#[test]
fn question_about_replacing_should_not_outlive_its_project() {
    let mut screen = Screen::seal();
    let (path, other) = (screen.path("selo.aio"), screen.path("outro.aio"));
    fs::write(&other, SEAL.replacen("\"K1\"", "\"K7\"", 1)).unwrap();
    let external = SEAL.replacen("\"H1\"", "\"H9\"", 1);
    fs::write(&path, &external).unwrap();
    screen.disk.hold();
    screen.key(COMMAND, Key::S);
    screen.harness.state_mut().picked(&Ask::Open, Some(other.clone()));
    screen.disk.release();
    screen.settle();
    assert_eq!(screen.harness.state().project().file().unwrap().path, other);
    assert!(!screen.shows("Substituir o arquivo?"));
    assert!(screen.shows("selo.aio"), "a falha continua sendo contada");
    assert_eq!(fs::read_to_string(&path).unwrap(), external);
}

/// A pessoa pediu para abrir outro arquivo e mudou o desenho antes de escolher qual. Nem todo sistema
/// impede isso.
#[test]
fn change_made_while_choosing_a_file_should_not_be_lost() {
    let mut screen = Screen::seal();
    let other = screen.path("outro.aio");
    fs::write(&other, SEAL).unwrap();
    screen.key(COMMAND, Key::O);
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    screen.key(Modifiers::NONE, Key::ArrowRight);
    screen.open(other.clone());
    assert!(!screen.shows("Salvar as alterações?"));
    screen.settle();
    assert_eq!(screen.harness.state().project().file().unwrap().path, other);
    screen.key(Modifiers::CTRL, Key::Tab);
    assert!(screen.pending());
}

#[test]
fn ca_47_cancel_or_interrupted_save_should_postpone_installation() {
    use crate::window::Next;
    let mut screen = Screen::seal();
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::ArrowDown);
    let version = screen.harness.state().project().version();
    for answer in ["Cancelar", "Salvar"] {
        screen.harness.state_mut().request(Next::Install(version));
        screen.harness.run();
        assert!(screen.shows("Salvar as alterações?"));
        if answer == "Salvar" {
            screen.disk.break_once();
        }
        screen.press(answer);
        screen.settle();
        assert!(screen.pending() && !screen.harness.state().is_closing());
        assert_eq!(fs::read_to_string(screen.path("selo.aio")).unwrap(), SEAL);
    }
    assert!(screen.shows("A gravação parou de forma inesperada"));
}

#[test]
fn ca_47_unconfirmed_or_outdated_save_should_return_to_updates() {
    use crate::window::Next;
    for edit_during_save in [false, true] {
        let mut screen = Screen::seal();
        let coil = screen.symbol("K1");
        screen.click(coil);
        screen.key(Modifiers::NONE, Key::ArrowDown);
        let version = screen.harness.state().project().version();
        screen.harness.state_mut().request(Next::Install(version));
        screen.harness.run();
        if edit_during_save {
            screen.disk.hold();
        } else {
            screen.disk.skip_confirmation_once();
        }
        screen.press("Salvar");
        if edit_during_save {
            let before = screen.document().clone();
            screen.key(Modifiers::NONE, Key::ArrowDown);
            assert_ne!(screen.document(), &before);
            screen.disk.release();
        }
        screen.settle();
        assert!(screen.shows("Atualizações"));
        assert!(screen.pending() && !screen.harness.state().is_closing());
    }
}

#[test]
fn ca_79_a_terminal_number_should_be_typed_in_the_properties_and_undone() {
    let mut screen = Screen::seal();
    let before = screen.document().clone();
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    let field = screen.harness.get_all_by_label("X1").last().unwrap();
    field.focus();
    screen.harness.run();
    screen.harness.event(Event::Text("7".to_owned()));
    screen.harness.run();
    // Sair do campo com um clique em outro componente aplica o número.
    let coil = screen.symbol("K1");
    screen.click(coil);
    let number = screen.find("H1").numbers.get(&"X1".try_into().unwrap());
    assert_eq!(number.map(|number| number.as_str()), Some("7"));
    assert!(screen.pending());
    screen.key(COMMAND, Key::Z);
    assert_eq!(screen.document(), &before);
}

#[test]
fn ca_80_the_properties_should_swap_a_contact_for_its_variation_and_undo() {
    let mut screen = Screen::seal();
    let before = screen.document().clone();
    assert_eq!(screen.find("S1").kind.as_str(), "button.momentary.no");
    let button = screen.symbol("S1");
    screen.click(button);
    screen.open_named_choice("Contato");
    screen.press("NF, normalmente fechado");
    assert_eq!(screen.find("S1").kind.as_str(), "button.momentary.nc");
    // Os fios seguem: o desenho tem as mesmas ligações.
    assert_eq!(screen.document().wires().len(), before.wires().len());
    assert!(screen.pending());
    screen.press("Simular");
    assert_eq!(screen.active(), labels(&["H1", "K1"]));
    screen.press("Parar");
    screen.key(COMMAND, Key::Z);
    assert_eq!(screen.document(), &before);
    // Um componente sem variações não oferece a escolha.
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    let role = eframe::egui::accesskit::Role::ComboBox;
    assert!(screen.harness.query_by_role_and_label(role, "Contato").is_none());
}

/// CA-81: esconder a camada de uma cor ou de um condutor tira o que é dela do desenho e do mouse,
/// sem mudar o projeto nem a simulação, e `Mostrar todas` devolve tudo.
#[test]
fn ca_81_hidden_layers_should_leave_the_drawing_and_the_pointer_but_not_the_project() {
    let mut screen = colored();
    let before = screen.document().clone();
    let (red, plus) = ("vermelho", "positivo");

    screen.press("Preferências");
    screen.press("Camadas");
    screen.press(red);
    screen.key(Modifiers::NONE, Key::Escape);
    screen.key(Modifiers::NONE, Key::Escape);
    assert!(screen.shows("Camadas ocultas: 1"));
    let lamp = screen.symbol("H3");
    screen.click(lamp);
    assert!(screen.harness.state().canvas().selection.components.is_empty());
    let other = screen.symbol("H2");
    screen.click(other);
    assert_eq!(screen.harness.state().canvas().selection.components.len(), 1);

    // O fio de condutor positivo some do mouse, e o negativo continua.
    let wire_point = |screen: &Screen, conductor: &str| {
        let found =
            screen.document().wires().values().find(|wire| {
                wire.conductor.as_ref().is_some_and(|found| found.as_str() == conductor)
            });
        let line = crate::view::line(screen.document(), found.unwrap());
        let (from, to) = (line[0], line[1]);
        let step = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
        screen.at(from.0 + step.0, from.1 + step.1)
    };
    screen.press("Preferências");
    screen.press("Camadas");
    screen.press(plus);
    screen.key(Modifiers::NONE, Key::Escape);
    screen.key(Modifiers::NONE, Key::Escape);
    assert!(screen.shows("Camadas ocultas: 2"));
    let on_plus = wire_point(&screen, "plus");
    screen.click(on_plus);
    assert!(screen.harness.state().canvas().selection.wires.is_empty());
    let on_minus = wire_point(&screen, "minus");
    screen.click(on_minus);
    assert_eq!(screen.harness.state().canvas().selection.wires.len(), 1);

    // Nada mudou no projeto, e a simulação acende o que está escondido.
    assert_eq!(screen.document(), &before);
    assert!(!screen.pending());
    screen.press("Simular");
    assert_eq!(screen.active(), labels(&["H1", "H2", "H3"]));
    screen.press("Parar");

    screen.press("Preferências");
    screen.press("Camadas");
    screen.press("Mostrar todas");
    screen.key(Modifiers::NONE, Key::Escape);
    screen.key(Modifiers::NONE, Key::Escape);
    assert!(!screen.shows("Camadas ocultas"));
    let lamp = screen.symbol("H3");
    screen.click(lamp);
    assert_eq!(screen.harness.state().canvas().selection.components.len(), 1);
}

#[test]
fn ca_84_each_tab_should_keep_its_project_simulation_and_history() {
    let mut screen = Screen::seal();
    let seal = screen.document().clone();
    screen.key(Modifiers::NONE, Key::F5);
    screen.key(Modifiers::NONE, Key::F8);
    let second = screen.path("saidas.aio");
    fs::write(&second, include_str!("../../../fuzz/seeds/aio-v20-values.aio")).unwrap();
    screen.open(second);
    screen.key(Modifiers::NONE, Key::F5);
    assert_eq!(screen.active(), labels(&["H2"]));
    let next = Modifiers::CTRL;
    screen.key(next, Key::Tab);
    assert_eq!(screen.document(), &seal);
    assert_eq!(screen.harness.state().project().simulation().unwrap().elapsed_ms(), 1000);
    screen.key(next, Key::Tab);
    assert_eq!(screen.active(), labels(&["H2"]));
    assert_eq!(screen.harness.state().project().simulation().unwrap().elapsed_ms(), 0);

    let same = screen.path("selo.aio");
    screen.open(same);
    assert_eq!(screen.document(), &seal);
    assert_eq!(screen.harness.get_all_by_label("selo.aio").count(), 1);
}

#[test]
fn ca_85_display_value_should_be_editable_in_properties_and_undoable() {
    let mut screen = Screen::seal();
    screen.click(screen.symbol("G1"));
    let field = screen.harness.get_by_label("Tensão");
    field.focus();
    screen.harness.run();
    screen.harness.event(Event::Text("24 V".to_owned()));
    screen.harness.run();
    screen.key(Modifiers::NONE, Key::Enter);
    let voltage = argio_app::model::DisplayField::Voltage;
    assert_eq!(screen.find("G1").display.get(voltage), Some("24 V"));
    screen.focus_drawing();
    screen.key(COMMAND, Key::Z);
    assert_eq!(screen.find("G1").display.get(voltage), None);
}
