//! Barra de título própria: a logo, o acesso rápido, o nome do projeto, a procura e os controles da
//! janela. A barra do sistema fica desligada, então mover e redimensionar também são daqui.

use super::console::Entry;
use super::focus::Region;
use super::reader::entitle;
use super::widgets::{galley, icon_button};
use super::{Next, OPEN, PRINT, REDO, SAVE, SAVE_AS, UNDO, Window, keys, picked};
use crate::command::Mistake;
use crate::icons::{self, Icon};
use crate::theme::{self, skin};
use argio_app::Action;
use argio_app::files::Disk;
use eframe::egui::{
    Align, Context, CursorIcon, Id, Layout, Panel, PointerButton, Popup, ResizeDirection, Sense,
    Ui, Vec2, ViewportCommand, pos2,
};

const BUTTON: f32 = 26.0;
/// Lado dos três controles da janela.
const CONTROL: f32 = 30.0;
/// Largura a partir da qual a procura cabe ao lado do nome do projeto.
const SEARCH_FROM: f32 = 1000.0;
/// Menor espaço em que o nome do projeto ainda diz alguma coisa.
const NAME_FROM: f32 = 90.0;

/// Ação de um botão do acesso rápido.
#[derive(Clone, Copy)]
enum Quick {
    New,
    Open,
    Save,
    SaveAs,
    Print,
    Undo,
    Redo,
}

impl<D: Disk + Send + Sync + 'static> Window<D> {
    pub(super) fn title_bar(&mut self, ui: &mut Ui) {
        let fill = skin(ui.visuals()).title;
        let panel = Panel::top("titulo")
            .exact_size(theme::TITLE_HEIGHT)
            .frame(theme::frame(fill, 0))
            .show_separator_line(false);
        let response = panel.show(ui, |ui| {
            entitle(ui, self.texts.title_bar());
            let bar = ui.max_rect();
            // O fundo move a janela. Os botões vêm depois e têm prioridade. Sem foco: quem usa o
            // teclado move a janela pelo sistema.
            let drag = ui.interact(bar, Id::unique("mover janela"), Sense::CLICK | Sense::DRAG);
            if drag.drag_started_by(PointerButton::Primary) {
                ui.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            if drag.double_clicked() {
                toggle_maximized(ui.ctx());
            }
            let mut middle = bar.x_range();
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.add_space(6.0);
                let (logo, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                icons::logo(ui.painter(), logo);
                ui.add_space(6.0);
                self.quick_access(ui);
                middle.min = ui.min_rect().right();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    self.window_controls(ui);
                    ui.add_space(10.0);
                    self.title_tools(ui, bar.width());
                    middle.max = ui.min_rect().left();
                });
            });
            let middle = middle.shrink(12.0);
            if middle.span() < NAME_FROM {
                return;
            }
            let color = skin(ui.visuals()).text;
            let name = if self.tabs.home {
                "ArgIO".to_owned()
            } else {
                let mark = if self.project().has_unsaved_changes() { "• " } else { "" };
                format!("ArgIO — [{mark}{}]", self.name())
            };
            let text = galley(ui, &name, 14.0, color, middle.span(), 1);
            let half = text.size().x / 2.0;
            // No meio da janela, ou o mais perto dele que os botões deixarem.
            // Um nome comprido ocupa tudo, e o arredondamento pode deixar o fim antes do começo.
            let center = bar.center().x.min(middle.max - half).max(middle.min + half);
            ui.painter().galley(pos2(center, bar.center().y - text.size().y / 2.0), text, color);
        });
        self.region(Region::Title, &response.response);
    }

    fn quick_access(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        let open = !self.tabs.home;
        let edit = open && self.project().simulation().is_none();
        let undo = edit && self.project().editor().can_undo();
        let redo = edit && self.project().editor().can_redo();
        for (action, icon, name, shortcut, enabled) in [
            (Quick::New, Icon::New, texts.new_project(), super::NEW, true),
            (Quick::Open, Icon::Open, texts.open(), OPEN, true),
            (Quick::Save, Icon::Save, texts.save(), SAVE, open),
            (Quick::SaveAs, Icon::SaveAs, texts.save_as(), SAVE_AS, open),
            (Quick::Print, Icon::Print, texts.print(), PRINT, self.has_drawing()),
            (Quick::Undo, Icon::Undo, texts.undo(), UNDO, undo),
            (Quick::Redo, Icon::Redo, texts.redo(), REDO, redo),
        ] {
            let name = format!("{name} ({})", keys(ui, shortcut));
            if icon_button(ui, icon, BUTTON, enabled, &name).clicked() {
                match action {
                    Quick::New => self.request(Next::New),
                    Quick::Open => self.request(Next::Open),
                    Quick::Save => self.save(),
                    Quick::SaveAs => self.save_as(),
                    Quick::Print => self.print(),
                    Quick::Undo => self.perform(&Action::Undo),
                    Quick::Redo => self.perform(&Action::Redo),
                }
            }
        }
    }

    /// Da direita para a esquerda, como o resto deste lado da barra.
    fn window_controls(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        if icon_button(ui, Icon::Close, CONTROL, true, texts.close_window()).clicked() {
            ui.send_viewport_cmd(ViewportCommand::Close);
        }
        let name = if is_maximized(ui.ctx()) { texts.restore() } else { texts.maximize() };
        if icon_button(ui, Icon::Maximize, CONTROL, true, name).clicked() {
            toggle_maximized(ui.ctx());
        }
        if icon_button(ui, Icon::Minimize, CONTROL, true, texts.minimize()).clicked() {
            ui.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    }

    fn title_tools(&mut self, ui: &mut Ui, width: f32) {
        let texts = self.texts;
        let open = !self.tabs.home;
        if icon_button(ui, Icon::Help, BUTTON, open, texts.list_commands()).clicked() {
            self.console_open = true;
            self.record(Entry::Reply(super::Reply::Mistake(Mistake::Help)));
            self.show_history();
        }
        let gear = icon_button(ui, Icon::Gear, BUTTON, true, texts.open_preferences());
        Popup::menu(&gear).show(|ui| self.preferences_menu(ui));
        if !open || width < SEARCH_FROM {
            return;
        }
        ui.add_space(6.0);
        if icon_button(ui, Icon::Search, BUTTON, true, texts.open_library()).clicked() {
            self.look_up();
        }
        let field = self.search_field(ui, (width * 0.16).clamp(120.0, 270.0));
        if field.changed() {
            self.show_library();
        }
    }

    /// As opções da janela: o tema, o idioma, as camadas e o que aparece.
    pub(super) fn preferences_menu(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        self.layers_menu(ui);
        ui.menu_button(texts.theme_menu(), |ui| {
            let current = self.tabs.settings.theme.as_deref().unwrap_or("dark");
            for (key, title) in [
                ("dark", texts.theme_dark()),
                ("light", texts.theme_light()),
                ("system", texts.follow_system()),
            ] {
                if picked(&ui.radio(current == key, title)) {
                    self.tabs.settings.theme = Some(key.to_owned());
                    theme::choose(ui.ctx(), Some(key));
                    self.save_settings();
                    break;
                }
            }
        });
        ui.menu_button(texts.menu_language(), |ui| {
            let languages = super::Language::ALL.map(|language| (Some(language), language.name()));
            for (manual, name) in [(None, texts.follow_system())].into_iter().chain(languages) {
                if picked(&ui.radio(self.language.manual == manual, name)) {
                    self.choose_language(manual);
                }
            }
        });
        ui.separator();
        for (shown, name) in [
            (&mut self.canvas.show_values, texts.show_values()),
            (&mut self.canvas.numbers, texts.show_numbers()),
            (&mut self.sidebar_open, texts.side_panel()),
            (&mut self.console_open, texts.command_line()),
        ] {
            if picked(&ui.checkbox(shown, name)) {
                // A opção só muda o que se vê: a tela precisa ser redesenhada.
                ui.ctx().request_repaint();
            }
        }
    }
}

fn is_maximized(context: &Context) -> bool {
    context.input(|input| input.viewport().maximized.unwrap_or(false))
}

fn toggle_maximized(context: &Context) {
    context.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized(context)));
}

/// Sem a borda do sistema, a janela é redimensionada pelas margens dela.
pub fn resize_borders(context: &Context) {
    const MARGIN: f32 = 5.0;
    if is_maximized(context) {
        return;
    }
    let area = context.content_rect();
    let Some(at) = context.input(|input| input.pointer.hover_pos()) else { return };
    let (left, right) = (at.x < area.left() + MARGIN, at.x > area.right() - MARGIN);
    let (top, bottom) = (at.y < area.top() + MARGIN, at.y > area.bottom() - MARGIN);
    let (direction, cursor) = match (left, right, top, bottom) {
        (true, _, true, _) => (ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest),
        (true, _, _, true) => (ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest),
        (_, true, true, _) => (ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast),
        (_, true, _, true) => (ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast),
        (true, ..) => (ResizeDirection::West, CursorIcon::ResizeWest),
        (_, true, ..) => (ResizeDirection::East, CursorIcon::ResizeEast),
        (_, _, true, _) => (ResizeDirection::North, CursorIcon::ResizeNorth),
        (_, _, _, true) => (ResizeDirection::South, CursorIcon::ResizeSouth),
        (false, false, false, false) => return,
    };
    context.set_cursor_icon(cursor);
    if context.input(|input| input.pointer.primary_pressed()) {
        context.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}
