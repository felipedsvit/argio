//! Cargas sem estado próprio além de receber corrente: resistor e emissor fotoelétrico.

use super::dimensions::TERMINAL_Y;
use super::pen::Pen;
use eframe::egui::Color32;

/// Meia largura do retângulo do resistor.
const RESISTOR_HALF_WIDTH: f32 = 0.4;

/// Meia altura do retângulo do resistor.
const RESISTOR_HALF_HEIGHT: f32 = 1.0;

/// Meio lado do corpo do emissor.
const EMITTER_HALF_SIDE: f32 = 0.95;

/// Retângulo estreito entre os terminais, a forma geral do resistor. Com corrente, fica preenchido
/// e ganha um traço no eixo.
pub(super) fn resistor(pen: &Pen<'_>, active: bool, color: Color32) {
    let (x, y) = (RESISTOR_HALF_WIDTH, RESISTOR_HALF_HEIGHT);
    let corners = [(-x, -y), (x, -y), (x, y), (-x, y)];
    if active {
        pen.fill(&corners, color);
        pen.line(&[(0.0, -y), (0.0, y)]);
    }
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, -y)]);
    pen.line(&[(0.0, TERMINAL_Y), (0.0, y)]);
    pen.line(&[corners[0], corners[1], corners[2], corners[3], corners[0]]);
}

/// Freio: um retângulo com duas sapatas. Alimentado, as sapatas se afastam e o corpo fica
/// preenchido, o freio liberado.
pub(super) fn brake(pen: &Pen<'_>, active: bool, color: Color32) {
    let (x, y) = (0.7, 0.9);
    let corners = [(-x, -y), (x, -y), (x, y), (-x, y)];
    if active {
        pen.fill(&corners, color);
    }
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, -y)]);
    pen.line(&[(0.0, TERMINAL_Y), (0.0, y)]);
    pen.line(&[corners[0], corners[1], corners[2], corners[3], corners[0]]);
    let gap = if active { 0.45 } else { 0.2 };
    pen.thick(&[(-x + 0.15, -gap), (x - 0.15, -gap)]);
    pen.thick(&[(-x + 0.15, gap), (x - 0.15, gap)]);
}

/// Quadrado com a letra `E` e duas setas que saem dele, a luz emitida. Alimentado, fica preenchido
/// e as setas engrossam.
pub(super) fn emitter(pen: &Pen<'_>, active: bool, color: Color32) {
    let side = EMITTER_HALF_SIDE;
    let corners = [(-side, -side), (side, -side), (side, side), (-side, side)];
    if active {
        pen.fill(&corners, color);
    }
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, -side)]);
    pen.line(&[(0.0, TERMINAL_Y), (0.0, side)]);
    pen.line(&[corners[0], corners[1], corners[2], corners[3], corners[0]]);
    pen.text((0.0, 0.0), "E", 1.0);
    for y in [-0.35, 0.35] {
        let (from, to) = ((side + 0.2, y), (side + 1.1, y));
        pen.arrow(from, to);
        if active {
            pen.thick(&[from, to]);
        }
    }
}
