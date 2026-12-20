//! O assistente de IA conectado à janela (ADR-015).

use super::Window;
use super::focus::{Region, picked};
use super::reader::{announce, entitle};
use crate::i18n::Texts;
use argio_app::files::{Disk, SaveError};
use argio_tools::live::{Host, Visitor};
use argio_tools::{Assistant, Code, Problem, Request, Save, saved};
use eframe::egui::{Button, Context, Frame, Panel, RichText, Ui};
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
    saving: Option<(u64, u64)>,
    target: Option<u64>,
    /// O visitante que pediu permissão e quando o pedido apareceu na tela.
    asked: Option<(u64, f64, u64)>,
    focused: bool,
}

impl Live {
    pub(super) fn new(host: Host) -> Self {
        Self {
            host,
            memory: Assistant::default(),
            serving: 0,
            saving: None,
            target: None,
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
        let target = live.target;
        let result = if target.is_none() || (request.changes_something() && self.is_busy(target)) {
            Err(busy())
        } else if let Request::Save(save) = &request {
            match self.save_for_assistant(target, save) {
                Ok(()) => {
                    if let Some(live) = &mut self.live {
                        live.saving = target.map(|id| (number, id));
                    }
                    return;
                }
                Err(problem) => Err(problem),
            }
        } else {
            self.work(target, &request)
        };
        if let Some(live) = &self.live {
            live.host.answer(number, result);
        }
    }

    /// Executa um pedido sobre o projeto aberto.
    fn work(
        &mut self,
        target: Option<u64>,
        request: &Request,
    ) -> Result<serde_json::Value, Problem> {
        let Some(live) = &mut self.live else { return Err(busy()) };
        if let Some(target) = target.filter(|id| *id != self.tabs.active) {
            let Some(tab) = self.tabs.parked.get_mut(&target) else { return Err(busy()) };
            let project = tab.workspace.project_mut();
            let before = project.version();
            let result = live.memory.call(project, request);
            if before != project.version() {
                tab.refused.clear();
                tab.status = Some(Texts::assistant_changed);
            }
            return result;
        }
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
    fn is_busy(&self, target: Option<u64>) -> bool {
        if self.workspace.is_opening()
            || self.tabs.parked.values().any(|tab| tab.workspace.is_opening())
        {
            return true;
        }
        if let Some(target) = target.filter(|id| *id != self.tabs.active) {
            return self.dialog.is_some()
                || self.closing
                || self.choosing
                || self.tabs.parked.get(&target).is_none_or(super::tabs::Parked::busy);
        }
        let typing = !self.command.is_empty()
            || self.renaming.as_ref().is_some_and(|renaming| renaming.typed != renaming.from);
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
    fn save_for_assistant(
        &mut self,
        target: Option<u64>,
        Save { path, replace: _ }: &Save,
    ) -> Result<(), Problem> {
        if path.is_some() {
            return Err(Problem::new(
                Code::PathNotAllowed,
                "the project open in the window can only be saved to its own file; leave path out",
            ));
        }
        let workspace = if let Some(id) = target.filter(|id| *id != self.tabs.active) {
            &mut self.tabs.parked.get_mut(&id).ok_or_else(busy)?.workspace
        } else {
            &mut self.workspace
        };
        let Some(file) = workspace.project().file() else {
            return Err(Problem::new(
                Code::NoPath,
                "this project was never saved; ask the person to save it in the window first",
            ));
        };
        if workspace.is_saving() {
            return Err(busy());
        }
        let path = file.path.clone();
        workspace.save(path, false);
        Ok(())
    }

    /// Conta ao assistente como terminou o salvamento que ele pediu.
    pub(super) fn report_save(&mut self, tab: u64, result: Result<bool, Option<&SaveError>>) {
        let name = if tab == self.tabs.active {
            self.name()
        } else {
            self.tabs
                .parked
                .get(&tab)
                .and_then(|tab| tab.workspace.project().file())
                .and_then(|file| file.path.file_name())
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
        };
        let Some(live) = &mut self.live else { return };
        let Some((number, _)) = live.saving.take_if(|(_, id)| *id == tab) else { return };
        let result = match result {
            Ok(confirmed) => Ok(saved(&name, confirmed)),
            Err(Some(error)) => Err(Problem::save_in_window(error)),
            Err(None) => Err(Problem::new(Code::SaveInterrupted, "the project was not saved")),
        };
        live.host.answer(number, result);
    }

    pub(super) fn disconnect_tab(&mut self, tab: u64) {
        if let Some(live) = &mut self.live
            && live.target == Some(tab)
        {
            live.target = None;
            live.host.set_accepting(false);
        }
    }

    fn visitor(&self) -> Option<Visitor> {
        self.live.as_ref().and_then(|live| live.host.visitor())
    }

    fn set_accepting(&self, accepting: bool) {
        if let Some(live) = &self.live {
            live.host.set_accepting(accepting);
        }
    }

    pub(super) fn assistant_controls(&self, ui: &mut Ui) {
        let texts = self.texts;
        let Some(live) = &self.live else {
            ui.label(texts.assistants_unavailable());
            return;
        };
        let mut accepting = live.host.is_accepting();
        if picked(&ui.checkbox(&mut accepting, texts.accept_assistants())) {
            live.host.set_accepting(accepting);
        }
        ui.label(texts.assistants_need_permission());
    }

    /// Mostra quem está conectado e a ação para desconectar.
    pub(super) fn connected(&self, ui: &mut Ui) {
        let Some(visitor) = self.visitor().filter(|visitor| visitor.allowed) else { return };
        ui.horizontal_wrapped(|ui| {
            if ui.button(self.texts.disconnect()).clicked() {
                self.set_accepting(false);
            }
            let text = RichText::new(self.texts.assistant_connected(&visitor.name)).strong();
            ui.label(text);
        });
    }

    /// Pede a permissão em uma faixa, sem interromper o que a pessoa estiver fazendo.
    pub(super) fn permission(&mut self, ui: &mut Ui) {
        let active_name = self.name();
        let active = self.tabs.active;
        let home = self.tabs.home;
        let visitor = self.visitor().filter(|visitor| !visitor.allowed);
        let Some(live) = &mut self.live else { return };
        let Some(Visitor { number, name, write, .. }) = visitor else {
            live.asked = None;
            return;
        };
        let texts = self.texts;
        let now = ui.input(|input| input.time);
        let since = match live.asked {
            Some((asked, since, tab)) if asked == number && tab == active => since,
            Some(_) | None => now,
        };
        live.asked = Some((number, since, active));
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
            ui.label(texts.active_document(&active_name));
            ui.label(texts.permission_warning());
            ui.horizontal(|ui| {
                let button =
                    |ui: &mut Ui, text| ui.add_enabled(left <= 0.0 && !home, Button::new(text));
                if button(ui, texts.allow()).clicked() {
                    live.target = Some(active);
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
