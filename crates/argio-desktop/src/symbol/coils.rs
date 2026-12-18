//! Bobinas (UNE-EN 60617, 07-15).

use super::dimensions::{COIL_HEIGHT, COIL_WIDTH, TERMINAL_Y};
use super::pen::Pen;
use eframe::egui::Color32;

/// Bobina geral (07-15-01): retângulo. Energizada, fica preenchida e ganha uma diagonal.
pub(super) fn coil(pen: &Pen<'_>, active: bool, color: Color32) {
    let (x, y) = (COIL_WIDTH / 2.0, COIL_HEIGHT / 2.0);
    let corners = [(-x, -y), (x, -y), (x, y), (-x, y)];
    if active {
        pen.fill(&corners, color);
    }
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, -y)]);
    pen.line(&[(0.0, TERMINAL_Y), (0.0, y)]);
    pen.line(&[corners[0], corners[1], corners[2], corners[3], corners[0]]);
    if active {
        pen.line(&[(-x, y), (x, -y)]);
    }
}
