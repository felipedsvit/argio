//! Uso completo só com o teclado (RF-09).

use super::*;
use crate::canvas::Tool;
use crate::i18n::Language;
use crate::view::position;
use argio_app::model::Rotation;
use argio_tools::Code;
use eframe::egui::Popup;
use egui_kittest::kittest::NodeT;

/// Uma janela operada só pelo teclado. Qualquer evento de ponteiro faz o teste falhar.
///
/// O segundo campo conta as teclas, para que uma procura sem fim também falhe.
struct Keyboard(Screen, usize);

impl Keyboard {
    fn new(screen: Screen) -> Self {
        Self(screen, 0)
    }

    fn key(&mut self, key: Key) {
        self.with(Modifiers::NONE, key);
    }

    fn with(&mut self, modifiers: Modifiers, key: Key) {
        self.1 += 1;
        assert!(self.1 < 9_000, "a procura não termina");
        self.0.key(modifiers, key);
        self.check();
    }

    fn times(&mut self, count: usize, key: Key) {
        for _ in 0..count {
            self.key(key);
        }
    }

    /// O foco está em algum lugar, e aparece. Nenhum ponteiro foi usado.
    fn check(&mut self) {
        if focus_ring(&self.0).is_none() {
            // A área de rolagem aplica o novo deslocamento ao desenhar o quadro seguinte.
            self.0.harness.run();
        }
        let context = &self.0.harness.ctx;
        assert!(context.input(|input| input.pointer.latest_pos().is_none()), "usou o ponteiro");
        assert!(context.memory(|memory| memory.focused()).is_some(), "o foco sumiu");
        assert!(focus_ring(&self.0).is_some(), "o foco não aparece: {}", self.focused());
    }

    /// Procura um elemento a partir de cada painel, com `F6` e depois `Tab`.
    fn reach(&mut self, name: &str) {
        for panels in 0..8 {
            self.reach_canvas();
            self.times(panels, Key::F6);
            while self.focused() != name && !self.on_canvas() {
                self.key(Key::Tab);
            }
            if self.focused() == name {
                return;
            }
        }
        panic!("{name} não é alcançável");
    }

    /// Procura com `Tab` um elemento do menu, da lista ou do diálogo que está aberto.
    fn tab_to(&mut self, name: &str) {
        // Em um menu, o nome inclui o atalho.
        let with_shortcut = format!("{name} ");
        for _ in 0..30 {
            let focused = self.focused();
            if focused == name || focused.starts_with(&with_shortcut) {
                return;
            }
            self.key(Key::Tab);
        }
        panic!("{name} não é alcançável");
    }

    fn ribbon(&mut self, name: &str) {
        let first = self.0.harness.state().texts().menu_file();
        let mut visited = Vec::new();
        for _ in 0..12 {
            let at = self.focused();
            if at == first {
                self.tab_to(name);
                return;
            }
            visited.push(at);
            self.key(Key::F6);
        }
        panic!("a faixa de comandos não é alcançável: {visited:?}");
    }

    fn on_canvas(&self) -> bool {
        self.0.harness.ctx.memory(|memory| memory.focused()) == Some(Canvas::id())
    }

    fn reach_canvas(&mut self) {
        for _ in 0..8 {
            if self.on_canvas() {
                return;
            }
            self.key(Key::F6);
        }
        panic!("a área de desenho não é alcançável");
    }

    /// Nome acessível do que está em foco.
    fn focused(&self) -> String {
        focused_name(&self.0)
    }

    /// Insere um componente pela procura da biblioteca e o deixa em `to`. O cursor está em `from`.
    fn insert(&mut self, name: &str, from: &mut (i32, i32), to: (i32, i32)) {
        self.key(Key::A);
        assert_eq!(self.focused(), self.0.harness.state().texts().search_symbol());
        self.0.harness.event(Event::Text(name.to_owned()));
        self.0.harness.run();
        self.key(Key::Enter);
        assert!(self.on_canvas());
        self.go(from, to);
        self.key(Key::Enter);
    }

    /// Leva o cursor de grade de um ponto a outro.
    fn go(&mut self, from: &mut (i32, i32), to: (i32, i32)) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let count = |delta: i32| usize::try_from(delta.abs()).unwrap();
        self.times(count(dx), if dx < 0 { Key::ArrowLeft } else { Key::ArrowRight });
        self.times(count(dy), if dy < 0 { Key::ArrowUp } else { Key::ArrowDown });
        *from = to;
        assert_eq!(self.0.harness.state().canvas().cursor(), Some(to));
    }

    /// Percorre o desenho com `Tab` até um terminal, como `K1.A1`.
    fn terminal(&mut self, name: &str) {
        for _ in 0..80 {
            if self.0.harness.state().focused_terminal().as_deref() == Some(name) {
                return;
            }
            self.key(Key::Tab);
        }
        panic!("{name} não é alcançável");
    }

    fn select(&mut self, label: &str) {
        for _ in 0..80 {
            let window = self.0.harness.state();
            let chosen = &window.canvas().selection.components;
            let chosen = chosen.iter().map(|id| window.document().components()[id].label.as_str());
            if chosen.eq([label]) && window.focused_terminal().is_none() {
                return;
            }
            self.key(Key::Tab);
        }
        panic!("{label} não é alcançável");
    }

    fn connect(&mut self, from: &str, to: &str) {
        self.terminal(from);
        self.key(Key::W);
        self.terminal(to);
        self.key(Key::Enter);
    }
}

fn focused_name(screen: &Screen) -> String {
    let node = screen.harness.root();
    let node = node.children_recursive().find(|node| node.is_focused());
    node.and_then(|node| node.accesskit_node().label()).unwrap_or_default()
}

/// A moldura em volta do que está em foco.
fn focus_ring(screen: &Screen) -> Option<eframe::egui::Rect> {
    let focused = screen.harness.ctx.memory(|memory| memory.focused())?;
    let place =
        screen.harness.ctx.viewport(|found| found.prev_pass.widgets.get(focused).copied())?;
    let mut shapes = screen.harness.output().shapes.iter().rev();
    shapes.find_map(|found| {
        let Shape::Rect(frame) = &found.shape else { return None };
        let around = frame.rect.expand(4.0).contains_rect(place.interact_rect)
            && place.interact_rect.expand(4.0).contains_rect(frame.rect);
        let seen = found.clip_rect.expand(1.0).contains_rect(frame.rect);
        (around && seen && frame.stroke.width >= 2.0 && frame.fill.a() == 0).then_some(frame.rect)
    })
}

#[test]
fn ca_11_reference_exercise_should_be_done_without_the_mouse() {
    let mut keys = Keyboard::new(Screen::empty());
    assert!(keys.on_canvas(), "dá para começar sem procurar o desenho");
    keys.key(Key::C);
    let mut at = keys.0.harness.state().canvas().cursor().unwrap();
    for (name, to) in [
        ("Fonte CC", (0, 8)),
        ("Botão NA", (8, 4)),
        ("Bobina de relé", (8, 12)),
        ("Contato NA", (16, 4)),
        ("Lâmpada piloto", (16, 12)),
    ] {
        keys.insert(name, &mut at, to);
    }
    assert_eq!(keys.0.document().components().len(), 5);
    keys.key(Key::C);
    for (from, to) in [
        ("G1.+", "S1.1"),
        ("S1.1", "C1.1"),
        ("S1.2", "K1.A1"),
        ("C1.2", "H1.X1"),
        ("G1.-", "K1.A2"),
        ("K1.A2", "H1.X2"),
    ] {
        keys.connect(from, to);
    }
    assert_eq!(keys.0.document().wires().len(), 6);

    // A verificação aponta o contato, e o vínculo é feito nas propriedades.
    keys.key(Key::F5);
    assert_eq!(keys.0.active(), None);
    // O terminal que estava em foco era de outro componente.
    assert_eq!(keys.0.harness.state().focused_terminal(), None);
    keys.reach("C1: Contato sem bobina. Escolha uma nas propriedades.");
    keys.key(Key::Enter);
    keys.reach("Bobina");
    keys.key(Key::Enter);
    keys.tab_to("K1");
    keys.key(Key::Enter);
    assert!(!Popup::is_any_open(&keys.0.harness.ctx) && keys.focused() == "Bobina");
    let contact = keys.0.find("C1").clone();
    assert!(contact.coil.is_some());
    assert!(!framed(&keys.0, "C1"), "o que foi resolvido não continua apontado");

    keys.key(Key::F5);
    assert_eq!(keys.0.active(), labels(&[]));
    keys.reach_canvas();
    keys.select("S1");
    keys.0.harness.key_down(Key::Space);
    keys.0.harness.run();
    assert_eq!(keys.0.active(), labels(&["H1", "K1"]));
    keys.0.harness.key_up(Key::Space);
    keys.0.harness.run();
    assert_eq!(keys.0.active(), labels(&[]));
    keys.with(Modifiers::SHIFT, Key::F5);

    keys.with(COMMAND, Key::S);
    let path = keys.0.path("exercicio.aio");
    let ask = keys.0.harness.state_mut().next_ask().unwrap();
    assert!(matches!(ask, Ask::Save(_)));
    keys.0.harness.state_mut().picked(&ask, Some(path.clone()));
    keys.0.settle();
    assert!(!keys.0.pending());
    let saved = keys.0.document().clone();
    let mut again = Screen::empty();
    again.open(path);
    assert_eq!(again.document(), &saved);
    keys.check();
}

#[test]
fn ca_19_junction_should_be_placed_with_the_grid_cursor() {
    let mut keys = Keyboard::new(Screen::empty());
    keys.key(Key::C);
    let mut at = keys.0.harness.state().canvas().cursor().unwrap();
    for to in [(0, 6), (16, 6), (8, 0), (8, 12)] {
        keys.insert("Lâmpada piloto", &mut at, to);
    }
    for points in [[(0, 4), (16, 4)], [(8, 2), (8, 10)]] {
        keys.go(&mut at, points[0]);
        keys.key(Key::W);
        keys.go(&mut at, points[1]);
        keys.key(Key::Enter);
    }
    let before = keys.0.document().clone();
    assert_eq!((before.wires().len(), before.junctions().len()), (2, 0));
    keys.go(&mut at, (8, 4));
    keys.key(Key::J);
    assert_eq!((keys.0.document().wires().len(), keys.0.document().junctions().len()), (4, 1));
    keys.with(COMMAND, Key::Z);
    assert_eq!(keys.0.document(), &before);

    // No campo do rótulo, as mesmas letras são só texto.
    keys.key(Key::C);
    keys.select("H1");
    keys.reach("Rótulo");
    for (key, text) in [(Key::R, "R"), (Key::A, "A"), (Key::W, "W"), (Key::C, "C"), (Key::J, "J")] {
        keys.0.harness.key_down(key);
        keys.0.harness.event(Event::Text(text.to_owned()));
        keys.0.harness.key_up(key);
        keys.0.harness.run();
    }
    assert_eq!(keys.0.document(), &before);
    assert_eq!(keys.focused(), "Rótulo");
    assert_eq!(keys.0.harness.state().canvas().cursor(), None);
    keys.key(Key::Enter);
    let renamed = keys.0.document().components().values();
    let names: Vec<_> = renamed.map(|component| component.label.as_str().to_owned()).collect();
    assert!(names.iter().any(|name| name.contains("RAWCJ")), "{names:?}");
}

#[test]
fn cursor_should_bend_wires_and_select_what_is_under_it() {
    let mut keys = Keyboard::new(Screen::empty());
    keys.key(Key::C);
    let mut at = keys.0.harness.state().canvas().cursor().unwrap();
    keys.insert("Lâmpada piloto", &mut at, (0, 0));
    keys.insert("Lâmpada piloto", &mut at, (12, 0));
    // Um vértice em um lugar vazio, e o fim no terminal.
    keys.go(&mut at, (0, 2));
    keys.key(Key::W);
    keys.go(&mut at, (6, 8));
    keys.key(Key::Enter);
    assert!(keys.0.document().wires().is_empty(), "um vértice não termina o fio");
    keys.go(&mut at, (12, 2));
    keys.key(Key::Enter);
    let wire = keys.0.document().wires().values().next().unwrap();
    assert!(wire.points.iter().any(|at| at.y() == 8), "{:?}", wire.points);

    // `Esc` desiste do fio começado.
    keys.key(Key::W);
    keys.key(Key::ArrowDown);
    keys.key(Key::Escape);
    keys.key(Key::ArrowUp);
    keys.key(Key::Enter);
    assert_eq!(keys.0.document().wires().len(), 1);

    // `Enter` seleciona o fio, e `Shift+Enter` acrescenta.
    let selected = |keys: &Keyboard| keys.0.harness.state().canvas().selection.clone();
    keys.key(Key::Escape);
    keys.go(&mut at, (6, 8));
    keys.key(Key::Enter);
    assert_eq!(selected(&keys).wires.len(), 1);
    keys.go(&mut at, (12, 0));
    keys.with(Modifiers::SHIFT, Key::Enter);
    assert_eq!((selected(&keys).wires.len(), selected(&keys).components.len()), (1, 1));
    keys.with(Modifiers::SHIFT, Key::Enter);
    assert_eq!((selected(&keys).wires.len(), selected(&keys).components.len()), (1, 0));
    keys.key(Key::Delete);
    assert!(keys.0.document().wires().is_empty());

    // Um lugar ocupado é recusado, e a ferramenta continua na mão.
    keys.insert("Lâmpada piloto", &mut at, (12, 0));
    assert!(keys.0.shows("Já há um componente neste lugar"));
    keys.go(&mut at, (18, 0));
    keys.key(Key::Enter);
    assert_eq!(keys.0.document().components().len(), 3);
}

#[test]
fn drawing_should_zoom_with_the_keyboard() {
    let mut keys = Keyboard::new(Screen::seal());
    for simulating in [false, true] {
        if simulating {
            keys.key(Key::F5);
        }
        keys.select("K1");
        let size = |keys: &Keyboard| keys.0.symbol("K1").distance(keys.0.symbol("G1"));
        let (place, before) = (keys.0.symbol("K1"), size(&keys));
        keys.key(Key::Plus);
        assert!(size(&keys) > before * 1.1, "{simulating}");
        assert!(keys.0.symbol("K1").distance(place) < 0.5, "o que está em foco não sai do lugar");
        keys.key(Key::Minus);
        assert!((size(&keys) - before).abs() < 0.5, "{simulating}");
        keys.times(12, Key::Plus);
        let area = keys.0.harness.state().canvas().area();
        assert!(area.contains(keys.0.symbol("K1")));
        keys.times(12, Key::Minus);
    }
}

/// Com o desenho ampliado, o lugar escolhido nunca fica fora da vista.
#[test]
fn chosen_place_should_stay_in_sight() {
    let mut keys = Keyboard::new(Screen::seal());
    let place = |keys: &Keyboard| {
        let window = keys.0.harness.state();
        let canvas = window.canvas();
        let terminal = || canvas.terminal().and_then(|end| position(window.document(), end));
        let component = || {
            let id = canvas.selection.components.iter().next()?;
            let at = window.document().components()[id].at;
            Some((at.x(), at.y()))
        };
        terminal().or_else(component).unwrap()
    };
    let in_sight = |keys: &Keyboard, (x, y): (i32, i32)| {
        let area = keys.0.harness.state().canvas().area();
        assert!(area.contains(keys.0.at(x, y)), "{x}, {y} fora da vista");
    };
    keys.select("G1");
    keys.times(8, Key::Plus);
    let mut forward = vec![];
    for _ in 0..21 {
        forward.push(place(&keys));
        in_sight(&keys, place(&keys));
        keys.key(Key::Tab);
    }

    // `Shift+Tab` desfaz o caminho, e o cursor de grade, ligado, vai junto.
    keys.key(Key::C);
    let mut back = vec![];
    for _ in 0..21 {
        keys.with(Modifiers::SHIFT, Key::Tab);
        back.push(place(&keys));
        assert_eq!(keys.0.harness.state().canvas().cursor(), Some(place(&keys)));
        in_sight(&keys, place(&keys));
    }
    back.reverse();
    assert_eq!(back, forward);

    let mut at = place(&keys);
    keys.go(&mut at, (60, 40));
    in_sight(&keys, (60, 40));
    // O cursor é para desenhar, e some na simulação.
    keys.key(Key::F5);
    assert_eq!(keys.0.harness.state().canvas().cursor(), None);
}

/// Com uma ferramenta na mão, as setas escolhem onde usá-la, e não movem o que está selecionado.
#[test]
fn arrows_should_not_move_the_selection_with_a_tool_in_hand() {
    let mut keys = Keyboard::new(Screen::seal());
    keys.select("K1");
    let before = keys.0.document().clone();
    keys.key(Key::W);
    assert_eq!(keys.0.harness.state().canvas().cursor(), None);
    keys.key(Key::ArrowRight);
    assert_eq!(keys.0.document(), &before);
    assert!(keys.0.harness.state().canvas().cursor().is_some());
}

/// Quem usa o teclado lê as teclas, e quem usa o ponteiro, os cliques.
#[test]
fn hint_should_follow_the_device_in_use() {
    let mut screen = Screen::seal();
    let (keys, pointer) = ("Tab percorre o desenho", "Arraste de um terminal");
    screen.key(Modifiers::NONE, Key::Tab);
    assert!(screen.shows(keys) && !screen.shows(pointer));
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    assert!(screen.shows(pointer) && !screen.shows(keys));
}

#[test]
fn f6_and_tab_should_reach_everything_and_come_back() {
    let mut keys = Keyboard::new(Screen::seal());
    keys.select("K1.1");
    keys.key(Key::F5);
    keys.with(Modifiers::SHIFT, Key::F5);
    // O aviso abre o histórico, e outra vez volta às propriedades.
    keys.reach("Nenhuma pendência.");
    keys.key(Key::Enter);
    keys.key(Key::Enter);
    keys.reach_canvas();

    // `F6` passa por todos os painéis e volta, nos dois sentidos.
    let mut around = |modifiers| {
        let mut seen = vec![];
        loop {
            keys.with(modifiers, Key::F6);
            if keys.on_canvas() {
                break seen;
            }
            seen.push(keys.focused());
            assert!(seen.len() < 12, "{seen:?}");
        }
    };
    let forward = around(Modifiers::NONE);
    let panels = [
        "Propriedades",
        "Comando:",
        "Mostrar grade",
        "Novo (Ctrl+N)",
        "Arquivo",
        "Opções",
        "Início",
    ];
    assert_eq!(forward, panels);
    let mut back = around(Modifiers::SHIFT);
    back.reverse();
    assert_eq!(back, forward);

    // `Tab` sai do desenho? Não: ele percorre componentes e terminais. `F6` sai, e fora do desenho
    // o `Tab` passa por todos os comandos.
    keys.key(Key::F6);
    while keys.focused() != "Novo (Ctrl+N)" {
        keys.key(Key::F6);
    }
    let mut seen = vec![];
    while !keys.on_canvas() {
        seen.push(keys.focused());
        assert!(!seen.last().unwrap().is_empty(), "elemento sem nome depois de {seen:?}");
        keys.key(Key::Tab);
        assert!(seen.len() < 200, "{seen:?}");
    }
    for command in [
        "Arquivo",
        "Editar",
        "Assistente",
        "Preferências",
        "Ver tudo",
        "Simular",
        "Fonte CC",
        "Bateria",
        "Proteção",
        "Sensores",
        "Mais em Bornes: 2",
        "Procurar símbolo",
        "Abrir as preferências",
        "Minimizar",
        "Propriedades",
        "Biblioteca",
        "Histórico",
        "Minimizar o console",
        "Ampliar",
        "Enquadrar o desenho",
        "Painel lateral",
        "Fio (W)",
        "Junção (J)",
        "Rótulo",
        "Bobina",
        "Girar",
        "Remover",
        "Nenhuma pendência.",
    ] {
        assert!(seen.iter().any(|name| name == command), "{command}: {seen:?}");
    }

    let first = keys.0.harness.state().canvas().selection.clone();
    let mut stops = 0;
    loop {
        keys.key(Key::Tab);
        stops += 1;
        let window = keys.0.harness.state();
        if window.canvas().selection == first && window.focused_terminal().is_none() {
            break;
        }
        assert!(stops < 60);
    }
    // Sete componentes de dois terminais.
    assert_eq!(stops, 21);
}

#[test]
fn dialog_should_give_the_focus_back_to_where_it_was() {
    let mut keys = Keyboard::new(Screen::seal());
    keys.select("K1");
    keys.key(Key::ArrowRight);
    keys.reach("Ver tudo");
    // Fora do desenho, uma letra não é um comando.
    keys.key(Key::A);
    assert_eq!(keys.focused(), "Ver tudo");
    keys.with(COMMAND, Key::W);
    assert_eq!(keys.focused(), "Salvar");
    keys.key(Key::Escape);
    assert_eq!(keys.focused(), "Ver tudo");
}

#[test]
fn every_dialog_should_be_answered_with_the_keyboard() {
    let mut keys = Keyboard::new(Screen::seal());
    keys.select("K1");
    keys.key(Key::ArrowRight);
    let changed = keys.0.document().clone();
    assert!(keys.0.pending());

    // O diálogo recebe o foco, `Tab` não sai dele, e as teclas não chegam ao desenho.
    keys.with(COMMAND, Key::W);
    let mut seen = vec![];
    for _ in 0..4 {
        seen.push(keys.focused());
        keys.key(Key::Tab);
    }
    assert_eq!(seen, ["Salvar", "Não salvar", "Cancelar", "Salvar"]);
    keys.key(Key::Delete);
    keys.key(Key::F6);
    assert_eq!(keys.0.document(), &changed);
    keys.key(Key::Escape);
    assert!(!keys.0.shows("Salvar as alterações?") && keys.on_canvas());
    assert_eq!(keys.0.document(), &changed);

    // Substituir começa na resposta que não perde nada.
    let path = keys.0.path("selo.aio");
    fs::write(&path, "{}").unwrap();
    keys.with(COMMAND, Key::S);
    keys.0.settle();
    assert_eq!(keys.focused(), "Cancelar");
    keys.key(Key::Enter);
    assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
    keys.with(COMMAND, Key::S);
    keys.0.settle();
    keys.tab_to("Substituir");
    keys.key(Key::Enter);
    keys.0.settle();
    assert!(!keys.0.pending() && keys.on_canvas());

    keys.0.harness.state_mut().picked(&Ask::Open, Some(keys.0.folder.join("nenhum.aio")));
    keys.0.settle();
    assert_eq!(keys.focused(), "Fechar");
    keys.key(Key::Enter);
    assert!(keys.on_canvas());

    // Recuperação.
    keys.select("K1");
    keys.key(Key::ArrowLeft);
    keys.0.harness.state_mut().pass(COPY_INTERVAL);
    keys.0.settle();
    let changed = keys.0.document().clone();
    let other = keys.0.path("outra");
    fs::create_dir(&other).unwrap();
    keys.0.harness = window(&other, TestDisk::default());
    keys.0.harness = window(&keys.0.folder, TestDisk::default());
    assert_eq!(keys.focused(), "Recuperar");
    keys.key(Key::Enter);
    assert_eq!(keys.0.document(), &changed);
    assert!(keys.on_canvas());
}

/// O botão encerra o processo, então o teste só chega até ele.
#[test]
fn closing_without_waiting_should_be_reachable_with_the_keyboard() {
    let mut keys = Keyboard::new(Screen::seal());
    keys.select("K1");
    keys.key(Key::ArrowRight);
    keys.0.disk.hold();
    keys.with(COMMAND, Key::S);
    keys.reach("Arquivo");
    keys.key(Key::Enter);
    keys.tab_to("Sair");
    keys.key(Key::Enter);
    keys.tab_to("Não salvar");
    keys.0.key(Modifiers::NONE, Key::Enter);
    assert!(keys.0.harness.state().is_closing());
    keys.0.key(Modifiers::NONE, Key::Tab);
    assert_eq!(keys.focused(), "Fechar sem esperar");
    keys.check();
    keys.0.disk.release();
}

#[test]
fn ca_51_switch_should_toggle_with_each_press_of_the_space_bar() {
    let mut keys = Keyboard::new(switch_circuit());
    keys.key(Key::F5);
    keys.select("S1");
    for after in [labels(&["H1"]), labels(&[])] {
        keys.0.harness.key_down(Key::Space);
        keys.0.harness.run();
        keys.0.harness.key_up(Key::Space);
        keys.0.harness.run();
        assert_eq!(keys.0.active(), after);
    }
}

#[test]
fn ca_56_breaker_should_trip_with_shift_and_the_space_bar() {
    let mut keys = Keyboard::new(circuit_with("protection.motor_breaker.i"));
    keys.key(Key::F5);
    keys.select("S1");
    let space = |keys: &mut Keyboard, modifiers: Modifiers| {
        keys.0.harness.key_down_modifiers(modifiers, Key::Space);
        keys.0.harness.run();
        keys.0.harness.key_up_modifiers(modifiers, Key::Space);
        keys.0.harness.run();
    };
    space(&mut keys, Modifiers::NONE);
    assert_eq!(keys.0.active(), labels(&["H1"]));
    space(&mut keys, Modifiers::SHIFT);
    assert_eq!(keys.0.active(), labels(&[]));
    assert!(keys.0.shows("disparado"));
    space(&mut keys, Modifiers::NONE);
    assert!(!keys.0.shows("disparado"));
    space(&mut keys, Modifiers::NONE);
    assert_eq!(keys.0.active(), labels(&["H1"]));
}

#[test]
fn ca_59_overload_should_trip_and_reset_with_the_keyboard() {
    let mut keys = Keyboard::new(Screen::overload());
    keys.key(Key::F5);
    keys.select("Q1");
    keys.with(Modifiers::SHIFT, Key::Space);
    assert_eq!(keys.0.active(), labels(&["H5"]));
    keys.key(Key::Space);
    assert_eq!(keys.0.active(), labels(&["H1", "H2", "H3", "H4"]));
}

#[test]
fn buttons_should_be_chosen_with_the_keyboard_during_the_simulation() {
    let mut keys = Keyboard::new(Screen::seal());
    keys.key(Key::F5);
    for (button, after) in [("S1", labels(&["H1", "K1"])), ("S0", labels(&[]))] {
        keys.select(button);
        keys.0.harness.key_down(Key::Space);
        keys.0.harness.run();
        keys.0.harness.key_up(Key::Space);
        keys.0.harness.run();
        assert_eq!(keys.0.active(), after, "{button}");
    }
    // O `A`, sem efeito na simulação, não tira o foco nem solta o botão pressionado.
    keys.select("S1");
    keys.0.harness.key_down(Key::Space);
    keys.0.harness.run();
    keys.key(Key::A);
    assert_eq!(keys.0.active(), labels(&["H1", "K1"]));
    keys.0.harness.key_up(Key::Space);
    keys.0.harness.run();
    // O catálogo e a edição continuam fechados.
    let before = keys.0.document().clone();
    for key in [Key::A, Key::Insert, Key::C, Key::W, Key::J, Key::R, Key::Delete, Key::Enter] {
        keys.key(key);
        assert!(keys.on_canvas(), "{key:?}");
    }
    assert_eq!(keys.0.document(), &before);
    assert_eq!(keys.0.harness.state().canvas().cursor(), None);

    // `F6` não para nos painéis que a simulação desativa.
    let mut seen = vec![];
    loop {
        keys.key(Key::F6);
        if keys.on_canvas() {
            break;
        }
        seen.push(keys.focused());
        assert!(seen.len() < 12, "{seen:?}");
    }
    let panels = [
        "Propriedades",
        "Comando:",
        "Mostrar grade",
        "Novo (Ctrl+N)",
        "Arquivo",
        "Opções",
        "Início",
    ];
    assert_eq!(seen, panels);
    // O `A` de antes não ficou guardado para quando a simulação terminasse.
    keys.with(Modifiers::SHIFT, Key::F5);
    assert!(keys.on_canvas() && keys.0.active().is_none());
}

/// Com escala de 200% na menor janela, tudo continua alcançável e o foco sempre aparece inteiro.
#[test]
fn every_command_should_be_reachable_at_200_percent_in_every_language() {
    for language in Language::ALL {
        let mut screen = Screen::seal();
        let system = match language {
            Language::Portuguese => "pt-BR",
            Language::Spanish => "es-ES",
            Language::English => "en-US",
        };
        screen.harness = window_in(Some(system), &screen.folder, TestDisk::default());
        screen.harness.set_size(Vec2::new(720.0, 480.0)).set_pixels_per_point(2.0);
        let seal = screen.path("selo.aio");
        screen.open(seal);
        let texts = screen.harness.state().texts();
        assert!(screen.shows(texts.menu_file()), "{}", language.name());
        let mut keys = Keyboard::new(screen);
        keys.select("K1");
        keys.key(Key::Delete);
        keys.key(Key::F5);
        keys.select("K1.1");

        let problem = |contact| format!("{contact}: {}", texts.problem(Code::UnlinkedContact));
        let mut wanted = vec![
            texts.menu_file().to_owned(),
            texts.menu_edit().to_owned(),
            texts.menu_assistant().to_owned(),
            texts.menu_preferences().to_owned(),
            texts.show_all().to_owned(),
            texts.simulate().to_owned(),
            texts.wire().to_owned(),
            texts.junction().to_owned(),
            texts.label().to_owned(),
            texts.coil().to_owned(),
            texts.rotate().to_owned(),
            texts.remove().to_owned(),
        ];
        let sections = [
            texts.section_supply(),
            texts.section_protection(),
            texts.section_switching(),
            texts.section_components(),
            texts.section_sensors(),
            texts.section_options(),
        ];
        wanted.extend(sections.map(str::to_owned));
        let groups = [texts.group_ac(), texts.group_dc(), texts.group_conductors()];
        wanted.extend(groups.map(str::to_owned));

        let walk = |keys: &mut Keyboard, wanted: Vec<String>| {
            keys.ribbon(texts.menu_file());
            let mut seen = vec![];
            for _ in 0..250 {
                let ring = focus_ring(&keys.0).unwrap();
                let at = keys.focused();
                assert!(ring.height() > 15.0, "{}: {at} em {ring:?}", language.name());
                seen.push(at);
                if wanted.iter().all(|command| seen.contains(command)) {
                    break;
                }
                keys.key(Key::Tab);
            }
            for command in wanted {
                assert!(seen.contains(&command), "{}: {command} em {seen:?}", language.name());
            }
        };
        walk(&mut keys, wanted);
        // As pendências ficam no histórico, que o aviso da barra de estado abre.
        keys.reach(&texts.problems(2));
        keys.key(Key::Enter);
        walk(&mut keys, vec![problem("K1.1"), problem("K1.2")]);

        for (menu, item) in [
            (texts.menu_file(), texts.save_as()),
            (texts.menu_edit(), texts.undo()),
            (texts.menu_preferences(), texts.menu_layers()),
            (texts.menu_preferences(), texts.menu_language()),
        ] {
            keys.ribbon(menu);
            keys.key(Key::Enter);
            keys.tab_to(item);
            keys.key(Key::Escape);
            assert!(!Popup::is_any_open(&keys.0.harness.ctx));
        }
        keys.ribbon(texts.menu_edit());
        keys.key(Key::Enter);
        keys.tab_to(texts.undo());
        keys.key(Key::Enter);
        assert_eq!(keys.0.document().components().len(), 7);
        assert!(!Popup::is_any_open(&keys.0.harness.ctx));
        keys.ribbon(texts.menu_preferences());
        keys.key(Key::Enter);
        keys.tab_to(texts.menu_language());
        keys.key(Key::Enter);
        keys.tab_to("English");
        keys.key(Key::Enter);
        assert!(keys.0.shows("File"));
        assert!(!Popup::is_any_open(&keys.0.harness.ctx));
    }
}

/// A procura por cada nome é conferida em `window/library.rs`. Aqui, um tipo de cada seção.
#[test]
fn ca_87_types_should_be_found_and_taken_with_the_keyboard_in_every_language() {
    for tag in ["pt", "es", "en"] {
        let mut screen = Screen::empty();
        screen.harness = window_in(Some(tag), &screen.folder, TestDisk::default());
        let mut keys = Keyboard::new(screen);
        let texts = keys.0.harness.state().texts();
        for key in [
            "source.battery",
            "protection.mcb.iii",
            "contactor.iii",
            "motor.ac.3ph",
            "detector.inductive.pnp.no",
        ] {
            keys.key(Key::A);
            keys.0.harness.event(Event::Text(texts.kind(key).to_owned()));
            keys.0.harness.run();
            keys.key(Key::Enter);
            let tool = Tool::Insert(key.into(), Rotation::R0);
            assert_eq!(keys.0.harness.state().canvas().tool, tool);
            assert!(keys.on_canvas());
            keys.key(Key::Escape);
        }
    }
}

#[test]
fn ca_83_commands_should_use_the_edit_history_and_keep_invalid_input() {
    let mut keys = Keyboard::new(Screen::empty());
    keys.reach("Comando:");
    let mut line = |text: &str| {
        keys.0.harness.event(Event::Text(text.to_owned()));
        keys.0.harness.run();
        keys.key(Key::Enter);
        assert_eq!(keys.focused(), "Comando:");
    };
    for text in [
        "inserir source.dc2 G1 0 0",
        "inserir lamp.pilot H1 10 5",
        "ligar G1.+ H1.X1",
        "mover H1 12 5",
        "girar H1",
        "remover H1",
    ] {
        line(text);
    }
    line("mover H1 x 5");
    assert!(keys.0.shows("Esperava um número inteiro"));
    let input = keys.0.harness.get_by_label("Comando:");
    assert_eq!(input.accesskit_node().value().as_deref(), Some("mover H1 x 5"));
    keys.reach_canvas();
    keys.with(COMMAND, Key::Z);
    let restored = keys.0.find("H1");
    assert_eq!((restored.at.x(), restored.at.y(), restored.rotation), (12, 5, Rotation::R90));
    assert_eq!(keys.0.document().wires().len(), 1);
    keys.reach("Mostrar grade");
    keys.key(Key::Space);
    assert!(keys.0.harness.state().canvas().hide_grid);
    assert!(keys.0.shows("Encaixe em grade ativo"));
}

#[test]
fn every_recovery_copy_should_be_reachable_in_the_smallest_window() {
    let mut screen = Screen::empty();
    let folder = screen.folder.clone();
    // Mais cópias do que cabem na tela.
    for _ in 0..14 {
        screen.harness = window(&folder, TestDisk::default());
        let mut keys = Keyboard::new(screen);
        while keys.0.shows("Recuperar") {
            keys.tab_to("Decidir depois");
            keys.key(Key::Enter);
        }
        keys.key(Key::A);
        keys.0.harness.event(Event::Text("Fonte CC".to_owned()));
        keys.0.harness.run();
        keys.key(Key::Enter);
        keys.key(Key::Enter);
        keys.0.harness.state_mut().pass(COPY_INTERVAL);
        keys.0.settle();
        screen = keys.0;
    }
    // Uma cópia só é oferecida depois que a janela dela fecha.
    let other = screen.path("outra");
    fs::create_dir(&other).unwrap();
    screen.harness = window(&other, TestDisk::default());
    screen.harness = window(&folder, TestDisk::default());
    screen.harness.set_size(Vec2::new(720.0, 480.0)).set_pixels_per_point(2.0);
    screen.harness.run();
    let mut keys = Keyboard::new(screen);
    let mut stops = 1;
    let screen = keys.0.harness.ctx.content_rect();
    while keys.focused() != "Decidir depois" {
        keys.0.harness.run_steps(12);
        keys.check();
        // Os botões do fim continuam na tela, por mais cópias que haja.
        assert!(screen.contains_rect(keys.0.harness.get_by_label("Decidir depois").rect()));
        keys.key(Key::Tab);
        stops += 1;
    }
    assert_eq!(stops, 29);
    keys.key(Key::Enter);
    assert!(keys.on_canvas() && !keys.0.shows("Decidir depois"));
}

#[test]
fn ca_41_help_and_updates_should_work_without_a_pointer() {
    let mut keys = Keyboard::new(Screen::empty());
    keys.reach("Ajuda");
    keys.key(Key::Enter);
    keys.tab_to("Sobre o ArgIO");
    keys.key(Key::Enter);
    keys.tab_to("Verificar atualizações");
    keys.key(Key::Enter);
    assert!(keys.0.shows("Última verificação") || keys.0.shows("Nenhuma verificação"));
    keys.tab_to("Verificar atualizações semanalmente");
    keys.key(Key::Space);
    keys.0.settle();
    keys.key(Key::Escape);
    assert!(!keys.0.shows("Verificar atualizações semanalmente"));
}

#[test]
fn f8_should_let_one_second_pass_only_while_simulating() {
    let elapsed = |keys: &Keyboard| {
        keys.0.harness.state().project().simulation().map(|found| found.elapsed_ms())
    };
    let mut keys = Keyboard::new(switch_circuit());
    keys.key(Key::F8);
    assert_eq!(elapsed(&keys), None);
    keys.key(Key::F5);
    assert_eq!(elapsed(&keys), Some(0));
    keys.key(Key::F8);
    keys.key(Key::F8);
    assert_eq!(elapsed(&keys), Some(2000));
    keys.with(Modifiers::SHIFT, Key::F5);
    assert_eq!(elapsed(&keys), None);
}

#[test]
fn ca_81_layers_should_be_hidden_with_the_keyboard_and_still_be_reached_and_announced() {
    let mut keys = Keyboard::new(super::colored());
    keys.reach("Preferências");
    keys.key(Key::Enter);
    keys.tab_to("Camadas");
    keys.key(Key::Enter);
    keys.tab_to("vermelho");
    keys.key(Key::Enter);
    keys.key(Key::Escape);
    assert_eq!(keys.0.harness.state().canvas().layers.count(), 1);
    // O que está escondido segue alcançável pelo teclado, e o leitor diz que está oculto.
    keys.select("H3");
    let name = keys.focused();
    assert!(name.starts_with("H3, ") && name.ends_with(", oculto"), "{name}");
    keys.select("H2");
    assert!(!keys.focused().contains("oculto"), "{}", keys.focused());
    keys.reach("Preferências");
    keys.key(Key::Enter);
    keys.tab_to("Camadas");
    keys.key(Key::Enter);
    keys.tab_to("Mostrar todas");
    keys.key(Key::Enter);
    keys.key(Key::Escape);
    assert_eq!(keys.0.harness.state().canvas().layers.count(), 0);
}

#[test]
fn ca_47_esc_on_the_install_confirmation_should_release_the_updater() {
    let mut keys = Keyboard::new(Screen::seal());
    let t = keys.0.harness.state().texts();
    keys.reach(t.menu_help());
    keys.key(Key::Enter);
    keys.tab_to(t.menu_update());
    keys.key(Key::Enter);
    keys.0.harness.state_mut().pretend_update_ready();
    keys.0.harness.run();
    assert!(keys.0.shows(t.install_ready()));
    keys.key(Key::Escape);
    assert!(!keys.0.shows(t.install_ready()));
    keys.reach(t.menu_help());
    keys.key(Key::Enter);
    keys.tab_to(t.menu_update());
    keys.key(Key::Enter);
    // Sem o descarte, a consulta manual voltaria à confirmação.
    assert!(!keys.0.shows(t.install_ready()));
    assert!(keys.0.shows(t.check_update()));
}
