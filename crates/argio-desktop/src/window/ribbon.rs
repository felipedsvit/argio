//! A faixa: uma aba por seção do catálogo, mais a de opções, e um bloco por grupo. Cada grupo tem
//! de um a três botões grandes, colunas de três miniaturas com o nome resumido e o menu dos demais
//! (RF-54). Quando não cabem, os grupos encolhem da direita para a esquerda. Em uma janela pequena,
//! cada grupo é só um menu.

use super::families::{Group, Section, brief_name, short_name, types_in};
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
    Align, FontId, Panel, Popup, Pos2, Rect, Response, Role, ScrollArea, Sense, Ui, UiBuilder,
    Vec2, WidgetInfo, pos2, vec2,
};

/// Altura do corpo da faixa: os botões e, embaixo, o nome do grupo.
const BODY: f32 = 106.0;
const GROUP_NAME: f32 = 18.0;
const BUTTON_HEIGHT: f32 = BODY - GROUP_NAME;
/// Menor largura de um botão grande e a do nome embaixo dele.
const LARGE: f32 = 62.0;
const LARGE_TEXT: f32 = 78.0;
const LARGE_FONT: f32 = 10.5;
/// Uma miniatura: três empilhadas cabem na altura de um botão grande.
const SMALL: f32 = 29.0;
const SMALL_ICON: Vec2 = vec2(26.0, 27.0);
const SMALL_FONT: f32 = 11.5;
/// Margem, folga entre a miniatura e o nome, e margem.
const SMALL_PAD: [f32; 3] = [2.0, 5.0, 6.0];
const GROUP_FONT: f32 = 11.5;
const TAB_MARGIN: f32 = 7.0;
const TAB_INDENT: f32 = 6.0;
/// Espaço do símbolo em um botão grande.
const BUTTON_ICON: Vec2 = vec2(60.0, 50.0);
/// Largura do botão que abre os demais tipos do grupo.
const MORE: f32 = 15.0;
/// Espaço em volta de um grupo, com a divisória.
const GAP: f32 = 13.0;
/// Uma linha do menu de um grupo.
const ROW: Vec2 = vec2(290.0, 30.0);

/// O que um botão da faixa põe na mão ou faz.
#[derive(Clone, Copy, PartialEq)]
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

/// Quanto um grupo encolheu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Size {
    /// Os grandes e até duas colunas de miniaturas.
    Full,
    /// Uma coluna só.
    Narrow,
    /// Um grande e uma coluna sem os nomes.
    Icons,
    /// Um botão que abre o grupo todo.
    Menu,
}

impl Size {
    const ALL: [Self; 4] = [Self::Full, Self::Narrow, Self::Icons, Self::Menu];
}

/// O que um grupo mostra em um tamanho.
struct Content {
    large: Vec<Part>,
    small: Vec<Part>,
    /// Os que ficam no menu do grupo.
    hidden: Vec<Part>,
}

/// Os botões grandes do grupo e os demais, na ordem em que viram miniaturas.
fn featured(group: Group) -> (Vec<Part>, Vec<Part>) {
    let all = Part::of(group);
    let commands = Command::large(group);
    if commands > 0 {
        let mut large = all;
        let rest = large.split_off(commands.min(large.len()));
        return (large, rest);
    }
    let named = |keys: &'static [&'static str]| keys.iter().map(|key| Part::Kind(key));
    let tools = all.iter().filter(|part| matches!(part, Part::Wire | Part::Junction));
    let large: Vec<_> = tools.copied().chain(named(group.big())).collect();
    let mut rest: Vec<_> = named(group.first()).collect();
    for part in all {
        if !large.contains(&part) && !rest.contains(&part) {
            rest.push(part);
        }
    }
    (large, rest)
}

fn content(group: Group, size: Size) -> Content {
    let (mut large, mut small) = featured(group);
    let (larges, smalls) = match size {
        Size::Full => (3, 6),
        Size::Narrow => (3, 3),
        Size::Icons => (1, 3),
        Size::Menu => {
            return Content { large: Vec::new(), small: Vec::new(), hidden: Part::of(group) };
        }
    };
    if large.len() > larges {
        small.splice(0..0, large.split_off(larges));
    }
    let hidden = small.split_off(smalls.min(small.len()));
    Content { large, small, hidden }
}

/// O tamanho de cada grupo para todos caberem. Eles encolhem da direita para a esquerda, um passo
/// por volta, e só quando o passo ganha largura. Se nem assim couberem, a faixa rola.
fn fit(widths: &[[f32; 4]], room: f32) -> Vec<usize> {
    let mut sizes = vec![0; widths.len()];
    let mut total: f32 = widths.iter().map(|width| width[0]).sum();
    for next in 1..Size::ALL.len() {
        for (size, width) in sizes.iter_mut().zip(widths).rev() {
            if total > room && width[next] < width[*size] {
                total -= width[*size] - width[next];
                *size = next;
            }
        }
    }
    sizes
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
        let widths: Vec<_> = groups
            .iter()
            .map(|group| Size::ALL.map(|size| self.group_width(ui, *group, size)))
            .collect();
        let frames = GAP * groups.len() as f32;
        let sizes = fit(&widths, ui.available_width() - frames);
        ui.horizontal_top(|ui| {
            for ((group, widths), size) in groups.iter().zip(widths).zip(sizes) {
                let width = widths[size];
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| self.group(ui, *group, Size::ALL[size]));
                    let dim = skin(ui.visuals()).dim;
                    let name = galley(ui, group.title(texts), GROUP_FONT, dim, width, 1);
                    let (rect, _) = ui.allocate_exact_size(vec2(width, GROUP_NAME), Sense::hover());
                    ui.painter().galley(rect.center() - name.size() / 2.0, name, dim);
                });
                ui.add_space(6.0);
                let (line, _) = ui.allocate_exact_size(vec2(1.0, BODY), Sense::hover());
                ui.painter().rect_filled(line, 0, skin(ui.visuals()).border);
            }
        });
    }

    fn group(&mut self, ui: &mut Ui, group: Group, size: Size) {
        let content = content(group, size);
        if size == Size::Menu {
            self.whole(ui, group, &content.hidden);
            return;
        }
        for part in content.large {
            self.large(ui, part);
        }
        let labels = size != Size::Icons;
        for column in content.small.chunks(3) {
            let width = self.column_width(ui, column, labels);
            ui.vertical(|ui| {
                for part in column {
                    let enabled = self.is_part_enabled(*part);
                    ui.add_enabled_ui(enabled, |ui| self.small_button(ui, *part, width, labels));
                }
            });
        }
        if !content.hidden.is_empty() {
            self.more(ui, group, &content.hidden);
        }
    }

    /// A largura de um grupo em um tamanho, sem a folga em volta. Nunca é menor que o nome dele.
    fn group_width(&self, ui: &Ui, group: Group, size: Size) -> f32 {
        let color = skin(ui.visuals()).text;
        let title = group.title(self.texts);
        let name = galley(ui, title, GROUP_FONT, color, f32::INFINITY, 1).size().x;
        if size == Size::Menu {
            return large_width(ui, title);
        }
        let content = content(group, size);
        let large = content.large.iter().map(|part| large_width(ui, &self.large_text(ui, *part)));
        let columns = content.small.chunks(3);
        let small = columns.map(|column| self.column_width(ui, column, size != Size::Icons));
        let more = if content.hidden.is_empty() { 0.0 } else { MORE };
        (large.sum::<f32>() + small.sum::<f32>() + more).max(name.ceil())
    }

    fn column_width(&self, ui: &Ui, column: &[Part], labels: bool) -> f32 {
        let [before, between, after] = SMALL_PAD;
        if !labels {
            return before + SMALL_ICON.x + before;
        }
        let color = skin(ui.visuals()).text;
        let widest = column.iter().map(|part| {
            let text = self.small_text(ui, *part);
            galley(ui, &text, SMALL_FONT, color, f32::INFINITY, 1).size().x
        });
        before + SMALL_ICON.x + between + widest.fold(0.0, f32::max).ceil() + after
    }

    /// O nome embaixo de um botão grande: o curto, ou o resumido se aquele não couber.
    fn large_text(&self, ui: &Ui, part: Part) -> String {
        let name = self.part_name(part);
        match part {
            Part::Do(command) => command.short(self.texts).map_or(name, str::to_owned),
            Part::Wire | Part::Junction | Part::Kind(_) => {
                let short = short_name(&name, self.texts);
                let color = skin(ui.visuals()).text;
                if galley(ui, &short, LARGE_FONT, color, LARGE_TEXT, 2).elided {
                    brief_name(&name, self.texts)
                } else {
                    short
                }
            }
        }
    }

    /// O nome ao lado de uma miniatura.
    fn small_text(&self, ui: &Ui, part: Part) -> String {
        match part {
            Part::Kind(_) => brief_name(&self.part_name(part), self.texts),
            Part::Wire | Part::Junction | Part::Do(_) => self.large_text(ui, part),
        }
    }

    fn part_tip(&self, ui: &Ui, part: Part) -> String {
        match part {
            Part::Do(command) => self.command_tip(ui, command),
            Part::Wire | Part::Junction | Part::Kind(_) => self.part_name(part),
        }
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
        let short = self.large_text(ui, part);
        let size = vec2(large_width(ui, &short), BUTTON_HEIGHT);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, chosen, &name));
        back(ui, rect, chosen, response.hovered());
        let icon = Rect::from_center_size(pos2(rect.center().x, rect.top() + 30.0), BUTTON_ICON);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(rect));
        // Um símbolo largo não invade o botão ao lado.
        inside.set_clip_rect(rect.intersect(ui.clip_rect()));
        self.part_icon(&inside, part, icon);
        centered(ui, short, pos2(rect.center().x, rect.top() + 59.0), rect.width() - 2.0);
        self.finish(ui, response, part);
    }

    /// Miniatura com o nome resumido ao lado.
    fn small_button(&mut self, ui: &mut Ui, part: Part, width: f32, labels: bool) {
        let (name, chosen) = (self.part_name(part), self.is_part_on(part));
        let (rect, response) = ui.allocate_exact_size(vec2(width, SMALL), Sense::click());
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, chosen, &name));
        back(ui, rect, chosen, response.hovered());
        let [before, between, _] = SMALL_PAD;
        let at = pos2(rect.left() + before + SMALL_ICON.x / 2.0, rect.center().y);
        // Um ícone de ação ocupa só parte da área; o símbolo, toda.
        let area = match part {
            Part::Kind(_) => SMALL_ICON,
            Part::Wire | Part::Junction | Part::Do(_) => SMALL_ICON * 1.3,
        };
        let mut inside = ui.new_child(UiBuilder::new().max_rect(rect));
        inside.set_clip_rect(rect.intersect(ui.clip_rect()));
        self.part_icon(&inside, part, Rect::from_center_size(at, area));
        if labels {
            let color = skin(ui.visuals()).text;
            let text = galley(ui, &self.small_text(ui, part), SMALL_FONT, color, f32::INFINITY, 1);
            let left = rect.left() + before + SMALL_ICON.x + between;
            let at = pos2(left, rect.center().y - text.size().y / 2.0);
            ui.painter().galley(at, text, color);
        }
        self.finish(ui, response, part);
    }

    /// A dica, o menu das camadas e o que o botão faz.
    fn finish(&mut self, ui: &Ui, response: Response, part: Part) {
        let tip = self.part_tip(ui, part);
        let response = response.on_hover_text(tip);
        if let Part::Do(Command::Layers) = part {
            Popup::menu(&response).show(|ui| self.layers_list(ui));
        }
        self.use_part(ui, &response, part);
    }

    /// O grupo encolhido a um botão, que abre todos os itens dele.
    fn whole(&mut self, ui: &mut Ui, group: Group, parts: &[Part]) {
        let title = group.title(self.texts);
        let size = vec2(large_width(ui, title), BUTTON_HEIGHT);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, title));
        follow_focus(&response);
        let chosen = parts.iter().any(|part| self.is_part_on(*part));
        back(ui, rect, chosen, response.hovered());
        if let Some(first) = featured(group).0.first() {
            let at = pos2(rect.center().x, rect.top() + 23.0);
            let mut inside = ui.new_child(UiBuilder::new().max_rect(rect));
            inside.set_clip_rect(rect.intersect(ui.clip_rect()));
            self.part_icon(&inside, *first, Rect::from_center_size(at, BUTTON_ICON * 0.8));
        }
        centered(
            ui,
            title.to_owned(),
            pos2(rect.center().x, rect.top() + 46.0),
            rect.width() - 2.0,
        );
        let arrow =
            Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 8.0), Vec2::splat(12.0));
        icons::paint(ui.painter(), arrow, Icon::ChevronDown, skin(ui.visuals()).text);
        Popup::menu(&response).show(|ui| self.rows(ui, parts));
    }

    /// Os tipos do grupo que não couberam na faixa.
    fn more(&mut self, ui: &mut Ui, group: Group, parts: &[Part]) {
        let (rect, response) = ui.allocate_exact_size(vec2(MORE, BUTTON_HEIGHT), Sense::click());
        let name = self.texts.more_of(&parts.len().to_string(), group.title(self.texts));
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &name));
        back(ui, rect, false, response.hovered());
        let icon = Rect::from_center_size(rect.center(), Vec2::splat(12.0));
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

/// A largura de um botão grande com este nome.
fn large_width(ui: &Ui, text: &str) -> f32 {
    let color = skin(ui.visuals()).text;
    let text = galley(ui, text, LARGE_FONT, color, LARGE_TEXT, 2).size().x;
    (text.ceil() + 6.0).max(LARGE)
}

/// Escreve o nome de um botão grande, em até duas linhas centradas.
fn centered(ui: &Ui, text: String, at: Pos2, width: f32) {
    let color = skin(ui.visuals()).text;
    let mut job = LayoutJob::simple(text, FontId::proportional(LARGE_FONT), color, width);
    job.halign = Align::Center;
    job.wrap.max_rows = 2;
    ui.painter().galley(at, ui.painter().layout_job(job), color);
}

#[cfg(test)]
mod tests {
    use super::super::families::Section;
    use super::*;

    #[test]
    fn groups_should_shrink_from_the_right_only_as_much_as_needed() {
        let widths = [[100.0, 80.0, 60.0, 40.0]; 3];
        assert_eq!(fit(&widths, 300.0), [0, 0, 0]);
        assert_eq!(fit(&widths, 270.0), [0, 1, 1]);
        assert_eq!(fit(&widths, 200.0), [1, 2, 2]);
        assert_eq!(fit(&widths, 0.0), [3, 3, 3]);
        // Um passo que não ganha largura é pulado.
        assert_eq!(fit(&[[50.0, 50.0, 50.0, 40.0]], 45.0), [3]);
    }

    #[test]
    fn every_size_should_keep_every_item_of_the_group() {
        for group in Section::ALL.into_iter().chain([Section::Options]).flat_map(Section::groups) {
            for size in Size::ALL {
                let content = content(*group, size);
                let shown = content.large.len() + content.small.len() + content.hidden.len();
                assert_eq!(shown, Part::of(*group).len(), "{group:?} {size:?}");
                assert!(content.large.len() <= 3 && content.small.len() <= 6, "{group:?}");
            }
        }
    }
}
