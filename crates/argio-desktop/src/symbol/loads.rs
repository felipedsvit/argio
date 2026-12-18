//! Cargas sem estado próprio além de receber corrente: resistor e emissor fotoelétrico.

use super::dimensions::TERMINAL_Y;
use super::pen::Pen;
use eframe::egui::Color32;

/// Meia largura do retângulo do resistor.
const RESISTOR_HALF_WIDTH: f32 = 0.4;

/// Meia altura do retângulo do resistor.
const RESISTOR_HALF_HEIGHT: f32 = 1.0;

/// Meio lado do corpo do emissor.
const EMITTER_HALF_SIDE: f32 = 0.8;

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

/// Quadrado com duas setas que saem para a esquerda, a luz emitida, longe do rótulo. Alimentado,
/// fica preenchido e as setas engrossam.
pub(super) fn emitter(pen: &Pen<'_>, active: bool, color: Color32) {
    let side = EMITTER_HALF_SIDE;
    let corners = [(-side, -side), (side, -side), (side, side), (-side, side)];
    if active {
        pen.fill(&corners, color);
    }
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, -side)]);
    pen.line(&[(0.0, TERMINAL_Y), (0.0, side)]);
    pen.line(&[corners[0], corners[1], corners[2], corners[3], corners[0]]);
    for y in [-0.35, 0.25] {
        let (from, to) = ((-side - 0.15, y + 0.35), (-side - 0.75, y - 0.25));
        let head = [(to.0 + 0.3, to.1), to, (to.0, to.1 + 0.3)];
        if active {
            pen.thick(&[from, to]);
            pen.thick(&head);
        } else {
            pen.line(&[from, to]);
            pen.line(&head);
        }
    }
}
