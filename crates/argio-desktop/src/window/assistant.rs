//! O assistente de IA conectado à janela (ADR-015).

use super::Window;
use super::focus::{Region, picked};
use super::reader::{announce, entitle};
use crate::i18n::Texts;
use argio_app::files::{Disk, SaveError};
use argio_tools::live::{Host, Visitor};
use argio_tools::{Assistant, Code, Problem, Request, Save, saved};
use eframe::egui::{Align, Button, Context, Frame, Label, Layout, Panel, RichText, Ui};
use std::time::Duration;

/// Espera antes de aceitar a resposta ao pedido de permissão. Ele aparece sem aviso, e um clique
/// que já estava a caminho de outro lugar não pode autorizar ninguém.
const GUARD: f64 = 0.8;

/// A conversa com o assistente, quando a janela pode ser encontrada por um.
pub(super) struct Live {
    host: Host,
    /// O que o assistente atual já fez, para que ele só desfaça o que é dele.
    memory: Assistant,
    /// De quem é `memory`.
    serving: u64,
    /// Quem espera o fim de um salvamento.
    saving: Option<u64>,
    /// O visitante que pediu permissão e quando o pedido apareceu na tela.
    asked: Option<(u64, f64)>,
    focused: bool,
}

impl Live {
    pub(super) fn new(host: Host) -> Self {
        Self {
            host,
            memory: Assistant::default(),
            serving: 0,
            saving: None,
            asked: None,
            focused: false,
        }
    }
}

impl<D: Disk + Send + Sync + 'static> Window<D> {
    /// Atende o assistente, um pedido por vez. Cada pedido novo pede outro quadro.
    pub(super) fn attend(&mut self, context: &Context) {
        let Some(live) = &mut self.live else { return };
        let focused = context.input(|input| input.viewport().focused).unwrap_or_default();
        if focused && !live.focused {
            live.host.announce();
        }
        live.focused = focused;
        let Some((number, request)) = live.host.next() else { return };
        if live.serving != number {
            (live.serving, live.memory, live.saving) = (number, Assistant::default(), None);
        }
        let result = if request.changes_something() && self.is_busy() {
            Err(busy())
        } else if let Request::Save(save) = &request {
            match self.save_for_assistant(save) {
                Ok(()) => {
                    if let Some(live) = &mut self.live {
                        live.saving = Some(number);
                    }
                    return;
                }
                Err(problem) => Err(problem),
            }
        } else {
            self.work(&request)
        };
        if let Some(live) = &self.live {
            live.host.answer(number, result);
        }
    }

    /// Executa um pedido sobre o projeto aberto.
    fn work(&mut self, request: &Request) -> Result<serde_json::Value, Problem> {
        let Some(live) = &mut self.live else { return Err(busy()) };
        let project = self.workspace.project_mut();
        let before = project.version();
        let saw_all = self.canvas.shows_all(project.editor().document().document());
        let result = live.memory.call(project, request);
        if project.version() != before {
            // Quem via o desenho inteiro continua a vê-lo. Quem olhava um detalhe não é interrompido.
            if saw_all && !self.canvas.shows_all(project.editor().document().document()) {
                self.canvas.fit();
            }
            self.refused.clear();
            self.status = Some(Texts::assistant_changed);
        }
        result
    }

    /// Se uma mudança agora atrapalharia algo que a pessoa está fazendo.
    fn is_busy(&self) -> bool {
        let typing = self.renaming.as_ref().is_some_and(|renaming| renaming.typed != renaming.from);
        let numbering = self.numbering.as_ref().is_some_and(|number| number.typed != number.from);
        typing
            || numbering
            || self.canvas.is_busy()
            || self.dialog.is_some()
            || self.ask.is_some()
            || self.choosing
            || self.closing
            || self.workspace.is_opening()
            || !self.workspace.recoverable().is_empty()
    }

    /// O assistente não confirma uma substituição: a pergunta aparece para a pessoa, na janela.
    fn save_for_assistant(&mut self, Save { path, replace: _ }: &Save) -> Result<(), Problem> {
        if path.is_some() {
            return Err(Problem::new(
                Code::PathNotAllowed,
                "the project open in the window can only be saved to its own file; leave path out",
            ));
        }
        let Some(file) = self.project().file() else {
            return Err(Problem::new(
                Code::NoPath,
                "this project was never saved; ask the person to save it in the window first",
            ));
        };
        if self.workspace.is_saving() {
            return Err(busy());
        }
        let path = file.path.clone();
        self.workspace.save(path, false);
        Ok(())
    }

    /// Conta ao assistente como terminou o salvamento que ele pediu.
    pub(super) fn report_save(&mut self, result: Result<bool, Option<&SaveError>>) {
        let name = self.name();
        let Some(live) = &mut self.live else { return };
        let Some(number) = live.saving.take() else { return };
        let result = match result {
            Ok(confirmed) => Ok(saved(&name, confirmed)),
            Err(Some(error)) => Err(Problem::save_in_window(error)),
            Err(None) => Err(Problem::new(Code::SaveInterrupted, "the project was not saved")),
        };
        live.host.answer(number, result);
    }

    fn visitor(&self) -> Option<Visitor> {
        self.live.as_ref().and_then(|live| live.host.visitor())
    }

    fn set_accepting(&self, accepting: bool) {
        if let Some(live) = &self.live {
            live.host.set_accepting(accepting);
        }
    }

    pub(super) fn assistant_menu(&self, ui: &mut Ui) {
        let texts = self.texts;
        ui.menu_button(texts.menu_assistant(), |ui| {
            let Some(live) = &self.live else {
                ui.label(texts.assistants_unavailable());
                return;
            };
            let mut accepting = live.host.is_accepting();
            if picked(&ui.checkbox(&mut accepting, texts.accept_assistants())) {
                live.host.set_accepting(accepting);
            }
            ui.label(texts.assistants_need_permission());
        });
    }

    /// Mostra, no canto, quem está conectado.
    pub(super) fn connected(&self, ui: &mut Ui) {
        let Some(visitor) = self.visitor().filter(|visitor| visitor.allowed) else { return };
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button(self.texts.disconnect()).clicked() {
                self.set_accepting(false);
            }
            // Se não couber, o nome inteiro aparece ao passar o ponteiro.
            let text = RichText::new(self.texts.assistant_connected(&visitor.name)).strong();
            ui.add(Label::new(text).truncate());
        });
    }

    /// Pede a permissão em uma faixa, sem interromper o que a pessoa estiver fazendo.
    pub(super) fn permission(&mut self, ui: &mut Ui) {
        let visitor = self.visitor().filter(|visitor| !visitor.allowed);
        let Some(live) = &mut self.live else { return };
        let Some(Visitor { number, name, write, .. }) = visitor else {
            live.asked = None;
            return;
        };
        let texts = self.texts;
        let now = ui.input(|input| input.time);
        let since = match live.asked {
            Some((asked, since)) if asked == number => since,
            Some(_) | None => now,
        };
        live.asked = Some((number, since));
        let left = since + GUARD - now;
        if left > 0.0 {
            ui.request_repaint_after(Duration::from_secs_f64(left));
        }
        let host = &live.host;
        let frame = Frame::new().fill(ui.visuals().faint_bg_color).inner_margin(8);
        let banner = Panel::top("permissao").frame(frame).show(ui, |ui| {
            entitle(ui, texts.menu_assistant());
            announce(&ui.strong(if write {
                texts.permission_to_save(&name)
            } else {
                texts.permission_to_edit(&name)
            }));
            ui.label(texts.permission_warning());
            ui.horizontal(|ui| {
                let button = |ui: &mut Ui, text| ui.add_enabled(left <= 0.0, Button::new(text));
                if button(ui, texts.allow()).clicked() {
                    host.allow(number);
                }
                if button(ui, texts.refuse()).clicked() {
                    host.set_accepting(false);
                }
            });
        });
        self.region(Region::Permission, &banner.response);
    }
}

fn busy() -> Problem {
    Problem::new(
        Code::UserBusy,
        "the person is in the middle of something in the window; try again in a few seconds",
    )
}
