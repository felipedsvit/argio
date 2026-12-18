//! Ajuda, consulta e confirmação de uma entrega.
use super::{Ask, Dialog, Next, Window, announce, buttons, entitle, start_at};
use crate::i18n::Texts;
use argio_app::{VERSION, files::Disk};
use argio_update::{InstalledPackage, UpdateError, UpdateState, Wake};
use eframe::egui::{ColorImage, Context, ScrollArea, TextEdit, Ui, vec2};
use std::sync::Arc;

use argio_app::files::{NOTICE, draft_license, notices};

pub(super) fn wake(context: &Context) -> Wake {
    let context = context.clone();
    Arc::new(move || context.request_repaint())
}

impl<D: Disk + Send + Sync + 'static> Window<D> {
    pub(super) fn advance_updates(&mut self, context: &Context) {
        if let Some(path) = self.package_destination.take()
            && !self.closing
        {
            self.updates.save_package(path, wake(context));
        }
        if let Some(wait) = self.updates.advance(wake(context), self.closing) {
            context.request_repaint_after(wait);
        }
        let Some(Dialog::Launching(version)) = self.dialog else {
            return;
        };
        if version != self.project().version() {
            self.dialog = Some(Dialog::Updates);
            return;
        }
        match self.updates.state() {
            UpdateState::Ready(_) => {
                if self.workspace.is_idle() {
                    self.updates.install(wake(context));
                }
            }
            UpdateState::Installing => {}
            UpdateState::HandedOff => {
                self.dialog = None;
                self.proceed(Next::Close);
            }
            UpdateState::Idle
            | UpdateState::Checking
            | UpdateState::Current
            | UpdateState::Available(_)
            | UpdateState::Downloading(_)
            | UpdateState::Manual { .. }
            | UpdateState::SavingPackage
            | UpdateState::Failed(_) => {
                self.dialog = Some(Dialog::Updates);
            }
        }
    }

    pub(super) fn about(&mut self, ui: &mut Ui) -> Option<()> {
        let t = self.texts;
        entitle(ui, t.about());
        if self.logo.is_none()
            && let Ok(icon) =
                eframe::icon_data::from_png_bytes(include_bytes!("../../../../packaging/argio.png"))
        {
            let rgba = ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            );
            self.logo = Some(ui.ctx().load_texture("ArgIO", rgba, Default::default()));
        }
        ui.horizontal(|ui| {
            if let Some(logo) = &self.logo {
                ui.image((logo.id(), vec2(48.0, 48.0)));
            }
            ui.vertical(|ui| {
                ui.heading(t.about());
                ui.label(t.installed_version(VERSION));
            });
        });
        let os = t.system_name();
        let package = self.updates.format();
        let kind = if package == InstalledPackage::Unknown {
            t.unknown_package()
        } else {
            package.extension()
        };
        ui.label(format!("{os} · {} · {kind}", std::env::consts::ARCH));
        ui.add_space(6.0);
        let license = if draft_license() { t.draft_license() } else { t.license() };
        if ui.button(license).clicked() {
            self.dialog = Some(Dialog::Licenses(NOTICE.to_owned()));
            return Some(());
        }
        if ui.button(t.licenses()).clicked() {
            self.dialog = Some(Dialog::Licenses(
                notices().unwrap_or_else(|| t.missing_licenses().to_owned()),
            ));
            return Some(());
        }
        let choice = buttons(ui, &[t.check_update(), t.close()], 1)?;
        if choice == 0 {
            self.updates.check(wake(ui.ctx()));
            self.dialog = Some(Dialog::Updates);
        }
        Some(())
    }

    pub(super) fn licenses(&mut self, ui: &mut Ui, content: &str) -> Option<()> {
        let t = self.texts;
        let name = if content == NOTICE { t.license() } else { t.licenses() };
        entitle(ui, name);
        ui.heading(name);
        readable(ui, content, 240.0);
        buttons(ui, &[t.close()], 0)?;
        self.dialog = Some(Dialog::About);
        Some(())
    }

    pub(super) fn update_dialog(&mut self, ui: &mut Ui) -> Option<()> {
        let t = self.texts;
        entitle(ui, t.updates());
        ui.heading(t.updates());
        ui.label(t.installed_version(VERSION));
        ui.label(
            self.updates
                .last()
                .map_or_else(|| t.never_checked().to_owned(), |date| t.update_last(&date)),
        );
        ui.add_space(6.0);
        let mut weekly = self.updates.weekly();
        if ui.checkbox(&mut weekly, t.weekly()).changed() {
            self.updates.set_weekly(weekly, wake(ui.ctx()));
        }
        ui.weak(t.update_privacy());
        if self.updates.storage_failed() {
            announce(&ui.label(t.preferences_not_saved()));
        }
        ui.add_space(6.0);
        let mut check = true;
        let mut cancel = false;
        match self.updates.state() {
            UpdateState::Idle => {}
            UpdateState::Current => announce(&ui.label(t.current_version())),
            UpdateState::Failed(error) => announce(&ui.label(error_text(t, *error))),
            UpdateState::Checking => {
                announce(&ui.label(t.checking()));
                check = false;
                cancel = true;
            }
            UpdateState::Available(offer) => {
                announce(&ui.strong(
                    t.offer_version(&offer.size().to_string(), &offer.version().to_string()),
                ));
                ui.label(t.update_notes());
                readable(ui, offer.notes(t.tag()), 85.0);
                if self.updates.can_install() {
                    if ui.button(t.install()).clicked() {
                        self.updates.download(wake(ui.ctx()));
                    }
                } else {
                    ui.label(t.manual_only());
                }
            }
            UpdateState::Downloading(size) => {
                let percent = self.updates.progress().saturating_mul(100) / size;
                announce(&ui.label(t.download_progress(&percent.to_string())));
                check = false;
                cancel = true;
            }
            UpdateState::Ready(package) => {
                let offer = package.offer();
                ui.strong(t.offer_version(&offer.size().to_string(), &offer.version().to_string()));
                announce(&ui.label(t.install_ready()));
                ui.label(match self.updates.format() {
                    InstalledPackage::AppImage | InstalledPackage::Zip => t.portable_help(),
                    InstalledPackage::Dmg => t.dmg_help(),
                    InstalledPackage::Deb
                    | InstalledPackage::Rpm
                    | InstalledPackage::Msi
                    | InstalledPackage::Unknown => t.system_help(),
                });
                let choice = buttons(ui, &[t.install_confirm(), t.cancel()], 1)?;
                if choice == 0 {
                    self.finish_renaming();
                    self.request(Next::Install(self.project().version()));
                } else {
                    self.updates.cancel();
                }
                return Some(());
            }
            UpdateState::Installing | UpdateState::HandedOff => {
                ui.label(t.installing());
            }
            UpdateState::Manual { package, saved } => {
                announce(&ui.label(t.package_manual()));
                if let Some(result) = saved {
                    match result {
                        Ok(path) => {
                            announce(&ui.label(t.package_saved(&path.display().to_string())))
                        }
                        Err(error) => announce(&ui.label(error_text(t, *error))),
                    }
                }
                let saving = self.ask.is_some() || self.choosing;
                let name = package.filename().to_owned();
                let choice = ui
                    .add_enabled_ui(!saving, |ui| buttons(ui, &[t.save_package(), t.close()], 1))
                    .inner?;
                if choice == 0 {
                    self.ask = Some(Ask::SavePackage(name));
                    self.dialog = Some(Dialog::Updates);
                }
                return Some(());
            }
            UpdateState::SavingPackage => {
                announce(&ui.label(t.saving_package()));
                check = false;
            }
        }
        ui.horizontal_wrapped(|ui| {
            if check && ui.button(t.check_update()).clicked() {
                self.updates.check(wake(ui.ctx()));
            }
            if cancel && ui.button(t.cancel()).clicked() {
                self.updates.cancel();
            }
            let close = ui.button(t.close());
            start_at(&close);
            close.clicked().then_some(())
        })
        .inner
    }
}

fn error_text(t: Texts, error: UpdateError) -> &'static str {
    match error {
        UpdateError::Unconfigured => t.no_channel(),
        UpdateError::Offline => t.offline(),
        UpdateError::Transfer => t.transfer_failed(),
        UpdateError::Invalid => t.update_invalid(),
        UpdateError::Incompatible => t.no_package(),
        UpdateError::Storage => t.update_storage(),
        UpdateError::Cancelled => t.update_cancelled(),
        UpdateError::Installer => t.installer_failed(),
    }
}

/// Texto literal selecionável e percorrível com o teclado.
fn readable(ui: &mut Ui, mut text: &str, height: f32) {
    ScrollArea::vertical().max_height(height).show(ui, |ui| {
        ui.add(TextEdit::multiline(&mut text).desired_width(345.0).desired_rows(1));
    });
}
