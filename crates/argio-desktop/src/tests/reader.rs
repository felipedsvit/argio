//! O que um leitor de tela encontra, ouve e pode acionar (ADR-010).

use super::assistant::Outside;
use super::*;
use crate::i18n::Texts;
use eframe::egui::accesskit::{Action, ActionRequest, Live, NodeId, Role, TreeId};
use eframe::egui::{Context, RawInput};
use egui_kittest::kittest::NodeT;

/// Um nó, como o leitor de tela o recebe.
#[derive(Clone, Debug, PartialEq)]
struct Found {
    id: NodeId,
    role: Role,
    name: String,
    description: String,
    live: bool,
}

/// Todos os nós com nome, na ordem em que o leitor os percorre.
fn nodes(screen: &Screen) -> Vec<Found> {
    let mut found = vec![];
    let mut left = vec![screen.harness.root()];
    while let Some(node) = left.pop() {
        let data = node.accesskit_node();
        // Um texto comum tem o nome no valor, e um trecho dele, que o leitor não percorre.
        let name = data.label().or_else(|| data.value());
        if let Some(name) = name.filter(|_| data.role() != Role::TextRun) {
            found.push(Found {
                id: data.locate().0,
                role: data.role(),
                name,
                description: data.description().unwrap_or_default(),
                live: data.live() != Live::Off,
            });
        }
        let children: Vec<_> = node.children().collect();
        left.extend(children.into_iter().rev());
    }
    found
}

fn node(screen: &Screen, name: &str) -> Found {
    let mut found: Vec<_> = nodes(screen).into_iter().filter(|node| node.name == name).collect();
    assert_eq!(found.len(), 1, "{name}: {found:?}");
    found.remove(0)
}

/// O que está em foco para o leitor, que no desenho é um nó, e não a área inteira.
fn focused(screen: &Screen) -> String {
    let root = screen.harness.root();
    let mut left = vec![root];
    while let Some(node) = left.pop() {
        if node.accesskit_node().is_focused() {
            return node.accesskit_node().label().unwrap_or_default();
        }
        left.extend(node.children());
    }
    String::new()
}

/// O aviso sem texto visível que está na árvore, e o nó dele.
fn notice(screen: &Screen) -> Option<(NodeId, String)> {
    let root = screen.harness.root();
    let mut found = root.children().filter(|node| node.accesskit_node().live() != Live::Off);
    let found = found.next()?;
    Some((found.accesskit_node().locate().0, found.accesskit_node().value().unwrap()))
}

impl Screen {
    /// Entrega um pedido do leitor de tela sobre um nó, sem esperar o resultado.
    fn request(&mut self, name: &str, action: Action) {
        let target_node = node(self, name).id;
        let request = ActionRequest { action, target_tree: TreeId::ROOT, target_node, data: None };
        self.harness.event(Event::AccessKitActionRequest(request));
    }

    fn ask(&mut self, name: &str, action: Action) {
        self.request(name, action);
        self.harness.run();
    }

    /// O que é falado nos próximos quadros. Um aviso só conta uma vez, como no leitor.
    fn listen(&mut self) -> Vec<String> {
        let mut last = notice(self).map(|(id, _)| id);
        let mut heard = vec![];
        for _ in 0..6 {
            self.harness.run_steps(1);
            if let Some((id, text)) = notice(self)
                && last != Some(id)
            {
                last = Some(id);
                heard.push(text);
            }
        }
        heard
    }

    fn hear(&mut self, modifiers: Modifiers, key: Key) -> Vec<String> {
        self.harness.key_press_modifiers(modifiers, key);
        self.listen()
    }
}

fn about(screen: &Screen, name: &str) -> String {
    node(screen, name).description
}

#[test]
fn ca_40_every_component_and_terminal_should_have_a_name_and_its_connections() {
    let screen = Screen::seal();
    assert_eq!(node(&screen, "Área de desenho").role, Role::Canvas);
    let names: Vec<_> = nodes(&screen).into_iter().map(|node| node.name).collect();
    let first = names.iter().position(|name| name == "Área de desenho").unwrap() + 1;
    let expected = [
        "G1, Fonte CC",
        "G1.+",
        "G1.-",
        "H1, Lâmpada piloto",
        "H1.X1",
        "H1.X2",
        "K1, Bobina de relé",
        "K1.A1",
        "K1.A2",
        "K1.1, Contato NA",
        "K1.1.1",
        "K1.1.2",
        "K1.2, Contato NA",
        "K1.2.1",
        "K1.2.2",
        "S0, Botão NF",
        "S0.1",
        "S0.2",
        "S1, Botão NA",
        "S1.1",
        "S1.2",
    ];
    assert_eq!(names[first..first + expected.len()], expected);
    let drawing = screen.harness.get_by_role(Role::Canvas);
    assert!(drawing.query_by_label("K1.A1").is_some(), "o nó precisa estar dentro do desenho");
    assert_eq!(about(&screen, "K1.A1"), "ligado a K1.2.2, S1.2");
    assert_eq!(
        about(&screen, "K1.1, Contato NA"),
        "aberto. Bobina: K1. 1: ligado a G1.+, S0.1. 2: ligado a H1.X1"
    );
    assert_eq!(
        about(&screen, "S0, Botão NF"),
        "fechado. 1: ligado a G1.+, K1.1.1. 2: ligado a K1.2.1, S1.1"
    );
}

/// Os nós ficam sobre os símbolos, para quem explora a tela com o ponteiro ou o dedo. O de um
/// comando também cobre o acionamento, que sai do centro do símbolo.
#[test]
fn nodes_should_be_where_the_symbols_are() {
    let mut screen = Screen::seal();
    let check = |screen: &Screen| {
        for (label, name) in [("K1", "K1, Bobina de relé"), ("S1", "S1, Botão NA")] {
            let area = screen.harness.get_by_label(name).rect();
            assert!(area.contains(screen.symbol(label)), "{name}: {area}");
        }
    };
    check(&screen);
    screen.key(Modifiers::NONE, Key::Plus);
    screen.key(Modifiers::NONE, Key::Plus);
    check(&screen);
}

#[test]
fn edits_should_change_what_is_described() {
    let mut screen = Screen::seal();
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::Delete);
    assert!(!screen.shows("K1.A1"));
    assert!(about(&screen, "K1.1, Contato NA").starts_with("aberto. sem bobina. 1: "));
    assert_eq!(about(&screen, "S1.2"), "ligado a K1.2.2");
    screen.key(COMMAND, Key::Z);
    assert_eq!(about(&screen, "S1.2"), "ligado a K1.2.2, K1.A1");
}

#[test]
fn unconnected_and_crowded_terminals_should_be_described() {
    let mut screen = Screen::empty();
    let mut desk = Desk::new(&screen.folder, true).unwrap();
    let version = desk.call("describe", json!({})).unwrap()["version"].clone();
    let lamps =
        (1..=11).map(|n| json!({ "op": "insert", "type": "lamp.pilot", "label": format!("H{n}") }));
    let wires =
        (2..=11).map(|n| json!({ "op": "connect", "from": "H1.X1", "to": format!("H{n}.X1") }));
    let operations: Vec<_> = lamps.chain(wires).collect();
    desk.call("edit", json!({ "version": version, "operations": operations })).unwrap();
    desk.call("save", json!({ "path": "cheio.aio" })).unwrap();
    let path = screen.path("cheio.aio");
    screen.open(path);
    assert_eq!(about(&screen, "H1.X2"), "sem ligação");
    assert_eq!(
        about(&screen, "H1.X1"),
        "ligado a H10.X1, H11.X1, H2.X1, H3.X1, H4.X1, H5.X1, H6.X1, H7.X1 e mais 2"
    );
}

#[test]
fn focus_should_follow_the_keyboard_inside_the_drawing() {
    let mut screen = Screen::seal();
    screen.focus_drawing();
    assert_eq!(focused(&screen), "Área de desenho");
    for name in ["G1, Fonte CC", "G1.+", "G1.-", "H1, Lâmpada piloto", "H1.X1"] {
        screen.key(Modifiers::NONE, Key::Tab);
        assert_eq!(focused(&screen), name);
    }
    screen.key(Modifiers::NONE, Key::C);
    let at = screen.find("H1").at;
    let spoken = |x: i32, y: i32, what: &str| format!("Posição {x}, {y}: {what}");
    assert_eq!(focused(&screen), spoken(at.x(), at.y() - 2, "H1.X1"));
    screen.key(Modifiers::NONE, Key::ArrowDown);
    screen.key(Modifiers::NONE, Key::ArrowDown);
    assert_eq!(focused(&screen), spoken(at.x(), at.y(), "H1, Lâmpada piloto"));
    assert!(about(&screen, &focused(&screen)).starts_with("X1: ligado a K1.1.2"));
    for _ in 0..3 {
        screen.key(Modifiers::NONE, Key::ArrowUp);
    }
    assert_eq!(focused(&screen), spoken(at.x(), at.y() - 3, "fio"));
    for step in 1..=3 {
        let before = node(&screen, &focused(&screen)).id;
        screen.key(Modifiers::NONE, Key::ArrowRight);
        let now = node(&screen, &focused(&screen)).id;
        assert_ne!(now, before, "o leitor só fala do foco quando ele muda de nó");
        let left = nodes(&screen).into_iter().find(|node| node.id == before);
        assert!(left.is_some(), "sem o nó anterior, o leitor repete o nome da área: {step}");
    }
    assert_eq!(focused(&screen), spoken(at.x() + 3, at.y() - 3, "vazio"));
}

#[test]
fn cursor_should_tell_a_junction_from_a_wire() {
    let mut screen = Screen::seal();
    screen.focus_drawing();
    screen.key(Modifiers::NONE, Key::C);
    let junction = screen.document().junctions().values().next().unwrap().at;
    let (x, y) = screen.harness.state().canvas().cursor().unwrap();
    let (dx, dy) = (junction.x() - x, junction.y() - y);
    for _ in 0..dx.abs() {
        screen.key(Modifiers::NONE, if dx < 0 { Key::ArrowLeft } else { Key::ArrowRight });
    }
    for _ in 0..dy.abs() {
        screen.key(Modifiers::NONE, if dy < 0 { Key::ArrowUp } else { Key::ArrowDown });
    }
    assert_eq!(focused(&screen), format!("Posição {}, {}: junção", junction.x(), junction.y()));
}

/// Focar e acionar pelo leitor equivalem a `Tab` e `Enter`: o fio sai igual.
#[test]
fn reader_should_draw_a_wire_between_two_terminals() {
    let mut screen = Screen::empty();
    for (name, x, y) in [("Fonte CC", 0, 8), ("Lâmpada piloto", 8, 8)] {
        screen.press(name);
        let at = screen.at(x, y);
        screen.click(at);
    }
    screen.ask("Ver tudo", Action::Focus);
    assert_eq!(focused(&screen), "Ver tudo");
    screen.ask("G1.+", Action::Focus);
    assert_eq!(focused(&screen), "G1.+");
    assert_eq!(screen.harness.state().focused_terminal().as_deref(), Some("G1.+"));
    // Sem ferramenta na mão, acionar só põe o foco.
    screen.ask("H1.X1", Action::Click);
    assert_eq!(focused(&screen), "H1.X1");
    assert!(screen.document().wires().is_empty());

    screen.ask("Fio (W)", Action::Click);
    for name in ["G1.+", "H1.X1"] {
        screen.ask(name, Action::Focus);
        assert!(screen.document().wires().is_empty(), "focar não pode usar a ferramenta");
    }
    screen.ask("G1.+", Action::Click);
    assert!(screen.document().wires().is_empty());
    screen.ask("H1.X1", Action::Click);
    assert_eq!(screen.document().wires().len(), 1);
    assert_eq!(about(&screen, "G1.+"), "ligado a H1.X1");
}

#[test]
fn ca_40_simulation_should_be_heard_once_and_run_from_the_reader() {
    let mut screen = Screen::seal();
    screen.focus_drawing();
    assert_eq!(notice(&screen), None);
    assert_eq!(node(&screen, "S1, Botão NA").role, Role::GraphicsSymbol);
    assert_eq!(screen.hear(Modifiers::NONE, Key::F5), ["Simulação iniciada"]);
    assert_eq!(screen.listen(), [""; 0], "o mesmo aviso não se repete");
    assert!(about(&screen, "K1, Bobina de relé").starts_with("desligada. "));
    assert!(about(&screen, "H1, Lâmpada piloto").starts_with("apagada. "));
    assert!(about(&screen, "S1, Botão NA").starts_with("solto, aberto. "));
    assert!(!screen.shows("S1.1"), "na simulação, só os componentes são paradas");

    let start = node(&screen, "S1, Botão NA");
    assert_eq!(start.role, Role::Button);
    screen.request("S1, Botão NA", Action::Click);
    assert_eq!(
        screen.listen(),
        [
            "H1 acesa. K1 ligada. S1 pressionado, fechado. K1.1 fechado. K1.2 fechado",
            "S1 solto, aberto"
        ]
    );
    assert_eq!(screen.active(), labels(&["H1", "K1"]));
    assert!(about(&screen, "K1, Bobina de relé").starts_with("ligada. "));
    assert!(about(&screen, "H1, Lâmpada piloto").starts_with("acesa. "));
    assert!(about(&screen, "K1.1, Contato NA").starts_with("fechado. "));

    screen.ask("S1, Botão NA", Action::Click);
    assert!(about(&screen, "S1, Botão NA").starts_with("solto, "), "ninguém segura o botão");

    screen.ask("S0, Botão NF", Action::Focus);
    assert_eq!(focused(&screen), "S0, Botão NF");
    assert_eq!(
        screen.hear(Modifiers::SHIFT, Key::Space),
        ["H1 apagada. K1 desligada. S0 travado, aberto. K1.1 aberto. K1.2 aberto"]
    );
    assert!(about(&screen, "S0, Botão NF").starts_with("travado, aberto. "));
    assert_eq!(screen.hear(Modifiers::SHIFT, Key::F5), ["Simulação encerrada"]);
    assert_eq!(screen.active(), None);
}

/// Um contador que S1 conta e S2 zera, e uma biestável que S1 liga e S2 desliga.
fn counter_and_latch() -> Screen {
    let mut screen = Screen::empty();
    let mut desk = Desk::new(&screen.folder, true).unwrap();
    let version = desk.call("describe", json!({})).unwrap()["version"].clone();
    let operations = json!([
        { "op": "insert", "type": "source.dc2", "label": "G1" },
        { "op": "insert", "type": "button.momentary.no", "label": "S1" },
        { "op": "insert", "type": "button.momentary.no", "label": "S2" },
        { "op": "insert", "type": "signal.pulse_counter", "label": "P1" },
        { "op": "insert", "type": "coil.latching", "label": "K1" },
        { "op": "connect", "from": "G1.+", "to": "S1.1" },
        { "op": "connect", "from": "G1.+", "to": "S2.1" },
        { "op": "connect", "from": "S1.2", "to": "P1.A1" },
        { "op": "connect", "from": "S1.2", "to": "K1.A1" },
        { "op": "connect", "from": "S2.2", "to": "P1.R1" },
        { "op": "connect", "from": "S2.2", "to": "K1.B1" },
        { "op": "connect", "from": "P1.A2", "to": "G1.-" },
        { "op": "connect", "from": "P1.R2", "to": "G1.-" },
        { "op": "connect", "from": "K1.A2", "to": "G1.-" },
        { "op": "connect", "from": "K1.B2", "to": "G1.-" },
    ]);
    desk.call("edit", json!({ "version": version, "operations": operations })).unwrap();
    desk.call("save", json!({ "path": "contador.aio" })).unwrap();
    let path = screen.path("contador.aio");
    screen.open(path);
    screen
}

/// Contador e biestável: o leitor diz o valor e a retenção, e cada mudança uma vez (CA-62 e CA-63).
#[test]
fn ca_62_ca_63_counter_and_latch_should_be_spoken_once_per_change() {
    let mut screen = counter_and_latch();
    screen.press("Simular");
    assert!(about(&screen, "P1, Contador de pulsos").starts_with("Contagem: 0"));
    assert!(about(&screen, "K1, Bobina biestável").starts_with("não retida"));

    screen.request("S1, Botão NA", Action::Click);
    let heard = screen.listen().join(" | ");
    assert_eq!(heard.matches("P1 Contagem: 1").count(), 1, "{heard}");
    assert!(heard.contains("K1 retida"), "{heard}");
    assert!(about(&screen, "P1, Contador de pulsos").starts_with("Contagem: 1"));
    assert!(about(&screen, "K1, Bobina biestável").starts_with("retida"));

    // Soltar não conta de novo, e a retenção continua anunciada como está.
    assert!(!screen.listen().join(" | ").contains("Contagem"));

    screen.request("S2, Botão NA", Action::Click);
    let heard = screen.listen().join(" | ");
    assert_eq!(heard.matches("P1 Contagem: 0").count(), 1, "{heard}");
    assert!(heard.contains("K1 não retida"), "{heard}");
}

/// O leitor de tela diz a posição do seletor de três posições e a retenção do relé de impulsos
/// (CA-93).
#[test]
fn ca_93_selector_position_and_impulse_relay_should_be_spoken() {
    let mut screen = Screen::empty();
    let mut desk = Desk::new(&screen.folder, true).unwrap();
    let version = desk.call("describe", json!({})).unwrap()["version"].clone();
    let operations = json!([
        { "op": "insert", "type": "source.dc2", "label": "G1" },
        { "op": "insert", "type": "switch.selector.3", "label": "S1" },
        { "op": "insert", "type": "coil.impulse", "label": "K1" },
        { "op": "insert", "type": "lamp.pilot", "label": "H1" },
        { "op": "connect", "from": "G1.+", "to": "S1.23" },
        { "op": "connect", "from": "S1.24", "to": "H1.X1" },
        { "op": "connect", "from": "H1.X2", "to": "G1.-" },
        { "op": "connect", "from": "G1.+", "to": "S1.13" },
        { "op": "connect", "from": "S1.14", "to": "K1.A1" },
        { "op": "connect", "from": "K1.A2", "to": "G1.-" },
    ]);
    desk.call("edit", json!({ "version": version, "operations": operations })).unwrap();
    desk.call("save", json!({ "path": "seletor.aio" })).unwrap();
    let path = screen.path("seletor.aio");
    screen.open(path);
    screen.press("Simular");
    assert!(about(&screen, "K1, Relé de impulsos").starts_with("não retida"));

    let selector = screen.symbol("S1");
    screen.click(selector);
    assert!(about(&screen, "S1, Seletor 3 posições").starts_with("Posição I. "));
    assert!(about(&screen, "K1, Relé de impulsos").starts_with("retida"));
    screen.button(selector, true, Modifiers::SHIFT);
    screen.button(selector, false, Modifiers::SHIFT);
    assert!(about(&screen, "S1, Seletor 3 posições").starts_with("Posição II. "));
}

/// O leitor de tela diz o sentido, a ligação e o repouso dos motores, uma vez por mudança (CA-67
/// e CA-68).
#[test]
fn ca_67_ca_68_motors_should_be_spoken_with_direction_and_connection() {
    let mut screen = Screen::motors();
    screen.press("Simular");
    assert!(about(&screen, "M1, Motor trifásico").starts_with("parado"));
    assert!(about(&screen, "M2, Motor trifásico estrela-triângulo").starts_with("parado"));
    assert!(about(&screen, "M3, Motor monofásico").starts_with("gira"));

    screen.request("S1, Botão NA", Action::Click);
    let heard = screen.listen().join(" | ");
    assert_eq!(heard.matches("M1 gira à direita").count(), 1, "{heard}");
    assert_eq!(heard.matches("M2 gira à direita, estrela").count(), 1, "{heard}");
    assert!(!heard.contains("M3"), "{heard}");
    // O clique aperta e solta: com o botão solto, os motores voltam a parar.
    assert!(about(&screen, "M1, Motor trifásico").starts_with("parado"));
    assert!(about(&screen, "M3, Motor monofásico").starts_with("gira"));
}

/// O leitor de tela diz que o transformador está energizado e que o banco de resistores conduz,
/// e a lâmpada do secundário acende (CA-69 e CA-70).
#[test]
fn ca_69_ca_70_transformer_and_resistor_bank_should_be_spoken() {
    let mut screen = Screen::transformers();
    screen.press("Simular");
    assert!(about(&screen, "T1, Transformador").starts_with("ligada"));
    assert!(about(&screen, "H1, Lâmpada piloto").starts_with("acesa"));
    assert!(about(&screen, "R1, Resistor trifásico").starts_with("com corrente"));
    assert!(about(&screen, "M1, Motor trifásico").starts_with("gira à direita"));
    assert!(!about(&screen, "A1, Autotransformador trifásico").starts_with("ligada"));
}

/// O leitor de tela diz o sentido do motor de corrente contínua e se o freio está liberado
/// (CA-71 e CA-72).
#[test]
fn ca_71_ca_72_dc_motors_and_brake_should_be_spoken() {
    let mut screen = Screen::dc_motors();
    screen.press("Simular");
    assert!(about(&screen, "M1, Motor CC de ímã permanente").starts_with("parado"));
    assert!(about(&screen, "Y1, Freio de motor").starts_with("freado"));
    screen.request("S1, Botão NA", Action::Click);
    let heard = screen.listen().join(" | ");
    assert_eq!(heard.matches("M1 gira à direita").count(), 1, "{heard}");
    assert_eq!(heard.matches("M2 gira à direita").count(), 1, "{heard}");
    assert_eq!(heard.matches("Y1 liberado").count(), 1, "{heard}");
}

/// O leitor de tela diz o que está ligado e o sentido que o variador dá ao motor (CA-88 a CA-90).
#[test]
fn ca_88_ca_89_ca_90_converters_should_be_spoken() {
    let mut screen = Screen::converters();
    let texts = screen.harness.state().texts();
    let named = |label: &str, kind: &str| format!("{label}, {}", texts.kind(kind));
    screen.press("Simular");
    assert!(about(&screen, &named("T1", "supply.psu.1ph")).starts_with("ligado"));
    assert!(about(&screen, &named("Y1", "coil.solenoid")).starts_with("ligada"));
    assert!(!about(&screen, &named("Q1", "power.soft_starter")).starts_with("ligado"));
    screen.request("S1, Botão NA", Action::Click);
    let heard = screen.listen().join(" | ");
    for said in ["M1 gira à direita", "M2 gira à esquerda", "M3 gira à direita", "Q1 ligado"] {
        assert_eq!(heard.matches(said).count(), 1, "{said}: {heard}");
    }
}

/// O leitor de tela diz a posição dos motores de passo (CA-76 e CA-77).
#[test]
fn ca_76_ca_77_stepper_positions_should_be_spoken() {
    let mut screen = Screen::steppers();
    screen.press("Simular");
    let bipolar = about(&screen, "M1, Motor de passo bipolar");
    assert!(bipolar.starts_with("parado, Posição: 0 meios-passos"), "{bipolar}");
    let unipolar = about(&screen, "M2, Motor de passo unipolar");
    assert!(unipolar.starts_with("parado, Posição: 0 meios-passos"), "{unipolar}");
}

/// O leitor de tela diz a velocidade e o sentido dos motores (CA-73 a CA-75).
#[test]
fn ca_73_ca_74_ca_75_speeds_should_be_spoken() {
    let mut screen = Screen::speeds();
    screen.press("Simular");
    let first = about(&screen, "M1, Motor de duas velocidades");
    assert!(first.starts_with("gira à direita, baixa velocidade"), "{first}");
    assert!(about(&screen, "M2, Motor Dahlander").starts_with("gira à direita, alta velocidade"));
    let rotor = about(&screen, "M3, Motor de rotor bobinado");
    assert!(rotor.starts_with("gira à direita, alta velocidade"), "{rotor}");
    assert!(about(&screen, "M4, Motor trifásico como monofásico").starts_with("gira à direita"));
}

/// O leitor de tela diz disparado, com corrente e emitindo (CA-55 e CA-56).
#[test]
fn ca_56_tripped_breaker_and_new_loads_should_be_spoken() {
    let mut screen = circuit_with("protection.mcb.i");
    screen.press("Simular");
    let breaker = screen.symbol("S1");
    screen.click(breaker);
    assert!(about(&screen, "S1, Disjuntor").starts_with("ligado. "));
    screen.button(breaker, true, Modifiers::SHIFT);
    screen.button(breaker, false, Modifiers::SHIFT);
    assert!(about(&screen, "S1, Disjuntor").starts_with("disparado. "));
    drop(screen);

    let mut screen = single_poles();
    // O polo avulso tem um terminal só.
    assert_eq!(about(&screen, "P1.+"), "ligado a S1.1");
    assert!(node_names(&screen).iter().all(|name| !name.starts_with("P1.") || name == "P1.+"));
    screen.press("Simular");
    assert!(about(&screen, "R1, Resistor").starts_with("com corrente. "));
    assert!(about(&screen, "B1, Emissor fotoelétrico").starts_with("emitindo. "));
}

/// Com mais de um caminho, o leitor diz se o componente está acionado, e não se está fechado.
#[test]
fn ca_57_components_with_several_paths_should_be_spoken_as_actuated_or_at_rest() {
    let mut screen = changeover();
    screen.press("Simular");
    assert!(about(&screen, "S1, Botão comutado").starts_with("solto, em repouso. "));
    let button = screen.symbol("S1");
    screen.down(button);
    assert!(about(&screen, "S1, Botão comutado").starts_with("pressionado, acionado. "));
}

/// CA-58, parte do leitor de tela: a cor entra no nome do componente, e o condutor, no do fio.
#[test]
fn ca_58_color_and_conductor_should_be_spoken() {
    let mut screen = colored();
    let texts = screen.harness.state().texts();
    let lamp = texts.kind("lamp.pilot");
    node(&screen, &format!("H1, {lamp}"));
    node(&screen, &format!("H2, {lamp}, {}", texts.color_name("green")));
    node(&screen, &format!("H3, {lamp}, {}", texts.color_name("red")));

    // O cursor sobre um fio com tipo diz o tipo, e sobre um fio comum, só que é um fio.
    screen.focus_drawing();
    screen.key(Modifiers::NONE, Key::C);
    let found = screen.document().wires().values().find(|wire| wire.conductor.is_some()).unwrap();
    let line = crate::view::line(screen.document(), found);
    let kind = found.conductor.clone().unwrap();
    let (from, to) = (line[0], line[1]);
    let at = (from.0 + (to.0 - from.0).signum(), from.1 + (to.1 - from.1).signum());
    let (x, y) = screen.harness.state().canvas().cursor().unwrap();
    for _ in 0..(at.0 - x).abs() {
        let key = if at.0 < x { Key::ArrowLeft } else { Key::ArrowRight };
        screen.key(Modifiers::NONE, key);
    }
    for _ in 0..(at.1 - y).abs() {
        screen.key(Modifiers::NONE, if at.1 < y { Key::ArrowUp } else { Key::ArrowDown });
    }
    let wanted = format!("{}, {}", texts.a_wire(), texts.conductor_name(kind.as_str()));
    assert_eq!(focused(&screen), format!("Posição {}, {}: {wanted}", at.0, at.1));
}

#[test]
fn ca_59_overload_state_should_be_spoken() {
    let mut screen = Screen::overload();
    screen.press("Simular");
    let device = screen.symbol("Q1");
    let name = "Q1, Relé térmico";
    assert!(about(&screen, name).starts_with("em repouso. "));
    screen.button(device, true, Modifiers::SHIFT);
    screen.button(device, false, Modifiers::SHIFT);
    assert!(about(&screen, name).starts_with("disparado. "));
    screen.click(device);
    assert!(about(&screen, name).starts_with("em repouso. "));
}

fn node_names(screen: &Screen) -> Vec<String> {
    nodes(screen).into_iter().map(|node| node.name).collect()
}

/// Um contato fechado em repouso liga a lâmpada já no início.
#[test]
fn start_should_tell_what_is_already_on() {
    let mut screen = exercise();
    let contact = screen.symbol("C1");
    screen.click(contact);
    screen.key(Modifiers::NONE, Key::Delete);
    screen.press("Botão NA");
    let at = screen.at(16, 4);
    screen.click(at);
    screen.click(at);
    screen.open_named_choice("Contato");
    screen.press("NF, normalmente fechado");
    for (from, to) in [((8, 2), (16, 2)), ((16, 6), (16, 10))] {
        let (from, to) = (screen.at(from.0, from.1), screen.at(to.0, to.1));
        screen.drag(from, to);
    }
    screen.focus_drawing();
    assert_eq!(screen.hear(Modifiers::NONE, Key::F5), ["Simulação iniciada. H1 acesa"]);
}

/// A mesma recusa, pedida de novo, é falada de novo.
#[test]
fn ca_40_refusals_should_be_heard_every_time() {
    let mut screen = exercise();
    screen.focus_drawing();
    for _ in 0..2 {
        let heard = screen.hear(Modifiers::NONE, Key::F5);
        assert_eq!(heard, ["C1: Contato sem bobina. Escolha uma nas propriedades."]);
        assert_eq!(screen.listen(), [""; 0]);
    }
}

#[test]
fn ca_40_requests_behind_a_dialog_should_have_no_effect() {
    let mut screen = exercise();
    let before = screen.harness.state().canvas().terminal().cloned();
    screen.key(COMMAND, Key::W);
    let dialog = nodes(&screen).into_iter().find(|node| node.role == Role::Dialog);
    assert_eq!(dialog.unwrap().name, "Salvar as alterações?");
    for action in [Action::Click, Action::Focus] {
        screen.ask("H1.X1", action);
        assert_eq!(screen.harness.state().canvas().terminal().cloned(), before);
        assert_eq!(focused(&screen), "Salvar", "{action:?}");
    }
    screen.ask("Cancelar", Action::Click);
    screen.ask("H1.X1", Action::Focus);
    assert_eq!(focused(&screen), "H1.X1");
}

#[test]
fn panels_should_have_names() {
    let mut screen = Screen::seal();
    screen.press("Nenhuma pendência.");
    let panels: Vec<_> =
        nodes(&screen).into_iter().filter(|node| node.role == Role::Pane).collect();
    let mut names: Vec<_> = panels.iter().map(|panel| panel.name.as_str()).collect();
    names.sort_unstable();
    let expected = [
        "Abas de projeto",
        "Barra de estado",
        "Barra de título",
        "Faixa de comandos",
        "Histórico",
        "Linha de comando",
        "Menus",
    ];
    assert_eq!(names, expected);
    let window = screen.harness.root().accesskit_node().label();
    assert_eq!(window.as_deref(), Some("selo.aio — ArgIO"));
    screen.press("Arquivo");
    assert_eq!(node(&screen, "Sair").role, Role::Button);
}

#[test]
fn visible_news_should_be_heard() {
    let mut screen = Screen::seal();
    let hint = "Tab percorre o desenho. A insere, W traça um fio, C liga o cursor.";
    screen.key(Modifiers::NONE, Key::Tab);
    assert!(!node(&screen, hint).live, "sem ferramenta, a dica não interrompe a leitura");
    screen.key(Modifiers::NONE, Key::W);
    let live: Vec<_> = nodes(&screen).into_iter().filter(|node| node.live).collect();
    assert_eq!(live.len(), 1, "{live:?}");
    screen.harness.state_mut().notify(Texts::preferences_not_saved);
    screen.harness.run();
    assert!(nodes(&screen).iter().filter(|node| node.live).count() > 1);
}

#[test]
fn ca_40_assistant_request_should_be_heard() {
    let mut screen = Screen::seal();
    screen.welcome_assistants();
    let mut outside = Outside::named("claude-code", &screen, false);
    let mut heard = false;
    let _ = outside.call_while(&mut screen, "check", json!({}), |screen| {
        let asking = nodes(screen).into_iter().find(|node| node.live);
        if let Some(asking) = asking
            && !heard
        {
            assert!(asking.name.contains("claude-code"), "{asking:?}");
            heard = true;
            screen.harness.run_steps(8);
            screen.press("Recusar");
        }
    });
    assert!(heard);
}

#[test]
fn ca_40_descriptions_should_follow_the_language() {
    let mut screen = Screen::seal();
    screen.focus_drawing();
    screen.ask("Preferências", Action::Click);
    screen.press("Idioma");
    screen.press("English");
    assert!(about(&screen, "K1.1, Contact NO").starts_with("open. Coil: K1. 1: connected to G1.+"));
    assert_eq!(screen.hear(Modifiers::NONE, Key::F5), ["Simulation started"]);
}

/// Acionar o lugar sob o cursor equivale a `Enter`.
#[test]
fn reader_should_use_the_tool_at_the_cursor() {
    let mut screen = Screen::empty();
    screen.focus_drawing();
    screen.key(Modifiers::NONE, Key::C);
    let (x, y) = screen.harness.state().canvas().cursor().unwrap();
    screen.ask("Componentes", Action::Click);
    screen.ask("Lâmpada piloto", Action::Click);
    let here = format!("Posição {x}, {y}: vazio");
    assert_eq!(focused(&screen), here);
    screen.ask(&here, Action::Click);
    assert_eq!((screen.find("H1").at.x(), screen.find("H1").at.y()), (x, y));
    assert_eq!(focused(&screen), format!("Posição {x}, {y}: H1, Lâmpada piloto"));
}

/// Uma recusa que já não vale não pode ser encontrada por quem percorre a janela.
#[test]
fn old_news_should_not_be_found_after_a_change() {
    let mut screen = exercise();
    screen.focus_drawing();
    screen.key(Modifiers::NONE, Key::F5);
    assert!(notice(&screen).is_some());
    let contact = screen.symbol("C1");
    screen.click(contact);
    screen.key(Modifiers::NONE, Key::Delete);
    assert_eq!(notice(&screen), None);
}

/// Sem um leitor de tela, o desenho não é descrito nem comparado com o quadro anterior.
#[test]
fn nothing_should_be_prepared_without_a_reader() {
    let mut screen = Screen::seal();
    assert!(screen.harness.state().canvas().is_described());
    let context = Context::default();
    let mut frame = || {
        let window = screen.harness.state_mut();
        let mut output = context.run_ui(RawInput::default(), |ui| {
            window.advance(ui.ctx());
            window.show(ui);
        });
        output.textures_delta.clear();
        let described = screen.harness.state().canvas().is_described();
        (output.platform_output.accesskit_update.is_some(), described)
    };
    assert_eq!(frame(), (false, false));
    context.enable_accesskit();
    assert_eq!(frame(), (true, true));
}

/// O que houve antes de o leitor ser ligado não é contado como novidade.
#[test]
fn reader_turned_on_later_should_not_hear_old_news() {
    let mut screen = exercise();
    let context = Context::default();
    let mut frame = |events: Vec<Event>| {
        let window = screen.harness.state_mut();
        let mut output = context.run_ui(RawInput { events, ..RawInput::default() }, |ui| {
            window.advance(ui.ctx());
            window.show(ui);
        });
        output.textures_delta.clear();
        let nodes = output.platform_output.accesskit_update.map(|update| update.nodes);
        let news = nodes.into_iter().flatten().filter(|(_, node)| node.live().is_some());
        news.filter_map(|(_, node)| node.value().map(str::to_owned)).collect::<Vec<_>>()
    };
    let start = Event::Key {
        key: Key::F5,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    assert_eq!(frame(vec![start.clone()]), [""; 0]);
    context.enable_accesskit();
    assert_eq!(frame(vec![]), [""; 0]);
    assert_eq!(frame(vec![start]), ["C1: Contato sem bobina. Escolha uma nas propriedades."]);
}

#[test]
fn ca_42_manual_check_should_never_claim_success_without_a_channel() {
    let mut screen = Screen::seal();
    let version = screen.harness.state().project().version();
    let t = screen.harness.state().texts();
    screen.press(t.menu_help());
    screen.press(t.menu_update());
    assert!(screen.shows(t.never_checked()));
    if !argio_update::Updater::new(Some(screen.folder.clone())).configured() {
        assert!(nodes(&screen).iter().any(|n| n.name == t.no_channel() && n.live));
        assert!(!screen.shows(t.current_version()));
    }
    screen.press(t.weekly());
    screen.settle();
    screen.press(t.close());
    assert_eq!(version, screen.harness.state().project().version());
    assert!(argio_update::Updater::new(Some(screen.folder.clone())).weekly());
    assert!(!screen.pending());
}
