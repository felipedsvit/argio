//! Abas de documento e encaminhamento de resultados para a origem.

use super::Dialog;
use super::{Next, Numbering, Renaming, Reply, Window};
use crate::canvas::Canvas;
use crate::i18n::Texts;
use argio_app::files::{Disk, Preferences};
use argio_app::workspace::{Event, Workspace};
use argio_app::{Action, Version};
use argio_tools::{Problem, Report};
use eframe::egui::{
    Key, Modifiers, Panel, Rect, Response, Role, ScrollArea, Sense, Ui, Vec2, WidgetInfo, pos2,
    vec2,
};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::focus::Region;
use super::reader::{announce, entitle};
use super::widgets::{back, galley, icon_button};
use crate::icons::{self, Icon};
use crate::theme::{self, DOCUMENTS_HEIGHT, skin};

const MAX_TABS: usize = 12;

/// Estado que deixa de estar à vista sem deixar de existir.
pub(super) struct Parked<D> {
    pub(super) workspace: Workspace<D>,
    canvas: Canvas,
    report: Option<(Version, Report)>,
    pub(super) refused: Vec<Problem>,
    show_problems: bool,
    renaming: Option<Renaming>,
    numbering: Option<Numbering>,
    command: String,
    reply: Option<Reply>,
    pub(super) status: Option<fn(Texts) -> &'static str>,
    history: VecDeque<String>,
}

impl<D: Disk + Send + Sync + 'static> Parked<D> {
    pub(super) fn busy(&self) -> bool {
        self.workspace.is_opening() || self.canvas.is_busy() || !self.command.is_empty()
    }
}

pub(super) struct Tabs<D> {
    pub(super) active: u64,
    sequence: u64,
    order: Vec<u64>,
    pub(super) parked: BTreeMap<u64, Parked<D>>,
    retired: Vec<Workspace<D>>,
    pub(super) pending: BTreeMap<u64, Vec<Event>>,
    opening: BTreeMap<u64, (PathBuf, Option<u64>)>,
    pub(super) home: bool,
    pub(super) discard: BTreeMap<u64, Version>,
    pub(super) save_target: Option<u64>,
    pub(super) settings: Preferences,
    pub(super) history: VecDeque<String>,
}

impl<D> Default for Tabs<D> {
    fn default() -> Self {
        Self {
            active: 0,
            sequence: 0,
            order: vec![0],
            parked: BTreeMap::new(),
            retired: Vec::new(),
            pending: BTreeMap::new(),
            opening: BTreeMap::new(),
            home: false,
            discard: BTreeMap::new(),
            save_target: None,
            settings: Preferences::default(),
            history: VecDeque::new(),
        }
    }
}

fn name<D: Disk + Send + Sync + 'static>(workspace: &Workspace<D>, texts: Texts) -> String {
    workspace
        .project()
        .file()
        .and_then(|file| file.path.file_name())
        .map_or_else(|| texts.untitled().to_owned(), |name| name.to_string_lossy().into_owned())
}

impl<D: Disk + Send + Sync + 'static> Window<D> {
    pub fn configure(&mut self, settings: Preferences) {
        self.tabs.settings = settings;
        self.tabs.home = true;
        self.tabs.order.clear();
    }

    pub(super) fn add_tab(&mut self) -> bool {
        if self.tabs.order.is_empty() {
            self.tabs.order.push(self.tabs.active);
            self.tabs.home = false;
            return true;
        }
        if self.tabs.order.len() >= MAX_TABS {
            self.status = Some(Texts::tab_limit);
            return false;
        }
        self.tabs.sequence += 1;
        let id = self.tabs.sequence;
        let (workspace, failure) = self.workspace.sibling(Instant::now());
        self.tabs.parked.insert(
            id,
            Parked {
                workspace,
                canvas: Canvas::default(),
                report: None,
                refused: Vec::new(),
                show_problems: false,
                renaming: None,
                numbering: None,
                command: String::new(),
                reply: None,
                status: failure.map(|_| Texts::no_recovery as fn(Texts) -> _),
                history: VecDeque::new(),
            },
        );
        self.tabs.order.push(id);
        self.activate_tab(id);
        true
    }

    fn activate_tab(&mut self, id: u64) {
        self.tabs.home = false;
        if id == self.tabs.active {
            return;
        }
        let Some(mut tab) = self.tabs.parked.remove(&id) else { return };
        self.finish_renaming();
        self.canvas.leave_tab();
        if self.workspace.project().simulation().is_some() {
            self.perform(&Action::ReleaseUnlocked);
        }
        tab.workspace.take_recoverable_from(&mut self.workspace);
        let window_options = (
            self.canvas.layers.clone(),
            self.canvas.hide_grid,
            self.canvas.numbers,
            self.canvas.show_values,
        );
        std::mem::swap(&mut self.workspace, &mut tab.workspace);
        std::mem::swap(&mut self.canvas, &mut tab.canvas);
        std::mem::swap(&mut self.report, &mut tab.report);
        std::mem::swap(&mut self.refused, &mut tab.refused);
        std::mem::swap(&mut self.show_problems, &mut tab.show_problems);
        std::mem::swap(&mut self.renaming, &mut tab.renaming);
        std::mem::swap(&mut self.numbering, &mut tab.numbering);
        std::mem::swap(&mut self.command, &mut tab.command);
        std::mem::swap(&mut self.reply, &mut tab.reply);
        std::mem::swap(&mut self.status, &mut tab.status);
        std::mem::swap(&mut self.tabs.history, &mut tab.history);
        (self.canvas.layers, self.canvas.hide_grid, self.canvas.numbers, self.canvas.show_values) =
            window_options;
        let previous = std::mem::replace(&mut self.tabs.active, id);
        self.tabs.parked.insert(previous, tab);
        self.voice.say(self.texts.active_document(&self.name()));
    }

    fn other_owner(&self, path: &Path, except: u64) -> Option<u64> {
        self.tabs.order.iter().copied().find(|&id| {
            if id == except {
                return false;
            }
            let workspace = if id == self.tabs.active {
                &self.workspace
            } else if let Some(tab) = self.tabs.parked.get(&id) {
                &tab.workspace
            } else {
                return false;
            };
            workspace.project().file().is_some_and(|file| file.path == path)
        })
    }

    pub(super) fn open_tab(&mut self, path: PathBuf) {
        if let Some(id) = self.other_owner(&path, u64::MAX) {
            self.activate_tab(id);
            return;
        }
        if let Some((&id, _)) = self.tabs.opening.iter().find(|(_, (opening, _))| *opening == path)
        {
            self.activate_tab(id);
            return;
        }
        let previous = self.tabs.active;
        let reusable = self.tabs.order.is_empty()
            || (self.project().file().is_none()
                && self.document().components().is_empty()
                && self.document().wires().is_empty()
                && !self.project().has_unsaved_changes()
                && !self.workspace.is_opening());
        if reusable {
            if self.tabs.order.is_empty() {
                self.tabs.order.push(self.tabs.active);
            }
            self.tabs.home = false;
        } else if !self.add_tab() {
            return;
        }
        let prior = (self.tabs.active != previous).then_some(previous);
        self.tabs.opening.insert(self.tabs.active, (path.clone(), prior));
        self.workspace.open(path);
    }

    pub(super) fn failed_tab_open(&mut self) {
        let Some((_, Some(previous))) = self.tabs.opening.remove(&self.tabs.active) else { return };
        if !self.project().has_unsaved_changes() {
            self.close_tab();
            self.activate_tab(previous);
        }
    }

    fn show_start(&mut self) {
        self.finish_renaming();
        self.canvas.leave_tab();
        if self.project().simulation().is_some() {
            self.perform(&Action::ReleaseUnlocked);
        }
        self.tabs.home = true;
    }

    pub(super) fn opened_tab(&mut self) {
        self.tabs.opening.remove(&self.tabs.active);
        let owner =
            self.project().file().and_then(|file| self.other_owner(&file.path, self.tabs.active));
        if let Some(owner) = owner {
            self.close_tab();
            self.activate_tab(owner);
        } else {
            self.remember_active();
        }
    }

    pub(super) fn check_recovered_path(&mut self) {
        if self
            .project()
            .file()
            .and_then(|file| self.other_owner(&file.path, self.tabs.active))
            .is_some()
        {
            self.workspace.detach_file();
        }
    }

    pub(super) fn save_tab(&mut self, id: u64, path: PathBuf, replace: bool) {
        if self.other_owner(&path, id).is_some() {
            self.status = Some(Texts::open_in_other_tab);
            self.after_save = None;
            return;
        }
        if id == self.tabs.active {
            self.workspace.save(path, replace);
        } else if let Some(tab) = self.tabs.parked.get_mut(&id) {
            tab.workspace.save(path, replace);
        }
    }

    pub(super) fn remember_active(&mut self) {
        let Some(path) =
            self.project().file().and_then(|file| file.path.to_str()).map(str::to_owned)
        else {
            return;
        };
        let recent = &mut self.tabs.settings.recent;
        if path.len() > 4096 || recent.first() == Some(&path) {
            return;
        }
        recent.retain(|entry| entry != &path);
        recent.insert(0, path);
        recent.truncate(10);
        self.save_settings();
    }

    pub(super) fn save_settings(&mut self) {
        if let Some(path) = &self.preferences {
            self.workspace.save_preferences(path.clone(), self.tabs.settings.clone());
        }
    }

    pub(super) fn close_tab(&mut self) {
        let id = self.tabs.active;
        if !self.tabs.order.contains(&id) {
            return;
        }
        self.disconnect_tab(id);
        let next = self.tabs.order.iter().copied().find(|&other| other != id);
        if let Some(next) = next {
            self.activate_tab(next);
            if let Some(mut closed) = self.tabs.parked.remove(&id) {
                closed.workspace.close();
                self.tabs.retired.push(closed.workspace);
            }
        } else {
            let (mut empty, _) = self.workspace.sibling(Instant::now());
            empty.take_recoverable_from(&mut self.workspace);
            self.workspace.close();
            self.tabs.retired.push(std::mem::replace(&mut self.workspace, empty));
            self.tabs.sequence += 1;
            self.tabs.active = self.tabs.sequence;
            self.tabs.home = true;
            self.changed_project();
        }
        self.tabs.order.retain(|&other| other != id);
        self.tabs.pending.remove(&id);
        self.tabs.opening.remove(&id);
    }

    pub(super) fn review_close(&mut self, next: &Next) -> bool {
        let dirty = self.tabs.order.iter().copied().find(|&id| {
            let project = if id == self.tabs.active {
                self.project()
            } else if let Some(tab) = self.tabs.parked.get(&id) {
                tab.workspace.project()
            } else {
                return false;
            };
            project.has_unsaved_changes() && self.tabs.discard.get(&id) != Some(&project.version())
        });
        if let Some(id) = dirty {
            self.activate_tab(id);
            self.dialog = Some(Dialog::Unsaved(next.clone()));
            true
        } else {
            self.tabs.discard.clear();
            false
        }
    }

    pub(super) fn close_all_tabs(&mut self) {
        self.workspace.close();
        for tab in self.tabs.parked.values_mut() {
            tab.workspace.close();
        }
    }

    pub(super) fn tabs_idle(&self) -> bool {
        self.workspace.is_idle()
            && self.tabs.parked.values().all(|tab| tab.workspace.is_idle())
            && self.tabs.retired.iter().all(Workspace::is_idle)
    }

    pub(super) fn next_tab_copy(&self) -> Option<Duration> {
        let now = Instant::now();
        self.workspace
            .next_copy_in(now)
            .into_iter()
            .chain(self.tabs.parked.values().filter_map(|tab| tab.workspace.next_copy_in(now)))
            .min()
    }

    pub(super) fn poll_tabs(&mut self) {
        let now = Instant::now();
        let mut saves = Vec::new();
        for (&id, tab) in &mut self.tabs.parked {
            for event in tab.workspace.poll(now) {
                match &event {
                    Event::Saved(_) | Event::SaveFailed(..) | Event::Interrupted => {
                        saves.push((id, event))
                    }
                    Event::Recoverable => self.workspace.take_recoverable_from(&mut tab.workspace),
                    Event::Opened
                    | Event::OpenFailed(..)
                    | Event::OpenCancelled
                    | Event::Exported(..)
                    | Event::ExportFailed(..)
                    | Event::RecoveryFailed(_)
                    | Event::PreferencesFailed(_) => {
                        self.tabs.pending.entry(id).or_default().push(event)
                    }
                }
            }
        }
        for (id, event) in saves {
            match &event {
                Event::Saved(confirmed) => self.report_save(id, Ok(*confirmed)),
                Event::SaveFailed(_, error, _) => self.report_save(id, Err(Some(error))),
                Event::Interrupted => self.report_save(id, Err(None)),
                Event::Opened
                | Event::OpenFailed(..)
                | Event::OpenCancelled
                | Event::Exported(..)
                | Event::ExportFailed(..)
                | Event::Recoverable
                | Event::RecoveryFailed(_)
                | Event::PreferencesFailed(_) => {}
            }
            self.tabs.pending.entry(id).or_default().push(event);
        }
        self.tabs.retired.retain_mut(|workspace| {
            workspace.poll(now);
            !workspace.is_idle()
        });
    }

    pub(super) fn tab_shortcuts(&mut self, ui: &Ui) -> bool {
        if ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::W)) && !self.tabs.home {
            self.request(Next::CloseTab);
            return true;
        }
        let back =
            ui.input_mut(|input| input.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab));
        if !back && !ui.input_mut(|input| input.consume_key(Modifiers::CTRL, Key::Tab)) {
            return false;
        }
        let count = self.tabs.order.len();
        if count > 0 {
            let index =
                self.tabs.order.iter().position(|&id| id == self.tabs.active).unwrap_or_default();
            self.activate_tab(self.tabs.order[(index + if back { count - 1 } else { 1 }) % count]);
        }
        true
    }

    pub(super) fn draw_tabs(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        let rows: Vec<_> = self
            .tabs
            .order
            .iter()
            .filter_map(|&id| {
                let workspace = if id == self.tabs.active {
                    &self.workspace
                } else {
                    &self.tabs.parked.get(&id)?.workspace
                };
                let name =
                    self.tabs.opening.get(&id).and_then(|(path, _)| path.file_name()).map_or_else(
                        || name(workspace, texts),
                        |leaf| leaf.to_string_lossy().into_owned(),
                    );
                let dirty = workspace.project().has_unsaved_changes();
                let title = if dirty { format!("• {name}") } else { name };
                Some((id, title))
            })
            .collect();
        let fill = skin(ui.visuals()).background;
        let panel = Panel::top("documentos")
            .show_separator_line(false)
            .exact_size(DOCUMENTS_HEIGHT)
            .frame(theme::frame(fill, 0));
        let response = panel
            .show(ui, |ui| {
                entitle(ui, texts.document_tabs());
                ScrollArea::horizontal().id_salt("documentos").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        ui.add_space(8.0);
                        if self.document_tab(ui, texts.start_page(), self.tabs.home, 56.0).clicked()
                        {
                            self.show_start();
                        }
                        self.project_tabs(ui, &rows);
                        let name = texts.new_project();
                        if icon_button(ui, Icon::Plus, 24.0, true, name).clicked() {
                            self.request(Next::New);
                        }
                    });
                });
            })
            .response;
        self.region(Region::Documents, &response);
    }

    /// Uma aba, com `margin` de espaço além do nome.
    fn document_tab(&self, ui: &mut Ui, name: &str, current: bool, margin: f32) -> Response {
        let skin = skin(ui.visuals());
        let text = galley(ui, name, 13.0, skin.text, 260.0, 1);
        let size = vec2(text.size().x + margin, DOCUMENTS_HEIGHT - 3.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Tab, true, current, name));
        let fill = if current {
            skin.panel
        } else if response.hovered() {
            skin.hover
        } else {
            skin.sunken
        };
        ui.painter().rect_filled(rect, 3, fill);
        let at = pos2(rect.left() + 12.0, rect.center().y - text.size().y / 2.0);
        ui.painter().galley(at, text, skin.text);
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        response
    }

    fn project_tabs(&mut self, ui: &mut Ui, rows: &[(u64, String)]) {
        let mut move_to = None;
        let mut focus_ids = Vec::new();
        for (index, (id, name)) in rows.iter().enumerate() {
            let current = !self.tabs.home && *id == self.tabs.active;
            let tab = self.document_tab(ui, name, current, 46.0);
            focus_ids.push(tab.id);
            if tab.has_focus() {
                let pressed = |key| ui.input_mut(|input| input.consume_key(Modifiers::NONE, key));
                if pressed(Key::ArrowLeft) {
                    move_to = Some((index + rows.len() - 1) % rows.len());
                } else if pressed(Key::ArrowRight) {
                    move_to = Some((index + 1) % rows.len());
                }
            }
            if tab.clicked() {
                self.activate_tab(*id);
            }
            // O botão de fechar fica dentro da aba, à direita do nome.
            let place = pos2(tab.rect.right() - 14.0, tab.rect.center().y);
            let place = Rect::from_center_size(place, Vec2::splat(18.0));
            let close = ui.interact(place, tab.id.with(id), Sense::click());
            let title = self.texts.close_document(name);
            close.widget_info(|| WidgetInfo::labeled(Role::Button, true, &title));
            back(ui, place, false, close.hovered());
            let color = skin(ui.visuals()).text;
            icons::paint(ui.painter(), place.shrink(3.0), Icon::Close, color);
            if close.on_hover_text(title).clicked() {
                self.activate_tab(*id);
                self.request(Next::CloseTab);
            }
        }
        if let Some(index) = move_to {
            self.activate_tab(rows[index].0);
            ui.memory_mut(|memory| memory.request_focus(focus_ids[index]));
        }
    }

    pub(super) fn draw_home(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        entitle(ui, texts.start_page());
        ui.horizontal(|ui| {
            let (logo, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
            icons::logo(ui.painter(), logo);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.heading(texts.start_page());
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button(texts.new_project()).clicked() {
                        self.request(Next::New);
                    }
                    if ui.button(texts.open()).clicked() {
                        self.request(Next::Open);
                    }
                });
            });
        });
        ui.separator();
        ui.strong(texts.recent_projects());
        if self.tabs.settings.recent.is_empty() {
            ui.label(texts.no_recent_projects());
        }
        ScrollArea::vertical().show(ui, |ui| {
            for path in self.tabs.settings.recent.clone() {
                let name = Path::new(&path)
                    .file_name()
                    .map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned());
                if ui.button(name).on_hover_text(&path).clicked() {
                    self.open_tab(path.into());
                }
            }
        });
        if let Some(status) = self.status {
            announce(&ui.label(status(texts)));
        }
    }
}
