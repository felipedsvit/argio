//! Janela do ArgIO. Por enquanto, apenas confirma que a versão fixada do `eframe` funciona.

// Sem console extra em Windows na versão de entrega.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;

struct Window;

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| ui.heading("ArgIO"));
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "ArgIO",
        eframe::NativeOptions::default(),
        Box::new(|_context| Ok(Box::new(Window))),
    )
}
