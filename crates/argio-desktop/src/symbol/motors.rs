//! Motores: um círculo com a letra `M` e a alimentação, e um traço do círculo até cada terminal.

use super::pen::Pen;
use argio_app::model::{MotorKind, Pin};
use argio_app::{Motion, Spin};
use eframe::egui::Color32;

/// Raio do círculo, em unidades de grade.
const RADIUS: f32 = 1.4;

/// Altura em que um terminal mais largo que o círculo vira para ele.
const ELBOW_Y: f32 = 0.95;

/// Altura do enrolamento de excitação.
const FIELD_Y: f32 = 1.65;

/// O traço de um terminal até o círculo, só com trechos retos, como os fios.
fn lead(pen: &Pen<'_>, (x, y): (f32, f32)) {
    let edge = |at: f32| (RADIUS * RADIUS - at * at).max(0.0).sqrt();
    if x.abs() < RADIUS {
        pen.line(&[(x, y), (x, y.signum() * edge(x))]);
    } else {
        let turn = if y == 0.0 { 0.0 } else { y.signum() * ELBOW_Y };
        pen.line(&[(x, y), (x, turn), (x.signum() * edge(turn), turn)]);
    }
}

/// A letra `M` e, embaixo, como o motor é alimentado. Fica de pé em qualquer rotação.
fn face(pen: &Pen<'_>, kind: MotorKind) {
    let below = match kind {
        MotorKind::Single | MotorKind::ThreeAsSingle => "1~",
        MotorKind::Three | MotorKind::StarDelta => "3~",
        MotorKind::Dahlander => "D/YY",
        MotorKind::TwoSpeed => "2v",
        MotorKind::WoundRotor => {
            // O rotor, dentro do estator.
            pen.circle((0.0, 0.0), 0.95);
            pen.text((0.0, 0.0), "M", 1.1);
            return;
        }
        MotorKind::DirectPermanent
        | MotorKind::DirectSeparate
        | MotorKind::StepperBipolar
        | MotorKind::StepperUnipolar => "",
    };
    pen.text((0.0, -0.3), "M", 1.2);
    if kind.steps() {
        // Uma escada: o motor anda por passos.
        pen.line(&[
            (-0.5, 0.85),
            (-0.5, 0.7),
            (-0.17, 0.7),
            (-0.17, 0.55),
            (0.17, 0.55),
            (0.17, 0.4),
            (0.5, 0.4),
        ]);
    } else if below.is_empty() {
        // Corrente contínua.
        pen.line(&[(-0.4, 0.5), (0.4, 0.5)]);
        pen.dashed((-0.4, 0.75), (0.4, 0.75));
    } else {
        pen.text((0.0, 0.62), below, 0.7);
    }
}

/// Desenha o motor. Girando, o círculo é preenchido e uma seta curva, à esquerda, mostra o sentido:
/// subindo é à direita (horário), e descendo, à esquerda.
pub(super) fn motor(pen: &Pen<'_>, pins: &[Pin], kind: MotorKind, motion: Motion, active: Color32) {
    if motion.spin != Spin::Stopped {
        pen.circle_filled((0.0, 0.0), RADIUS, active);
    }
    let separate = kind == MotorKind::DirectSeparate;
    for pin in pins {
        let (x, y) = (
            f32::from(i16::try_from(pin.at.0).unwrap_or(0)),
            f32::from(i16::try_from(pin.at.1).unwrap_or(0)),
        );
        if separate && y > 0.0 {
            pen.line(&[(x, y), (x, FIELD_Y)]);
        } else {
            lead(pen, (x, y));
        }
    }
    if separate {
        // O enrolamento de excitação, separado da armadura.
        for x in [-0.75, -0.25, 0.25, 0.75] {
            pen.arc((x, FIELD_Y), 0.25, 0.0, 180.0);
        }
    }
    pen.circle((0.0, 0.0), RADIUS);
    face(&pen.upright(), kind);
    let arrow = match motion.spin {
        Spin::Right => Some(true),
        Spin::Left => Some(false),
        Spin::Stopped | Spin::On => None,
    };
    if let Some(up) = arrow {
        let arc: Vec<_> = (0..=8u8)
            .map(|step| {
                let angle = f32::from(step).mul_add(5.0, 160.0).to_radians();
                (1.9 * angle.cos(), -1.9 * angle.sin())
            })
            .collect();
        pen.line(&arc);
        // A ponta no fim do arco: em cima para a direita, embaixo para a esquerda.
        let (tip, sign) = if up { (arc[8], 1.0) } else { (arc[0], -1.0) };
        pen.line(&[(tip.0 - 0.25, tip.1 - 0.05 * sign), tip, (tip.0 + 0.2, tip.1 - 0.05 * sign)]);
    }
}
