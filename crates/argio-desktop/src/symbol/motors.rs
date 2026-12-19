//! Motores: um círculo com a letra M, a corrente alternada e o número de fases, e um traço do
//! círculo até cada terminal.

use super::pen::Pen;
use argio_app::model::{MotorKind, Pin};
use argio_app::{Motion, Spin};
use eframe::egui::Color32;

/// Raio do círculo, em unidades de grade.
const RADIUS: f32 = 1.4;

/// Desenha o motor. Girando, o círculo é preenchido e uma seta curva, à esquerda, mostra o sentido:
/// subindo é à direita (horário), e descendo, à esquerda.
pub(super) fn motor(pen: &Pen<'_>, pins: &[Pin], kind: MotorKind, motion: Motion, active: Color32) {
    if motion.spin != Spin::Stopped {
        pen.circle_filled((0.0, 0.0), RADIUS, active);
    }
    for pin in pins {
        let (x, y) = (
            f32::from(i16::try_from(pin.at.0).unwrap_or(0)),
            f32::from(i16::try_from(pin.at.1).unwrap_or(0)),
        );
        let scale = RADIUS / x.hypot(y).max(1.0);
        pen.line(&[(x, y), (x * scale, y * scale)]);
    }
    pen.circle((0.0, 0.0), RADIUS);
    // A letra M, e embaixo a marca da corrente: a senoide e o número de fases, ou os dois traços
    // da corrente contínua.
    pen.line(&[(-0.5, -0.1), (-0.5, -0.85), (0.0, -0.35), (0.5, -0.85), (0.5, -0.1)]);
    if kind.alternating() {
        let wave: Vec<_> = (0..=8u8)
            .map(|step| {
                let t = f32::from(step) / 8.0;
                (t.mul_add(0.7, -0.55), 0.55 - 0.14 * (std::f32::consts::TAU * t).sin())
            })
            .collect();
        pen.line(&wave);
        let phases: &[(f32, f32)] = match kind {
            MotorKind::StepperBipolar | MotorKind::StepperUnipolar => &[],
            MotorKind::Single | MotorKind::DirectPermanent | MotorKind::DirectSeparate => {
                &[(0.35, 0.4), (0.45, 0.35), (0.45, 0.75)]
            }
            MotorKind::Three
            | MotorKind::StarDelta
            | MotorKind::TwoSpeed
            | MotorKind::Dahlander
            | MotorKind::WoundRotor
            | MotorKind::ThreeAsSingle => {
                &[(0.3, 0.38), (0.55, 0.38), (0.42, 0.55), (0.55, 0.65), (0.55, 0.75), (0.3, 0.75)]
            }
        };
        pen.line(phases);
    } else if kind.steps() {
        // Uma escada: o motor anda por passos.
        pen.line(&[
            (-0.5, 0.75),
            (-0.5, 0.6),
            (-0.17, 0.6),
            (-0.17, 0.45),
            (0.17, 0.45),
            (0.17, 0.3),
            (0.5, 0.3),
        ]);
    } else {
        pen.line(&[(-0.45, 0.45), (0.45, 0.45)]);
        pen.dashed((-0.45, 0.72), (0.45, 0.72));
    }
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
