//! Os três idiomas da interface (ADR-007).

use super::assistant::Outside;
use super::*;
use crate::i18n::{Language, Texts};
use eframe::egui::{MouseWheelSource, MouseWheelUnit, Order, Rect, TouchPhase, vec2};
use std::collections::BTreeSet;

/// Troca o idioma pelo menu, com o mouse.
fn choose(screen: &mut Screen, option: &str) {
    let texts = screen.harness.state().texts();
    for step in [texts.menu_preferences(), texts.menu_language(), option] {
        screen.press(step);
    }
    screen.settle();
}

/// Letras e siglas da norma que fazem parte do desenho de um símbolo. Não se traduzem.
const SYMBOL_LETTERS: [&str; 16] = [
    "E", "R", "M", "N", "NPN", "PNP", "IΔ", "I>", "1~", "3~", "D/YY", "2v", "K", "CONT", "I", "II",
];

/// Se o texto é parte do desenho de um símbolo na lista de componentes, e não um texto da janela.
fn is_symbol_letter(text: &str, place: Rect) -> bool {
    const SMALLEST_WINDOW_TEXT: f32 = 10.0;
    let is_terminal = || {
        let mut roles = argio_app::model::definitions().iter().map(|definition| definition.role);
        roles.any(|role| role.pins().any(|pin| pin.name == text))
    };
    place.height() < SMALLEST_WINDOW_TEXT && (SYMBOL_LETTERS.contains(&text) || is_terminal())
}

/// Tudo o que está escrito na tela, com o lugar de cada linha e o limite de onde ela aparece.
pub(super) fn written_texts(screen: &Screen) -> Vec<(String, Rect, Rect)> {
    fn visit(shape: &Shape, clip: Rect, found: &mut Vec<(String, Rect, Rect)>) {
        if let Shape::Vec(shapes) = shape {
            shapes.iter().for_each(|shape| visit(shape, clip, found));
        }
        let Shape::Text(text) = shape else { return };
        for row in &text.galley.rows {
            // Na barra de estado, a primeira linha de um texto começa depois do anterior.
            let (Some(first), Some(last)) = (row.glyphs.first(), row.glyphs.last()) else {
                continue;
            };
            let mut place = row.rect();
            place.max.x = place.min.x + last.max_x();
            place.min.x += first.pos.x;
            let place = place.translate(text.pos.to_vec2());
            found.push((text.galley.text().to_owned(), place, clip));
        }
    }
    let mut found = vec![];
    for clipped in &screen.harness.output().shapes {
        visit(&clipped.shape, clipped.clip_rect, &mut found);
    }
    found
}

/// Nenhum texto fora da área de desenho pode sair cortado nem por cima de outro. Um que passe do
/// limite de baixo precisa aparecer com a roda do mouse.
fn assert_readable(screen: &mut Screen, context: &str) {
    let canvas = screen.harness.state().canvas().area();
    let window = screen.harness.ctx.content_rect();
    let mut texts = written_texts(screen);
    texts.retain(|(text, place, clip)| {
        !canvas.expand(1.0).contains_rect(*clip) && !is_symbol_letter(text, *place)
    });
    assert!(texts.len() > 10, "{context}");
    let floating = screen.harness.ctx.memory(|memory| {
        memory.areas().visible_layer_ids().iter().any(|layer| layer.order != Order::Background)
    });
    let mut swept: Vec<(Rect, BTreeSet<String>)> = vec![];
    for (index, (text, place, clip)) in texts.iter().enumerate() {
        let limit = clip.intersect(window).expand(1.0);
        let inside = place.left() >= limit.left() && place.right() <= limit.right();
        if place.bottom() > limit.bottom() && inside && !clip.contains_rect(window) {
            // Atrás de um diálogo ou menu, a rolagem espera.
            if floating {
                continue;
            }
            if !swept.iter().any(|(area, _)| area == clip) {
                let seen = sweep(screen, *clip, limit);
                swept.push((*clip, seen));
            }
            let seen = swept.iter().any(|(area, seen)| area == clip && seen.contains(text));
            assert!(seen, "{context}: “{text}” inalcançável: {place:?} em {limit:?}");
            continue;
        }
        assert!(limit.contains_rect(*place), "{context}: “{text}” cortado: {place:?} em {limit:?}");
        if floating {
            continue;
        }
        for (other, over, _) in &texts[..index] {
            let shared = place.intersect(*over);
            assert!(
                !shared.is_positive() || shared.width() < 1.0 || shared.height() < 1.0,
                "{context}: “{text}” por cima de “{other}”"
            );
        }
    }
}

/// Os textos que aparecem inteiros ao rolar uma área do começo ao fim. Em passos, porque o meio de uma
/// lista longa não aparece em nenhum dos extremos.
fn sweep(screen: &mut Screen, area: Rect, limit: Rect) -> BTreeSet<String> {
    let step = (area.height() / 2.0).clamp(20.0, 120.0);
    let mut seen = BTreeSet::new();
    let mut before = vec![];
    loop {
        let now = written_texts(screen);
        let whole = now.iter().filter(|(_, place, _)| limit.contains_rect(*place));
        seen.extend(whole.map(|(text, ..)| text.clone()));
        if now == before {
            break;
        }
        before = now;
        scroll(screen, area.center(), -step);
    }
    scroll(screen, area.center(), 20_000.0);
    seen
}

fn scroll(screen: &mut Screen, at: Pos2, amount: f32) {
    screen.harness.event(Event::PointerMoved(at));
    screen.harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, amount),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    // A rolagem é animada.
    screen.harness.run_steps(12);
}

#[test]
fn ca_14_language_should_follow_the_system_until_one_is_chosen() {
    let mut screen = Screen::empty();
    let folder = screen.folder.clone();
    let start = |system| window_in(system, &folder, TestDisk::default());
    for (system, word) in [
        (Some("pt-PT"), "Arquivo"),
        (Some("es-MX"), "Archivo"),
        (Some("en-US"), "File"),
        (Some("fr-FR"), "File"),
        (None, "File"),
    ] {
        // O primeiro quadro já sai no idioma certo.
        assert!(start(system).query_by_label(word).is_some(), "{system:?}");
    }

    screen.harness = start(Some("fr-FR"));
    choose_with_keys(&mut screen, "Español");
    assert!(screen.shows("Archivo") && !screen.shows("File"));
    screen.harness = start(Some("fr-FR"));
    assert!(screen.shows("Archivo"), "a escolha vale na próxima abertura");
    choose_with_keys(&mut screen, "Seguir el sistema");
    assert!(screen.shows("File"));
    screen.harness = start(Some("pt-PT"));
    assert!(screen.shows("Arquivo"), "sem escolha, muda com o sistema");
}

#[test]
fn choice_that_could_not_be_saved_should_still_apply_and_be_reported() {
    let mut screen = Screen::empty();
    // Uma pasta no lugar do arquivo impede a leitura e a gravação.
    fs::create_dir(screen.path(PREFERENCES)).unwrap();
    choose(&mut screen, "English");
    assert!(screen.shows("File"));
    assert!(screen.shows("The choice was not saved and only applies to this session."));
}

/// Troca o idioma sem o mouse: `F6` até os menus, `Tab` até o menu, `Enter` para abrir, `Tab` até a opção.
fn choose_with_keys(screen: &mut Screen, option: &str) {
    let texts = screen.harness.state().texts();
    for _ in 0..8 {
        if screen.harness.get_by_label(texts.menu_file()).is_focused() {
            break;
        }
        screen.key(Modifiers::NONE, Key::F6);
    }
    for step in [texts.menu_preferences(), texts.menu_language(), option] {
        let focused =
            |screen: &Screen| screen.harness.get_all_by_label(step).any(|node| node.is_focused());
        for _ in 0..60 {
            if focused(screen) {
                break;
            }
            screen.key(Modifiers::NONE, Key::Tab);
        }
        assert!(focused(screen), "{step}");
        screen.key(Modifiers::NONE, Key::Enter);
    }
    screen.settle();
}

#[test]
fn ca_15_language_change_should_not_touch_the_simulation() {
    let mut screen = Screen::seal();
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::ArrowDown);
    screen.key(COMMAND, Key::Z);
    let before = screen.document().clone();
    let version = screen.harness.state().project().version();
    let selection = screen.harness.state().canvas().selection.clone();
    assert_eq!(selection.components.len(), 1);
    screen.press("Simular");
    let (start, stop) = (screen.symbol("S1"), screen.symbol("S0"));
    screen.click(start);
    for (language, lit) in [("English", "lit"), ("Español", "encendida"), ("English", "lit")] {
        choose(&mut screen, language);
        assert_eq!(screen.active(), labels(&["H1", "K1"]));
        assert!(written(&screen, lit) && !written(&screen, "acesa"));
    }
    screen.click(stop);
    assert_eq!(screen.active(), labels(&[]));
    screen.press("Stop");
    let window = screen.harness.state();
    assert_eq!(window.document(), &before);
    assert_eq!(window.project().version(), version);
    assert_eq!(window.canvas().selection, selection);
    let editor = window.project().editor();
    assert!(!screen.pending() && !editor.can_undo() && editor.can_redo());
    assert_eq!(fs::read_to_string(screen.path("selo.aio")).unwrap(), SEAL);
}

#[test]
fn ca_16_visible_diagnosis_should_change_language_at_200_percent() {
    let mut screen = Screen::seal();
    screen.harness.set_pixels_per_point(2.0).set_size(MINIMUM);
    screen.harness.run();
    screen.press("Ver tudo");
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::Delete);
    screen.key(Modifiers::NONE, Key::F5);
    let said = [
        ("Português (Brasil)", "Contato sem bobina. Escolha uma nas propriedades."),
        ("Español", "Contacto sin bobina. Elija una en las propiedades."),
        ("English", "Contact without a coil. Choose one in the properties."),
    ];
    let shown = |screen: &Screen, text: &str| {
        // O nome acessível e o que está escrito são conferidos separadamente.
        ["K1.1", "K1.2"].map(|contact| {
            let line = format!("{contact}: {text}");
            assert_eq!(written(screen, &line), screen.harness.query_by_label(&line).is_some());
            written(screen, &line)
        })
    };
    for (language, text) in said {
        choose(&mut screen, language);
        for (_, other) in said {
            assert_eq!(shown(&screen, other), [other == text; 2], "{language}: {other}");
        }
        assert!(framed(&screen, "K1.1") && framed(&screen, "K1.2") && !framed(&screen, "S1"));
        assert_readable(&mut screen, language);
    }

    choose(&mut screen, "Español");
    let window = screen.harness.state_mut();
    window.speak(|texts| texts.without("problem.unlinked_contact"));
    screen.harness.run();
    assert_eq!(shown(&screen, said[2].1), [true; 2]);
    assert!(screen.shows("Archivo") && screen.shows("Propiedades"), "só a mensagem que falta muda");
    assert!(!screen.shows("unlinked_contact"));
}

/// A menor janela permitida.
const MINIMUM: Vec2 = vec2(720.0, 480.0);

/// Mostra as telas principais e chama `look` em cada uma.
pub(super) fn tour(
    language: Language,
    size: Vec2,
    scale: f32,
    mut look: impl FnMut(&mut Screen, &str),
) {
    let mut screen = Screen::empty();
    choose(&mut screen, language.name());
    screen.harness.set_pixels_per_point(scale).set_size(size);
    screen.harness.run();
    let texts = screen.harness.state().texts();
    look(&mut screen, "vazia");
    screen.press(texts.menu_help());
    look(&mut screen, "ajuda");
    screen.press(texts.about());
    look(&mut screen, "sobre");
    screen.press(texts.check_update());
    look(&mut screen, "atualizações");
    screen.press(texts.close());
    for menu in [texts.menu_file(), texts.menu_edit(), texts.menu_assistant()] {
        screen.press(menu);
        look(&mut screen, menu);
        screen.key(Modifiers::NONE, Key::Escape);
    }
    screen.press(texts.menu_preferences());
    screen.press(texts.menu_language());
    look(&mut screen, "idiomas");
    screen.key(Modifiers::NONE, Key::Escape);
    screen.key(Modifiers::NONE, Key::Escape);
    screen.press(texts.menu_preferences());
    screen.press(texts.menu_layers());
    look(&mut screen, "camadas");
    screen.key(Modifiers::NONE, Key::Escape);
    screen.key(Modifiers::NONE, Key::Escape);

    let seal = screen.path("selo.aio");
    fs::write(&seal, SEAL).unwrap();
    screen.open(seal.clone());
    screen.press(texts.menu_file());
    screen.press(texts.sheet_data());
    look(&mut screen, "carimbo");
    screen.key(Modifiers::NONE, Key::Escape);
    for tool in [texts.kind("lamp.pilot"), texts.wire(), texts.junction()] {
        screen.press(tool);
        look(&mut screen, tool);
        screen.press(tool);
    }
    for section in [
        texts.section_protection(),
        texts.section_switching(),
        texts.section_components(),
        texts.section_sensors(),
        texts.section_options(),
        texts.section_supply(),
    ] {
        screen.press(section);
        look(&mut screen, section);
    }
    screen.press(texts.library());
    look(&mut screen, "biblioteca");
    screen.search("NPN");
    look(&mut screen, "procura");
    screen.search("?");
    look(&mut screen, "procura vazia");
    screen.press(texts.properties());
    let contact = screen.symbol("K1.1");
    screen.click(contact);
    look(&mut screen, "contato");
    screen.press(texts.simulate());
    look(&mut screen, "simulação");
    let start = screen.symbol("S1");
    screen.click(start);
    look(&mut screen, "simulação ligada");
    screen.press(texts.stop());

    screen.key(COMMAND, Key::P);
    screen.settle();
    look(&mut screen, "impressão");

    // Na menor janela, o dock pode cobrir o que antes estava à vista.
    screen.press(texts.show_all());
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::Delete);
    screen.key(Modifiers::NONE, Key::F5);
    look(&mut screen, "pendências");
    screen.key(COMMAND, Key::W);
    look(&mut screen, "não salvas");
    screen.press(texts.cancel());
    fs::write(&seal, "{}").unwrap();
    screen.key(COMMAND, Key::S);
    screen.settle();
    look(&mut screen, "substituir");
    screen.press(texts.replace());
    screen.settle();
    look(&mut screen, "salvo");
    let damaged = screen.path("danificado.aio");
    fs::write(&damaged, "{").unwrap();
    screen.open(damaged);
    look(&mut screen, "falha");
    screen.press(texts.close());

    screen.key(COMMAND, Key::Z);
    screen.harness.state_mut().pass(COPY_INTERVAL);
    screen.settle();
    let other = screen.path("outra");
    fs::create_dir(&other).unwrap();
    screen.harness = window(&other, TestDisk::default());
    screen.harness = window(&screen.folder, TestDisk::default());
    screen.harness.set_pixels_per_point(scale).set_size(size);
    screen.harness.run();
    look(&mut screen, "recuperação");
}

#[test]
fn whole_drawing_should_include_the_texts_beside_the_symbols() {
    let mut screen = Screen::seal();
    let coil = screen.symbol("K1");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::Delete);
    for language in Language::ALL {
        choose(&mut screen, language.name());
        screen.press(screen.harness.state().texts().show_all());
        let area = screen.harness.state().canvas().area();
        let visible = screen.harness.state().canvas().visible();
        let mut texts = written_texts(&screen);
        texts.retain(|(_, _, clip)| area.expand(1.0).contains_rect(*clip));
        // O dock também escreve ali.
        texts.retain(|(_, place, _)| place.bottom() <= visible.bottom());
        assert!(texts.len() > 7);
        for (text, place, _) in texts {
            // A folga é para a fonte do sistema, que pode ser mais larga do que a dos testes.
            assert!(visible.shrink(20.0).contains_rect(place), "{}: “{text}”", language.name());
        }
    }
}

/// Os avisos mais longos da barra de estado, junto da dica mais longa, e o assistente com o maior
/// nome aceito.
#[test]
fn notices_should_fit_in_every_language() {
    for language in Language::ALL {
        let mut screen = Screen::seal();
        choose(&mut screen, language.name());
        screen.harness.set_size(MINIMUM);
        let texts = screen.harness.state().texts();
        screen.press(texts.kind("lamp.pilot"));
        for (index, notice) in NOTICES.into_iter().enumerate() {
            screen.harness.state_mut().notify(notice);
            screen.harness.run();
            assert!(screen.shows(notice(texts)));
            assert_readable(&mut screen, &format!("{} aviso {index}", language.name()));
        }

        screen.welcome_assistants();
        let name = "ASSISTENTE COM O MAIOR NOME POSSÍVEL WWW";
        assert_eq!(name.chars().count(), 40);
        let mut outside = Outside::named(name, &screen, true);
        let mut allowed = false;
        let answer = outside.call_while(&mut screen, "check", json!({}), |screen| {
            if !allowed && screen.shows(texts.permission_warning()) {
                screen.harness.run_steps(8);
                assert_readable(screen, &format!("{} permissão", language.name()));
                screen.press(texts.allow());
                allowed = true;
            }
        });
        assert!(answer.is_ok() && allowed, "{answer:?}");
        assert!(screen.shows(&texts.assistant_connected(name)));
        assert_readable(&mut screen, &format!("{} conectado", language.name()));
        assert!(screen.harness.query_by_label(texts.disconnect()).is_some());
    }
}

const NOTICES: [fn(Texts) -> &'static str; 5] = [
    Texts::saved_unconfirmed,
    Texts::open_cancelled,
    Texts::no_recovery,
    Texts::preferences_not_saved,
    Texts::assistant_changed,
];

fn texts_should_fit(language: Language) {
    for (size, scale) in [(vec2(1100.0, 720.0), 1.0), (MINIMUM, 1.0), (MINIMUM, 2.0)] {
        tour(language, size, scale, |screen, place| {
            assert_readable(screen, &format!("{} {size} {scale}x {place}", language.name()));
        });
    }
}

#[test]
fn texts_should_fit_in_portuguese() {
    texts_should_fit(Language::Portuguese);
}

#[test]
fn texts_should_fit_in_spanish() {
    texts_should_fit(Language::Spanish);
}

#[test]
fn texts_should_fit_in_english() {
    texts_should_fit(Language::English);
}

/// Textos entre aspas de um arquivo Rust, com o código que vem antes de cada um.
fn literals(source: &str) -> Vec<(String, String)> {
    let mut found = vec![];
    let mut before = String::new();
    let mut rest = source.replace("'\"'", "' '").chars().collect::<Vec<_>>().into_iter().peekable();
    while let Some(next) = rest.next() {
        if next == '/' && rest.peek() == Some(&'/') {
            rest.by_ref().find(|c| *c == '\n');
        } else if next == '"' {
            let mut text = String::new();
            while let Some(c) = rest.next().filter(|c| *c != '"') {
                text.push(c);
                if c == '\\' {
                    text.extend(rest.next());
                }
            }
            found.push((before.trim_end().to_owned(), text));
        } else {
            before.push(next);
        }
    }
    found
}

/// Textos que a pessoa veria sem passar pelo catálogo.
/// Se o texto é um começo de chave do catálogo, como `cable.`, que escolhe os tipos de um grupo.
fn is_key_start(text: &str) -> bool {
    let mut definitions = argio_app::model::definitions().iter();
    definitions.any(|definition| text.contains('.') && definition.key.starts_with(text))
}

fn untranslated(source: &str) -> Vec<String> {
    let internal = |before: &str| {
        let identifiers = ["Id::unique(", "reason =", "windows_subsystem =", "include_bytes!("];
        let panels = ["top", "bottom", "left", "right"].map(|side| format!("Panel::{side}("));
        // As mensagens para o assistente são em inglês e vêm depois do código.
        let call = before.rsplit('(').next().unwrap_or_default().trim();
        identifiers.iter().any(|end| before.ends_with(end))
            || panels.iter().any(|end| before.ends_with(end))
            || before.ends_with(".id_salt(")
            || (call.starts_with("Code::") && call.ends_with(','))
    };
    // Identificadores do catálogo usados para agrupar e desenhar amostras da faixa.
    let names = [
        "argio",
        "recuperacao",
        "component",
        "X",
        "terminal_block",
        "cable",
        "connector",
        "source",
        "supply",
        "protection",
        "button",
        "contact",
        "contactor",
        "detector",
        "switch",
        "terminal_block.round.2",
        "source.dc2",
        "contact.aux.no",
        "coil.relay",
        "dark",
        "light",
        "system",
        "WH",
        "BU",
        "N1",
        "contactor.",
        "protection.motor_breaker.",
        // O nome do formato, igual nos três idiomas, e o que abre um arquivo em cada sistema.
        "PDF",
        "pdf",
        "impressao.pdf",
        "SystemRoot",
        "explorer.exe",
        "macos",
        "/usr/bin/open",
        "/usr/bin/xdg-open",
    ];
    let outside = |text: &str| {
        let parts = text.split('{').map(|part| part.split_once('}').map_or(part, |(_, rest)| rest));
        parts.collect::<String>().replace("ArgIO", "")
    };
    let mut found = literals(source);
    found.retain(|(before, text)| {
        !internal(before)
            && !names.contains(&text.as_str())
            && !SYMBOL_LETTERS.contains(&text.as_str())
            && !is_key_start(text)
            && !argio_app::model::definitions().iter().any(|definition| definition.key == text)
            && outside(text).contains(char::is_alphabetic)
    });
    found.into_iter().map(|(_, text)| text).collect()
}

#[test]
fn every_visible_text_should_come_from_the_catalog() {
    for bad in
        ["ui.label(\"Salvar\")", "format!(\"{name}: erro\")", "f(Code::A); g(\"Olá \\\" b\")"]
    {
        assert_eq!(untranslated(bad).len(), 1, "{bad}");
    }
    let good =
        "Id::unique(\"a b\") // \"nota\"\nProblem::new(Code::A, \"text\"); format!(\"{a}: {b}\")";
    assert_eq!(untranslated(good), [""; 0]);

    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut read = 0;
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            if path.is_dir() && name != "tests" {
                folders.push(path);
            } else if ["pdf.rs", "font.rs"].contains(&name) {
                // Só tem a sintaxe do arquivo: as palavras da folha chegam prontas da janela.
            } else if name.ends_with(".rs") && name != "tests.rs" && name != "i18n.rs" {
                let found = untranslated(&fs::read_to_string(&path).unwrap());
                assert!(found.is_empty(), "{}: {found:?}", path.display());
                read += 1;
            }
        }
    }
    assert!(read >= 6, "{read}");
}

#[test]
fn ca_83_wide_electrical_ribbon_should_be_readable_in_each_language() {
    for language in Language::ALL {
        let mut screen = Screen::seal();
        choose(&mut screen, language.name());
        screen.harness.set_size(vec2(1222.0, 800.0));
        screen.harness.run();
        let texts = screen.harness.state().texts();
        for (section, key) in [
            (texts.section_supply(), "source.battery"),
            (texts.section_protection(), "protection.mcb.i"),
            (texts.section_switching(), "contact.aux.no"),
            (texts.section_components(), "coil.relay"),
            (texts.section_sensors(), "detector.inductive.2w.no"),
        ] {
            screen.press(section);
            assert!(screen.shows(texts.kind(key)), "{section}: {key}");
            assert_readable(&mut screen, &format!("{} {section}", language.name()));
        }
        // Todas as opções à vista, com a edição e com a simulação.
        screen.harness.set_size(vec2(1720.0, 900.0));
        screen.press(texts.section_options());
        assert_readable(&mut screen, &format!("{} opções", language.name()));
        screen.press(texts.simulate());
        assert_readable(&mut screen, &format!("{} opções na simulação", language.name()));
    }
}
