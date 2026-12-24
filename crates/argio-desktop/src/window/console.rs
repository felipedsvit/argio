//! O console: o que já foi pedido e a linha em que se escreve o próximo comando. É claro nos dois
//! temas.

use super::reader::{announce, entitle};
use super::{Reply, Window};
use crate::command::{self, Mistake};
use crate::icons::{self, Icon};
use crate::theme::{self, CONSOLE, CONSOLE_DIM, CONSOLE_INPUT, CONSOLE_TEXT};
use argio_app::files::Disk;
use eframe::egui::{
    FontId, Frame, Id, Key, Margin, Panel, Rect, Response, RichText, Role, ScrollArea, Sense,
    Stroke, TextEdit, Ui, Vec2, Visuals, WidgetInfo, vec2,
};

/// Altura do histórico em uma janela com espaço.
const HISTORY: f32 = 62.0;

impl<D: Disk + Send + Sync + 'static> Window<D> {
    pub(super) fn console(&mut self, ui: &mut Ui) -> Response {
        let history = if self.is_compact(ui) { 0.0 } else { HISTORY };
        let panel =
            Panel::bottom("comando").show_separator_line(false).frame(theme::frame(CONSOLE, 4));
        panel
            .show(ui, |ui| {
                *ui.visuals_mut() = Visuals::light();
                ui.visuals_mut().weak_text_color = Some(CONSOLE_DIM);
                ui.visuals_mut().override_text_color = Some(CONSOLE_TEXT);
                entitle(ui, self.texts.command_line());
                let corner = Rect::from_min_size(ui.cursor().min, Vec2::splat(18.0));
                if history > 0.0 {
                    self.console_history(ui, history);
                }
                self.command_field(ui);
                if history > 0.0 {
                    // Depois do campo, para o `F6` chegar primeiro a ele.
                    self.minimize_button(ui, corner);
                }
                if history == 0.0
                    && let Some(reply) = self.reply_text()
                {
                    announce(&ui.label(reply));
                }
            })
            .response
    }

    fn console_history(&self, ui: &mut Ui, height: f32) {
        ui.allocate_ui(vec2(ui.available_width(), height), |ui| {
            ui.set_min_height(height);
            ui.horizontal_top(|ui| {
                ui.add_space(22.0);
                let area = ScrollArea::vertical()
                    .id_salt("retorno")
                    .max_height(height)
                    .auto_shrink(false)
                    .stick_to_bottom(true);
                area.show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.vertical(|ui| {
                        if self.tabs.history.is_empty() && self.reply.is_none() {
                            let help = self.texts.command_help();
                            ui.label(RichText::new(help).font(font()));
                        }
                        for line in &self.tabs.history {
                            ui.label(RichText::new(line).font(font()));
                        }
                        if let Some(reply) = self.reply_text() {
                            announce(&ui.label(RichText::new(reply).font(font())));
                        }
                        self.hint(ui, |text| text.font(font()));
                    });
                });
            });
        });
    }

    fn minimize_button(&mut self, ui: &mut Ui, rect: Rect) {
        let response = ui.interact(rect, Id::unique("minimizar console"), Sense::click());
        let name = self.texts.minimize_console();
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        if response.hovered() {
            ui.painter().rect_filled(rect, theme::RADIUS, CONSOLE_INPUT);
        }
        icons::paint(ui.painter(), rect.shrink(2.0), Icon::ChevronDown, CONSOLE_TEXT);
        if response.on_hover_text(name).clicked() {
            self.console_open = false;
        }
    }

    /// Se o console mostra a dica do que fazer em seguida. Sem espaço nele, ela vai para a barra de
    /// estado.
    pub(super) fn console_has_hint(&self, ui: &Ui) -> bool {
        self.console_open && !self.is_compact(ui)
    }

    /// A linha de comando: um texto curto que vira as operações de `argio edit`.
    fn command_field(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        let frame = Frame::new()
            .fill(CONSOLE_INPUT)
            .stroke(Stroke::new(1.0, CONSOLE_TEXT))
            .inner_margin(Margin::symmetric(6, 2));
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                let label = ui.label(RichText::new(texts.command_label()).font(font()).strong());
                let field = TextEdit::singleline(&mut self.command)
                    .hint_text(texts.command_hint())
                    .char_limit(4096)
                    .font(font())
                    .frame(Frame::NONE)
                    .desired_width(f32::INFINITY);
                let response = ui.add(field).labelled_by(label.id);
                let sent = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                if sent {
                    self.run_command();
                    response.request_focus();
                }
            });
        });
    }

    fn reply_text(&self) -> Option<String> {
        let texts = self.texts;
        Some(match self.reply.as_ref()? {
            Reply::Done => texts.command_done().to_owned(),
            Reply::Mistake(mistake) => match mistake {
                Mistake::Empty => texts.command_empty().to_owned(),
                Mistake::Help => texts.command_help().to_owned(),
                Mistake::Unknown(word) => texts.command_unknown(word),
                Mistake::Number(word) => texts.command_not_number(word),
                Mistake::Usage(verb) => texts.command_usage(texts.command_form(*verb)),
            },
        })
    }

    /// Executa o que está na linha de comando. Em uma etapa do histórico, ou em nenhuma.
    fn run_command(&mut self) {
        let text = std::mem::take(&mut self.command);
        if !text.trim().is_empty() {
            if self.tabs.history.len() == 32 {
                self.tabs.history.pop_front();
            }
            self.tabs.history.push_back(format!("› {text}"));
        }
        match command::parse(&text, self.texts) {
            Err(mistake) => {
                // O que não foi entendido fica na linha, para a pessoa corrigir.
                if mistake != Mistake::Empty && mistake != Mistake::Help {
                    self.command = text;
                }
                self.reply = Some(Reply::Mistake(mistake));
            }
            Ok(operations) => match argio_tools::edit(self.workspace.project_mut(), &operations) {
                Ok(_) => {
                    self.refused.clear();
                    self.reply = Some(Reply::Done);
                }
                Err(problem) => {
                    self.command = text;
                    self.reply = None;
                    self.refuse(vec![problem]);
                }
            },
        }
    }
}

fn font() -> FontId {
    FontId::monospace(12.5)
}
