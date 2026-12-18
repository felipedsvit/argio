//! Sinalização: lâmpada (UNE-EN 60617, 11-15-03), sirene e cigarra.

use super::dimensions::{LAMP_RADIUS, TERMINAL_Y};
use super::pen::Pen;
use eframe::egui::Color32;

/// Círculo com um X. Acesa, fica preenchida e ganha raios em volta.
pub(super) fn lamp(pen: &Pen<'_>, active: bool, color: Color32) {
    const DIAGONAL: f32 = LAMP_RADIUS * std::f32::consts::FRAC_1_SQRT_2;
    if active {
        pen.circle_filled((0.0, 0.0), LAMP_RADIUS, color);
        for (x, y) in
            [(1.0, 0.0), (-1.0, 0.0), (0.75, -0.75), (-0.75, -0.75), (0.75, 0.75), (-0.75, 0.75)]
        {
            pen.line(&[(x * 1.1, y * 1.1), (x * 1.5, y * 1.5)]);
        }
    }
    pen.circle((0.0, 0.0), LAMP_RADIUS);
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, -LAMP_RADIUS)]);
    pen.line(&[(0.0, TERMINAL_Y), (0.0, LAMP_RADIUS)]);
    pen.line(&[(-DIAGONAL, -DIAGONAL), (DIAGONAL, DIAGONAL)]);
    pen.line(&[(-DIAGONAL, DIAGONAL), (DIAGONAL, -DIAGONAL)]);
}

/// Buzina em trapézio. Tocando, fica preenchida e ganha os traços do som.
pub(super) fn siren(pen: &Pen<'_>, active: bool, color: Color32) {
    sounder(pen, &[(-0.4, -0.5), (0.8, -0.9), (0.8, 0.9), (-0.4, 0.5)], 0.63, active, color);
}

/// Meia-lua. Tocando, fica preenchida e ganha os traços do som.
pub(super) fn buzzer(pen: &Pen<'_>, active: bool, color: Color32) {
    let arc =
        [(-0.3, -0.9), (0.2, -0.8), (0.55, -0.5), (0.7, 0.0), (0.55, 0.5), (0.2, 0.8), (-0.3, 0.9)];
    sounder(pen, &arc, 0.84, active, color);
}

/// Corpo convexo entre os dois terminais. `edge` é a distância do centro ao contorno no eixo dos
/// terminais.
fn sounder(pen: &Pen<'_>, outline: &[(f32, f32)], edge: f32, active: bool, color: Color32) {
    if active {
        pen.fill(outline, color);
        for y in [-0.6, 0.0, 0.6] {
            pen.line(&[(1.1, y), (1.6, y * 1.5)]);
        }
    }
    let closed: Vec<_> = outline.iter().chain(outline.first()).copied().collect();
    pen.line(&closed);
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, -edge)]);
    pen.line(&[(0.0, TERMINAL_Y), (0.0, edge)]);
}
