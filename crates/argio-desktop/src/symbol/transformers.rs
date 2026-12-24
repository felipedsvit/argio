//! Transformador, autotransformador e banco de resistores trifásico.

use super::loads::resistor;
use super::pen::Pen;
use argio_app::model::Pin;
use eframe::egui::Color32;

/// Raio de cada espira do enrolamento do transformador.
const TURN: f32 = 0.33;

/// Quatro terminais: o primário em cima e o secundário embaixo, cada um um enrolamento de três
/// espiras, com o núcleo entre os dois. Alimentado, as espiras ficam preenchidas.
pub(super) fn transformer(pen: &Pen<'_>, active: bool, color: Color32) {
    for (y, ends) in [(-0.75_f32, -2.0_f32), (0.75, 2.0)] {
        for index in 0..3u8 {
            let x = f32::from(index).mul_add(TURN * 2.0, -TURN * 2.0);
            if active {
                pen.circle_filled((x, y), TURN, color);
            }
            pen.circle((x, y), TURN);
        }
        pen.line(&[(-1.0, ends), (-1.0, y)]);
        pen.line(&[(1.0, ends), (1.0, y)]);
    }
    // O núcleo, duas linhas entre os enrolamentos.
    pen.line(&[(-1.25, -0.1), (1.25, -0.1)]);
    pen.line(&[(-1.25, 0.1), (1.25, 0.1)]);
}

/// Três enrolamentos lado a lado, com a seta de derivação e o ponto zero ligado a todos por uma
/// linha tracejada.
pub(super) fn autotransformer(pen: &Pen<'_>, active: bool, color: Color32) {
    for column in [-2.0_f32, 0.0, 2.0] {
        let at = pen.shifted(column);
        let corners = [(-0.3, -1.0), (0.3, -1.0), (0.3, 1.0), (-0.3, 1.0)];
        if active {
            at.fill(&corners, color);
        }
        at.line(&[(0.0, -2.0), (0.0, -1.0)]);
        at.line(&[(0.0, 2.0), (0.0, 1.0)]);
        at.line(&[corners[0], corners[1], corners[2], corners[3], corners[0]]);
        // A seta de derivação, que atravessa o enrolamento na diagonal.
        at.line(&[(-0.55, 0.55), (0.55, -0.55)]);
    }
    pen.dashed((-2.0, 0.0), (3.0, 0.0));
}

/// Três resistores lado a lado, cada um com o próprio estado.
pub(super) fn resistors(pen: &Pen<'_>, parts: u8, color: Color32) {
    for (index, column) in [-2.0_f32, 0.0, 2.0].into_iter().enumerate() {
        resistor(&pen.shifted(column), parts & (1 << index) != 0, color);
    }
}

/// Transformador trifásico: um bloco com as três fases que entram em cima e as três que saem
/// embaixo. Alimentado, fica preenchido.
pub(super) fn three_phase(pen: &Pen<'_>, pins: &[Pin], active: bool, color: Color32) {
    let (x, y) = (2.5, 1.2);
    let corners = [(-x, -y), (x, -y), (x, y), (-x, y)];
    if active {
        pen.fill(&corners, color);
    }
    for pin in pins {
        let column = f32::from(i16::try_from(pin.at.0).unwrap_or(0));
        let side = if pin.at.1 < 0 { -1.0 } else { 1.0 };
        pen.line(&[(column, side * 2.0), (column, side * y)]);
        pen.text((column, side * 0.7), pin.name, 0.6);
    }
    pen.line(&[corners[0], corners[1], corners[2], corners[3], corners[0]]);
}
