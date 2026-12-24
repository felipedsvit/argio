//! A aba de opções da faixa e as ferramentas dela (RF-51).

use super::*;
use argio_app::model::Rotation;
use eframe::egui::accesskit::{Role, Toggled};
use eframe::egui::vec2;

/// Uma janela larga, com todos os botões da aba à vista.
fn options(mut screen: Screen) -> Screen {
    screen.harness.set_size(vec2(1720.0, 900.0));
    screen.harness.run();
    screen.press(screen.harness.state().texts().section_options());
    screen
}

/// O botão da faixa com este nome: há outros com o mesmo texto em outros painéis, fora da altura
/// que ela ocupa abaixo das abas.
fn in_ribbon<'a>(screen: &'a Screen, name: &'a str) -> egui_kittest::Node<'a> {
    let tab = screen.harness.state().texts().section_options();
    let top = screen.harness.get_by_role_and_label(Role::Tab, tab).rect().bottom();
    let band = top..=top + 120.0;
    let mut found = screen.harness.query_all_by_role_and_label(Role::Button, name);
    let inside = found.find(|node| {
        let rect = node.rect();
        band.contains(&rect.top()) && band.contains(&rect.bottom())
    });
    inside.unwrap_or_else(|| panic!("{name}"))
}

fn click(screen: &mut Screen, name: &str) {
    assert!(is_enabled(screen, name), "{name}");
    in_ribbon(screen, name).click();
    screen.harness.run();
}

fn is_enabled(screen: &Screen, name: &str) -> bool {
    !in_ribbon(screen, name).accesskit_node().is_disabled()
}

fn is_on(screen: &Screen, name: &str) -> bool {
    let node = in_ribbon(screen, name);
    let node = node.accesskit_node();
    node.toggled() == Some(Toggled::True) || node.is_selected() == Some(true)
}

fn tool(screen: &Screen) -> Tool {
    screen.harness.state().canvas().tool.clone()
}

fn place(screen: &Screen, label: &str) -> (i32, i32) {
    let at = screen.find(label).at;
    (at.x(), at.y())
}

fn scale(screen: &Screen) -> f32 {
    screen.harness.state().canvas().magnification()
}

#[test]
fn ca_92_move_tool_should_take_the_part_from_one_point_to_another() {
    let mut screen = options(Screen::seal());
    let (x, y) = place(&screen, "H1");
    let from = screen.symbol("H1");
    click(&mut screen, "Mover");
    assert!(is_on(&screen, "Mover") && !is_on(&screen, "Selecionar"));
    assert!(screen.shows("Clique no ponto de partida. Sem seleção, clique no que vai mover."));

    // Dois cliques: o ponto de partida, que escolhe o componente, e o destino.
    screen.click(from);
    assert_eq!(tool(&screen), Tool::Move(Some((x, y))));
    assert!(screen.shows("Clique no destino. Esc cancela."));
    let to = screen.at(x + 6, y);
    screen.click(to);
    assert_eq!(place(&screen, "H1"), (x + 6, y));
    assert_eq!(tool(&screen), Tool::Select);

    // Uma etapa só no histórico, desfeita e refeita pela aba.
    click(&mut screen, "Desfazer");
    assert_eq!(place(&screen, "H1"), (x, y));
    assert!(!is_enabled(&screen, "Desfazer"));
    click(&mut screen, "Refazer");
    assert_eq!(place(&screen, "H1"), (x + 6, y));

    // Com o que já está selecionado, o ponto de partida pode ser qualquer um, e arrastar também vale.
    click(&mut screen, "Mover");
    let (from, to) = (screen.at(x + 10, y + 3), screen.at(x + 8, y + 3));
    screen.drag(from, to);
    assert_eq!(place(&screen, "H1"), (x + 4, y));
}

#[test]
fn ca_92_move_tool_should_be_cancelled_without_changing_anything() {
    let mut screen = options(Screen::seal());
    let before = screen.document().clone();
    let from = screen.symbol("H1");
    click(&mut screen, "Mover");
    screen.click(from);
    screen.key(Modifiers::NONE, Key::Escape);
    assert_eq!(tool(&screen), Tool::Select);
    // Em um lugar vazio e sem seleção, não há o que mover.
    screen.key(Modifiers::NONE, Key::Escape);
    click(&mut screen, "Mover");
    let empty = screen.harness.state().canvas().area().left_bottom() + vec2(90.0, -40.0);
    screen.click(empty);
    assert_eq!(tool(&screen), Tool::Move(None));
    // O botão ligado devolve a ferramenta.
    click(&mut screen, "Mover");
    assert_eq!(tool(&screen), Tool::Select);
    assert_eq!(*screen.document(), before);
}

#[test]
fn ca_92_zooms_should_only_change_the_view() {
    let mut screen = options(Screen::seal());
    let before = screen.document().clone();
    // A janela cresceu depois de abrir o desenho.
    click(&mut screen, "Enquadrar o desenho");
    let fitted = scale(&screen);
    click(&mut screen, "Ampliar");
    assert!((scale(&screen) / fitted - 1.25).abs() < 0.01);
    click(&mut screen, "Reduzir");
    assert!((scale(&screen) - fitted).abs() < 0.01);
    click(&mut screen, "Ampliar");
    let name = format!("Escala {:.0}%. Voltar a 100%", scale(&screen) * 100.0);
    click(&mut screen, &name);
    assert!((scale(&screen) - 1.0).abs() < 0.01);
    click(&mut screen, "Enquadrar o desenho");
    assert!((scale(&screen) - fitted).abs() < 0.01);

    // Dois cantos: a área escolhida fica no centro, maior.
    click(&mut screen, "Zoom em janela");
    let center = screen.symbol("K1");
    let corner = (center - vec2(60.0, 40.0), center + vec2(60.0, 40.0));
    screen.click(corner.0);
    assert!(matches!(tool(&screen), Tool::Zoom(Some(_))));
    screen.click(corner.1);
    assert_eq!(tool(&screen), Tool::Select);
    assert!(scale(&screen) > fitted * 1.5, "{} e {fitted}", scale(&screen));
    let middle = screen.harness.state().canvas().visible().center();
    assert!(screen.symbol("K1").distance(middle) < 3.0);
    click(&mut screen, "Enquadrar o desenho");

    // Arrastar dá no mesmo, e uma área sem tamanho não muda a escala.
    click(&mut screen, "Zoom em janela");
    screen.drag(corner.0, corner.1);
    assert!(scale(&screen) > fitted * 1.5);
    click(&mut screen, "Enquadrar o desenho");
    click(&mut screen, "Zoom em janela");
    screen.click(corner.0);
    screen.click(corner.0);
    assert!((scale(&screen) - fitted).abs() < 0.01);
    screen.key(Modifiers::NONE, Key::Escape);

    // A seleção.
    screen.key(Modifiers::NONE, Key::Escape);
    assert!(!is_enabled(&screen, "Zoom na seleção"));
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    click(&mut screen, "Zoom na seleção");
    assert!(scale(&screen) > fitted);
    assert!(middle.distance(screen.symbol("H1")) < 60.0);
    click(&mut screen, "Enquadrar o desenho");

    // Arrastar a vista leva o desenho junto e não seleciona nem move nada.
    click(&mut screen, "Mover a vista");
    let lamp = screen.symbol("H1");
    screen.drag(lamp, lamp + vec2(80.0, 30.0));
    assert!(screen.symbol("H1").distance(lamp + vec2(80.0, 30.0)) < 2.0);
    assert_eq!(tool(&screen), Tool::Pan);
    screen.key(Modifiers::NONE, Key::Escape);
    assert_eq!(tool(&screen), Tool::Select);
    assert_eq!(*screen.document(), before);
}

#[test]
fn ca_92_simulation_should_start_advance_and_stop_from_the_tab() {
    let mut screen = options(Screen::seal());
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    assert!(!is_enabled(&screen, "Avançar 1 s"));
    click(&mut screen, "Simular");
    assert!(screen.harness.state().is_running());
    assert!(is_on(&screen, "Parar"));
    for name in ["Selecionar", "Mover", "Girar", "Remover", "Desfazer", "Organizar a seleção"] {
        assert!(!is_enabled(&screen, name), "{name}");
    }
    for name in ["Retraçar os fios", "Mover a vista", "Zoom em janela"] {
        assert!(!is_enabled(&screen, name), "{name}");
    }
    // Ampliar e exibir continuam valendo.
    let before = scale(&screen);
    click(&mut screen, "Ampliar");
    assert!(scale(&screen) > before);
    click(&mut screen, "Mostrar grade");
    assert!(!is_on(&screen, "Mostrar grade"));
    click(&mut screen, "Avançar 1 s");
    click(&mut screen, "Parar");
    assert!(!screen.harness.state().is_running());
    assert!(is_enabled(&screen, "Mover"));
}

#[test]
fn ca_92_edit_show_and_sheet_buttons_should_do_what_they_say() {
    let mut screen = options(Screen::seal());
    screen.key(Modifiers::NONE, Key::Escape);
    assert!(!is_enabled(&screen, "Girar") && !is_enabled(&screen, "Remover"));
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    click(&mut screen, "Girar");
    assert_eq!(screen.find("H1").rotation, Rotation::R90);
    click(&mut screen, "Desfazer");
    click(&mut screen, "Remover");
    assert_eq!(screen.document().components().len(), 6);
    click(&mut screen, "Desfazer");
    assert_eq!(screen.document().components().len(), 7);
    click(&mut screen, "Organizar tudo");
    click(&mut screen, "Retraçar os fios");

    for name in ["Mostrar grade", "Números dos terminais", "Mostrar valores"] {
        let before = is_on(&screen, name);
        click(&mut screen, name);
        assert_ne!(is_on(&screen, name), before, "{name}");
        click(&mut screen, name);
        assert_eq!(is_on(&screen, name), before, "{name}");
    }
    click(&mut screen, "Camadas");
    let texts = screen.harness.state().texts();
    assert!(screen.harness.query_all_by_label(texts.layers_colors()).next().is_some());
    screen.key(Modifiers::NONE, Key::Escape);

    click(&mut screen, texts.export_pdf());
    assert!(screen.harness.state_mut().next_ask().is_some());
}

/// Sem desenho não há o que imprimir, mas a vista e a simulação respondem.
#[test]
fn empty_project_should_not_offer_the_sheet() {
    let screen = options(Screen::empty());
    let texts = screen.harness.state().texts();
    assert!(!is_enabled(&screen, texts.export_pdf()) && !is_enabled(&screen, texts.print()));
    assert!(is_enabled(&screen, texts.zoom_in()) && is_enabled(&screen, texts.move_tool()));
}

/// Só com o teclado: `M` põe a ferramenta na mão, e as setas escolhem o destino.
#[test]
fn ca_92_move_zoom_and_pan_should_work_from_the_keyboard() {
    let mut screen = options(Screen::seal());
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    let (x, y) = place(&screen, "H1");
    screen.key(Modifiers::NONE, Key::M);
    assert_eq!(tool(&screen), Tool::Move(None));
    screen.key(Modifiers::NONE, Key::Enter);
    assert!(matches!(tool(&screen), Tool::Move(Some(_))));
    for _ in 0..6 {
        screen.key(Modifiers::NONE, Key::ArrowRight);
    }
    // Até o `Enter`, só a prévia anda.
    assert_eq!(place(&screen, "H1"), (x, y));
    screen.key(Modifiers::NONE, Key::Enter);
    assert_eq!(place(&screen, "H1"), (x + 6, y));

    // O botão acionado por `Enter` leva o foco ao desenho.
    let before = scale(&screen);
    in_ribbon(&screen, "Zoom em janela").focus();
    screen.harness.run();
    screen.key(Modifiers::NONE, Key::Enter);
    assert_eq!(tool(&screen), Tool::Zoom(None));
    screen.key(Modifiers::NONE, Key::Enter);
    for key in [Key::ArrowRight, Key::ArrowDown] {
        for _ in 0..5 {
            screen.key(Modifiers::NONE, key);
        }
    }
    screen.key(Modifiers::NONE, Key::Enter);
    assert!(scale(&screen) > before);

    in_ribbon(&screen, "Mover a vista").focus();
    screen.harness.run();
    screen.key(Modifiers::NONE, Key::Enter);
    let at = screen.symbol("H1");
    screen.key(Modifiers::NONE, Key::ArrowRight);
    assert!(screen.symbol("H1").x < at.x);
    assert_eq!(place(&screen, "H1"), (x + 6, y));
}

/// Em uma janela pequena, cada grupo é um menu, e as ações são as mesmas.
#[test]
fn small_window_should_have_the_options_in_menus() {
    let mut screen = Screen::seal();
    screen.harness.set_size(vec2(720.0, 480.0));
    screen.harness.run();
    let texts = screen.harness.state().texts();
    screen.press(texts.section_options());
    let before = scale(&screen);
    screen.press(texts.group_zoom());
    let role = Role::Button;
    let found = screen.harness.query_all_by_role_and_label(role, texts.zoom_in());
    found.min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
    screen.harness.run();
    assert!(scale(&screen) > before);
}

#[test]
fn library_should_not_list_the_options() {
    let mut screen = Screen::empty();
    let texts = screen.harness.state().texts();
    screen.press(texts.library());
    // Na biblioteca, o título de cada seção vem com a quantidade.
    let titled = |title: &str| screen.shows(&format!("{title} ("));
    assert!(titled(texts.section_sensors()) && !titled(texts.section_options()));
}

/// Uma segunda linha de abas tiraria a altura do desenho.
#[test]
fn every_tab_should_fit_in_one_row_of_the_smallest_window() {
    for tag in ["pt", "es", "en"] {
        let mut screen = Screen::empty();
        screen.harness = window_in(Some(tag), &screen.folder, TestDisk::default());
        screen.harness.set_pixels_per_point(2.0).set_size(vec2(720.0, 480.0));
        screen.harness.run();
        let texts = screen.harness.state().texts();
        let top = |title| screen.harness.get_by_role_and_label(Role::Tab, title).rect().top();
        assert_eq!(top(texts.section_supply()), top(texts.section_options()), "{tag}");
    }
}
