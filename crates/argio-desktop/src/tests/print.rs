//! Exportar e imprimir a folha (RF-50, ADR-036).

use super::*;
use std::collections::BTreeMap;

/// O arquivo como texto, com um caractere de um byte no lugar de cada byte, para procurar pela
/// posição.
fn read_pdf(path: &Path) -> String {
    let plain = |byte: u8| if byte.is_ascii() { char::from(byte) } else { '?' };
    let file: String = fs::read(path).unwrap().into_iter().map(plain).collect();
    assert!(file.starts_with("%PDF-1.7\n") && file.ends_with("%%EOF\n"));
    // Um leitor acha cada parte pela posição que a tabela dá.
    let start: usize =
        file.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
    let table = file[start..].strip_prefix("xref\n").unwrap();
    for (index, line) in table.lines().skip(2).take_while(|line| line.ends_with("n ")).enumerate() {
        let place: usize = line[..10].parse().unwrap();
        assert!(file[place..].starts_with(&format!("{} 0 obj\n", index + 1)), "{line}");
    }
    file
}

/// Os textos da folha, na ordem em que foram escritos.
fn written(file: &str) -> Vec<String> {
    let letters: BTreeMap<&str, char> = file
        .lines()
        .filter_map(|line| line.strip_prefix('<')?.strip_suffix('>')?.split_once("> <"))
        .filter(|(glyph, letter)| glyph.len() == 4 && letter.len() == 4)
        .map(|(glyph, letter)| {
            let code = u32::from_str_radix(letter, 16).unwrap();
            (glyph, char::from_u32(code).unwrap())
        })
        .collect();
    let lines = file.lines().filter_map(|line| line.strip_suffix("> Tj ET")?.rsplit_once('<'));
    let word = |(_, codes): (&str, &str)| {
        (0..codes.len()).step_by(4).map(|at| letters[&codes[at..at + 4]]).collect()
    };
    lines.map(word).collect()
}

fn paper(file: &str) -> &str {
    file.split("/MediaBox [0 0 ").nth(1).unwrap().split(']').next().unwrap()
}

fn export(screen: &mut Screen, name: &str) -> PathBuf {
    let texts = screen.harness.state().texts();
    screen.press(texts.menu_file());
    screen.press(texts.export_pdf());
    let ask = screen.harness.state_mut().next_ask().unwrap();
    let path = screen.path(name);
    screen.harness.state_mut().picked(&ask, Some(path.clone()));
    screen.settle();
    path
}

#[test]
fn ca_91_sheet_should_have_the_whole_drawing_and_leave_the_project_as_it_was() {
    let mut screen = Screen::seal();
    let before = screen.document().clone();
    let path = export(&mut screen, "folha.pdf");
    assert!(screen.shows("PDF exportado."));
    let file = read_pdf(&path);
    let words = written(&file);
    for component in before.components().values() {
        assert!(words.iter().any(|word| word == component.label.as_str()), "{words:?}");
    }
    for fixed in ["selo", "A4", &format!("ArgIO {}", argio_app::VERSION)] {
        assert!(words.iter().any(|word| word == fixed), "{fixed}: {words:?}");
    }
    assert_eq!(paper(&file), "841.89 595.28");
    assert_eq!((screen.document(), screen.pending()), (&before, false));

    // A simulação, a seleção e a escala da janela não mudam a folha.
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::F5);
    let again = export(&mut screen, "folha 2.pdf");
    assert_eq!(fs::read(again).unwrap(), fs::read(path).unwrap());
}

#[test]
fn ca_91_sheet_should_follow_the_hidden_layers_and_say_so() {
    let mut screen = Screen::seal();
    let whole = written(&read_pdf(&export(&mut screen, "inteira.pdf")));
    assert!(!whole.iter().any(|word| word.starts_with("Camadas ocultas")), "{whole:?}");
    let texts = screen.harness.state().texts();
    for layer in crate::layers::Layers::all() {
        screen.harness.state_mut().hide(layer);
    }
    screen.harness.run();
    let file = read_pdf(&export(&mut screen, "parcial.pdf"));
    let hidden = texts.layers_hidden(&crate::layers::Layers::all().len().to_string());
    assert!(written(&file).contains(&hidden));
}

#[test]
fn ca_91_a_large_drawing_should_use_a_larger_sheet_and_a_long_name_should_fit() {
    let mut screen = Screen::empty();
    let far = json!([
        { "op": "insert", "type": "lamp.pilot", "label": "10 kΩ ação", "at": [0, 0] },
        { "op": "insert", "type": "lamp.pilot", "label": "H2", "at": [150, 40] },
    ]);
    let name = format!("{}.aio", "QUADRO DE COMANDO ".repeat(13));
    let path = screen.path(&name);
    let mut desk = Desk::new(&screen.folder, true).unwrap();
    let version = desk.call("describe", json!({})).unwrap()["version"].clone();
    desk.call("edit", json!({ "version": version, "operations": far })).unwrap();
    desk.call("save", json!({ "path": name })).unwrap();
    screen.open(path);
    let file = read_pdf(&export(&mut screen, "grande.pdf"));
    assert_eq!(paper(&file), "1190.55 841.89");
    let words = written(&file);
    assert!(words.iter().any(|word| word == "10 kΩ ação"), "{words:?}");
    assert!(
        words.iter().any(|word| word.starts_with("QUADRO") && word.ends_with('…')),
        "{words:?}"
    );
}

#[test]
fn ca_91_print_should_hand_the_sheet_to_the_system_with_the_keyboard() {
    let mut screen = Screen::empty();
    screen.key(COMMAND, Key::P);
    assert!(screen.shows("Não há desenho para imprimir."));
    assert_eq!(screen.harness.state_mut().next_print(), None);

    let path = screen.path("selo.aio");
    fs::write(&path, SEAL).unwrap();
    screen.open(path);
    screen.key(COMMAND, Key::P);
    screen.settle();
    let sheet = screen.harness.state_mut().next_print().unwrap();
    assert_eq!(sheet, screen.path("impressao.pdf"));
    assert!(written(&read_pdf(&sheet)).contains(&"K1".to_owned()));
    assert_eq!(screen.harness.state_mut().next_print(), None);
    screen.harness.state_mut().print_failed();
    screen.harness.run();
    assert!(screen.shows("O leitor de PDF não abriu."));
}

#[test]
fn ca_91_an_unconfirmed_file_should_not_be_replaced_and_giving_up_should_do_nothing() {
    let mut screen = Screen::seal();
    let taken = screen.path("folha.pdf");
    fs::write(&taken, "de outra pessoa").unwrap();
    // O sistema só perguntou pelo nome sem extensão.
    export(&mut screen, "folha");
    assert_eq!(fs::read_to_string(&taken).unwrap(), "de outra pessoa");
    let texts = screen.harness.state().texts();
    assert!(!screen.shows(texts.exported()));
    screen.press(texts.close());

    screen.press(texts.menu_file());
    screen.press(texts.export_pdf());
    let ask = screen.harness.state_mut().next_ask().unwrap();
    assert_eq!(ask, Ask::Export("selo.pdf".to_owned()));
    screen.harness.state_mut().picked(&ask, None);
    screen.settle();
    assert_eq!(fs::read_to_string(&taken).unwrap(), "de outra pessoa");
    // Nem o desenho pedido antes continua à espera.
    let other = screen.path("outra.pdf");
    screen.harness.state_mut().picked(&ask, Some(other.clone()));
    screen.settle();
    assert!(!other.exists());
}

#[test]
fn ca_96_sheet_should_have_zones_and_the_title_block_typed_in_the_window() {
    let mut screen = Screen::seal();
    let texts = screen.harness.state().texts();
    screen.press(texts.menu_file());
    screen.press(texts.sheet_data());
    // O foco começa no título, e o teclado basta para preencher.
    for typed in ["Partida direta", "Oficina Alfa", "DE-001", "Ana", "Bruno", "Carla"] {
        screen.harness.event(eframe::egui::Event::Text(typed.to_owned()));
        screen.harness.run();
        screen.key(Modifiers::NONE, Key::Tab);
    }
    screen.press(texts.sheet_apply());
    assert!(screen.pending());

    let words = written(&read_pdf(&export(&mut screen, "carimbo.pdf")));
    let zones = ["A", "B", "C", "D", "E", "F", "G", "H", "1", "2", "3", "4", "5", "6"];
    let fields = [texts.sheet_field_responsible(), texts.sheet_field_designer()];
    let values = ["Partida direta", "Oficina Alfa", "DE-001", "Ana", "Bruno", "Carla"];
    for expected in zones.into_iter().chain(fields).chain(values) {
        assert!(words.iter().any(|word| word == expected), "{expected}: {words:?}");
    }

    // O carimbo é parte do projeto: desfazer o tira da folha.
    screen.key(Modifiers::COMMAND, Key::Z);
    let words = written(&read_pdf(&export(&mut screen, "sem.pdf")));
    assert!(!words.iter().any(|word| word == "Bruno"), "{words:?}");
}
