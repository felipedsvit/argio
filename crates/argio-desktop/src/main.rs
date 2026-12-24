//! Janela do ArgIO.

// Sem console extra em Windows na versão de entrega.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod canvas;
mod command;
mod i18n;
mod icons;
mod layers;
mod log;
mod pdf;
mod symbol;
#[cfg(test)]
mod tests;
mod theme;
mod tint;
mod view;
mod window;

use argio_app::files::{self, EXTENSION, PREFERENCES, RealDisk};
use argio_app::workspace::Workspace;
use argio_app::{Notify, VERSION};
use argio_tools::live::{self, Host};
use eframe::egui::{Context, Ui, ViewportBuilder};
use eframe::icon_data::from_png_bytes;
use i18n::Choice;
use log::Log;
use rfd::AsyncFileDialog;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Instant;
use window::{Ask, Next, PDF, Window};

type Picked = (Ask, Option<PathBuf>);

struct App {
    window: Window,
    picked: Receiver<Picked>,
    sender: Sender<Picked>,
    /// Quando o programa começou, até o primeiro quadro.
    started: Option<Instant>,
}

impl App {
    fn new(context: &Context, files: Vec<PathBuf>, started: Instant) -> Self {
        theme::apply(context);
        let notify: Notify = {
            let context = context.clone();
            Arc::new(move || context.request_repaint())
        };
        // Sem isto a janela funciona igual, apenas não é encontrada por assistentes.
        let host =
            live::meeting_place().and_then(|folder| Host::start(&folder, Arc::clone(&notify)).ok());
        let data = files::data_folder();
        let folder = data.as_ref().map(|folder| folder.join("recuperacao"));
        let preferences = data.map(|folder| folder.join(PREFERENCES));
        // Antes do primeiro quadro, para que tudo já apareça no idioma certo.
        let saved = preferences.as_deref().map(files::preferences).unwrap_or_default();
        theme::choose(context, saved.theme.as_deref());
        let language = Choice::new(sys_locale::get_locale().as_deref(), &saved);
        let (workspace, failure) =
            Workspace::new(RealDisk, folder.as_deref(), Instant::now(), notify);
        let mut window = Window::new(workspace, host, failure, language, preferences);
        window.configure(saved);
        for file in files {
            window.request(Next::OpenFile(file));
        }
        let (sender, picked) = channel();
        Self { window, picked, sender, started: Some(started) }
    }

    /// Abre o diálogo do sistema. Ele é criado nesta thread, como o macOS exige, e esperado em
    /// outra, para que a janela continue respondendo.
    fn choose(&mut self, ask: Ask, context: &Context, frame: &eframe::Frame) {
        let kind = self.window.texts().project_file();
        let dialog = AsyncFileDialog::new().set_parent(frame);
        let (sender, context) = (self.sender.clone(), context.clone());
        let answer = move |ask, file: Option<rfd::FileHandle>| {
            // Sem destinatário, a janela já fechou.
            drop(sender.send((ask, file.map(|file| file.path().to_owned()))));
            context.request_repaint();
        };
        let failure = ask.clone();
        let spawned = match &ask {
            Ask::Open => {
                let chosen = dialog.add_filter(kind, &[EXTENSION]).pick_file();
                thread::Builder::new().spawn(move || answer(Ask::Open, pollster::block_on(chosen)))
            }
            Ask::Save(name) => {
                let chosen = dialog.add_filter(kind, &[EXTENSION]).set_file_name(name).save_file();
                thread::Builder::new().spawn(move || answer(ask, pollster::block_on(chosen)))
            }
            Ask::Export(name) => {
                let chosen = dialog.add_filter("PDF", &[PDF]).set_file_name(name).save_file();
                thread::Builder::new().spawn(move || answer(ask, pollster::block_on(chosen)))
            }
            Ask::SavePackage(name) => {
                let chosen = dialog
                    .set_title(self.window.texts().save_package())
                    .set_file_name(name)
                    .save_file();
                thread::Builder::new().spawn(move || answer(ask, pollster::block_on(chosen)))
            }
        };
        if spawned.is_err() {
            self.window.picked(&failure, None);
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, context: &Context, _frame: &mut eframe::Frame) {
        self.window.advance(context);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        while let Ok((ask, path)) = self.picked.try_recv() {
            self.window.picked(&ask, path);
        }
        window::resize_borders(ui.ctx());
        self.window.show(ui);
        if let Some(ask) = self.window.next_ask() {
            self.choose(ask, ui.ctx(), frame);
        }
        if let Some(path) = self.window.next_print()
            && view(&path).is_err()
        {
            self.window.print_failed();
        }
        if let Some(started) = self.started.take() {
            tracing::info!(first_frame_ms = started.elapsed().as_millis());
        }
    }
}

/// Abre o PDF no programa do sistema, sem esperar que ele feche.
fn view(path: &Path) -> std::io::Result<()> {
    let program = if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).filter(|p| p.is_absolute());
        root.ok_or(std::io::ErrorKind::NotFound)?.join("explorer.exe")
    } else if cfg!(target_os = "macos") {
        PathBuf::from("/usr/bin/open")
    } else {
        PathBuf::from("/usr/bin/xdg-open")
    };
    let mut child = Command::new(program).arg(path).spawn()?;
    // Alguém precisa recolher o processo quando ele terminar.
    thread::Builder::new().spawn(move || drop(child.wait()))?;
    Ok(())
}

fn main() -> eframe::Result {
    let started = Instant::now();
    let log = files::data_folder().map(Log::new);
    if let Some(log) = &log {
        // Só falha se já houver outro, e este é o único lugar que inicia um.
        drop(tracing::subscriber::set_global_default(log.subscriber()));
        log.watch_panics();
    }
    tracing::info!(version = VERSION, system = std::env::consts::OS);
    let files = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let icon = from_png_bytes(include_bytes!("../../../packaging/argio.png")).unwrap_or_default();
    let viewport = ViewportBuilder::default()
        .with_app_id("argio")
        .with_icon(icon)
        .with_decorations(false)
        .with_inner_size([1400.0, 860.0])
        .with_min_inner_size([720.0, 480.0]);
    let result = eframe::run_native(
        "ArgIO",
        eframe::NativeOptions { viewport, ..Default::default() },
        Box::new(|creation| Ok(Box::new(App::new(&creation.egui_ctx, files, started)))),
    );
    if let Some(log) = &log {
        log.flush();
    }
    result
}
