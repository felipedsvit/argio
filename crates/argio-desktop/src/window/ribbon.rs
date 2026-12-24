//! A faixa: uma aba por seção do catálogo, mais a de opções, e um bloco por grupo. Em cada grupo
//! aparecem os botões que couberem, e os demais ficam no menu dele. Em uma janela pequena, cada
//! grupo é só um menu.

use super::families::{Group, Section, short_name, types_in};
use super::options::Command;
use super::reader::entitle;
use super::widgets::{back, galley};
use super::{Window, follow_focus, picked};
use crate::canvas::Tool;
use crate::icons::{self, Icon};
use crate::theme::{self, RIBBON_TAB_HEIGHT, skin};
use argio_app::files::Disk;
use argio_app::model::{Rotation, TypeKey};
use eframe::egui::text::LayoutJob;
use eframe::egui::{
    Align, FontId, Panel, Popup, Rect, Response, Role, ScrollArea, Sense, Ui, UiBuilder, Vec2,
    WidgetInfo, pos2, vec2,
};

/// Altura do corpo da faixa: os botões e, embaixo, o nome do grupo.
const BODY: f32 = 106.0;
const GROUP_NAME: f32 = 18.0;
const BUTTON: Vec2 = vec2(66.0, BODY - GROUP_NAME);
/// Largura de um botão da aba de opções, que tem mais botões e ícones menores.
const COMMAND: f32 = 60.0;
/// Menor folga entre os títulos de duas abas.
const TAB_MARGIN: f32 = 7.0;
const TAB_INDENT: f32 = 6.0;
/// Espaço do símbolo em um botão.
const BUTTON_ICON: Vec2 = vec2(60.0, 50.0);
/// Largura do botão que abre os demais tipos do grupo.
const MORE: f32 = 20.0;
/// Espaço em volta de um grupo, com a divisória.
const GAP: f32 = 13.0;
/// Uma linha do menu de um grupo.
const ROW: Vec2 = vec2(290.0, 30.0);

/// O que um botão da faixa põe na mão ou faz.
#[derive(Clone, Copy)]
enum Part {
    Wire,
    Junction,
    Kind(&'static str),
    Do(Command),
}

impl Part {
    /// `None` para uma ação da aba de opções, que [`Window::obey`] executa.
    fn tool(self) -> Option<Tool> {
        match self {
            Self::Wire => Some(Tool::Wire(None)),
            Self::Junction => Some(Tool::Join),
            Self::Kind(key) => Some(Tool::Insert(TypeKey::from(key), Rotation::R0)),
            Self::Do(_) => None,
        }
    }

    /// As ferramentas de fio abrem os grupos a que pertencem.
    fn of(group: Group) -> Vec<Self> {
        let wire = (group == Group::Conductors).then_some(Self::Wire);
        let junction = (group == Group::Joints).then_some(Self::Junction);
        wire.into_iter()
            .chain(junction)
            .chain(types_in(group).iter().map(|key| Self::Kind(key)))
            .chain(Command::of(group).iter().map(|command| Self::Do(*command)))
            .collect()
    }
}

/// Quantos tipos de cada grupo aparecem: um por grupo em cada volta, até acabar a largura.
fn share(sizes: &[usize], width: f32, button: f32) -> Vec<usize> {
    let mut shown = vec![0; sizes.len()];
    let mut left = width;
    loop {
        let before = left;
        for (shown, size) in shown.iter_mut().zip(sizes) {
            let first = *shown == 0;
            if *shown < *size && (first || left >= button) {
                *shown += 1;
                left -= button;
            }
        }
        if left >= before {
            return shown;
        }
    }
}

impl<D: Disk + Send + Sync + 'static> Window<D> {
    pub(super) fn ribbon(&mut self, ui: &mut Ui) -> Response {
        let sunken = skin(ui.visuals()).sunken;
        let panel = Panel::top("faixa").show_separator_line(false).frame(theme::frame(sunken, 0));
        let compact = self.is_compact(ui);
        panel
            .show(ui, |ui| {
                entitle(ui, self.texts.menu_bar());
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(TAB_INDENT);
                    let (font, margin) = self.tab_size(ui);
                    for section in Section::RIBBON {
                        self.section_tab(ui, section, font, margin);
                    }
                });
                let fill = skin(ui.visuals()).panel;
                theme::frame(fill, 0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    // Na simulação não se insere nada, mas cada opção decide por si.
                    let options = self.section == Section::Options;
                    if self.tabs.home || (self.project().simulation().is_some() && !options) {
                        ui.disable();
                    }
                    if compact {
                        self.group_menus(ui);
                    } else {
                        ui.add_space(4.0);
                        ScrollArea::horizontal().show(ui, |ui| self.groups(ui));
                    }
                });
            })
            .response
    }

    /// A letra e a folga das abas, para todas caberem em uma linha: na menor janela, cada linha a
    /// mais sai da altura do desenho.
    fn tab_size(&self, ui: &Ui) -> (f32, f32) {
        let widest = if self.is_compact(ui) { 14.0 } else { 24.0 };
        let color = skin(ui.visuals()).text;
        let count = Section::RIBBON.len() as f32;
        let margin = |font: f32| {
            let titles = Section::RIBBON.map(|section| {
                galley(ui, section.title(self.texts), font, color, f32::INFINITY, 1).size().x
            });
            // Em uma linha que quebra, a largura disponível conta também o recuo do começo.
            let left = ui.available_width() - TAB_INDENT - titles.iter().sum::<f32>();
            (left / count).floor()
        };
        let sizes = [13.0, 12.0].map(|font| (font, margin(font)));
        let fits = sizes.into_iter().find(|(_, margin)| *margin >= TAB_MARGIN);
        let (font, margin) = fits.unwrap_or((12.0, TAB_MARGIN));
        (font, margin.min(widest))
    }

    fn section_tab(&mut self, ui: &mut Ui, section: Section, font: f32, margin: f32) {
        let title = section.title(self.texts);
        let selected = self.section == section;
        let color = skin(ui.visuals()).text;
        let text = galley(ui, title, font, color, f32::INFINITY, 1);
        let size = vec2(text.size().x + margin, RIBBON_TAB_HEIGHT);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Tab, true, selected, title));
        let skin = skin(ui.visuals());
        if selected {
            ui.painter().rect_filled(rect, 0, skin.panel);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 0, skin.hover);
        }
        ui.painter().galley(rect.center() - text.size() / 2.0, text, color);
        if response.clicked() {
            self.section = section;
        }
    }

    fn groups(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        let groups = self.section.groups();
        let parts: Vec<_> = groups.iter().map(|group| Part::of(*group)).collect();
        let sizes: Vec<_> = parts.iter().map(Vec::len).collect();
        let frames: f32 = groups.iter().map(|_| GAP + MORE).sum();
        let button = if self.section == Section::Options { COMMAND } else { BUTTON.x };
        let shown = share(&sizes, ui.available_width() - frames, button);
        ui.horizontal_top(|ui| {
            for ((group, parts), shown) in groups.iter().zip(parts).zip(shown) {
                let (first, rest) = parts.split_at(shown);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    let row = ui.horizontal(|ui| {
                        for part in first {
                            self.large(ui, *part);
                        }
                        if !rest.is_empty() {
                            self.more(ui, *group, rest);
                        }
                    });
                    let width = row.response.rect.width();
                    let dim = skin(ui.visuals()).dim;
                    let name = galley(ui, group.title(texts), 11.5, dim, width, 1);
                    let (rect, _) = ui.allocate_exact_size(vec2(width, GROUP_NAME), Sense::hover());
                    ui.painter().galley(rect.center() - name.size() / 2.0, name, dim);
                });
                ui.add_space(6.0);
                let (line, _) = ui.allocate_exact_size(vec2(1.0, BODY), Sense::hover());
                ui.painter().rect_filled(line, 0, skin(ui.visuals()).border);
            }
        });
    }

    fn part_name(&self, part: Part) -> String {
        match part {
            Part::Wire => self.texts.wire().to_owned(),
            Part::Junction => self.texts.junction().to_owned(),
            Part::Kind(key) => self.texts.kind(key).to_owned(),
            Part::Do(command) => self.command_name(command),
        }
    }

    /// Se o botão aparece ligado.
    fn is_part_on(&self, part: Part) -> bool {
        match part {
            Part::Do(command) => self.is_command_on(command),
            Part::Wire | Part::Junction | Part::Kind(_) => {
                part.tool().is_some_and(|tool| self.has_in_hand(&tool))
            }
        }
    }

    fn is_part_enabled(&self, part: Part) -> bool {
        match part {
            Part::Do(command) => self.is_command_enabled(command),
            Part::Wire | Part::Junction | Part::Kind(_) => true,
        }
    }

    /// Usa o botão que foi acionado: põe a ferramenta na mão, ou faz a ação.
    fn use_part(&mut self, ui: &Ui, response: &Response, part: Part) {
        match (part, part.tool()) {
            (Part::Do(command), _) => {
                follow_focus(response);
                if response.clicked() {
                    self.obey(ui, response, command);
                }
            }
            (_, Some(tool)) => {
                let chosen = self.has_in_hand(&tool);
                self.take_up(ui, response, chosen, tool);
            }
            (_, None) => {}
        }
    }

    fn part_icon(&self, ui: &Ui, part: Part, area: Rect) {
        let color = skin(ui.visuals()).text;
        let small = Rect::from_center_size(area.center(), area.size() * 0.55);
        match part {
            Part::Wire => icons::paint(ui.painter(), small, Icon::Wire, color),
            Part::Junction => icons::paint(ui.painter(), small, Icon::Junction, color),
            Part::Kind(key) => Self::palette_icon(ui, key, area),
            Part::Do(command) => {
                let icon = command.icon(self.project().simulation().is_some());
                icons::paint(ui.painter(), small, icon, color);
            }
        }
    }

    /// Botão com o símbolo acima e o nome curto embaixo. A dica e o leitor de tela dizem o nome
    /// inteiro.
    fn large(&mut self, ui: &mut Ui, part: Part) {
        let enabled = self.is_part_enabled(part);
        ui.add_enabled_ui(enabled, |ui| self.large_button(ui, part));
    }

    fn large_button(&mut self, ui: &mut Ui, part: Part) {
        let (name, chosen) = (self.part_name(part), self.is_part_on(part));
        let (short, tip, width) = match part {
            Part::Do(command) => {
                let short = command.short(self.texts).map_or_else(|| name.clone(), str::to_owned);
                (short, self.command_tip(ui, command), COMMAND)
            }
            Part::Wire | Part::Junction | Part::Kind(_) => {
                (short_name(&name, self.texts), name.clone(), BUTTON.x)
            }
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, BUTTON.y), Sense::click());
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, chosen, &name));
        back(ui, rect, chosen, response.hovered());
        let icon = Rect::from_center_size(pos2(rect.center().x, rect.top() + 30.0), BUTTON_ICON);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(rect));
        // Um símbolo largo não invade o botão ao lado.
        inside.set_clip_rect(rect.intersect(ui.clip_rect()));
        self.part_icon(&inside, part, icon);
        let color = skin(ui.visuals()).text;
        let mut job =
            LayoutJob::simple(short, FontId::proportional(10.5), color, rect.width() - 2.0);
        job.halign = Align::Center;
        job.wrap.max_rows = 2;
        let text = ui.painter().layout_job(job);
        ui.painter().galley(pos2(rect.center().x, rect.top() + 59.0), text, color);
        let response = response.on_hover_text(tip);
        if let Part::Do(Command::Layers) = part {
            Popup::menu(&response).show(|ui| self.layers_list(ui));
        }
        self.use_part(ui, &response, part);
    }

    /// Os tipos do grupo que não couberam na faixa.
    fn more(&mut self, ui: &mut Ui, group: Group, parts: &[Part]) {
        let (rect, response) = ui.allocate_exact_size(vec2(MORE, BUTTON.y), Sense::click());
        let name = self.texts.more_of(&parts.len().to_string(), group.title(self.texts));
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &name));
        back(ui, rect, false, response.hovered());
        let icon = Rect::from_center_size(rect.center(), Vec2::splat(14.0));
        icons::paint(ui.painter(), icon, Icon::ChevronDown, skin(ui.visuals()).text);
        let response = response.on_hover_text(name);
        Popup::menu(&response).show(|ui| self.rows(ui, parts));
    }

    /// A faixa de uma janela pequena: as ferramentas de fio e um menu por grupo.
    fn group_menus(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(6.0);
            for group in self.section.groups() {
                let parts = Part::of(*group);
                let (tools, rest): (Vec<_>, Vec<_>) =
                    parts.into_iter().partition(|part| matches!(part, Part::Wire | Part::Junction));
                for part in tools {
                    let response = ui.selectable_label(self.is_part_on(part), self.part_name(part));
                    self.use_part(ui, &response, part);
                }
                ui.menu_button(group.title(self.texts), |ui| self.rows(ui, &rest));
            }
        });
        ui.add_space(2.0);
    }

    fn rows(&mut self, ui: &mut Ui, parts: &[Part]) {
        ui.set_min_width(ROW.x);
        let height = (ui.ctx().content_rect().height() * 0.6).min(360.0);
        ScrollArea::vertical().max_height(height).show(ui, |ui| {
            for part in parts {
                if let Part::Do(Command::Layers) = part {
                    self.layers_menu(ui);
                } else {
                    let enabled = self.is_part_enabled(*part);
                    ui.add_enabled_ui(enabled, |ui| self.row(ui, *part));
                }
            }
        });
    }

    fn row(&mut self, ui: &mut Ui, part: Part) {
        let (name, chosen) = (self.part_name(part), self.is_part_on(part));
        let (rect, response) = ui.allocate_exact_size(ROW, Sense::click());
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, chosen, &name));
        follow_focus(&response);
        back(ui, rect, chosen, response.hovered());
        let icon = Rect::from_min_size(rect.min, Vec2::splat(ROW.y));
        self.part_icon(ui, part, icon);
        let color = skin(ui.visuals()).text;
        let text = galley(ui, &name, 12.0, color, ROW.x - ROW.y - 12.0, 1);
        let at = pos2(icon.right() + 8.0, rect.center().y - text.size().y / 2.0);
        ui.painter().galley(at, text, color);
        if picked(&response) {
            self.use_part(ui, &response, part);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_group_should_show_something_and_the_rest_should_share_the_width() {
        assert_eq!(share(&[10, 1, 5], BUTTON.x * 7.0, BUTTON.x), [3, 1, 3]);
        assert_eq!(share(&[3, 2], 0.0, BUTTON.x), [1, 1]);
        assert_eq!(share(&[3, 2], 5000.0, BUTTON.x), [3, 2]);
    }
}
