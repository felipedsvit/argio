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

/// Sirene: um corpo quadrado na linha dos terminais e a corneta à direita. Tocando, fica preenchida
/// e ganha as ondas do som.
pub(super) fn siren(pen: &Pen<'_>, active: bool, color: Color32) {
    let (x, y) = (0.5, 0.6);
    let body = [(-x, -y), (x, -y), (x, y), (-x, y)];
    let horn = [(x, -0.3), (1.35, -1.0), (1.35, 1.0), (x, 0.3)];
    if active {
        pen.fill(&body, color);
        pen.fill(&horn, color);
        pen.arc((1.35, 0.0), 0.5, -50.0, 50.0);
        pen.arc((1.35, 0.0), 0.9, -50.0, 50.0);
    }
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, -y)]);
    pen.line(&[(0.0, TERMINAL_Y), (0.0, y)]);
    pen.line(&[body[0], body[1], body[2], body[3], body[0]]);
    pen.line(&horn);
}

/// Cigarra: meia-lua ligada pelo lado reto. Tocando, fica preenchida e ganha os traços do som.
pub(super) fn buzzer(pen: &Pen<'_>, active: bool, color: Color32) {
    const FLAT_X: f32 = 0.45;
    let dome: Vec<_> = (0..=12u8)
        .map(|step| {
            let angle = f32::from(step).mul_add(15.0, -90.0).to_radians();
            (angle.cos() + FLAT_X, angle.sin())
        })
        .collect();
    if active {
        pen.fill(&dome, color);
        for y in [-0.6, 0.0, 0.6] {
            pen.line(&[(1.65, y), (2.1, y * 1.4)]);
        }
    }
    pen.line(&dome);
    pen.line(&[(FLAT_X, -1.0), (FLAT_X, 1.0)]);
    for side in [-1.0, 1.0] {
        pen.line(&[(0.0, side * TERMINAL_Y), (0.0, side * 0.6), (FLAT_X, side * 0.6)]);
    }
}
