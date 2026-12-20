//! Detectores de três e quatro fios. Desenho provisório, sem conferência com a base oficial da IEC 60617:
//! uma caixa com a grandeza percebida e um contato de saída, ligado ao negativo (NPN) ou ao
//! positivo (PNP).

use super::contacts::contact_tip;
use super::detectors::detector;
use super::dimensions::{CONTACT_Y, TERMINAL_Y};
use super::pen::Pen;
use argio_app::model::{ContactState, Detects};

/// Posição horizontal do contato de saída dentro da caixa.
const OUTPUT_X: f32 = 0.5;

/// A caixa tem os terminais de alimentação à esquerda, e a saída à direita: em cima se comuta o
/// negativo, e embaixo se comuta o positivo.
pub(super) fn sensor(
    pen: &Pen<'_>,
    detects: Detects,
    negative: bool,
    (rest, closed): (ContactState, bool),
) {
    pen.line(&[(-1.2, -1.4), (1.2, -1.4), (1.2, 1.4), (-1.2, 1.4), (-1.2, -1.4)]);
    pen.line(&[(-1.0, -TERMINAL_Y), (-1.0, -1.0)]);
    pen.line(&[(-1.0, TERMINAL_Y), (-1.0, 1.0)]);
    detector(pen, -0.05, detects);
    let (output, rail) = if negative { (-1.0, 1.0) } else { (1.0, -1.0) };
    pen.line(&[(2.0, output), (1.2, output)]);
    pen.line(&[(1.2, output), (OUTPUT_X, output)]);
    pen.line(&[(OUTPUT_X, rail), (-1.0, rail)]);
    let output_pen = pen.shifted(OUTPUT_X);
    let (top, bottom) = (-1.0, 1.0);
    output_pen.line(&[(0.0, top), (0.0, -CONTACT_Y)]);
    output_pen.line(&[(0.0, bottom), (0.0, CONTACT_Y)]);
    let blade = [(0.0, CONTACT_Y), contact_tip(rest, closed)];
    if rest == ContactState::Open && closed {
        output_pen.thick(&blade);
    } else {
        output_pen.line(&blade);
    }
    if rest == ContactState::Closed {
        output_pen.line(&[(0.0, -CONTACT_Y), (0.7, -CONTACT_Y)]);
    }
}

/// As duas lâminas saem do mesmo polo e mostram separadamente o estado de cada saída.
pub(super) fn dual_sensor(pen: &Pen<'_>, detects: Detects, negative: bool, closed: [bool; 2]) {
    pen.line(&[(-1.25, -1.5), (1.45, -1.5), (1.45, 1.5), (-1.25, 1.5), (-1.25, -1.5)]);
    pen.line(&[(-1.0, -TERMINAL_Y), (-1.0, -1.0)]);
    pen.line(&[(-1.0, TERMINAL_Y), (-1.0, 1.0)]);
    detector(pen, 0.1, detects);
    let rail = if negative { 1.0 } else { -1.0 };
    pen.line(&[(-1.0, rail), (-0.65, rail), (-0.65, -rail)]);
    for (y, is_closed) in [-1.0, 1.0].into_iter().zip(closed) {
        pen.line(&[(-0.65, y), (-0.4, y)]);
        pen.line(&[(0.65, y), (2.0, y)]);
        let tip = if is_closed { (0.65, y) } else { (0.55, y - 0.33) };
        if is_closed {
            pen.thick(&[(-0.4, y), tip]);
        } else {
            pen.line(&[(-0.4, y), tip]);
        }
    }
}
