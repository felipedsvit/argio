//! A janela: menus, painéis, diálogos e o andamento dos pedidos.

mod assistant;
mod console;
mod families;
mod focus;
mod library;
mod menus;
mod options;
mod reader;
mod ribbon;
mod status;
mod tabs;
mod title;
mod updates;
mod widgets;

use crate::canvas::reader::list;
use crate::canvas::{Canvas, Tool, UNIT};
use crate::command::Mistake;
use crate::i18n::{Choice, Language, Texts};
use crate::log;
use crate::pdf::{Cell, Sheet, Value};
use crate::symbol::{self, Ink, RenderMode, Standard, SymbolMetadata, ValidationStatus};
use crate::view::{self, View};
use argio_app::editor::{Edit, EditError, Selection};
use argio_app::files::{Disk, EXTENSION, RealDisk, SaveError};
use argio_app::model::{
    CONDUCTORS, Choice as Pick, Component, ComponentId, Delays, Designation, DisplayField,
    Document, ElectricalRole, Endpoint, Label, MAX_DELAY_MS, MAX_TITLE_CHARS, Point, Rotation,
    TerminalKey, TitleBlock, TitleField, TypeKey, WireId, correspondence, find, terminals,
    variations,
};
use argio_app::workspace::{Abandoned, ActiveProject, Event, Workspace};
use argio_app::{Action, ActionError, VERSION, Version};
use argio_tools::live::Host;
use argio_tools::{Code, Element, Problem, Report, check, problems};
use argio_update::Updater;
use assistant::Live;
use console::{DOCK_COVERS, Entry};
use eframe::egui::{
    Button, CentralPanel, ComboBox, Context, DragValue, Frame, Grid, Id, Key, KeyboardShortcut,
    Modal, Modifiers, PointerButton, Pos2, Rect, Response, RichText, ScrollArea, Sense, TextEdit,
    Ui, ViewportCommand, vec2,
};
use families::Section;
use focus::{Held, Region, picked};
use library::Side;
use reader::{Voice, announce, entitle};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
pub use title::resize_borders;

/// Extensão da folha exportada.
pub const PDF: &str = "pdf";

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
    /// Destino do PDF, com o nome sugerido.
    Export(String),
    /// Destino de um pacote já verificado, com o nome sugerido.
    SavePackage(String),
}

#[derive(Debug, PartialEq, Eq)]
enum Dialog {
    About,
    /// Os campos do carimbo, na ordem de `TitleField::ALL`.
    SheetData(Vec<String>),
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
    /// O PDF pronto, à espera de um destino: o desenho como estava quando a pessoa pediu.
    sheet: Option<Vec<u8>>,
    /// O PDF a abrir no programa do sistema, de onde a pessoa imprime.
    to_print: Option<PathBuf>,
    /// Se o diálogo do sistema está aberto.
    choosing: bool,
    /// O que fazer quando o salvamento terminar.
    after_save: Option<(u64, Next)>,
    /// A verificação da versão atual do desenho.
    report: Option<(Version, Report)>,
    /// O que encerrou a simulação ou recusou a última ação.
    refused: Vec<Problem>,
    renaming: Option<Renaming>,
    numbering: Option<Numbering>,
    /// O que está escrito na linha de comando, e a resposta ao último comando.
    command: String,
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
    /// A aba da faixa.
    section: Section,
    sidebar_open: bool,
    side: Side,
    console_open: bool,
    /// O que se procura na biblioteca, e se a procura deve receber o foco quando for desenhada.
    search: String,
    enter_search: bool,
    /// O que o painel lateral mostrava antes de uma procura, para voltar depois da escolha.
    lent: Option<Side>,
    voice: Voice,
    updates: Updater,
}

const fn shortcut(modifiers: Modifiers, key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(modifiers, key)
}

const NEW: KeyboardShortcut = shortcut(Modifiers::COMMAND, Key::N);
const OPEN: KeyboardShortcut = shortcut(Modifiers::COMMAND, Key::O);
const SAVE: KeyboardShortcut = shortcut(Modifiers::COMMAND, Key::S);
const SAVE_AS: KeyboardShortcut = shortcut(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S);
const PRINT: KeyboardShortcut = shortcut(Modifiers::COMMAND, Key::P);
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
            sheet: None,
            to_print: None,
            choosing: false,
            after_save: None,
            report: None,
            refused: vec![],
            renaming: None,
            numbering: None,
            command: String::new(),
            status: failure.map(|_| {
                tracing::warn!(recovery_failed = true);
                Texts::no_recovery as fn(Texts) -> _
            }),
            language,
            texts: language.texts(),
            updates: Updater::new(preferences.as_ref().and_then(|p| p.parent()).map(PathBuf::from)),
            preferences,
            closing: false,
            closed: false,
            shown_title: String::new(),
            regions: BTreeMap::new(),
            held: Held::default(),
            section: Section::Supply,
            sidebar_open: true,
            side: Side::Properties,
            console_open: true,
            search: String::new(),
            enter_search: false,
            lent: None,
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
        self.refused.clear();
        // Responder agora gravaria o projeto novo no lugar do que saiu.
        self.dialog = self.dialog.take().map(|dialog| match dialog {
            Dialog::Replace(path, reason) => Dialog::Failure(reason, Some(path)),
            Dialog::Launching(_) => Dialog::Updates,
            Dialog::About
            | Dialog::Updates
            | Dialog::SheetData(_)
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
            self.sheet = None;
            if !matches!(ask, Ask::SavePackage(_) | Ask::Export(_)) {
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
            Ask::Export(_) => {
                let complete = path.extension().is_some_and(|extension| extension == PDF);
                let mut name = path.into_os_string();
                if !complete {
                    name.push(".");
                    name.push(PDF);
                }
                if let Some(sheet) = self.sheet.take() {
                    self.workspace.export(name.into(), sheet, complete);
                }
            }
            Ask::SavePackage(_) => self.package_destination = Some(path),
        }
    }

    /// Se há um desenho para pôr na folha.
    fn has_drawing(&self) -> bool {
        let document = self.project().editor().document().document();
        !self.tabs.home && !(document.components().is_empty() && document.wires().is_empty())
    }

    /// O PDF do desenho como está agora, em uma folha (ADR-036). Sem desenho, ou sem a fonte, avisa.
    fn pdf(&mut self) -> Option<Vec<u8>> {
        self.finish_renaming();
        let texts = self.texts;
        let document = self.project().editor().document();
        let made = self.canvas.sheet(document.document(), texts).and_then(|(shapes, bounds)| {
            let hidden = self.canvas.layers.count();
            // Quem recebe o papel precisa saber que falta algo nele.
            let hidden = (hidden > 0).then(|| texts.layers_hidden(&hidden.to_string()));
            let name = self.name();
            let name = name.strip_suffix(&format!(".{EXTENSION}")).unwrap_or(&name);
            let rows = title_rows(document.document().title_block(), name, texts);
            let note = hidden.as_deref();
            Sheet { shapes: &shapes, bounds, unit: UNIT, name, rows: &rows, note }.pdf()
        });
        if made.is_none() {
            self.status = Some(Texts::nothing_to_print);
        }
        made
    }

    /// Abre o diálogo com os campos do carimbo como estão no projeto.
    fn edit_sheet_data(&mut self) {
        let title = self.project().editor().document().document().title_block();
        let typed = TitleField::ALL.map(|field| title.get(field).unwrap_or("").to_owned());
        self.dialog = Some(Dialog::SheetData(typed.to_vec()));
    }

    /// Devolve `Some` quando a pessoa aplica ou desiste.
    fn sheet_data(&mut self, ui: &mut Ui, typed: &mut [String]) -> Option<()> {
        let texts = self.texts;
        entitle(ui, texts.sheet_title());
        ui.heading(texts.sheet_title());
        Grid::new(Id::unique("carimbo")).num_columns(2).show(ui, |ui| {
            for (field, typed) in TitleField::ALL.into_iter().zip(typed.iter_mut()) {
                let label = ui.label(field_name(field, texts));
                let input =
                    TextEdit::singleline(typed).char_limit(MAX_TITLE_CHARS).desired_width(240.0);
                let input = ui.add(input).labelled_by(label.id);
                if field == TitleField::Title {
                    start_at(&input);
                }
                ui.end_row();
            }
        });
        let choice = buttons(ui, &[texts.sheet_apply(), texts.cancel()], usize::MAX)?;
        if choice == 0 {
            let mut title = TitleBlock::default();
            let all = TitleField::ALL.into_iter().zip(typed.iter());
            // O campo limita o tamanho e não aceita controles, então nada é recusado aqui.
            if all.into_iter().try_for_each(|(field, text)| title.set(field, text)).is_ok() {
                self.perform(&Action::Edit(Edit::TitleBlock(title)));
            }
        }
        Some(())
    }

    /// Pede o destino do PDF.
    fn export(&mut self) {
        if self.choosing {
            return;
        }
        self.sheet = self.pdf();
        if self.sheet.is_some() {
            let name = PathBuf::from(self.name()).with_extension(PDF);
            self.ask = Some(Ask::Export(name.to_string_lossy().into_owned()));
        }
    }

    /// Onde fica o PDF que o programa do sistema imprime. É sempre o mesmo, na pasta de dados da
    /// pessoa, para não deixar cópias do desenho para trás.
    fn print_path(&self) -> Option<PathBuf> {
        Some(self.preferences.as_ref()?.with_file_name("impressao.pdf"))
    }

    fn print(&mut self) {
        let Some(sheet) = self.pdf() else { return };
        match self.print_path() {
            Some(path) => self.workspace.export(path, sheet, true),
            None => self.print_failed(),
        }
    }

    /// O PDF que o sistema precisa abrir agora. Se não conseguir, chamar
    /// [`print_failed`](Self::print_failed).
    pub fn next_print(&mut self) -> Option<PathBuf> {
        self.to_print.take()
    }

    pub fn print_failed(&mut self) {
        self.status = Some(Texts::print_failed);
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
        let ran = self.project().simulation().is_some();
        let result = self.workspace.project_mut().perform(action).map(drop);
        self.after(result);
        let runs = self.project().simulation().is_some();
        if runs && !ran {
            self.record(Entry::Started);
            self.show_history();
        } else if ran && !runs && matches!(action, Action::Stop) {
            self.record(Entry::Stopped);
            if self.side == Side::History {
                self.side = Side::Properties;
            }
        }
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
        // O que a verificação já mostra não se repete no histórico.
        let listed = self.report.as_ref().map(|(_, report)| report.problems.as_slice());
        let news = self.refused.iter().filter(|found| !listed.unwrap_or_default().contains(found));
        let news: Vec<_> = news.cloned().collect();
        if !news.is_empty() {
            self.record(Entry::Refused(news));
        }
        self.show_history();
        if !components.is_empty() {
            let document = self.project().editor().document().clone();
            self.canvas.point_out(document.document(), components);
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
                Event::Exported(path, confirmed) => {
                    let printing = self.print_path().as_ref() == Some(&path);
                    self.status = Some(match (printing, confirmed) {
                        (true, _) => Texts::print_opened,
                        (false, true) => Texts::exported,
                        (false, false) => Texts::saved_unconfirmed,
                    });
                    if printing {
                        self.to_print = Some(path);
                    }
                }
                Event::ExportFailed(path, error) => {
                    let reason = Problem::save(&error).code;
                    log::problem(reason);
                    self.dialog = Some(Dialog::Failure(reason, Some(path)));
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
        self.title_bar(ui);
        let menus = self.menu_bar(ui);
        self.region(Region::Menus, &menus);
        let ribbon = self.ribbon(ui);
        self.region(Region::Ribbon, &ribbon);
        self.permission(ui);
        self.draw_tabs(ui);
        if self.tabs.home && !self.closing {
            let home = CentralPanel::default()
                .frame(crate::theme::frame(crate::theme::skin(ui.visuals()).viewport, 24));
            let home = home.show(ui, |ui| self.draw_home(ui)).response;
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
        let status = self.status_bar(ui);
        self.region(Region::Status, &status);
        if self.sidebar_open {
            let side = self.side_panel(ui);
            self.region(Region::Side, &side);
        }
        let covered = if self.console_open { DOCK_COVERS } else { 0.0 };
        self.canvas.cover(covered);
        // Antes do desenho, para o `Tab` passar por ele: o desenho fica com o `Tab` para si.
        if self.console_open {
            let dock = self.dock(ui, ui.available_rect_before_wrap());
            self.region(Region::Command, &dock);
        }
        let canvas = CentralPanel::no_frame().show(ui, |ui| {
            let simulating = self.project().simulation().map(|found| found.number());
            let version = self.project().version();
            let selection =
                ui.input(|input| !input.events.is_empty()).then(|| self.canvas.selection.clone());
            let result = self.canvas.show(ui, self.workspace.project_mut(), self.texts);
            let refused = result.is_some();
            if let Some(error) = result {
                self.after(Err(error));
            } else if simulating.is_none() && self.report_is_old() {
                self.refused.clear();
            }
            let chosen = selection.as_ref().is_some_and(|before| *before != self.canvas.selection);
            // Quem escolhe ou clica em algo no desenho quer ver as propriedades dele.
            let clicked = ui.input(|input| input.pointer.primary_pressed())
                && ui.ctx().read_response(Canvas::id()).is_some_and(|it| it.contains_pointer());
            if (chosen || clicked)
                && !refused
                && simulating.is_none()
                && self.side == Side::History
                && self.canvas.selection != Selection::default()
            {
                self.side = Side::Properties;
                ui.request_repaint();
            }
            if chosen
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
        } else if pressed(PRINT) {
            self.print();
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
                self.look_up();
            }
            if pressed(REDO) {
                self.perform(&Action::Redo);
            } else if pressed(UNDO) {
                self.perform(&Action::Undo);
            }
        }
    }

    /// Uma janela pequena mostra a faixa só com menus.
    fn is_compact(&self, ui: &Ui) -> bool {
        let size = ui.ctx().content_rect().size();
        size.x < 1000.0 || size.y < 640.0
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

    /// O mesmo símbolo acompanha a família na faixa e o tipo no catálogo.
    fn palette_icon(ui: &Ui, key: &str, area: Rect) {
        if let Ok(label) = Label::try_from("X") {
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
            // O desenho inteiro cabe na área, sem que um símbolo pequeno fique grande demais.
            let ends = view::ends_of(&sample).map(Pos2::from);
            let bounds = ends.fold(view::body(&sample), |mut bounds, end| {
                bounds.extend_with(end);
                bounds
            });
            let mut view = View::default();
            view.set_area(area);
            view.show_box(bounds.expand(0.3), area.height() / 5.0);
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
            self.pick_up(ui, if chosen { Tool::Select } else { tool }, keyed);
        }
    }

    fn properties(&mut self, ui: &mut Ui) {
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
        ui.horizontal(|ui| {
            let (icon, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
            Self::palette_icon(ui, component.kind.as_str(), icon);
            let name = RichText::new(self.texts.kind(component.kind.as_str())).strong();
            ui.add(eframe::egui::Label::new(name).wrap());
        });
        ui.add_space(4.0);
        property_section(ui, self.texts.group_general());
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
            matches!(
                role,
                Some(
                    ElectricalRole::Coil { .. }
                        | ElectricalRole::Latch { .. }
                        | ElectricalRole::Impulse { .. }
                )
            )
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
        let mut dialog = dialog;
        let response = Modal::new(Id::unique("dialogo")).show(ui.ctx(), |ui| {
            ui.set_max_width(400.0);
            match &mut dialog {
                Dialog::About => self.about(ui),
                Dialog::SheetData(typed) => self.sheet_data(ui, typed),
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
            // Esc ou clique fora não respondem, e não podem deixar o pacote à espera.
            if response.inner.is_none() && matches!(dialog, Dialog::Updates) {
                self.updates.dismiss();
            }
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

    pub fn hide(&mut self, layer: crate::layers::Layer) {
        self.canvas.layers.toggle(layer);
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

    /// Onde estão a barra de estado e a linha de comando.
    pub fn status_and_command(&self) -> (Rect, Option<Rect>) {
        (self.regions[&Region::Status], self.regions.get(&Region::Command).copied())
    }

    pub fn is_running(&self) -> bool {
        self.project().simulation().is_some()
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

/// O nome de um campo do carimbo.
fn field_name(field: TitleField, texts: Texts) -> &'static str {
    match field {
        TitleField::Title => texts.sheet_field_title(),
        TitleField::Client => texts.sheet_field_client(),
        TitleField::Number => texts.sheet_field_number(),
        TitleField::Designer => texts.sheet_field_designer(),
        TitleField::Responsible => texts.sheet_field_responsible(),
        TitleField::Approver => texts.sheet_field_approver(),
        TitleField::Date => texts.sheet_field_date(),
        TitleField::Revision => texts.sheet_field_revision(),
    }
}

/// O carimbo da folha. Sem título no projeto, vale o nome do arquivo.
fn title_rows(title: &TitleBlock, name: &str, texts: Texts) -> Vec<Vec<Cell>> {
    let cell = |label: &str, value: Value, share: f32| Cell {
        label: label.to_owned(),
        value,
        share,
        heading: false,
    };
    let text = |field| Value::Text(title.get(field).unwrap_or("").to_owned());
    let typed = |field, share| cell(field_name(field, texts), text(field), share);
    let heading = title.get(TitleField::Title).unwrap_or(name).to_owned();
    let program = Value::Text(format!("ArgIO {VERSION}"));
    vec![
        vec![
            Cell { heading: true, ..cell(texts.sheet_field_title(), Value::Text(heading), 0.40) },
            typed(TitleField::Client, 0.27),
            typed(TitleField::Number, 0.19),
            cell(texts.sheet_program(), program, 0.14),
        ],
        vec![
            typed(TitleField::Designer, 0.19),
            typed(TitleField::Responsible, 0.19),
            typed(TitleField::Approver, 0.18),
            typed(TitleField::Date, 0.12),
            typed(TitleField::Revision, 0.09),
            cell(texts.sheet_scale(), Value::Text(texts.sheet_no_scale().to_owned()), 0.08),
            cell(texts.sheet_format(), Value::Paper, 0.07),
            cell(texts.sheet_number(), Value::Text("1/1".to_owned()), 0.08),
        ],
    ]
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
