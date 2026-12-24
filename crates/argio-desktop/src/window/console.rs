//! A linha de comando, em um dock sobre o pé do desenho, e o histórico, no painel lateral. O dock é
//! claro nos dois temas.

use super::library::Side;
use super::reader::{announce, entitle};
use super::{Reply, Window, components, follow_focus, line};
use crate::command::{self, Mistake};
use crate::icons::{self, Icon};
use crate::theme::{self, CONSOLE, CONSOLE_DIM, CONSOLE_INPUT, CONSOLE_TEXT};
use argio_app::files::Disk;
use argio_tools::Problem;
use eframe::egui::{
    Align2, Area, FontId, Frame, Id, Key, Margin, Order, Rect, Response, RichText, Role,
    ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2, Visuals, WidgetInfo, pos2,
};

/// Identifica o dock, que o `F6` precisa reconhecer: ele fica em uma camada própria.
#[derive(Debug, Hash)]
pub(super) struct Dock;
/// Quanto do pé do desenho o dock cobre, com o espaço embaixo dele.
pub(super) const DOCK_COVERS: f32 = 44.0;
const DOCK_WIDTH: f32 = 640.0;
const DOCK_GAP: f32 = 8.0;
const DOCK_MARGIN: i8 = 4;
/// Quantas entradas o histórico de um projeto guarda.
const KEPT: usize = 64;

/// Uma entrada do histórico. Guarda o motivo, e não o texto, porque o idioma pode mudar.
pub(super) enum Entry {
    Command(String),
    Reply(Reply),
    Refused(Vec<Problem>),
    Started,
    Stopped,
}

impl<D: Disk + Send + Sync + 'static> Window<D> {
    /// A linha de comando, centrada no pé de `canvas`.
    pub(super) fn dock(&mut self, ui: &Ui, canvas: Rect) -> Response {
        let width = DOCK_WIDTH.min(canvas.width() - 2.0 * DOCK_GAP);
        let at = pos2(canvas.center().x, canvas.bottom() - DOCK_GAP);
        let area = Area::new(Id::unique(Dock))
            .order(Order::Middle)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(at);
        area.show(ui.ctx(), |ui| {
            let frame = theme::frame(CONSOLE, DOCK_MARGIN);
            frame.show(ui, |ui| {
                *ui.visuals_mut() = Visuals::light();
                ui.visuals_mut().weak_text_color = Some(CONSOLE_DIM);
                ui.visuals_mut().override_text_color = Some(CONSOLE_TEXT);
                entitle(ui, self.texts.command_line());
                ui.set_width(width - 2.0 * f32::from(DOCK_MARGIN));
                self.command_field(ui);
            });
        })
        .response
    }

    /// A linha de comando: um texto curto que vira as operações de `argio edit`.
    fn command_field(&mut self, ui: &mut Ui) {
        const CLOSE: f32 = 18.0;
        let texts = self.texts;
        ui.horizontal(|ui| {
            let frame = Frame::new()
                .fill(CONSOLE_INPUT)
                .stroke(Stroke::new(1.0, CONSOLE_TEXT))
                .inner_margin(Margin::symmetric(6, 2));
            let width = ui.available_width() - CLOSE - ui.spacing().item_spacing.x;
            ui.allocate_ui(Vec2::new(width, CLOSE), |ui| {
                frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let text = RichText::new(texts.command_label()).font(font()).strong();
                        let label = ui.label(text);
                        let field = TextEdit::singleline(&mut self.command)
                            .hint_text(texts.command_hint())
                            .char_limit(4096)
                            .font(font())
                            .frame(Frame::NONE)
                            .desired_width(f32::INFINITY);
                        let response = ui.add(field).labelled_by(label.id);
                        let enter = ui.input(|input| input.key_pressed(Key::Enter));
                        if response.lost_focus() && enter {
                            self.run_command();
                            // O painel lateral já foi desenhado neste quadro.
                            ui.ctx().request_repaint();
                            response.request_focus();
                        }
                    });
                });
            });
            // Depois do campo, para o `F6` chegar primeiro a ele.
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(CLOSE), Sense::click());
            let name = texts.minimize_console();
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
            if response.hovered() {
                ui.painter().rect_filled(rect, theme::RADIUS, CONSOLE_INPUT);
            }
            icons::paint(ui.painter(), rect.shrink(2.0), Icon::ChevronDown, CONSOLE_TEXT);
            if response.on_hover_text(name).clicked() {
                self.console_open = false;
            }
        });
    }

    /// Acrescenta uma entrada ao histórico do projeto.
    pub(super) fn record(&mut self, entry: Entry) {
        if self.tabs.history.len() == KEPT {
            self.tabs.history.pop_front();
        }
        self.tabs.history.push_back(entry);
    }

    /// Abre o painel lateral no histórico.
    pub(super) fn show_history(&mut self) {
        self.sidebar_open = true;
        (self.side, self.lent) = (Side::History, None);
    }

    /// O que falta para simular e, abaixo, o que já foi pedido, respondido e recusado, do mais novo
    /// para o mais antigo. O começo fica à vista sem rolar.
    pub(super) fn history(&mut self, ui: &mut Ui) {
        let (problems, warnings) = self
            .report
            .as_ref()
            .map(|(_, report)| (report.problems.clone(), report.warnings.clone()))
            .unwrap_or_default();
        let area = ScrollArea::vertical()
            .id_salt("historico")
            .min_scrolled_height(24.0)
            .auto_shrink(false);
        area.show(ui, |ui| {
            for problem in problems.iter().chain(&warnings) {
                let response = ui.selectable_label(false, line(problem, self.texts));
                follow_focus(&response);
                if response.clicked() {
                    let document = self.project().editor().document().clone();
                    self.canvas.point_out(document.document(), components(&problem.elements));
                    // O vínculo que falta se escolhe nas propriedades.
                    self.side = Side::Properties;
                    ui.ctx().request_repaint();
                }
            }
            if !(problems.is_empty() && warnings.is_empty()) {
                ui.separator();
            }
            if self.tabs.history.is_empty() {
                ui.label(self.texts.command_help());
            }
            // Um pedido e o que veio dele ficam juntos, na ordem em que aconteceram.
            let entries: Vec<_> = self.tabs.history.iter().collect();
            let groups = entries.chunk_by(|first, next| {
                matches!(first, Entry::Command(_))
                    && matches!(next, Entry::Reply(_) | Entry::Refused(_))
            });
            for (age, group) in groups.collect::<Vec<_>>().into_iter().rev().enumerate() {
                for entry in group {
                    self.entry(ui, entry, age == 0);
                }
            }
        });
    }

    fn entry(&self, ui: &mut Ui, entry: &Entry, last: bool) {
        let texts = self.texts;
        match entry {
            Entry::Command(text) => {
                ui.label(RichText::new(format!("› {text}")).font(font()));
            }
            Entry::Reply(reply) => {
                let label = ui.label(self.reply_text(reply));
                // Só a resposta mais nova é falada.
                if last {
                    announce(&label);
                }
            }
            // A recusa já é falada quando acontece.
            Entry::Refused(found) => {
                for problem in found {
                    ui.label(line(problem, texts));
                }
            }
            Entry::Started => {
                ui.label(RichText::new(texts.simulation_started()).strong());
            }
            Entry::Stopped => {
                ui.label(RichText::new(texts.simulation_stopped()).strong());
            }
        }
    }

    fn reply_text(&self, reply: &Reply) -> String {
        let texts = self.texts;
        match reply {
            Reply::Done => texts.command_done().to_owned(),
            Reply::Mistake(mistake) => match mistake {
                Mistake::Empty => texts.command_empty().to_owned(),
                Mistake::Help => texts.command_help().to_owned(),
                Mistake::Unknown(word) => texts.command_unknown(word),
                Mistake::Number(word) => texts.command_not_number(word),
                Mistake::Usage(verb) => texts.command_usage(texts.command_form(*verb)),
            },
        }
    }

    /// Executa o que está na linha de comando. Em uma etapa do histórico, ou em nenhuma.
    fn run_command(&mut self) {
        let text = std::mem::take(&mut self.command);
        if !text.trim().is_empty() {
            self.record(Entry::Command(text.clone()));
        }
        self.show_history();
        match command::parse(&text, self.texts) {
            Err(mistake) => {
                // O que não foi entendido fica na linha, para a pessoa corrigir.
                if mistake != Mistake::Empty && mistake != Mistake::Help {
                    self.command = text;
                }
                self.record(Entry::Reply(Reply::Mistake(mistake)));
            }
            Ok(operations) => match argio_tools::edit(self.workspace.project_mut(), &operations) {
                Ok(_) => {
                    self.refused.clear();
                    self.record(Entry::Reply(Reply::Done));
                }
                Err(problem) => {
                    self.command = text;
                    self.refuse(vec![problem]);
                }
            },
        }
    }
}

fn font() -> FontId {
    FontId::monospace(12.5)
}
