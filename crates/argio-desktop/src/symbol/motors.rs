//! Motores: um círculo com a letra `M` e a alimentação, e um traço do círculo até cada terminal.

use super::pen::Pen;
use argio_app::model::{MotorKind, Pin};
use argio_app::{Connection, Motion, Spin};
use eframe::egui::Color32;

/// Raio do círculo, em unidades de grade.
const RADIUS: f32 = 1.4;

/// Altura em que um terminal mais largo que o círculo vira para ele.
const ELBOW_Y: f32 = 0.95;

/// Altura do enrolamento de excitação.
const FIELD_Y: f32 = 1.65;

/// Raio do anel de um motor girando, em volta do círculo.
const RING: f32 = 1.9;

/// Quantos graus cada uma das duas setas do anel cobre.
const SWEEP: u16 = 100;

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

/// O ponto de um círculo de raio `radius`, com o ângulo em graus no sentido anti-horário da tela.
fn on_circle(radius: f32, degrees: f32) -> (f32, f32) {
    let angle = degrees.to_radians();
    (radius * angle.cos(), -radius * angle.sin())
}

/// As duas setas do anel, depois de rodar `turn` graus. Cada uma vai da cauda para a ponta: à
/// direita no sentido horário, à esquerda no anti-horário. Sem sentido conhecido, roda no horário.
fn ring(spin: Spin, turn: u16) -> [Vec<(f32, f32)>; 2] {
    let sign = if spin == Spin::Left { 1.0 } else { -1.0 };
    [0u16, 180].map(|half| {
        (0..=SWEEP / 10)
            .map(|step| on_circle(RING, sign * f32::from(half + turn + step * 10)))
            .collect()
    })
}

/// A ponta de uma seta, no fim do arco, apontando para onde ele segue.
fn head(pen: &Pen<'_>, arc: &[(f32, f32)]) {
    let [.., before, tip] = arc else { return };
    let (dx, dy) = (tip.0 - before.0, tip.1 - before.1);
    let length = dx.hypot(dy);
    let (dx, dy) = (dx / length, dy / length);
    let back = (tip.0 - 0.5 * dx, tip.1 - 0.5 * dy);
    let barb = |side: f32| (back.0 - side * 0.3 * dy, back.1 + side * 0.3 * dx);
    pen.thick(&[barb(1.0), *tip, barb(-1.0)]);
}

/// A ligação em estrela ou triângulo, desenhada com traços para se ler sem aproximar.
fn connection_mark(pen: &Pen<'_>, connection: Connection) {
    match connection {
        Connection::Star => {
            pen.thick(&[(-0.42, 0.2), (0.0, 0.62), (0.42, 0.2)]);
            pen.thick(&[(0.0, 0.62), (0.0, 1.12)]);
        }
        Connection::Delta => {
            pen.thick(&[(0.0, 0.2), (0.5, 1.05), (-0.5, 1.05), (0.0, 0.2)]);
        }
    }
}

/// A letra `M` e, embaixo, como o motor é alimentado, ou a ligação em que está. Fica de pé em
/// qualquer rotação.
fn face(pen: &Pen<'_>, kind: MotorKind, connection: Option<Connection>) {
    if let Some(found) = connection {
        pen.text((0.0, -0.45), "M", 1.0);
        connection_mark(pen, found);
        return;
    }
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

/// Desenha o motor. Girando, o círculo é preenchido e um anel de duas setas, que roda na tela,
/// mostra o sentido. Sem sentido conhecido, o anel não tem pontas.
pub(super) fn motor(
    pen: &Pen<'_>,
    pins: &[Pin],
    kind: MotorKind,
    (motion, turn): (Motion, u16),
    active: Color32,
) {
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
    face(&pen.upright(), kind, motion.connection);
    if motion.spin != Spin::Stopped {
        for arc in ring(motion.spin, turn) {
            pen.thick(&arc);
            if motion.spin != Spin::On {
                head(pen, &arc);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O ângulo da ponta da primeira seta, crescendo no sentido anti-horário da tela.
    fn tip(spin: Spin, turn: u16) -> f32 {
        let [first, _] = ring(spin, turn);
        let (x, y) = first[first.len() - 1];
        (-y).atan2(x).to_degrees()
    }

    #[test]
    fn ring_should_turn_clockwise_to_the_right_and_the_other_way_to_the_left() {
        for turn in [0, 9, 60] {
            let right = (tip(Spin::Right, turn + 9) - tip(Spin::Right, turn)).rem_euclid(360.0);
            assert!((right - 351.0).abs() < 0.1, "{right}");
            let left = (tip(Spin::Left, turn + 9) - tip(Spin::Left, turn)).rem_euclid(360.0);
            assert!((left - 9.0).abs() < 0.1, "{left}");
        }
    }
}
