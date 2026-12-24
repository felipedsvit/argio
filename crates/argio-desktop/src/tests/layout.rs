//! A disposição da janela: a ordem das abas e dos grupos, o dock da linha de comando e o histórico
//! no painel lateral (RF-44 e RF-48).

use super::languages::written_texts;
use super::*;
use eframe::egui::accesskit::Role;
use eframe::egui::{CornerRadius, Rect};

fn texts(screen: &Screen) -> crate::i18n::Texts {
    screen.harness.state().texts()
}

/// Onde um texto está escrito. Há textos que só são pintados, sem um nó com lugar.
fn written(screen: &Screen, text: &str) -> Rect {
    let found = written_texts(screen).into_iter().find(|(found, _, _)| found == text);
    found.unwrap_or_else(|| panic!("{text}")).1
}

/// Qual aba do painel lateral está à mostra.
fn shown_side(screen: &Screen) -> &'static str {
    let texts = texts(screen);
    [texts.properties(), texts.library(), texts.history()]
        .into_iter()
        .find(|name| screen.harness.query_by_role_and_label(Role::Pane, name).is_some())
        .unwrap()
}

/// Os cantos do fundo pintado sob a aba com este nome.
fn corners(screen: &Screen, name: &str) -> CornerRadius {
    fn find(shape: &Shape, tab: Rect, found: &mut Vec<CornerRadius>) {
        if let Shape::Vec(shapes) = shape {
            shapes.iter().for_each(|shape| find(shape, tab, found));
        }
        if let Shape::Rect(rect) = shape
            && (rect.rect.min - tab.min).length() < 1.0
        {
            found.push(rect.corner_radius);
        }
    }
    let tab = screen.harness.get_by_role_and_label(Role::Tab, name).rect();
    let mut found = vec![];
    for clipped in &screen.harness.output().shapes {
        find(&clipped.shape, tab, &mut found);
    }
    *found.first().unwrap()
}

#[test]
fn document_tabs_should_have_square_corners() {
    let screen = Screen::seal();
    for name in [texts(&screen).start_page(), "selo.aio"] {
        assert_eq!(corners(&screen, name), CornerRadius::ZERO, "{name}");
    }
}

#[test]
fn ribbon_should_start_with_the_options_and_order_the_switching_groups() {
    let mut screen = Screen::seal();
    screen.harness.set_size(Vec2::new(1700.0, 900.0));
    screen.harness.run();
    let texts = texts(&screen);
    let left = |screen: &Screen, title| {
        screen.harness.get_by_role_and_label(Role::Tab, title).rect().left()
    };
    assert!(left(&screen, texts.section_options()) < left(&screen, texts.section_supply()));
    screen.press(texts.section_switching());
    let groups = [
        texts.group_actuators(),
        texts.group_contacts(),
        texts.group_contactors(),
        texts.group_switches(),
    ];
    let places = groups.map(|group| written(&screen, group).left());
    assert!(places.is_sorted(), "{places:?}");
}

#[test]
fn drawing_should_reach_the_status_bar_under_a_centered_command_line() {
    let mut screen = Screen::seal();
    let texts = texts(&screen);
    let canvas = screen.harness.state().canvas().area();
    let (status, dock) = screen.harness.state().status_and_command();
    assert!((canvas.bottom() - status.top()).abs() < 1.0, "{canvas:?} {status:?}");
    let dock = dock.unwrap();
    assert!(canvas.contains_rect(dock), "{canvas:?} {dock:?}");
    assert!((dock.center().x - canvas.center().x).abs() < 1.0, "{canvas:?} {dock:?}");
    // O desenho enquadrado não fica sob o dock.
    assert!(screen.harness.state().canvas().visible().bottom() <= dock.top());
    // Um clique no dock não chega ao desenho que está embaixo.
    screen.press(texts.kind("lamp.pilot"));
    let count = screen.document().components().len();
    screen.click(dock.left_center() + Vec2::new(3.0, 0.0));
    assert_eq!(screen.document().components().len(), count);
    // Fechado, o dock não cobre nada.
    screen.press(texts.minimize_console());
    let canvas = screen.harness.state().canvas();
    assert_eq!(canvas.visible(), canvas.area());
}

#[test]
fn nothing_pending_should_be_in_the_status_bar() {
    let screen = Screen::seal();
    let texts = texts(&screen);
    let status = screen.harness.state().status_and_command().0;
    let label = written(&screen, texts.no_problems());
    assert!(status.contains_rect(label), "{status:?} {label:?}");
}

#[test]
fn history_should_show_with_the_simulation_and_keep_what_happened() {
    let mut screen = Screen::seal();
    let texts = texts(&screen);
    assert_eq!(shown_side(&screen), texts.properties());
    screen.press(texts.simulate());
    assert_eq!(shown_side(&screen), texts.history());
    assert!(screen.shows(texts.simulation_started()));
    screen.press(texts.stop());
    assert_eq!(shown_side(&screen), texts.properties());
    screen.press(texts.history());
    assert!(screen.shows(texts.simulation_started()) && screen.shows(texts.simulation_stopped()));
}

#[test]
fn command_answer_should_be_in_the_history_until_something_is_chosen() {
    let mut screen = Screen::seal();
    let texts = texts(&screen);
    screen.press(texts.command_label());
    screen.harness.event(Event::Text("voar".to_owned()));
    screen.harness.run();
    screen.key(Modifiers::NONE, Key::Enter);
    assert_eq!(shown_side(&screen), texts.history());
    assert!(screen.shows("› voar") && screen.shows(&texts.command_unknown("voar")));
    let lamp = screen.symbol("H1");
    screen.click(lamp);
    assert_eq!(shown_side(&screen), texts.properties());
}
