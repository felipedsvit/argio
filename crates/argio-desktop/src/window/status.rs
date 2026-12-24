//! A barra de estado: onde está o ponteiro, o que está ligado, o que fazer em seguida e a escala.

use super::library::Side;
use super::reader::{announce, entitle};
use super::widgets::{back, galley, icon_button};
use super::{ADVANCE, Dialog, SECOND, Window, keys};
use crate::canvas::Tool;
use crate::icons::Icon;
use crate::theme::{self, skin};
use argio_app::Action;
use argio_app::files::Disk;
use argio_update::UpdateState;
use eframe::egui::{
    Align, Layout, Panel, Rect, Response, RichText, Role, Sense, Ui, UiBuilder, WidgetInfo, pos2,
    vec2,
};

const HEIGHT: f32 = 22.0;
/// Largura dos controles da direita: cinco ícones, a escala e os espaços.
const TOOLS: f32 = 5.0 * HEIGHT + 48.0 + 5.0 * 2.0;

impl<D: Disk + Send + Sync + 'static> Window<D> {
    pub(super) fn status_bar(&mut self, ui: &mut Ui) -> Response {
        let fill = skin(ui.visuals()).title;
        let panel = Panel::bottom("estado").show_separator_line(false).frame(theme::frame(fill, 3));
        panel
            .show(ui, |ui| {
                entitle(ui, self.texts.status_bar());
                let bar = ui.available_rect_before_wrap();
                let split = bar.right() - TOOLS;
                // Em uma janela estreita, o que não cabe desce para outra linha.
                let left = UiBuilder::new()
                    .max_rect(Rect::from_min_size(bar.min, vec2(split - 6.0 - bar.left(), HEIGHT)))
                    .layout(Layout::left_to_right(Align::Center).with_main_wrap(true));
                ui.scope_builder(left, |ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
                    ui.spacing_mut().interact_size.y = HEIGHT;
                    self.modes(ui);
                    self.news(ui);
                });
                let right = UiBuilder::new()
                    .max_rect(Rect::from_min_size(pos2(split, bar.top()), vec2(TOOLS, HEIGHT)))
                    .layout(Layout::left_to_right(Align::Center));
                ui.scope_builder(right, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    self.scale_tools(ui);
                });
            })
            .response
    }

    /// As coordenadas e o que está ligado.
    fn modes(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        let coordinates = self.canvas.coordinates(ui, self.document()).map_or_else(
            || texts.grid_coordinates("—", "—"),
            |(x, y)| texts.grid_coordinates(&x.to_string(), &y.to_string()),
        );
        ui.label(RichText::new(coordinates).monospace().size(12.0));
        let running = self.project().simulation().is_some();
        let mode = if running { texts.mode_simulation() } else { texts.mode_edit() };
        mark(ui, mode, mode);
        let mut grid = !self.canvas.hide_grid;
        // Em uma janela pequena, os números e os valores ficam só nas preferências.
        let shown = if self.is_compact(ui) { 1 } else { 3 };
        for (on, text, name) in [
            (&mut grid, texts.chip_grid(), texts.show_grid()),
            (&mut self.canvas.numbers, texts.chip_numbers(), texts.show_numbers()),
            (&mut self.canvas.show_values, texts.chip_values(), texts.show_values()),
        ]
        .into_iter()
        .take(shown)
        {
            if toggle(ui, text, *on, name).clicked() {
                *on = !*on;
                ui.ctx().request_repaint();
            }
        }
        self.canvas.hide_grid = !grid;
        // O esquema só usa coordenadas inteiras: o encaixe não se desliga, e por isso não é botão.
        mark(ui, texts.chip_snap(), texts.snap_always());
        let count = self.report.as_ref().map_or(0, |(_, report)| report.problems.len());
        let text = match count {
            0 => texts.no_problems().to_owned(),
            count => texts.problems(count),
        };
        let shown = self.sidebar_open && self.side == Side::History;
        if toggle(ui, &text, shown, &text).clicked() {
            if shown {
                self.side = Side::Properties;
            } else {
                self.show_history();
            }
            ui.ctx().request_repaint();
        }
    }

    /// O que muda sozinho: camadas ocultas, o tempo, a dica e os avisos.
    fn news(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        let running = self.project().simulation().is_some();
        let hidden = self.canvas.layers.count();
        if hidden > 0 {
            ui.label(texts.layers_hidden(&hidden.to_string()));
        }
        if running {
            let elapsed = self.project().simulation().map_or(0, |found| found.elapsed_ms());
            ui.label(texts.elapsed(&elapsed.to_string()));
            if ui.button(texts.advance_time()).on_hover_text(keys(ui, ADVANCE)).clicked() {
                self.perform(&Action::Wait(SECOND));
            }
        }
        let dim = skin(ui.visuals()).dim;
        self.hint(ui, |text| text.color(dim));
        if matches!(
            self.updates.state(),
            UpdateState::Available(_) | UpdateState::Ready(_) | UpdateState::Manual { .. }
        ) && !matches!(self.dialog, Some(Dialog::Updates | Dialog::Launching(_)))
        {
            let button = ui.button(texts.available());
            announce(&button);
            if button.clicked() {
                self.dialog = Some(Dialog::Updates);
            }
        }
        let status = if self.workspace.is_saving() {
            Some(texts.saving())
        } else if self.workspace.is_opening() {
            Some(texts.opening())
        } else {
            self.status.map(|status| status(texts))
        };
        if let Some(status) = status {
            announce(&ui.label(RichText::new(status).strong()));
        }
    }

    /// O que fazer em seguida, com o dispositivo em uso.
    fn hint(&self, ui: &mut Ui, style: impl FnOnce(RichText) -> RichText) {
        let texts = self.texts;
        let running = self.project().simulation().is_some();
        let (pointer, keys) = match &self.canvas.tool {
            Tool::Insert(..) => (texts.hint_insert(), texts.hint_insert_keys()),
            Tool::Wire(None) => (texts.hint_wire_start(), texts.hint_wire_start_keys()),
            Tool::Wire(Some(_)) => (texts.hint_wire_end(), texts.hint_wire_end_keys()),
            Tool::Join => (texts.hint_join(), texts.hint_join_keys()),
            Tool::Move(None) => (texts.hint_move_start(), texts.hint_move_start_keys()),
            Tool::Move(Some(_)) => (texts.hint_move_end(), texts.hint_move_end_keys()),
            Tool::Zoom(None) => (texts.hint_zoom_start(), texts.hint_zoom_start_keys()),
            Tool::Zoom(Some(_)) => (texts.hint_zoom_end(), texts.hint_zoom_end_keys()),
            Tool::Pan => (texts.hint_pan(), texts.hint_pan_keys()),
            Tool::Select if running => (texts.hint_press(), texts.hint_press_keys()),
            Tool::Select => (texts.hint_select(), texts.hint_select_keys()),
        };
        let keyed = self.canvas.is_keyed();
        let text = if keyed { keys } else { pointer };
        // Uma dica que não cabe no resto da linha começa na seguinte, sem passar por cima de nada.
        let size = eframe::egui::TextStyle::Body.resolve(ui.style()).size;
        let width = galley(ui, text, size, skin(ui.visuals()).text, f32::INFINITY, 1).size().x;
        if width > ui.available_size_before_wrap().x {
            ui.end_row();
        }
        let hint = ui.label(style(RichText::new(text)));
        // Com uma ferramenta na mão, a dica diz o que fazer em seguida.
        if keyed && self.canvas.tool != Tool::Select {
            announce(&hint);
        }
    }

    fn scale_tools(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        if icon_button(ui, Icon::Minus, HEIGHT, true, texts.zoom_out()).clicked() {
            self.canvas.zoom(0.8);
        }
        let scale = format!("{:.0}%", self.canvas.magnification() * 100.0);
        let (rect, response) = ui.allocate_exact_size(vec2(48.0, HEIGHT), Sense::click());
        let name = texts.zoom_reset(&scale);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
        back(ui, rect, false, response.hovered());
        let color = skin(ui.visuals()).text;
        let text = galley(ui, &scale, 12.0, color, rect.width(), 1);
        ui.painter().galley(rect.center() - text.size() / 2.0, text, color);
        if response.on_hover_text(name).clicked() {
            self.canvas.zoom(1.0 / self.canvas.magnification());
        }
        if icon_button(ui, Icon::Plus, HEIGHT, true, texts.zoom_in()).clicked() {
            self.canvas.zoom(1.25);
        }
        if icon_button(ui, Icon::Fit, HEIGHT, true, texts.fit_drawing()).clicked() {
            self.canvas.fit();
        }
        for (open, icon, name) in [
            (&mut self.console_open, Icon::Console, texts.command_line()),
            (&mut self.sidebar_open, Icon::Panel, texts.side_panel()),
        ] {
            let button = icon_button(ui, icon, HEIGHT, true, name);
            if button.clicked() {
                *open = !*open;
                ui.ctx().request_repaint();
            }
        }
    }
}

/// O que está sempre ligado, ou só informa. Não recebe clique nem foco.
fn mark(ui: &mut Ui, text: &str, name: &str) {
    chip(ui, text, true, Sense::hover(), |_| WidgetInfo::labeled(Role::Label, true, name))
        .on_hover_text(name);
}

/// Um botão que liga e desliga. `name` é a dica e o que o leitor de tela anuncia.
fn toggle(ui: &mut Ui, text: &str, on: bool, name: &str) -> Response {
    chip(ui, text, on, Sense::click(), |on| WidgetInfo::selected(Role::CheckBox, true, on, name))
        .on_hover_text(name)
}

fn chip(
    ui: &mut Ui,
    text: &str,
    on: bool,
    sense: Sense,
    info: impl Fn(bool) -> WidgetInfo,
) -> Response {
    let color = if on { skin(ui.visuals()).text } else { skin(ui.visuals()).dim };
    let text = galley(ui, text, 12.0, color, f32::INFINITY, 1);
    let (rect, response) = ui.allocate_exact_size(vec2(text.size().x + 12.0, HEIGHT), sense);
    response.widget_info(|| info(on));
    back(ui, rect, on, response.hovered() && sense.senses_click());
    ui.painter().galley(rect.center() - text.size() / 2.0, text, color);
    response
}
