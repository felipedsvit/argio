//! Detectores de aproximação e fotoelétricos (UNE-EN 60617, 07-19 e 07-20): uma caixa com o
//! princípio de detecção à esquerda e o contato de saída no centro. Desenho próprio, sem
//! conferência com a base oficial da IEC 60617.

use super::contacts::contact;
use super::detectors::detector;
use super::dimensions::{CONTACT_Y, TERMINAL_Y};
use super::pen::Pen;
use argio_app::model::{ContactState, Detects};

/// Lados da caixa.
const LEFT: f32 = -1.95;
const RIGHT: f32 = 1.45;

/// Meia altura da caixa de uma saída, e da de duas.
const HALF: f32 = 1.1;
const DUAL_HALF: f32 = 1.5;

/// Onde a saída de três fios encontra o fio.
const OUTPUT_X: f32 = 2.0;

/// Se o detector é desenhado em uma caixa. Os de temperatura, vácuo e pressão são contatos comuns
/// com o losango do acionamento.
pub(super) fn is_boxed(detects: Detects) -> bool {
    match detects {
        Detects::Magnet
        | Detects::Material
        | Detects::Metal
        | Detects::Beam
        | Detects::Reflex
        | Detects::Proximity => true,
        Detects::Temperature | Detects::Vacuum | Detects::Pressure => false,
    }
}

fn frame(pen: &Pen<'_>, half: f32) {
    pen.line(&[(LEFT, -half), (RIGHT, -half), (RIGHT, half), (LEFT, half), (LEFT, -half)]);
}

/// O que o detector percebe: o princípio junto ao lado esquerdo e, nos que não usam luz, o losango
/// de detecção sem contato (07-19-02).
fn principle(pen: &Pen<'_>, detects: Detects) {
    const X: f32 = -1.6;
    match detects {
        // Bloco de metal.
        Detects::Metal => {
            pen.solid(&[(X - 0.15, -0.48), (X + 0.15, -0.48), (X + 0.15, 0.48), (X - 0.15, 0.48)]);
        }
        // Duas placas de capacitor.
        Detects::Material => {
            for side in [-1.0, 1.0] {
                pen.line(&[(X, side * 0.6), (X, side * 0.13)]);
                pen.line(&[(X - 0.24, side * 0.13), (X + 0.24, side * 0.13)]);
            }
        }
        // Ímã em ferradura.
        Detects::Magnet => {
            pen.line(&[(X - 0.2, -0.4), (X + 0.2, -0.4), (X + 0.2, 0.4), (X - 0.2, 0.4)]);
        }
        // O feixe que sai e o que volta.
        Detects::Reflex => {
            pen.arrow((LEFT - 0.05, -0.3), (LEFT - 0.7, -0.3));
            pen.arrow((LEFT - 0.7, 0.3), (LEFT - 0.05, 0.3));
        }
        // Aproximação, sem princípio: um círculo.
        Detects::Proximity => pen.circle((X, 0.0), 0.25),
        // O feixe que chega ao receptor.
        Detects::Beam => {
            pen.arrow((LEFT - 0.7, -0.65), (LEFT - 0.05, -0.25));
            pen.arrow((LEFT - 0.7, 0.05), (LEFT - 0.05, 0.45));
            pen.text((-1.25, 0.0), "R", 0.9);
            return;
        }
        Detects::Temperature | Detects::Vacuum | Detects::Pressure => {
            detector(pen, -0.75, detects);
            return;
        }
    }
    pen.line(&[(-0.95, -0.4), (-0.6, 0.0), (-0.95, 0.4), (-1.3, 0.0), (-0.95, -0.4)]);
}

/// Dois fios, em série com a carga: o contato fica na linha dos terminais.
pub(super) fn two_wire(pen: &Pen<'_>, detects: Detects, rest: ContactState, closed: bool) {
    frame(pen, HALF);
    principle(pen, detects);
    contact(pen, rest, closed);
}

/// Barreira em um componente: o emissor à esquerda, o contato do receptor à direita e o feixe
/// entre os dois.
pub(super) fn barrier(pen: &Pen<'_>, rest: ContactState, closed: bool) {
    const COLUMN: f32 = 2.0;
    for (column, half) in [(-COLUMN, 0.6), (COLUMN, 1.1)] {
        let at = pen.shifted(column);
        at.line(&[(-half, -HALF), (0.6, -HALF), (0.6, HALF), (-half, HALF), (-half, -HALF)]);
    }
    let emitter = pen.shifted(-COLUMN);
    emitter.line(&[(0.0, -TERMINAL_Y), (0.0, -HALF)]);
    emitter.line(&[(0.0, TERMINAL_Y), (0.0, HALF)]);
    emitter.text((0.0, 0.0), "E", 0.8);
    contact(&pen.shifted(COLUMN), rest, closed);
    pen.text((1.2, 0.45), "R", 0.55);
    for y in [-0.35, 0.35] {
        pen.arrow((-1.2, y), (0.7, y));
    }
}

/// Três fios: o positivo em cima, o negativo embaixo e a saída à direita. O contato mostra o
/// estado, e o transístor, se a saída comuta o negativo (`NPN`) ou o positivo (`PNP`).
pub(super) fn sensor(
    pen: &Pen<'_>,
    detects: Detects,
    negative: bool,
    (rest, closed): (ContactState, bool),
) {
    const BLADE: f32 = 0.42;
    frame(pen, HALF);
    principle(pen, detects);
    supply(pen, HALF);
    pen.line(&[(0.0, -0.75), (0.0, -BLADE)]);
    pen.line(&[(0.0, 0.75), (0.0, BLADE)]);
    let tip = match (rest, closed) {
        (ContactState::Open, false) => (-0.4, -BLADE),
        (ContactState::Open, true) => (0.0, -BLADE),
        (ContactState::Closed, true) => (0.3, -BLADE - 0.1),
        (ContactState::Closed, false) => (0.5, -0.2),
    };
    if closed {
        pen.thick(&[(0.0, BLADE), tip]);
    } else {
        pen.line(&[(0.0, BLADE), tip]);
    }
    if rest == ContactState::Closed {
        pen.line(&[(0.0, -BLADE), (0.34, -BLADE)]);
    }
    transistor(pen, negative);
    output_name(pen, negative, HALF, 1.0);
}

/// Os dois terminais de alimentação, até a caixa.
fn supply(pen: &Pen<'_>, half: f32) {
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, -half)]);
    pen.line(&[(0.0, TERMINAL_Y), (0.0, half)]);
}

/// O tipo de saída, junto à borda de baixo da caixa: por fora, ou por dentro com `side` negativo.
/// Fica antes da altura dos terminais, por onde passa o fio. Girado, o texto continua de pé e
/// precisa de mais folga até a borda.
fn output_name(pen: &Pen<'_>, negative: bool, edge: f32, side: f32) {
    let gap = if pen.is_sideways() { 0.56 } else { 0.46 };
    pen.text((-1.3, side.mul_add(gap, edge)), if negative { "NPN" } else { "PNP" }, 0.5);
}

/// O transístor da saída. A seta fica no emissor: sai dele no `NPN` e entra no `PNP`.
fn transistor(pen: &Pen<'_>, negative: bool) {
    const BASE: f32 = 0.7;
    const COLLECTOR: f32 = 1.05;
    pen.line(&[(0.45, 0.0), (BASE, 0.0)]);
    pen.line(&[(BASE, -0.48), (BASE, 0.48)]);
    let (emitter, side) = ((1.2, 0.65), if negative { -1.0 } else { 1.0 });
    if negative {
        pen.arrow((BASE, 0.17), emitter);
    } else {
        pen.arrow((emitter.0, -emitter.1), (BASE, -0.17));
    }
    pen.line(&[(BASE, side * 0.17), (COLLECTOR, side * 0.48), (COLLECTOR, 0.0), (OUTPUT_X, 0.0)]);
}

/// Duas saídas, NA em cima e NF embaixo. As lâminas saem do mesmo polo e mostram separadamente o
/// estado de cada uma.
pub(super) fn dual_sensor(pen: &Pen<'_>, detects: Detects, negative: bool, closed: [bool; 2]) {
    frame(pen, DUAL_HALF);
    principle(pen, detects);
    supply(pen, DUAL_HALF);
    let rail = if negative { DUAL_HALF } else { -DUAL_HALF };
    let far = if negative { -1.0 } else { 1.0 };
    pen.line(&[(0.0, rail), (0.0, far)]);
    for (y, is_closed) in [-1.0, 1.0].into_iter().zip(closed) {
        pen.line(&[(0.0, y), (0.25, y)]);
        pen.line(&[(1.05, y), (OUTPUT_X, y)]);
        if is_closed {
            pen.thick(&[(0.25, y), (1.05, y)]);
        } else {
            pen.line(&[(0.25, y), (0.95, y - 0.38)]);
        }
    }
    output_name(pen, negative, DUAL_HALF, -1.0);
}

// O contato de dois fios cabe na caixa.
const _: () = assert!(CONTACT_Y < HALF);
