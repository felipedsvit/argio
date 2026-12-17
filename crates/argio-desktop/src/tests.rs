//! Cenários de aceite e uso da janela, sem tela.

use crate::window::{Ask, Window};
use argio_app::files::{self, RealDisk};
use argio_app::model::{Component, Document};
use argio_app::workspace::{COPY_INTERVAL, Workspace};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

const SEAL: &str = include_str!("../../../docs/exemplos/selo.aio");
const COMMAND: Modifiers = Modifiers::COMMAND;

struct Screen {
    harness: Harness<'static, Window>,
    folder: PathBuf,
}

impl Drop for Screen {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.folder));
    }
}

/// Uma janela nova sobre a pasta.
fn window(folder: &std::path::Path) -> Harness<'static, Window> {
    let recovery = folder.join("recuperacao");
    let (workspace, failure) =
        Workspace::new(RealDisk, Some(&recovery), Instant::now(), Arc::new(|| ()));
    assert!(failure.is_none());
    let show = |ui: &mut eframe::egui::Ui, window: &mut Window| window.show(ui);
    let mut harness = Harness::builder()
        .with_size(Vec2::new(1100.0, 720.0))
        .build_ui_state(show, Window::new(workspace, None));
    harness.run();
    harness
}

impl Screen {
    /// Uma janela com um projeto vazio.
    fn empty() -> Self {
        let folder = std::env::temp_dir().join(format!("argio-window-{}", Uuid::new_v4()));
        fs::create_dir(&folder).unwrap();
        Self { harness: window(&folder), folder }
    }

    /// Uma janela com o circuito de selo, aberto do disco.
    fn seal() -> Self {
        let mut screen = Self::empty();
        let path = screen.path("selo.aio");
        fs::write(&path, SEAL).unwrap();
        screen.open(path);
        screen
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
        // O nome de um tipo também aparece nas propriedades, à direita.
        let nodes = self.harness.get_all_by_label(label);
        let first = nodes.min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()));
        first.unwrap().click();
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
    screen.harness.get_by_role(eframe::egui::accesskit::Role::ComboBox).click();
    screen.harness.run();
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

    let canvas = screen.at(20, 14);
    screen.click(canvas);
    screen.key(Modifiers::NONE, Key::J);
    let crossing = screen.at(8, 4);
    screen.click(crossing);
    assert_eq!((screen.document().wires().len(), screen.document().junctions().len()), (4, 1));
    screen.key(COMMAND, Key::Z);
    assert_eq!(screen.document(), &before);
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
    screen.key(COMMAND, Key::Z);
    assert_eq!(screen.document(), &before);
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
fn ca_12_copy_should_be_offered_after_a_crash() {
    let mut screen = Screen::seal();
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::ArrowDown);
    let changed = screen.document().clone();
    screen.harness.state_mut().pass(COPY_INTERVAL);
    screen.settle();

    // A cópia de uma janela que ainda está aberta não é oferecida.
    let other = window(&screen.folder);
    assert!(other.query_by_label("Recuperar").is_none());
    drop(other);

    // Encerra a primeira janela sem passar pelo fechamento normal.
    let other = screen.path("outra");
    fs::create_dir(&other).unwrap();
    screen.harness = window(&other);
    screen.harness = window(&PathBuf::from(&screen.folder));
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
    screen.harness.key_press_modifiers(COMMAND, Key::S);
    screen.harness.key_press(Key::ArrowDown);
    screen.settle();
    assert!(screen.pending());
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
}

#[test]
fn closing_with_changes_should_ask_first() {
    let mut screen = exercise();
    let close = |screen: &mut Screen| {
        let viewport = screen.harness.input_mut().viewports.values_mut().next().unwrap();
        viewport.events.push(eframe::egui::ViewportEvent::Close);
        screen.harness.step();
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
    let ask = screen.harness.state_mut().ask.take().unwrap();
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
fn new_project_should_discard_only_when_asked() {
    let mut screen = exercise();
    screen.key(COMMAND, Key::N);
    screen.key(Modifiers::NONE, Key::Escape);
    assert_eq!(screen.document().components().len(), 5);
    screen.key(COMMAND, Key::N);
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
    screen.key(COMMAND, Key::N);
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
    screen.drag(coil, free);
    assert_eq!((screen.find("K1").at.x(), screen.find("K1").at.y()), (4, 12));
    assert_straight(screen.document());
    assert!(!screen.shows("Já há um componente neste lugar"));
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
