//! O painel lateral: as propriedades do que está selecionado, a biblioteca de tipos, com a procura, e
//! o histórico, que está em `console.rs`.

use super::families::{Group, Section, short_name, types_in};
use super::reader::entitle;
use super::widgets::back;
use super::{Window, follow_focus};
use crate::canvas::{Canvas, Tool};
use crate::i18n::Texts;
use crate::theme::{self, skin};
use argio_app::files::Disk;
use argio_app::model::{Rotation, TypeKey};
use eframe::egui::text::LayoutJob;
use eframe::egui::{
    Align, CollapsingHeader, FontId, Id, Key, LayerId, Modifiers, Order, Panel, Rect, Response,
    Role, ScrollArea, Sense, TextEdit, Ui, Vec2, WidgetInfo, pos2, vec2,
};

/// O que o painel lateral mostra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Properties,
    Library,
    History,
}

/// Um tipo na biblioteca.
const CELL: Vec2 = vec2(86.0, 88.0);

/// Compara sem maiúsculas nem acentos: quem procura "rele" acha “Relé”.
fn fold(text: &str) -> String {
    let plain = |letter: char| match letter {
        'á' | 'à' | 'â' | 'ã' => 'a',
        'é' | 'ê' => 'e',
        'í' => 'i',
        'ó' | 'ô' | 'õ' => 'o',
        'ú' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    };
    text.to_lowercase().chars().map(plain).collect()
}

/// Os tipos de uma seção com todas as palavras procuradas no nome, no grupo ou na chave.
fn found(section: Section, search: &str, texts: Texts) -> Vec<&'static str> {
    let words: Vec<_> = fold(search).split_whitespace().map(str::to_owned).collect();
    let groups = section.groups().iter();
    let all = groups.flat_map(|group| types_in(*group).iter().map(move |key| (*group, *key)));
    let matches = |(group, key): &(Group, &str)| {
        if words.is_empty() {
            return true;
        }
        let text = fold(&format!("{} {} {key}", texts.kind(key), group.title(texts)));
        words.iter().all(|word| text.contains(word.as_str()))
    };
    all.filter(matches).map(|(_, key)| key).collect()
}

/// O primeiro tipo que a procura mostra. Um nome escrito por inteiro vem antes dos demais.
fn best(search: &str, texts: Texts) -> Option<&'static str> {
    let wanted = fold(search.trim());
    if wanted.is_empty() {
        return None;
    }
    let all: Vec<_> =
        Section::ALL.into_iter().flat_map(|section| found(section, search, texts)).collect();
    let exact = all.iter().find(|key| fold(texts.kind(key)) == wanted);
    exact.or(all.first()).copied()
}

impl<D: Disk + Send + Sync + 'static> Window<D> {
    pub(super) fn side_panel(&mut self, ui: &mut Ui) -> Response {
        let width = match ui.ctx().content_rect().width() {
            wide if wide >= 1300.0 => 310.0,
            medium if medium >= 1000.0 => 270.0,
            _ => 210.0,
        };
        let compact = self.is_compact(ui);
        let fill = skin(ui.visuals()).panel;
        // Uma largura que a pessoa mudasse só com o mouse ficaria fora do alcance do teclado.
        let panel = Panel::right("propriedades")
            .show_separator_line(false)
            .resizable(false)
            .exact_size(width);
        panel
            .frame(theme::frame(fill, if compact { 4 } else { 8 }))
            .show(ui, |ui| {
                let texts = self.texts;
                let tabs = [
                    (Side::Properties, texts.properties()),
                    (Side::Library, texts.library()),
                    (Side::History, texts.history()),
                ];
                for (side, name) in tabs {
                    if self.side == side {
                        entitle(ui, name);
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    for (side, name) in tabs {
                        if ui.selectable_label(self.side == side, name).clicked() {
                            (self.side, self.lent) = (side, None);
                        }
                    }
                });
                if !compact {
                    ui.separator();
                }
                match self.side {
                    Side::Properties => {
                        ScrollArea::vertical()
                            .min_scrolled_height(24.0)
                            .auto_shrink(false)
                            .show(ui, |ui| self.properties(ui));
                    }
                    Side::Library => self.library(ui),
                    Side::History => self.history(ui),
                }
            })
            .response
    }

    /// Mostra a biblioteca até a pessoa escolher um tipo.
    pub(super) fn show_library(&mut self) {
        if self.side != Side::Library {
            self.lent = Some(self.side);
        }
        self.sidebar_open = true;
        self.side = Side::Library;
    }

    /// Leva à procura da biblioteca, para inserir pelo teclado.
    pub(super) fn look_up(&mut self) {
        self.finish_renaming();
        self.show_library();
        self.search.clear();
        self.enter_search = true;
    }

    /// O campo de procura, na barra de título e na biblioteca. `Enter` pega o primeiro tipo achado.
    pub(super) fn search_field(&mut self, ui: &mut Ui, width: f32) -> Response {
        let name = self.texts.search_symbol();
        let field = TextEdit::singleline(&mut self.search)
            .hint_text(name)
            .char_limit(64)
            .desired_width(width);
        let response = ui.add(field);
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(name));
        let sent = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        let editing = !self.tabs.home && self.project().simulation().is_none();
        if sent
            && editing
            && let Some(key) = best(&self.search, self.texts)
        {
            self.pick_up(ui, Tool::Insert(TypeKey::from(key), Rotation::R0), true);
        }
        response
    }

    fn library(&mut self, ui: &mut Ui) {
        let field = self.search_field(ui, f32::INFINITY);
        if std::mem::take(&mut self.enter_search) {
            field.request_focus();
        }
        if self.tabs.home || self.project().simulation().is_some() {
            ui.disable();
        }
        let searching = !self.search.trim().is_empty();
        ScrollArea::vertical().min_scrolled_height(24.0).auto_shrink(false).show(ui, |ui| {
            let mut empty = true;
            for section in Section::ALL {
                let found = found(section, &self.search, self.texts);
                if found.is_empty() {
                    continue;
                }
                empty = false;
                let title = format!("{} ({})", section.title(self.texts), found.len());
                let header = CollapsingHeader::new(title)
                    .id_salt(section)
                    .default_open(section == Section::Supply)
                    .open(searching.then_some(true));
                let header = header.show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                        for key in found {
                            self.cell(ui, key);
                        }
                    });
                });
                follow_focus(&header.header_response);
            }
            if empty {
                ui.label(self.texts.nothing_found());
            }
        });
    }

    /// Um tipo: um clique o põe na mão, e arrastá-lo o solta no desenho.
    fn cell(&mut self, ui: &mut Ui, key: &'static str) {
        let name = self.texts.kind(key);
        let tool = Tool::Insert(TypeKey::from(key), Rotation::R0);
        let chosen = self.has_in_hand(&tool);
        let (rect, response) = ui.allocate_exact_size(CELL, Sense::click_and_drag());
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, chosen, name));
        if ui.is_rect_visible(rect) {
            let color = skin(ui.visuals()).text;
            ui.painter().rect_filled(rect, theme::RADIUS, skin(ui.visuals()).sunken);
            back(ui, rect, chosen, response.hovered());
            let icon =
                Rect::from_center_size(pos2(rect.center().x, rect.top() + 30.0), vec2(74.0, 50.0));
            Self::palette_icon(ui, key, icon);
            let font = FontId::proportional(10.5);
            let mut job =
                LayoutJob::simple(short_name(name, self.texts), font, color, CELL.x - 4.0);
            job.halign = Align::Center;
            job.wrap.max_rows = 2;
            let text = ui.painter().layout_job(job);
            ui.painter().galley(pos2(rect.center().x, rect.top() + 59.0), text, color);
        }
        if response.drag_started() {
            self.canvas.take_up(tool.clone(), false);
        }
        if response.dragged()
            && let Some(at) = ui.ctx().pointer_interact_pos()
            && !self.canvas.covers(at)
        {
            // Sobre o desenho, a prévia é a do próprio desenho.
            let layer = LayerId::new(Order::Tooltip, Id::unique("arraste"));
            let mut above = ui.new_child(eframe::egui::UiBuilder::new().layer_id(layer));
            above.set_clip_rect(ui.ctx().content_rect());
            Self::palette_icon(&above, key, Rect::from_center_size(at, Vec2::splat(56.0)));
        }
        if response.drag_stopped()
            && let Some(at) = ui.ctx().pointer_interact_pos()
        {
            let result = self.canvas.drop_at(self.workspace.project_mut(), at);
            self.after(result);
            ui.memory_mut(|memory| memory.request_focus(Canvas::id()));
        }
        let response = response.on_hover_text(name);
        self.take_up(ui, &response, chosen, tool);
    }

    /// Se a ferramenta é a que está na mão.
    pub(super) fn has_in_hand(&self, tool: &Tool) -> bool {
        match (&self.canvas.tool, tool) {
            (Tool::Insert(held, _), Tool::Insert(kind, _)) => held == kind,
            (Tool::Wire(_), Tool::Wire(_))
            | (Tool::Join, Tool::Join)
            | (Tool::Select, Tool::Select)
            | (Tool::Move(_), Tool::Move(_))
            | (Tool::Zoom(_), Tool::Zoom(_))
            | (Tool::Pan, Tool::Pan) => true,
            _ => false,
        }
    }

    /// Põe a ferramenta na mão e volta ao desenho.
    pub(super) fn pick_up(&mut self, ui: &Ui, tool: Tool, keyed: bool) {
        self.canvas.take_up(tool, keyed);
        self.side = self.lent.take().unwrap_or(self.side);
        // O desenho vem depois neste quadro, e o mesmo `Enter` já usaria a ferramenta.
        ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
        ui.memory_mut(|memory| memory.request_focus(Canvas::id()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Language;

    #[test]
    fn search_should_ignore_case_and_accents() {
        for texts in Language::ALL.map(Texts::of) {
            for definition in argio_app::model::definitions() {
                let folded = fold(texts.kind(definition.key));
                assert!(folded.is_ascii(), "{folded}");
                assert_eq!(folded, folded.to_lowercase());
            }
        }
    }

    #[test]
    fn every_type_should_be_found_by_its_name() {
        for texts in Language::ALL.map(Texts::of) {
            for definition in argio_app::model::definitions() {
                assert_eq!(best(texts.kind(definition.key), texts), Some(definition.key));
            }
            assert_eq!(best("  ", texts), None);
            assert_eq!(best("?", texts), None);
        }
    }
}
