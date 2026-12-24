//! Peças que mais de uma parte da janela usa.

use crate::icons::{self, Icon};
use crate::theme::{RADIUS, skin};
use eframe::egui::text::LayoutJob;
use eframe::egui::{Button, Color32, FontId, Galley, Rect, Response, Role, Sense, Ui, Vec2};
use eframe::egui::{KeyboardShortcut, WidgetInfo};
use std::sync::Arc;

use super::{keys, picked};

/// Botão quadrado só com o ícone. `name` é a dica e o que o leitor de tela anuncia.
pub(super) fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    side: f32,
    enabled: bool,
    name: &str,
) -> Response {
    let response = ui.add_enabled_ui(enabled, |ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
        back(ui, rect, response.is_pointer_button_down_on(), response.hovered());
        let color = skin(ui.visuals()).text;
        icons::paint(ui.painter(), rect.shrink(side * 0.18), icon, color);
        response
    });
    response.inner.on_hover_text(name)
}

/// O fundo de um controle desenhado aqui: ligado, sob o ponteiro ou nenhum.
pub(super) fn back(ui: &Ui, rect: Rect, active: bool, hovered: bool) {
    let skin = skin(ui.visuals());
    if active {
        ui.painter().rect_filled(rect, RADIUS, skin.active);
    } else if hovered {
        ui.painter().rect_filled(rect, RADIUS, skin.hover);
    }
}

/// Um texto medido, com no máximo `rows` linhas. O que não couber termina em reticências.
pub(super) fn galley(
    ui: &Ui,
    text: &str,
    size: f32,
    color: Color32,
    width: f32,
    rows: usize,
) -> Arc<Galley> {
    let mut job = LayoutJob::simple(text.to_owned(), FontId::proportional(size), color, width);
    job.wrap.max_rows = rows;
    ui.painter().layout_job(job)
}

/// Um item de menu, com o atalho ao lado. Devolve se foi escolhido.
pub(super) fn item(
    ui: &mut Ui,
    enabled: bool,
    text: &str,
    shortcut: Option<KeyboardShortcut>,
) -> bool {
    let button = Button::new(text);
    // Um atalho vazio deixaria um espaço no fim do nome lido pelo leitor de tela.
    let button = match shortcut {
        Some(shortcut) => button.shortcut_text(keys(ui, shortcut)),
        None => button,
    };
    picked(&ui.add_enabled(enabled, button))
}
