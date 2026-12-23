//! A janela: menus, painéis, diálogos e o andamento dos pedidos.

mod assistant;
mod focus;
mod reader;
mod ribbon;
mod tabs;
mod updates;

use crate::canvas::reader::list;
use crate::canvas::{Canvas, Tool};
use crate::command::{self, Mistake};
use crate::i18n::{Choice, Language, Texts};
use crate::layers::{Layer, Layers};
use crate::log;
use crate::symbol::{self, Ink, RenderMode, Standard, SymbolMetadata, ValidationStatus};
use crate::view::View;
use argio_app::editor::{Edit, EditError, Selection};
use argio_app::files::{Disk, EXTENSION, RealDisk, SaveError};
use argio_app::model::{
    CONDUCTORS, Choice as Pick, Component, ComponentId, Delays, Designation, DisplayField,
    Document, ElectricalRole, Endpoint, Label, MAX_DELAY_MS, Point, Rotation, TerminalKey, TypeKey,
    WireId, correspondence, find, palette_types, terminals, variations,
};
use argio_app::workspace::{Abandoned, ActiveProject, Event, Workspace};
use argio_app::{Action, ActionError, Version};
use argio_tools::live::Host;
use argio_tools::{Code, Element, Problem, Report, check, problems};
use argio_update::{UpdateState, Updater};
use assistant::Live;
use eframe::egui::{
    Button, CentralPanel, ComboBox, Context, DragValue, Frame, Id, Key, KeyboardShortcut, Modal,
    Modifiers, Panel, PointerButton, Rect, Response, RichText, ScrollArea, Sense, TextEdit, Ui,
    ViewportCommand, vec2,
};
use focus::{Held, Region, picked};
use reader::{Voice, announce, entitle};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    File,
    Edit,
    Assistant,
    Preferences,
    Help,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FamilyGroup {
    Connections,
    Supply,
    Controls,
    Loads,
}

impl FamilyGroup {
    fn title(self, texts: Texts) -> &'static str {
        match self {
            Self::Connections => texts.group_connections(),
            Self::Supply => texts.group_supply(),
            Self::Controls => texts.group_controls(),
            Self::Loads => texts.group_loads(),
        }
    }

    fn of(key: &str) -> Self {
        match key.split('.').next() {
            Some("terminal_block" | "cable" | "connector") => Self::Connections,
            Some("source" | "supply" | "protection") => Self::Supply,
            Some("button" | "contact" | "contactor" | "detector" | "switch") => Self::Controls,
            _ => Self::Loads,
        }
    }
}

/// O que o usuário pediu e que substitui ou fecha o projeto atual.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    New,
    Open,
    /// Um arquivo já escolhido, como o da linha de comando.
    OpenFile(PathBuf),
    Recover(usize),
    Install(Version),
    Close,
    /// Fechar a aba selecionada.
    CloseTab,
}

/// Arquivo que o usuário precisa escolher em um diálogo do sistema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Open,
    /// Com o nome sugerido.
    Save(String),
    /// Destino de um pacote já verificado, com o nome sugerido.
    SavePackage(String),
}

#[derive(Debug, PartialEq, Eq)]
enum Dialog {
    About,
    Licenses(String),
    Updates,
    Launching(Version),
    /// Há alterações não salvas.
    Unsaved(Next),
    /// O arquivo não é o esperado. Substituir mesmo assim?
    Replace(PathBuf, Code),
    /// Uma falha que o usuário precisa ver, com o arquivo envolvido.
    Failure(Code, Option<PathBuf>),
    /// A cópia de recuperação escolhida não serve.
    DamagedCopy,
}

/// Uma escolha entre as opções do catálogo, com a opção padrão no começo.
struct ChoiceList<'a> {
    name: &'a str,
    /// Texto da opção que não escolhe nada.
    default: &'a str,
    current: Option<&'a str>,
    options: &'a [&'a str],
}

/// Rótulo em edição.
struct Renaming {
    id: ComponentId,
    /// O rótulo de que a edição partiu.
    from: String,
    typed: String,
}

/// Número de terminal em edição.
struct Numbering {
    id: ComponentId,
    /// O terminal, pelo nome do catálogo.
    terminal: String,
    /// O número de que a edição partiu, vazio se o terminal mostra o nome do catálogo.
    from: String,
    typed: String,
}

/// O que a linha de comando respondeu. Guarda o motivo, e não o texto, porque o idioma pode mudar.
enum Reply {
    Done,
    Mistake(Mistake),
}

/// Estado da janela. Os testes usam um disco que espera ou falha.
pub struct Window<D = RealDisk> {
    workspace: Workspace<D>,
    tabs: tabs::Tabs<D>,
    /// `None` se não for possível esperar por assistentes.
    live: Option<Live>,
    canvas: Canvas,
    dialog: Option<Dialog>,
    /// Pedido de escolha de arquivo, atendido por quem tem acesso ao sistema.
    ask: Option<Ask>,
    package_destination: Option<PathBuf>,
    /// Se o diálogo do sistema está aberto.
    choosing: bool,
    /// O que fazer quando o salvamento terminar.
    after_save: Option<(u64, Next)>,
    /// A verificação da versão atual do desenho.
    report: Option<(Version, Report)>,
    /// O que encerrou a simulação ou recusou a última ação.
    refused: Vec<Problem>,
    show_problems: bool,
    renaming: Option<Renaming>,
    numbering: Option<Numbering>,
    /// O que está escrito na linha de comando, e a resposta ao último comando.
    command: String,
    reply: Option<Reply>,
    /// O último aviso. Guarda a mensagem, e não o texto, porque o idioma pode mudar.
    status: Option<fn(Texts) -> &'static str>,
    language: Choice,
    texts: Texts,
    /// Onde gravar a escolha do idioma, se o sistema informou a pasta do usuário.
    preferences: Option<PathBuf>,
    closing: bool,
    /// Se o pedido para fechar já foi enviado ao sistema.
    closed: bool,
    /// O título já enviado. Cada envio pede um quadro novo, e repeti-lo não deixaria parar.
    shown_title: String,
    /// Onde cada painel está, para o `F6`.
    regions: BTreeMap<Region, Rect>,
    held: Held,
    /// Se o catálogo deve receber o foco quando for desenhado.
    enter_catalog: bool,
    tab: Tab,
    catalog_open: bool,
    properties_open: bool,
    catalog_group: Option<FamilyGroup>,
    voice: Voice,
    updates: Updater,
    logo: Option<eframe::egui::TextureHandle>,
}

const fn shortcut(modifiers: Modifiers, key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(modifiers, key)
}

const NEW: KeyboardShortcut = shortcut(Modifiers::COMMAND, Key::N);
const OPEN: KeyboardShortcut = shortcut(Modifiers::COMMAND, Key::O);
const SAVE: KeyboardShortcut = shortcut(Modifiers::COMMAND, Key::S);
const SAVE_AS: KeyboardShortcut = shortcut(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S);
const UNDO: KeyboardShortcut = shortcut(Modifiers::COMMAND, Key::Z);
const REDO: KeyboardShortcut = shortcut(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);
const START: KeyboardShortcut = shortcut(Modifiers::NONE, Key::F5);
const STOP: KeyboardShortcut = shortcut(Modifiers::SHIFT, Key::F5);
/// Deixa passar um segundo de tempo simulado. Só age com a simulação rodando.
const ADVANCE: KeyboardShortcut = shortcut(Modifiers::NONE, Key::F8);
/// O tempo que `ADVANCE` e o botão deixam passar, em milissegundos.
const SECOND: u64 = 1000;
const INSERT: KeyboardShortcut = shortcut(Modifiers::NONE, Key::Insert);
const INSERT_LETTER: KeyboardShortcut = shortcut(Modifiers::NONE, Key::A);

impl<D: Disk + Send + Sync + 'static> Window<D> {
    /// `failure` é o motivo de não haver cópias de recuperação, se for o caso.
    pub fn new(
        workspace: Workspace<D>,
        host: Option<Host>,
        failure: Option<std::io::Error>,
        language: Choice,
        preferences: Option<PathBuf>,
    ) -> Self {
        Self {
            workspace,
            tabs: tabs::Tabs::default(),
            live: host.map(Live::new),
            canvas: Canvas::default(),
            dialog: None,
            ask: None,
            package_destination: None,
            choosing: false,
            after_save: None,
            report: None,
            refused: vec![],
            show_problems: false,
            renaming: None,
            numbering: None,
            command: String::new(),
            reply: None,
            status: failure.map(|_| {
                tracing::warn!(recovery_failed = true);
                Texts::no_recovery as fn(Texts) -> _
            }),
            language,
            texts: language.texts(),
            updates: Updater::new(preferences.as_ref().and_then(|p| p.parent()).map(PathBuf::from)),
            logo: None,
            preferences,
            closing: false,
            closed: false,
            shown_title: String::new(),
            regions: BTreeMap::new(),
            held: Held::default(),
            enter_catalog: false,
            tab: Tab::Edit,
            catalog_open: false,
            properties_open: true,
            catalog_group: None,
            voice: Voice::default(),
        }
    }

    pub const fn texts(&self) -> Texts {
        self.texts
    }

    pub fn project(&self) -> &ActiveProject {
        self.workspace.project()
    }

    pub fn document(&self) -> &Document {
        self.project().editor().document().document()
    }

    /// Pede algo que substitui o projeto atual, com confirmação se houver alterações pendentes.
    pub fn request(&mut self, next: Next) {
        if matches!(self.after_save, Some((_, Next::Install(_))))
            && !matches!(next, Next::Install(_))
        {
            self.after_save = None;
        }
        self.finish_renaming();
        if matches!(next, Next::Close | Next::Install(_)) && self.review_close(&next) {
            return;
        }
        if matches!(next, Next::CloseTab) && self.project().has_unsaved_changes() {
            self.dialog = Some(Dialog::Unsaved(next));
        } else {
            self.proceed(next);
        }
    }

    fn proceed(&mut self, next: Next) {
        match next {
            Next::New => {
                self.add_tab();
            }
            Next::Open => {
                self.ask = Some(Ask::Open);
            }
            Next::OpenFile(path) => self.open_tab(path),
            Next::Recover(index) => {
                if self.add_tab() {
                    match self.workspace.recover(index) {
                        Ok(()) => {
                            self.changed_project();
                            self.check_recovered_path();
                        }
                        Err(_) => self.dialog = Some(Dialog::DamagedCopy),
                    }
                }
            }
            Next::Install(_) => {
                self.dialog = Some(Dialog::Launching(self.project().version()));
            }
            Next::Close => {
                self.updates.cancel();
                self.close_all_tabs();
                self.closing = true;
            }
            Next::CloseTab => self.close_tab(),
        }
    }

    fn changed_project(&mut self) {
        self.canvas.reset();
        (self.report, self.renaming, self.status) = (None, None, None);
        self.numbering = None;
        self.command.clear();
        self.reply = None;
        self.refused.clear();
        self.show_problems = false;
        // Responder agora gravaria o projeto novo no lugar do que saiu.
        self.dialog = self.dialog.take().map(|dialog| match dialog {
            Dialog::Replace(path, reason) => Dialog::Failure(reason, Some(path)),
            Dialog::Launching(_) => Dialog::Updates,
            Dialog::About
            | Dialog::Updates
            | Dialog::Licenses(_)
            | Dialog::Unsaved(_)
            | Dialog::Failure(..)
            | Dialog::DamagedCopy => dialog,
        });
    }

    fn save_as(&mut self) {
        if self.choosing {
            return;
        }
        self.finish_renaming();
        self.tabs.save_target = Some(self.tabs.active);
        self.ask = Some(Ask::Save(self.name()));
    }

    fn start(&mut self) {
        self.finish_renaming();
        self.perform(&Action::Start);
    }

    fn save(&mut self) {
        self.finish_renaming();
        match self.project().file() {
            Some(file) => {
                let path = file.path.clone();
                self.save_tab(self.tabs.active, path, false);
            }
            None => self.save_as(),
        }
    }

    /// O próximo pedido de escolha de arquivo. Enquanto o diálogo do sistema não responder a ele,
    /// por [`picked`](Self::picked), não há outro.
    pub fn next_ask(&mut self) -> Option<Ask> {
        let ask = self.ask.take().filter(|_| !self.choosing)?;
        self.choosing = true;
        Some(ask)
    }

    /// Recebe a escolha feita no diálogo do sistema.
    pub fn picked(&mut self, ask: &Ask, path: Option<PathBuf>) {
        self.choosing = false;
        let Some(path) = path else {
            if !matches!(ask, Ask::SavePackage(_)) {
                self.after_save = None;
                self.tabs.discard.clear();
            }
            return;
        };
        match ask {
            Ask::Open => self.open_tab(path),
            Ask::Save(_) => {
                // Nem todo sistema acrescenta a extensão. O nome mudado não foi confirmado.
                let complete = path.extension().is_some_and(|extension| extension == EXTENSION);
                let mut name = path.into_os_string();
                if !complete {
                    name.push(".");
                    name.push(EXTENSION);
                }
                let target = self.tabs.save_target.take().unwrap_or(self.tabs.active);
                self.save_tab(target, name.into(), complete);
            }
            Ask::SavePackage(_) => self.package_destination = Some(path),
        }
    }

    fn name(&self) -> String {
        let name = self.project().file().and_then(|file| file.path.file_name());
        name.map_or_else(
            || format!("{}.{EXTENSION}", self.texts.untitled()),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    pub fn title(&self) -> String {
        let mark = if self.project().has_unsaved_changes() { "• " } else { "" };
        format!("{mark}{} — ArgIO", self.name())
    }

    /// Executa uma ação e guarda a recusa para mostrar.
    fn perform(&mut self, action: &Action) {
        let result = self.workspace.project_mut().perform(action).map(drop);
        self.after(result);
    }

    fn after(&mut self, result: Result<(), ActionError>) {
        match result {
            Ok(()) => self.refused.clear(),
            Err(error) => {
                let found = problems(self.project().editor().document(), &error);
                self.refuse(found);
            }
        }
    }

    /// Mostra o que recusou a última ação, diz em voz alta e aponta os componentes envolvidos.
    fn refuse(&mut self, found: Vec<Problem>) {
        self.refused = found;
        self.refused.iter().for_each(|problem| log::problem(problem.code));
        let lines: Vec<_> = self.refused.iter().map(|problem| line(problem, self.texts)).collect();
        self.voice.say(list(lines.iter().map(String::as_str), " ", self.texts));
        let elements = self.refused.iter().flat_map(|problem| &problem.elements);
        let components = components(elements);
        self.show_problems = true;
        if !components.is_empty() {
            let document = self.project().editor().document().clone();
            self.canvas.point_out(document.document(), components);
        }
    }

    /// A linha de comando: um texto curto que vira as operações de `argio edit`.
    fn command_line(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        entitle(ui, texts.command_line());
        if ui.available_height() >= 54.0 && !self.tabs.history.is_empty() {
            ScrollArea::vertical().id_salt("retorno").max_height(42.0).stick_to_bottom(true).show(
                ui,
                |ui| {
                    for line in &self.tabs.history {
                        ui.label(RichText::new(line).monospace().small());
                    }
                },
            );
        }
        ui.horizontal(|ui| {
            let label = ui.label(texts.command_label());
            let field = TextEdit::singleline(&mut self.command)
                .hint_text(texts.command_hint())
                .char_limit(4096)
                .desired_width(f32::INFINITY);
            let response = ui.add(field).labelled_by(label.id);
            let sent = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            if sent {
                self.run_command();
                response.request_focus();
            }
        });
        let reply = match &self.reply {
            None => None,
            Some(Reply::Done) => Some(texts.command_done().to_owned()),
            Some(Reply::Mistake(mistake)) => Some(match mistake {
                Mistake::Empty => texts.command_empty().to_owned(),
                Mistake::Help => texts.command_help().to_owned(),
                Mistake::Unknown(word) => texts.command_unknown(word),
                Mistake::Number(word) => texts.command_not_number(word),
                Mistake::Usage(verb) => texts.command_usage(texts.command_form(*verb)),
            }),
        };
        if let Some(reply) = reply {
            announce(&ui.label(reply));
        }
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

    /// Trata o que chegou da thread de entrada e saída.
    fn poll(&mut self) {
        self.poll_tabs();
        let pending = self.tabs.pending.remove(&self.tabs.active).unwrap_or_default();
        for event in pending.into_iter().chain(self.workspace.poll(Instant::now())) {
            match event {
                Event::Opened => {
                    self.changed_project();
                    self.opened_tab();
                }
                Event::OpenFailed(path, error) => {
                    self.failed_tab_open();
                    let reason = Problem::open(&error).code;
                    log::problem(reason);
                    self.dialog = Some(Dialog::Failure(reason, Some(path)));
                }
                Event::OpenCancelled => {
                    self.failed_tab_open();
                    self.status = Some(Texts::open_cancelled);
                }
                Event::Saved(confirmed) => {
                    self.report_save(self.tabs.active, Ok(confirmed));
                    self.remember_active();
                    self.status =
                        Some(if confirmed { Texts::saved } else { Texts::saved_unconfirmed });
                    if let Some((_, next)) =
                        self.after_save.take_if(|(tab, _)| *tab == self.tabs.active)
                    {
                        if matches!(next, Next::Install(_))
                            && (!confirmed || self.project().has_unsaved_changes())
                        {
                            self.dialog = Some(Dialog::Updates);
                        } else {
                            self.request(next);
                        }
                    }
                }
                Event::SaveFailed(path, error, current) => {
                    self.report_save(self.tabs.active, Err(Some(&error)));
                    self.after_save.take_if(|(tab, _)| *tab == self.tabs.active);
                    self.tabs.discard.clear();
                    let reason = Problem::save(&error).code;
                    log::problem(reason);
                    let replaceable = current
                        && matches!(
                            error,
                            SaveError::Changed | SaveError::Missing | SaveError::Exists
                        );
                    self.dialog = Some(if replaceable {
                        Dialog::Replace(path, reason)
                    } else {
                        Dialog::Failure(reason, Some(path))
                    });
                }
                Event::Interrupted => {
                    self.report_save(self.tabs.active, Err(None));
                    self.after_save = None;
                    log::problem(Code::SaveInterrupted);
                    self.dialog = Some(Dialog::Failure(Code::SaveInterrupted, None));
                }
                Event::Recoverable => {}
                Event::RecoveryFailed(_) => {
                    tracing::warn!(recovery_failed = true);
                    self.status = Some(Texts::no_recovery);
                }
                Event::PreferencesFailed(_) => {
                    tracing::warn!(preferences_failed = true);
                    self.status = Some(Texts::preferences_not_saved);
                }
            }
        }
    }

    /// Muda o idioma, ou volta a seguir o do sistema. O projeto não participa disso.
    fn choose_language(&mut self, manual: Option<Language>) {
        self.language.manual = manual;
        self.texts = self.language.texts();
        self.tabs.settings.language = self.language.preferences().language;
        self.save_settings();
    }

    /// Trata o que chegou de outras threads. Precisa ser chamada antes de cada quadro e também com a
    /// janela oculta, quando não há quadros.
    pub fn advance(&mut self, context: &Context) {
        self.poll();
        self.advance_updates(context);
        if let Some(wait) = self.next_tab_copy() {
            context.request_repaint_after(wait);
        }
        self.attend(context);
    }

    /// Desenha um quadro.
    pub fn show(&mut self, ui: &mut Ui) {
        ui.ctx().layer_painter(ui.layer_id()).rect_filled(
            ui.ctx().content_rect(),
            0,
            ui.visuals().panel_fill,
        );
        self.close_if_asked(ui);
        if self.dialog.is_none() && self.workspace.recoverable().is_empty() && !self.closing {
            self.shortcuts(ui);
            self.switch_panels(ui);
        }
        self.update_report();
        self.regions.clear();
        let menus = Panel::top("faixa").show(ui, |ui| self.ribbon(ui)).response;
        self.region(Region::Menus, &menus);
        self.permission(ui);
        self.draw_tabs(ui);
        if self.tabs.home && !self.closing {
            let home = CentralPanel::default().show(ui, |ui| self.draw_home(ui)).response;
            self.region(Region::Start, &home);
            self.dialogs(ui);
            self.show_focus(ui);
            self.speak_up(ui);
            let title = format!("{} — ArgIO", self.texts.start_page());
            if self.shown_title != title {
                self.shown_title.clone_from(&title);
                ui.send_viewport_cmd(ViewportCommand::Title(title));
            }
            return;
        }
        let status = Panel::bottom("estado").show(ui, |ui| self.status_bar(ui)).response;
        self.region(Region::Status, &status);
        if self.properties_open {
            let width = if ui.available_width() >= 1000.0 { 248.0 } else { 210.0 };
            let properties = Panel::right("propriedades").resizable(false).exact_size(width);
            let properties = properties
                .show(ui, |ui| ScrollArea::vertical().show(ui, |ui| self.properties(ui)))
                .response;
            self.region(Region::Properties, &properties);
        }
        let command = Panel::bottom("comando").show(ui, |ui| self.command_line(ui)).response;
        self.region(Region::Command, &command);
        if self.show_problems {
            // Uma altura que a pessoa mudasse só com o mouse ficaria fora do alcance do teclado.
            let remaining = ui.available_height();
            let height = (remaining / 3.0).clamp(60.0, 110.0).min(remaining * 0.55);
            let problems = Panel::bottom("problemas").resizable(false).exact_size(height);
            let problems = problems.show(ui, |ui| self.problem_list(ui)).response;
            self.region(Region::Problems, &problems);
        }
        if self.catalog_open {
            let catalog = Panel::left("componentes").resizable(false).exact_size(180.0);
            let catalog =
                catalog.show(ui, |ui| ScrollArea::vertical().show(ui, |ui| self.catalog(ui)));
            self.region(Region::Catalog, &catalog.response);
        }
        let canvas = CentralPanel::no_frame().show(ui, |ui| {
            let simulating = self.project().simulation().map(|found| found.number());
            let version = self.project().version();
            let selection =
                ui.input(|input| !input.events.is_empty()).then(|| self.canvas.selection.clone());
            let result = self.canvas.show(ui, self.workspace.project_mut(), self.texts);
            if let Some(error) = result {
                self.after(Err(error));
            } else if simulating.is_none() && self.report_is_old() {
                self.refused.clear();
            }
            if selection.is_some_and(|before| before != self.canvas.selection)
                || version != self.project().version()
                || simulating != self.project().simulation().map(|found| found.number())
            {
                ui.request_repaint();
            }
        });
        self.region(Region::Canvas, &canvas.response);
        self.dialogs(ui);
        self.show_focus(ui);
        self.speak_up(ui);
        let title = self.title();
        if title != self.shown_title {
            self.shown_title.clone_from(&title);
            ui.send_viewport_cmd(ViewportCommand::Title(title));
        }
    }

    fn close_if_asked(&mut self, ui: &Ui) {
        let asked = ui.input(|input| input.viewport().close_requested());
        if self.closing && self.tabs_idle() && !self.updates.saving() {
            if !asked && !self.closed {
                self.closed = true;
                ui.send_viewport_cmd(ViewportCommand::Close);
            }
        } else if asked {
            ui.send_viewport_cmd(ViewportCommand::CancelClose);
            if !self.closing && !matches!(self.dialog, Some(Dialog::Launching(_))) {
                self.after_save = None;
                self.request(Next::Close);
            }
        }
    }

    fn shortcuts(&mut self, ui: &Ui) {
        // O atalho mais específico vem primeiro: `consume_shortcut` aceita um `Shift` a mais.
        let pressed = |shortcut| ui.input_mut(|input| input.consume_shortcut(&shortcut));
        if self.tab_shortcuts(ui) {
            return;
        }
        if self.tabs.home {
            if pressed(NEW) {
                self.request(Next::New);
            } else if pressed(OPEN) {
                self.request(Next::Open);
            }
            return;
        }
        if pressed(SAVE_AS) {
            self.save_as();
        } else if pressed(SAVE) {
            self.save();
        } else if pressed(NEW) {
            self.request(Next::New);
        } else if pressed(OPEN) {
            self.request(Next::Open);
        } else if pressed(STOP) {
            self.perform(&Action::Stop);
        } else if pressed(START) {
            self.canvas.use_keys();
            self.start();
        } else if pressed(ADVANCE) && self.project().simulation().is_some() {
            self.perform(&Action::Wait(SECOND));
        }
        // Em um campo de texto, desfazer vale para o texto.
        if !ui.ctx().text_edit_focused() {
            let drawing = ui.memory(|memory| memory.has_focus(Canvas::id()));
            if self.project().simulation().is_none()
                && (pressed(INSERT) || (drawing && pressed(INSERT_LETTER)))
            {
                self.catalog_open = true;
                self.catalog_group = None;
                self.enter_catalog = true;
            }
            if pressed(REDO) {
                self.perform(&Action::Redo);
            } else if pressed(UNDO) {
                self.perform(&Action::Undo);
            }
        }
    }

    fn report_is_old(&self) -> bool {
        self.report.as_ref().is_none_or(|(version, _)| *version != self.project().version())
    }

    fn update_report(&mut self) {
        if self.report_is_old() {
            let report = check(self.project().editor().document());
            self.report = Some((self.project().version(), report));
            // O que estava apontado pode já estar resolvido.
            self.canvas.marked.clear();
        }
    }

    fn ribbon(&mut self, ui: &mut Ui) {
        let running = self.project().simulation().is_some();
        let editor = self.project().editor();
        let (can_undo, can_redo) = (!running && editor.can_undo(), !running && editor.can_redo());
        let some = !running && self.canvas.selection != Selection::default();
        let texts = self.texts;
        entitle(ui, texts.menu_bar());
        let wide = ui.available_width() >= 1120.0;
        if wide {
            self.quick_access(ui);
        }
        ui.horizontal_wrapped(|ui| {
            for (tab, title) in [
                (Tab::File, texts.menu_file()),
                (Tab::Edit, texts.menu_edit()),
                (Tab::Assistant, texts.menu_assistant()),
                (Tab::Preferences, texts.menu_preferences()),
                (Tab::Help, texts.menu_help()),
            ] {
                let response = ui.selectable_label(self.tab == tab, title);
                if self.tab == tab {
                    crate::theme::tab_bar(ui, response.rect);
                }
                if response.clicked() {
                    self.tab = tab;
                }
            }
            if ui.button(texts.show_all()).clicked() {
                self.canvas.fit();
            }
            let (action, shortcut) =
                if running { (texts.stop(), STOP) } else { (texts.simulate(), START) };
            if ui
                .add_enabled(!self.tabs.home, Button::new(action))
                .on_hover_text(keys(ui, shortcut))
                .clicked()
            {
                if running {
                    self.perform(&Action::Stop);
                } else {
                    self.start();
                }
            }
        });
        ui.separator();
        if self.tab != Tab::Edit || !wide {
            ui.horizontal_wrapped(|ui| {
                let item =
                    |ui: &mut Ui, enabled, text: &str, shortcut: Option<KeyboardShortcut>| {
                        let hint = shortcut.map(|shortcut| keys(ui, shortcut));
                        let button = Button::new(text);
                        // Um atalho vazio deixaria um espaço no fim do nome lido pelo leitor de tela.
                        let button = match hint {
                            Some(hint) => button.shortcut_text(hint),
                            None => button,
                        };
                        picked(&ui.add_enabled(enabled, button))
                    };
                match self.tab {
                    Tab::File => {
                        if item(ui, true, texts.new_project(), Some(NEW)) {
                            self.request(Next::New);
                        }
                        if item(ui, true, texts.open(), Some(OPEN)) {
                            self.request(Next::Open);
                        }
                        if item(ui, !self.tabs.home, texts.save(), Some(SAVE)) {
                            self.save();
                        }
                        if item(ui, !self.tabs.home, texts.save_as(), Some(SAVE_AS)) {
                            self.save_as();
                        }
                        if item(ui, true, texts.quit(), None) {
                            self.request(Next::Close);
                        }
                    }
                    Tab::Edit if !wide => {
                        if item(ui, can_undo, texts.undo(), Some(UNDO)) {
                            self.perform(&Action::Undo);
                        }
                        if item(ui, can_redo, texts.redo(), Some(REDO)) {
                            self.perform(&Action::Redo);
                        }
                        if item(ui, some, texts.rotate(), Some(shortcut(Modifiers::NONE, Key::R))) {
                            let result = self.canvas.rotate(self.workspace.project_mut());
                            self.after(result);
                        }
                        if item(
                            ui,
                            some,
                            texts.remove(),
                            Some(shortcut(Modifiers::NONE, Key::Delete)),
                        ) {
                            let result = self.canvas.remove(self.workspace.project_mut());
                            self.after(result);
                        }
                        if item(ui, !running, texts.reroute(), None) {
                            let wires = self.document().wires().keys().cloned().collect();
                            let all = Selection { wires, ..Selection::default() };
                            self.perform(&Action::Edit(Edit::Arrange(all)));
                        }
                        let arrange =
                            if some { texts.arrange_selection() } else { texts.arrange_all() };
                        if item(ui, !running, arrange, None) {
                            self.arrange();
                        }
                    }
                    Tab::Edit => {}
                    Tab::Assistant => self.assistant_controls(ui),
                    Tab::Preferences => self.preferences_controls(ui),
                    Tab::Help => {
                        if item(ui, true, texts.about(), None) {
                            self.dialog = Some(Dialog::About);
                        }
                        if item(ui, true, texts.menu_update(), None) {
                            self.updates.check(updates::wake(ui.ctx()));
                            self.dialog = Some(Dialog::Updates);
                        }
                    }
                }
            });
        }
        if self.tab == Tab::Edit && wide {
            self.electrical_ribbon(ui);
        }
        if self.tab == Tab::Edit && !wide {
            ui.horizontal_wrapped(|ui| {
                let wiring = matches!(self.canvas.tool, Tool::Wire(_));
                let joining = self.canvas.tool == Tool::Join;
                for (title, tool, chosen) in [
                    (texts.wire(), Tool::Wire(None), wiring),
                    (texts.junction(), Tool::Join, joining),
                ] {
                    let response = ui.add_enabled(!running, Button::new(title).selected(chosen));
                    self.take_up(ui, &response, chosen, tool);
                }
                let all = self.catalog_open && self.catalog_group.is_none();
                if ui
                    .add_enabled(!running, Button::new(texts.palette_toggle()).selected(all))
                    .clicked()
                {
                    self.show_catalog(None);
                }
                for (group, key) in [
                    (FamilyGroup::Connections, "terminal_block.round.2"),
                    (FamilyGroup::Supply, "source.dc2"),
                    (FamilyGroup::Controls, "contact.aux.no"),
                    (FamilyGroup::Loads, "coil.relay"),
                ] {
                    let open = self.catalog_open && self.catalog_group == Some(group);
                    let title = group.title(texts);
                    let font = eframe::egui::TextStyle::Button.resolve(ui.style());
                    let label = ui.painter().layout_no_wrap(
                        title.to_owned(),
                        font,
                        ui.visuals().text_color(),
                    );
                    let size = vec2(label.size().x + 45.0, 22.0);
                    let response =
                        ui.add_enabled(!running, Button::new(title).selected(open).min_size(size));
                    let area = Rect::from_center_size(
                        response.rect.left_center() + vec2(12.0, 0.0),
                        vec2(18.0, 18.0),
                    );
                    Self::palette_icon(ui, key, area);
                    if response.clicked() {
                        self.show_catalog(Some(group));
                    }
                }
                self.layers_menu(ui);
                if running {
                    ui.strong(texts.simulating());
                }
            });
        }
        self.connected(ui);
    }

    fn show_catalog(&mut self, group: Option<FamilyGroup>) {
        self.catalog_open = !self.catalog_open || self.catalog_group != group;
        self.catalog_group = group;
        self.enter_catalog = self.catalog_open;
    }

    /// Mostra ou esconde fios por tipo de condutor e componentes por cor. Só muda o desenho.
    fn layers_menu(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        ui.menu_button(texts.menu_layers(), |ui| {
            let layers = Layers::all();
            let (conductors, colors): (Vec<Layer>, Vec<Layer>) =
                layers.into_iter().partition(|layer| matches!(layer, Layer::Conductor(_)));
            let groups = [(texts.layers_conductors(), conductors), (texts.layers_colors(), colors)];
            for (title, group) in groups {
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
            if picked(&ui.add_enabled(any, Button::new(texts.layers_show_all()))) {
                self.canvas.layers.show_all();
            }
        });
    }

    fn preferences_controls(&mut self, ui: &mut Ui) {
        self.layers_menu(ui);
        ui.menu_button(self.texts.theme_menu(), |ui| {
            let current = self.tabs.settings.theme.as_deref().unwrap_or("dark");
            for (key, title) in [
                ("dark", self.texts.theme_dark()),
                ("light", self.texts.theme_light()),
                ("system", self.texts.follow_system()),
            ] {
                if picked(&ui.radio(current == key, title)) {
                    self.tabs.settings.theme = Some(key.to_owned());
                    crate::theme::choose(ui.ctx(), Some(key));
                    self.save_settings();
                    break;
                }
            }
        });
        ui.checkbox(&mut self.canvas.show_values, self.texts.show_values());
        ui.menu_button(self.texts.menu_language(), |ui| {
            let languages = Language::ALL.map(|language| (Some(language), language.name()));
            for (manual, name) in [(None, self.texts.follow_system())].into_iter().chain(languages)
            {
                if picked(&ui.radio(self.language.manual == manual, name)) {
                    self.choose_language(manual);
                }
            }
        });
        if picked(&ui.checkbox(&mut self.canvas.numbers, self.texts.show_numbers())) {
            // A opção só muda o desenho: o que está na tela precisa ser redesenhado.
            ui.ctx().request_repaint();
        }
    }

    /// Reposiciona a seleção ou, sem seleção, o desenho inteiro.
    fn arrange(&mut self) {
        let Selection { components, wires, .. } = self.canvas.selection.clone();
        let mut chosen = Selection { components, wires, ..Selection::default() };
        let all = chosen == Selection::default();
        if all {
            chosen.components = self.document().components().keys().cloned().collect();
        }
        self.perform(&Action::Edit(Edit::Arrange(chosen)));
        if all {
            self.canvas.fit();
        }
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        entitle(ui, texts.status_bar());
        // Em uma janela estreita, o que não cabe desce para outra linha.
        ui.horizontal_wrapped(|ui| {
            let coordinates = self.canvas.coordinates(ui, self.document()).map_or_else(
                || texts.grid_coordinates("—", "—"),
                |(x, y)| texts.grid_coordinates(&x.to_string(), &y.to_string()),
            );
            ui.label(coordinates);
            let mut shown = !self.canvas.hide_grid;
            if ui.checkbox(&mut shown, texts.show_grid()).changed() {
                self.canvas.hide_grid = !shown;
            }
            ui.label(texts.snap_always());
            let running = self.project().simulation().is_some();
            let count = self.report.as_ref().map_or(0, |(_, report)| report.problems.len());
            let text = match count {
                0 => texts.ready().to_owned(),
                count => texts.problems(count),
            };
            if ui.selectable_label(self.show_problems, text).clicked() {
                self.show_problems = !self.show_problems;
            }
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
                ui.separator();
            }
            let (pointer, keys) = match &self.canvas.tool {
                Tool::Insert(..) => (texts.hint_insert(), texts.hint_insert_keys()),
                Tool::Wire(None) => (texts.hint_wire_start(), texts.hint_wire_start_keys()),
                Tool::Wire(Some(_)) => (texts.hint_wire_end(), texts.hint_wire_end_keys()),
                Tool::Join => (texts.hint_join(), texts.hint_join_keys()),
                Tool::Select if running => (texts.hint_press(), texts.hint_press_keys()),
                Tool::Select => (texts.hint_select(), texts.hint_select_keys()),
            };
            let keyed = self.canvas.is_keyed();
            let hint = ui.label(if keyed { keys } else { pointer });
            // Com uma ferramenta na mão, a dica diz o que fazer em seguida.
            if keyed && self.canvas.tool != Tool::Select {
                announce(&hint);
            }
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
                ui.separator();
                announce(&ui.label(status));
            }
        });
    }

    fn problem_list(&mut self, ui: &mut Ui) {
        entitle(ui, self.texts.problem_list());
        let (problems, warnings) = self
            .report
            .as_ref()
            .map(|(_, report)| (report.problems.clone(), report.warnings.clone()))
            .unwrap_or_default();
        // Uma recusa ao iniciar repete o que a verificação já mostra.
        let refused = self.refused.iter().filter(|problem| !problems.contains(problem));
        let all: Vec<_> = refused.chain(&problems).chain(&warnings).cloned().collect();
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if all.is_empty() {
                ui.label(self.texts.no_problems());
            }
            for problem in all {
                let response = ui.selectable_label(false, line(&problem, self.texts));
                follow_focus(&response);
                if response.clicked() {
                    let document = self.project().editor().document().clone();
                    self.canvas.point_out(document.document(), components(&problem.elements));
                }
            }
        });
    }

    fn catalog(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        entitle(ui, self.texts.components());
        ui.strong(
            self.catalog_group.map_or(self.texts.components(), |group| group.title(self.texts)),
        );
        if self.project().simulation().is_some() {
            ui.disable();
        }
        static PALETTE: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
        for &key in PALETTE.get_or_init(palette_types) {
            if self.catalog_group.is_some_and(|group| FamilyGroup::of(key) != group) {
                continue;
            }
            let kind = TypeKey::from(key);
            let chosen = matches!(&self.canvas.tool, Tool::Insert(current, _) if *current == kind);
            let name = self.texts.kind(key);
            let icon = vec2(30.0, 34.0);
            let response = ui
                .horizontal(|ui| {
                    let (area, _) = ui.allocate_exact_size(icon, Sense::hover());
                    Self::palette_icon(ui, key, area);
                    ui.add(Button::new(name).selected(chosen).wrap())
                })
                .inner;
            if std::mem::take(&mut self.enter_catalog) {
                response.request_focus();
            }
            self.take_up(ui, &response, chosen, Tool::Insert(kind, Rotation::R0));
        }
    }

    /// O mesmo símbolo acompanha a família na faixa e o tipo no catálogo.
    fn palette_icon(ui: &Ui, key: &str, area: Rect) {
        if let Ok(label) = Label::try_from("X") {
            let mut view = View::default();
            view.set_area(area);
            view.center_on(area.height() / 5.0);
            let at = Point::default();
            let sample = Component {
                kind: TypeKey::from(key),
                label,
                at,
                rotation: Rotation::R0,
                coil: None,
                color: None,
                delays: None,
                display: Default::default(),
                numbers: std::collections::BTreeMap::new(),
            };
            let line = ui.visuals().text_color();
            let ink = Ink { line, active: line, dark: false };
            symbol::draw(ui.painter(), &view, &sample, RenderMode::Technical, ink);
        }
    }

    /// Pega a ferramenta clicada, ou larga a que já estava na mão, e volta ao desenho.
    fn take_up(&mut self, ui: &Ui, response: &Response, chosen: bool, tool: Tool) {
        follow_focus(response);
        if response.clicked() {
            let keyed = !response.clicked_by(PointerButton::Primary);
            self.canvas.take_up(if chosen { Tool::Select } else { tool }, keyed);
            // O desenho vem depois neste quadro, e o mesmo `Enter` já usaria a ferramenta.
            ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
            ui.memory_mut(|memory| memory.request_focus(Canvas::id()));
        }
    }

    fn properties(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        entitle(ui, self.texts.properties());
        ui.strong(self.texts.properties());
        let Selection { components, junctions, wires } = &self.canvas.selection;
        let mut chosen = components.iter();
        let (Some(id), None) = (chosen.next().cloned(), chosen.next()) else {
            let (parts, others) = (components.len(), junctions.len() + wires.len());
            let only_wire = (parts == 0 && junctions.is_empty()).then(|| wires.iter().next());
            let only_wire = only_wire.flatten().filter(|_| wires.len() == 1).cloned();
            self.finish_renaming();
            if let Some(wire) = only_wire {
                self.wire_properties(ui, &wire);
                return;
            }
            ui.label(match (parts, others) {
                (0, 0) => self.texts.nothing_selected().to_owned(),
                (0, others) => self.texts.wires_selected(&others.to_string()),
                (parts, _) => self.texts.components_selected(&parts.to_string()),
            });
            return;
        };
        if self.renaming.as_ref().is_some_and(|renaming| renaming.id != id) {
            self.finish_renaming();
        }
        let Some(component) = self.document().components().get(&id).cloned() else { return };
        if self.canvas.layers.hides_component(&component) {
            announce(&ui.label(self.texts.hidden_selection()));
        }
        if self.project().simulation().is_some() {
            ui.disable();
        }
        property_section(ui, self.texts.group_general());
        ui.label(self.texts.kind(component.kind.as_str()));
        ui.add_space(6.0);
        property_row(ui, self.texts.label(), |ui, name| {
            self.label_field(ui, name, &id, component.label.as_str());
        });
        let role = find(&component.kind).map(|definition| definition.role);
        if matches!(role, Some(ElectricalRole::Contact { .. })) {
            self.coil_field(ui, &id, component.coil.as_ref());
        }
        self.variation_fields(ui, &id, &component);
        let colors = role.map_or(&[][..], |role| role.colors());
        if !colors.is_empty() {
            ui.add_space(6.0);
            property_section(ui, self.texts.color());
            let current = component.color.as_ref().map(Pick::as_str);
            let texts = self.texts;
            let list = ChoiceList {
                name: texts.color(),
                default: texts.default_color(),
                current,
                options: colors,
            };
            let chosen = self.choice_field(ui, &list, &|key| texts.color_name(key));
            if let Some(color) = chosen {
                self.perform(&Action::Edit(Edit::Color { id: id.clone(), color }));
            }
        }
        if role.is_some_and(|role| role.accepts_delays()) {
            ui.add_space(6.0);
            property_section(ui, self.texts.group_time());
            self.delay_fields(ui, &id, component.delays);
        }
        self.display_fields(ui, &id, &component);
        self.number_fields(ui, &id, &component);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let rotate = ui.button(self.texts.rotate());
            follow_focus(&rotate);
            if rotate.clicked() {
                let result = self.canvas.rotate(self.workspace.project_mut());
                self.after(result);
            }
            let remove = ui.button(self.texts.remove());
            follow_focus(&remove);
            if remove.clicked() {
                let result = self.canvas.remove(self.workspace.project_mut());
                self.after(result);
            }
        });
        if let Some(found) = symbol::metadata(&component.kind) {
            self.symbol_notes(ui, component.kind.as_str(), found);
        }
    }

    /// Edita uma anotação por vez, no mesmo histórico das demais propriedades.
    fn display_fields(&mut self, ui: &mut Ui, id: &ComponentId, component: &Component) {
        let Some(definition) = find(&component.kind) else { return };
        ui.add_space(6.0);
        property_section(ui, self.texts.display_values());
        for field in
            DisplayField::ALL.into_iter().filter(|field| definition.accepts_display(*field))
        {
            let value = component.display.get(field).unwrap_or_default();
            let input = ui.make_persistent_id((self.tabs.active, id.as_str(), field.key()));
            let mut typed = ui
                .data_mut(|data| data.get_temp::<String>(input))
                .unwrap_or_else(|| value.to_owned());
            property_row(ui, self.texts.display_field(field), |ui, label| {
                let editor = if field == DisplayField::Note {
                    TextEdit::multiline(&mut typed).desired_rows(2).char_limit(512)
                } else {
                    TextEdit::singleline(&mut typed)
                        .hint_text(field.units().join(" / "))
                        .char_limit(96)
                };
                let response =
                    ui.add(editor.desired_width(ui.available_width())).labelled_by(label);
                follow_focus(&response);
                if response.has_focus() {
                    ui.data_mut(|data| data.insert_temp(input, typed.clone()));
                } else {
                    ui.data_mut(|data| data.remove::<String>(input));
                }
                if response.lost_focus()
                    && typed != value
                    && !ui.input(|input| input.key_pressed(Key::Escape))
                {
                    self.perform(&Action::Edit(Edit::DisplayValue {
                        id: id.clone(),
                        field,
                        value: (!typed.trim().is_empty()).then_some(typed),
                    }));
                }
            });
        }
    }

    /// Os atrasos de uma bobina temporizadora, em milissegundos. Zero nos dois é o mesmo que nenhum.
    fn delay_fields(&mut self, ui: &mut Ui, id: &ComponentId, current: Option<Delays>) {
        let texts = self.texts;
        let unit = format!(" {}", texts.unit_ms());
        let (mut on, mut off) = current.map_or((0, 0), |found| (found.on_ms(), found.off_ms()));
        let mut changed = false;
        property_row(ui, texts.delay_on(), |ui, name| {
            let field = DragValue::new(&mut on).range(0..=MAX_DELAY_MS).suffix(unit.clone());
            let response = ui.add(field).labelled_by(name);
            follow_focus(&response);
            changed |= response.changed();
        });
        property_row(ui, texts.delay_off(), |ui, name| {
            let field = DragValue::new(&mut off).range(0..=MAX_DELAY_MS).suffix(unit.clone());
            let response = ui.add(field).labelled_by(name);
            follow_focus(&response);
            changed |= response.changed();
        });
        if changed {
            let delays = if on == 0 && off == 0 { None } else { Delays::new(on, off).ok() };
            self.perform(&Action::Edit(Edit::Delays { id: id.clone(), delays }));
        }
    }

    /// De onde vem o desenho do símbolo e se ele já foi conferido com a norma.
    fn symbol_notes(&self, ui: &mut Ui, key: &str, found: SymbolMetadata) {
        let texts = self.texts;
        ui.add_space(6.0);
        ui.separator();
        ui.strong(texts.symbol_heading());
        ui.label(match found.validation {
            ValidationStatus::Draft => texts.status_draft(),
            ValidationStatus::UnderReview => texts.status_review(),
            ValidationStatus::Verified => texts.status_verified(),
        });
        ui.label(texts.symbol_key(key));
        ui.label(texts.symbol_standard(match found.standard {
            Standard::Iec60617 => texts.iec_60617(),
        }));
        ui.label(texts.symbol_legacy(found.legacy_reference.unwrap_or(texts.none_given())));
        ui.label(texts.symbol_official(found.iec_reference.unwrap_or(texts.pending())));
    }

    /// O rótulo muda ao sair do campo ou com `Enter`, em uma única etapa do histórico. `Esc`
    /// descarta o que foi digitado.
    fn label_field(&mut self, ui: &mut Ui, name: Id, id: &ComponentId, current: &str) {
        let mut typed = match self.renaming.take() {
            Some(renaming) if renaming.from == current => renaming.typed,
            Some(_) | None => current.to_owned(),
        };
        let field = TextEdit::singleline(&mut typed).desired_width(120.0);
        let response = ui.add(field).labelled_by(name);
        follow_focus(&response);
        let cancelled = ui.input(|input| input.key_pressed(Key::Escape));
        if !(response.lost_focus() && cancelled) {
            self.renaming = Some(Renaming { id: id.clone(), from: current.to_owned(), typed });
        }
        if response.lost_focus() {
            self.finish_renaming();
        }
    }

    /// Um campo por aspecto em que o tipo pode ser trocado, como o contato NA pelo NF. A troca
    /// mantém posição, rótulo, bobina e os fios dos terminais que o tipo novo também tem.
    fn variation_fields(&mut self, ui: &mut Ui, id: &ComponentId, component: &Component) {
        let texts = self.texts;
        for variation in variations(&component.kind) {
            let mut chosen = None;
            let mut focused = false;
            let name = texts.variation_name(variation.axis.name());
            let response = property_row(ui, name, |ui, label| {
                let list = ComboBox::from_id_salt(name)
                    .selected_text(texts.option_name(variation.current))
                    .width(ui.available_width().min(150.0))
                    .truncate()
                    .show_ui(ui, |ui| {
                        for choice in &variation.options {
                            let option = texts.option_name(choice.option);
                            let item =
                                ui.selectable_label(choice.option == variation.current, option);
                            if picked(&item) && choice.option != variation.current {
                                focused = item.has_focus();
                                chosen = Some(choice.kind);
                            }
                        }
                    });
                list.response.labelled_by(label)
            });
            // O item em foco some junto com a lista.
            if focused {
                response.request_focus();
            }
            follow_focus(&response);
            if let Some(kind) = chosen {
                self.retype(id, component, kind);
            }
        }
    }

    /// Troca o tipo por uma variação e avisa se algum fio ligado ficou sem terminal.
    fn retype(&mut self, id: &ComponentId, component: &Component, kind: &str) {
        let kind = TypeKey::from(kind);
        let kept = correspondence(&component.kind, &kind).unwrap_or_default();
        let ends: Vec<_> = self.document().wires().values().flat_map(|wire| wire.ends()).collect();
        let lost = ends.iter().any(|end| match end {
            Endpoint::Terminal(owner, terminal) => {
                owner == id && !kept.iter().any(|(old, _)| *old == terminal.as_str())
            }
            Endpoint::Junction(_) => false,
        });
        let lost_values = find(&kind).is_some_and(|definition| {
            component.display.iter().any(|(field, _)| !definition.accepts_display(field))
        });
        self.perform(&Action::Edit(Edit::Retype { id: id.clone(), kind }));
        if self.refused.is_empty() {
            self.status = match (lost, lost_values) {
                (true, true) => Some(Texts::variation_wires_and_values_removed),
                (true, false) => Some(Texts::variation_wires_removed),
                (false, true) => Some(Texts::variation_values_removed),
                (false, false) => self.status,
            };
        }
    }

    /// Um campo por terminal: o número mostrado ao lado dele. Vazio mostra o nome do catálogo.
    fn number_fields(&mut self, ui: &mut Ui, id: &ComponentId, component: &Component) {
        let names: Vec<&'static str> = terminals(component).map(|(name, _)| name).collect();
        // Um componente com um só terminal, ou nenhum, não ganha a lista.
        if names.len() < 2 {
            return;
        }
        ui.add_space(6.0);
        property_section(ui, self.texts.terminals_title());
        for name in names {
            let current = TerminalKey::try_from(name)
                .ok()
                .and_then(|key| component.numbers.get(&key))
                .map_or("", |number| number.as_str());
            property_row(ui, name, |ui, caption| {
                let mut typed = match self.numbering.take() {
                    Some(n) if n.id == *id && n.terminal == name && n.from == current => n.typed,
                    Some(other) if other.id != *id || other.terminal != name => {
                        // Outro campo ficou pela metade: o que foi digitado vale.
                        self.numbering = Some(other);
                        self.finish_numbering();
                        current.to_owned()
                    }
                    Some(_) | None => current.to_owned(),
                };
                let field = TextEdit::singleline(&mut typed).hint_text(name).desired_width(70.0);
                let response = ui.add(field).labelled_by(caption);
                follow_focus(&response);
                let response = response.on_hover_text(self.texts.terminal_number_of(name));
                let cancelled = ui.input(|input| input.key_pressed(Key::Escape));
                if !(response.lost_focus() && cancelled) {
                    self.numbering = Some(Numbering {
                        id: id.clone(),
                        terminal: name.to_owned(),
                        from: current.to_owned(),
                        typed,
                    });
                }
                if response.lost_focus() {
                    self.finish_numbering();
                }
            });
        }
    }

    /// Aplica o número de terminal que ainda está sendo digitado.
    fn finish_numbering(&mut self) {
        let Some(Numbering { id, terminal, from, typed }) = self.numbering.take() else { return };
        if typed == from {
            return;
        }
        let Ok(key) = TerminalKey::try_from(terminal.as_str()) else { return };
        let number = if typed.is_empty() {
            None
        } else {
            match Designation::try_from(typed.as_str()) {
                Ok(number) => Some(number),
                Err(error) => return self.after(Err(EditError::from(error).into())),
            }
        };
        self.perform(&Action::Edit(Edit::Number { id, terminal: key, number }));
    }

    /// Aplica o rótulo que ainda está sendo digitado.
    fn finish_renaming(&mut self) {
        self.finish_numbering();
        let Some(Renaming { id, from, typed }) = self.renaming.take() else { return };
        let component = self.document().components().get(&id);
        if typed == from || component.is_none_or(|component| component.label.as_str() != from) {
            return;
        }
        match Label::try_from(typed.as_str()) {
            Ok(label) => self.perform(&Action::Edit(Edit::Rename { id, label })),
            Err(error) => self.after(Err(EditError::from(error).into())),
        }
    }

    /// O fio escolhido: o tipo de condutor, que também define a cor e a sigla do traço.
    fn wire_properties(&mut self, ui: &mut Ui, wire: &WireId) {
        let Some(current) = self.document().wires().get(wire).map(|found| found.conductor.clone())
        else {
            return;
        };
        if self.project().simulation().is_some() {
            ui.disable();
        }
        ui.label(self.texts.a_wire());
        let texts = self.texts;
        let current = current.as_ref().map(Pick::as_str);
        let list = ChoiceList {
            name: texts.conductor(),
            default: texts.plain_wire(),
            current,
            options: &CONDUCTORS,
        };
        let chosen = self.choice_field(ui, &list, &|key| texts.conductor_name(key));
        if let Some(conductor) = chosen {
            self.perform(&Action::Edit(Edit::Conduct { wire: wire.clone(), conductor }));
        }
    }

    /// Uma lista de escolhas com a opção padrão no começo. Devolve a escolha feita.
    fn choice_field(
        &self,
        ui: &mut Ui,
        list: &ChoiceList<'_>,
        name_of: &dyn for<'k> Fn(&'k str) -> &'static str,
    ) -> Option<Option<Pick>> {
        let default = list.default;
        let shown = list.current.map_or(default, |key| name_of(key));
        let mut chosen = None;
        let mut focused = false;
        let response = property_row(ui, list.name, |ui, label| {
            let combo = ComboBox::from_id_salt(list.name)
                .selected_text(shown)
                .width(ui.available_width().min(120.0))
                .truncate();
            let combo = combo.show_ui(ui, |ui| {
                let mut offer = |key: Option<&str>, text: &str| {
                    let item = ui.selectable_label(list.current == key, text);
                    if picked(&item) {
                        focused = item.has_focus();
                        chosen = Some(key.and_then(|key| Pick::try_from(key).ok()));
                    }
                };
                offer(None, default);
                for key in list.options {
                    offer(Some(key), name_of(key));
                }
            });
            combo.response.labelled_by(label)
        });
        // O item em foco some junto com a lista.
        if focused {
            response.request_focus();
        }
        follow_focus(&response);
        chosen
    }

    fn coil_field(&mut self, ui: &mut Ui, contact: &ComponentId, current: Option<&ComponentId>) {
        let is_coil = |component: &Component| {
            let role = find(&component.kind).map(|definition| definition.role);
            matches!(role, Some(ElectricalRole::Coil { .. } | ElectricalRole::Latch { .. }))
        };
        let components = self.document().components().iter();
        let mut coils: Vec<_> = components
            .filter(|(_, component)| is_coil(component))
            .map(|(id, component)| (component.label.as_str().to_owned(), id.clone()))
            .collect();
        coils.sort();
        let label = |id: &ComponentId| coils.iter().find(|(_, coil)| coil == id);
        let shown = current.and_then(label).map_or(self.texts.no_coil(), |(label, _)| label);
        let mut chosen = None;
        let mut focused = false;
        let texts = self.texts;
        let response = property_row(ui, texts.coil(), |ui, name| {
            let list = ComboBox::from_id_salt(texts.coil())
                .selected_text(shown)
                .width(ui.available_width().min(100.0))
                .truncate();
            let list = list.show_ui(ui, |ui| {
                let mut offer = |id: Option<&ComponentId>, label: &str| {
                    let item = ui.selectable_label(current == id, label);
                    if picked(&item) {
                        focused = item.has_focus();
                        chosen = Some(id.cloned());
                    }
                };
                offer(None, texts.no_coil());
                for (label, id) in &coils {
                    offer(Some(id), label);
                }
            });
            list.response.labelled_by(name)
        });
        // O item em foco some junto com a lista.
        if focused {
            response.request_focus();
        }
        follow_focus(&response);
        if let Some(coil) = chosen {
            self.perform(&Action::Edit(Edit::Link { contact: contact.clone(), coil }));
        }
    }

    fn dialogs(&mut self, ui: &Ui) {
        let open = if self.closing {
            !self.tabs_idle() || self.updates.saving()
        } else {
            self.dialog.is_some() || !self.workspace.recoverable().is_empty()
        };
        self.hold_focus(ui, open);
        if self.closing {
            if !self.tabs_idle() || self.updates.saving() {
                self.finishing(ui);
            }
            return;
        }
        match self.dialog.take() {
            Some(dialog) => self.dialog = self.dialog(ui, dialog),
            None if !self.workspace.recoverable().is_empty() => self.recovery(ui),
            None => {}
        }
    }

    /// Mostra um diálogo e devolve o que deve continuar aberto.
    fn dialog(&mut self, ui: &Ui, dialog: Dialog) -> Option<Dialog> {
        let texts = self.texts;
        let response = Modal::new(Id::unique("dialogo")).show(ui.ctx(), |ui| {
            ui.set_max_width(380.0);
            match &dialog {
                Dialog::About => self.about(ui),
                Dialog::Licenses(content) => self.licenses(ui, content),
                Dialog::Updates => self.update_dialog(ui),
                Dialog::Launching(_) => {
                    entitle(ui, texts.installing());
                    announce(&ui.label(texts.installing()));
                    None
                }
                Dialog::Unsaved(next) => {
                    entitle(ui, texts.unsaved_title());
                    ui.heading(texts.unsaved_title());
                    ui.label(texts.unsaved_body(&self.name()));
                    buttons(ui, &[texts.save(), texts.dont_save(), texts.cancel()], 0).map(
                        |choice| match choice {
                            0 => {
                                self.after_save = Some((self.tabs.active, next.clone()));
                                self.save();
                            }
                            1 if matches!(next, Next::Close | Next::Install(_)) => {
                                self.tabs
                                    .discard
                                    .insert(self.tabs.active, self.project().version());
                                self.request(next.clone());
                            }
                            1 => self.proceed(next.clone()),
                            _ => self.tabs.discard.clear(),
                        },
                    )
                }
                Dialog::Replace(path, reason) => {
                    entitle(ui, texts.replace_title());
                    ui.heading(texts.replace_title());
                    ui.label(texts.problem(*reason));
                    ui.label(RichText::new(path.display().to_string()).weak());
                    buttons(ui, &[texts.replace(), texts.cancel()], 1).map(|choice| {
                        if choice == 0 {
                            self.workspace.save(path.clone(), true);
                        }
                    })
                }
                Dialog::Failure(reason, path) => {
                    entitle(ui, texts.problem(*reason));
                    ui.label(texts.problem(*reason));
                    if let Some(path) = path {
                        ui.label(RichText::new(path.display().to_string()).weak());
                    }
                    buttons(ui, &[texts.close()], 0).map(|_| ())
                }
                Dialog::DamagedCopy => {
                    entitle(ui, texts.copy_not_recovered());
                    ui.label(texts.copy_not_recovered());
                    buttons(ui, &[texts.close()], 0).map(|_| ())
                }
            }
        });
        if matches!(dialog, Dialog::Launching(_)) {
            return Some(dialog);
        }
        if response.inner.is_some() || response.should_close() {
            // A resposta pode ter aberto outro diálogo.
            return self.dialog.take();
        }
        Some(dialog)
    }

    fn recovery(&mut self, ui: &Ui) {
        let texts = self.texts;
        let copies = self.workspace.recoverable().iter().map(|copy| describe_copy(copy, texts));
        let copies: Vec<_> = copies.collect();
        Modal::new(Id::unique("recuperacao")).show(ui.ctx(), |ui| {
            ui.set_max_width(440.0);
            entitle(ui, texts.recovery_title());
            ui.heading(texts.recovery_title());
            ui.label(texts.recovery_body());
            // Muitas cópias rolam, para que os botões continuem na tela.
            let height = (ui.ctx().content_rect().height() - 160.0).max(80.0);
            ScrollArea::vertical().max_height(height).show(ui, |ui| {
                for (index, (name, usable)) in copies.iter().enumerate() {
                    Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(name);
                            let recover = ui.add_enabled(*usable, Button::new(texts.recover()));
                            if *usable {
                                start_at(&recover);
                            }
                            follow_focus(&recover);
                            if recover.clicked() {
                                self.proceed(Next::Recover(index));
                            }
                            let discard = ui.button(texts.discard());
                            follow_focus(&discard);
                            if discard.clicked() {
                                self.workspace.discard(index);
                            }
                        });
                    });
                }
            });
            let later = ui.button(texts.decide_later());
            start_at(&later);
            if later.clicked() {
                self.workspace.postpone();
            }
        });
    }

    fn finishing(&mut self, ui: &Ui) {
        Modal::new(Id::unique("encerrando")).show(ui.ctx(), |ui| {
            entitle(ui, self.texts.finishing());
            ui.label(self.texts.finishing());
            if ui.button(self.texts.close_without_waiting()).clicked() {
                std::process::exit(0);
            }
        });
    }
}

#[cfg(test)]
impl<D: Disk + Send + Sync + 'static> Window<D> {
    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    /// Mostra um aviso na barra de estado.
    pub fn notify(&mut self, notice: fn(Texts) -> &'static str) {
        self.status = Some(notice);
    }

    /// O terminal em foco pelo teclado, como `K1.A1`.
    pub fn focused_terminal(&self) -> Option<String> {
        let argio_app::model::Endpoint::Terminal(id, name) = self.canvas.terminal()? else {
            return None;
        };
        Some(format!("{}.{}", self.document().components()[id].label, name.as_str()))
    }

    pub fn welcome(&mut self, host: Host) {
        self.live = Some(Live::new(host));
    }

    /// Usa outros textos, como os de um catálogo incompleto.
    pub fn speak(&mut self, change: impl FnOnce(Texts) -> Texts) {
        self.texts = change(self.texts);
    }

    pub fn is_idle(&self) -> bool {
        self.tabs_idle() && !self.updates.saving()
    }

    pub fn is_closing(&self) -> bool {
        self.closing
    }

    /// Como se o tempo tivesse passado para a cópia de recuperação.
    pub fn pass(&mut self, time: Duration) {
        assert!(self.workspace.poll(Instant::now() + time).is_empty());
    }
}

/// Nome da cópia e se ela pode ser usada.
fn describe_copy(copy: &Abandoned, texts: Texts) -> (String, bool) {
    match copy.content() {
        Ok(content) => {
            let name = content.origin.as_ref().and_then(|origin| origin.path.file_name());
            let name = name.map(|name| name.to_string_lossy().into_owned());
            let name = name.unwrap_or_else(|| texts.never_saved().to_owned());
            (
                format!("{name} ({})", age(content.saved_at.elapsed().unwrap_or_default(), texts)),
                true,
            )
        }
        Err(_) => (texts.damaged_copy().to_owned(), false),
    }
}

/// Cabeçalho de uma seção do inspetor.
/// Uma linha da tabela de propriedades: o nome à esquerda, separado por uma linha vertical, e o
/// campo à direita. `field` recebe o id do nome, para o leitor de tela. As linhas vêm do
/// `TableStyle` do tema.
fn property_row<T>(ui: &mut Ui, name: &str, field: impl FnOnce(&mut Ui, Id) -> T) -> T {
    let table = ui.visuals().table;
    let split = ui.available_width() * 0.41;
    let row = ui.horizontal(|ui| {
        let caption = ui.scope(|ui| {
            ui.set_width(split);
            ui.add(eframe::egui::Label::new(name).wrap())
        });
        let divider = caption.response.rect.right();
        ui.add_space(table.cell_margin.leftf());
        (divider, field(ui, caption.inner.id))
    });
    let rect = row.response.rect;
    let (divider, value) = row.inner;
    ui.painter().vline(divider, rect.y_range(), table.column_stroke);
    ui.painter().hline(rect.x_range(), rect.bottom(), table.row_stroke);
    value
}

fn property_section(ui: &mut Ui, title: &str) {
    Frame::new().fill(ui.visuals().widgets.inactive.weak_bg_fill).inner_margin(3).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.strong(title);
    });
}

/// Rola a lista até o que acabou de receber o foco.
fn follow_focus(response: &Response) {
    if response.gained_focus() {
        response.scroll_to_me_animation(None, eframe::egui::style::ScrollAnimation::none());
    }
}

/// Dá o foco a um botão se nada no diálogo o tiver.
fn start_at(button: &Response) {
    if button.ctx.memory(|memory| memory.focused()).is_none() {
        button.request_focus();
    }
}

fn age(elapsed: Duration, texts: Texts) -> String {
    let minutes = usize::try_from(elapsed.as_secs() / 60).unwrap_or(usize::MAX);
    match minutes {
        0 => texts.moments_ago().to_owned(),
        1..60 => texts.minutes_ago(minutes),
        60..1440 => texts.hours_ago(minutes / 60),
        _ => texts.days_ago(minutes / 1440),
    }
}

/// Um atalho como aparece nos menus.
fn keys(ui: &Ui, shortcut: KeyboardShortcut) -> String {
    ui.ctx().format_shortcut(&shortcut)
}

/// Os elementos de um problema, como `K1.A1, K2.A1`.
/// Um problema em uma linha, com os componentes envolvidos.
fn line(problem: &Problem, texts: Texts) -> String {
    let (elements, explained) = (names(&problem.elements), texts.problem(problem.code));
    if elements.is_empty() { explained.to_owned() } else { format!("{elements}: {explained}") }
}

fn names(elements: &[Element]) -> String {
    let name = |element: &Element| {
        let name = element.label.as_deref()?;
        Some(match &element.terminal {
            Some(terminal) => format!("{name}.{terminal}"),
            None => name.to_owned(),
        })
    };
    let mut names: Vec<_> = elements.iter().filter_map(name).collect();
    // A ordem recebida segue os identificadores, que são aleatórios.
    names.sort_unstable();
    names.join(", ")
}

fn components<'a>(
    elements: impl IntoIterator<Item = &'a Element>,
) -> std::collections::BTreeSet<ComponentId> {
    let elements = elements.into_iter().filter(|element| element.kind == "component");
    elements.filter_map(|element| element.id.as_str().try_into().ok()).collect()
}

/// Botões de um diálogo, com a ação principal primeiro. O foco começa no de número `first`. Devolve
/// o escolhido.
fn buttons(ui: &mut Ui, names: &[&str], first: usize) -> Option<usize> {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let mut chosen = None;
        for (index, name) in names.iter().enumerate() {
            let button = ui.button(*name);
            if index == first {
                start_at(&button);
            }
            if button.clicked() {
                chosen = Some(index);
            }
        }
        chosen
    })
    .inner
}
