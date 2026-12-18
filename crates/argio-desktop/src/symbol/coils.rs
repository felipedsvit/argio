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

/// Meia largura do retângulo das bobinas com dois pares de terminais, que ficam nas colunas ±1.
const PAIR_HALF_WIDTH: f32 = 1.6;

/// Bobina biestável (07-15-04): duas bobinas lado a lado, com barras inclinadas. Ligada, fica
/// preenchida, e a memória segue assim até o par de desligar ser energizado.
pub(super) fn latch(pen: &Pen<'_>, latched: bool, color: Color32) {
    let (x, y) = (PAIR_HALF_WIDTH, COIL_HEIGHT / 2.0);
    let corners = [(-x, -y), (x, -y), (x, y), (-x, y)];
    if latched {
        pen.fill(&corners, color);
    }
    pair_windings(pen);
    pen.line(&[corners[0], corners[1], corners[2], corners[3], corners[0]]);
    pen.line(&[(-1.3, y), (-0.6, -y)]);
    pen.line(&[(0.6, y), (1.3, -y)]);
}

/// Contador de pulsos: retângulo com um degrau que sobe a cada pulso. Enquanto a entrada de
/// contagem estiver energizada, fica preenchido.
pub(super) fn counter(pen: &Pen<'_>, counting: bool, color: Color32) {
    let (x, y) = (PAIR_HALF_WIDTH, COIL_HEIGHT / 2.0);
    let corners = [(-x, -y), (x, -y), (x, y), (-x, y)];
    if counting {
        pen.fill(&corners, color);
    }
    pair_windings(pen);
    pen.line(&[corners[0], corners[1], corners[2], corners[3], corners[0]]);
    pen.line(&[(-0.9, 0.3), (-0.4, 0.3), (-0.4, -0.3), (0.4, -0.3), (0.4, 0.3), (0.9, 0.3)]);
}

/// Os dois terminais de cada par, de cima e de baixo, até o retângulo.
fn pair_windings(pen: &Pen<'_>) {
    let y = COIL_HEIGHT / 2.0;
    for cx in [-1.0, 1.0] {
        pen.line(&[(cx, -TERMINAL_Y), (cx, -y)]);
        pen.line(&[(cx, TERMINAL_Y), (cx, y)]);
    }
}
