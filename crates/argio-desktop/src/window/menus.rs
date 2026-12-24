//! A barra de menus. Ver tudo e Simular agem direto, sem abrir uma lista.

use super::families::Group;
use super::reader::entitle;
use super::widgets::item;
use super::{
    Dialog, NEW, Next, OPEN, PRINT, REDO, SAVE, SAVE_AS, START, STOP, UNDO, Window, keys, picked,
    shortcut, updates,
};
use crate::canvas::Tool;
use crate::layers::{Layer, Layers};
use crate::theme::{self, skin};
use argio_app::Action;
use argio_app::editor::{Edit, Selection};
use argio_app::files::Disk;
use eframe::egui::{Button, Key, MenuBar, Modifiers, Panel, Response, RichText, Ui};

impl<D: Disk + Send + Sync + 'static> Window<D> {
    pub(super) fn menu_bar(&mut self, ui: &mut Ui) -> Response {
        let fill = skin(ui.visuals()).title;
        let panel = Panel::top("menus").show_separator_line(false).frame(theme::frame(fill, 2));
        panel
            .show(ui, |ui| {
                let texts = self.texts;
                entitle(ui, texts.menu_titles());
                MenuBar::new().ui(ui, |ui| {
                    ui.menu_button(texts.menu_file(), |ui| self.file_menu(ui));
                    ui.menu_button(texts.menu_edit(), |ui| self.edit_menu(ui));
                    ui.menu_button(texts.menu_assistant(), |ui| self.assistant_controls(ui));
                    ui.menu_button(texts.menu_preferences(), |ui| self.preferences_menu(ui));
                    ui.menu_button(texts.menu_help(), |ui| {
                        if item(ui, true, texts.about(), None) {
                            self.dialog = Some(Dialog::About);
                        }
                        if item(ui, true, texts.menu_update(), None) {
                            self.updates.check(updates::wake(ui.ctx()));
                            self.dialog = Some(Dialog::Updates);
                        }
                    });
                    self.direct_commands(ui);
                });
                self.connected(ui);
            })
            .response
    }

    fn direct_commands(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        let open = !self.tabs.home;
        if ui.add_enabled(open, Button::new(texts.show_all())).clicked() {
            self.canvas.fit();
        }
        let running = self.project().simulation().is_some();
        let (name, shortcut) =
            if running { (texts.stop(), STOP) } else { (texts.simulate(), START) };
        let button = ui.add_enabled(open, Button::new(name).selected(running));
        if button.on_hover_text(keys(ui, shortcut)).clicked() {
            if running {
                self.perform(&Action::Stop);
            } else {
                self.start();
            }
        }
        if running && open {
            ui.strong(texts.simulating());
        }
    }

    fn file_menu(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        let open = !self.tabs.home;
        if item(ui, true, texts.new_project(), Some(NEW)) {
            self.request(Next::New);
        }
        if item(ui, true, texts.open(), Some(OPEN)) {
            self.request(Next::Open);
        }
        if item(ui, open, texts.save(), Some(SAVE)) {
            self.save();
        }
        if item(ui, open, texts.save_as(), Some(SAVE_AS)) {
            self.save_as();
        }
        ui.separator();
        let editable = open && self.project().simulation().is_none();
        if item(ui, editable, texts.sheet_data(), None) {
            self.edit_sheet_data();
        }
        let drawn = self.has_drawing();
        if item(ui, drawn, texts.export_pdf(), None) {
            self.export();
        }
        if item(ui, drawn, texts.print(), Some(PRINT)) {
            self.print();
        }
        ui.separator();
        if item(ui, true, texts.quit(), None) {
            self.request(Next::Close);
        }
    }

    fn edit_menu(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        let edit = !self.tabs.home && self.project().simulation().is_none();
        let some = edit && self.canvas.selection != Selection::default();
        let editor = self.project().editor();
        let (can_undo, can_redo) = (edit && editor.can_undo(), edit && editor.can_redo());
        if item(ui, can_undo, texts.undo(), Some(UNDO)) {
            self.perform(&Action::Undo);
        }
        if item(ui, can_redo, texts.redo(), Some(REDO)) {
            self.perform(&Action::Redo);
        }
        ui.separator();
        if item(ui, some, texts.rotate(), Some(shortcut(Modifiers::NONE, Key::R))) {
            let result = self.canvas.rotate(self.workspace.project_mut());
            self.after(result);
        }
        if item(ui, some, texts.remove(), Some(shortcut(Modifiers::NONE, Key::Delete))) {
            let result = self.canvas.remove(self.workspace.project_mut());
            self.after(result);
        }
        ui.separator();
        for (name, tool) in [(texts.wire(), Tool::Wire(None)), (texts.junction(), Tool::Join)] {
            let chosen = self.has_in_hand(&tool);
            let response = ui.add_enabled(edit, Button::new(name).selected(chosen));
            if picked(&response) {
                self.take_up(ui, &response, chosen, tool);
            }
        }
        if item(ui, edit, texts.reroute(), None) {
            let wires = self.document().wires().keys().cloned().collect();
            self.perform(&Action::Edit(Edit::Arrange(Selection { wires, ..Selection::default() })));
        }
        let arrange = if some { texts.arrange_selection() } else { texts.arrange_all() };
        if item(ui, edit, arrange, None) {
            self.arrange();
        }
        ui.separator();
        if item(ui, edit, texts.open_library(), Some(super::INSERT_LETTER)) {
            self.look_up();
        }
        self.layers_menu(ui);
    }

    /// Mostra ou esconde fios por tipo de condutor e componentes por cor. Só muda o desenho.
    pub(super) fn layers_menu(&mut self, ui: &mut Ui) {
        ui.menu_button(self.texts.menu_layers(), |ui| self.layers_list(ui));
    }

    pub(super) fn layers_list(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        let layers = Layers::all();
        let (conductors, colors): (Vec<Layer>, Vec<Layer>) =
            layers.into_iter().partition(|layer| matches!(layer, Layer::Conductor(_)));
        let conductors = (Group::Conductors.title(texts), conductors);
        for (title, group) in [conductors, (texts.layers_colors(), colors)] {
            ui.label(RichText::new(title).weak());
            for layer in &group {
                let name = match layer {
                    Layer::Conductor(key) => texts.conductor_name(key),
                    Layer::Color(key) => texts.color_name(key),
                };
                let mut shown = !self.canvas.layers.is_hidden(*layer);
                if picked(&ui.checkbox(&mut shown, name)) {
                    self.canvas.layers.toggle(*layer);
                }
            }
        }
        ui.add_space(4.0);
        let any = self.canvas.layers.count() > 0;
        if item(ui, any, texts.layers_show_all(), None) {
            self.canvas.layers.show_all();
        }
    }
}
