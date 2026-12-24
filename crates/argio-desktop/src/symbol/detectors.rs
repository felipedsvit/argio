//! Detectores. Desenho provisório, sem conferência com a base oficial da IEC 60617: um losango com a
//! grandeza percebida dentro.

use super::dimensions::DETECTOR_RADIUS;
use super::pen::Pen;
use argio_app::model::Detects;

/// Losango à esquerda de `x`, com a grandeza que o detector percebe desenhada dentro.
pub(super) fn detector(pen: &Pen<'_>, x: f32, detects: Detects) {
    let radius = DETECTOR_RADIUS;
    let cx = x - radius;
    pen.line(&[(x, 0.0), (cx, -radius), (cx - radius, 0.0), (cx, radius), (x, 0.0)]);
    let at = |dx: f32, dy: f32| (cx + dx, dy);
    match detects {
        // Letra grega theta.
        Detects::Temperature => {
            pen.circle((cx, 0.0), 0.2);
            pen.line(&[at(-0.2, 0.0), at(0.2, 0.0)]);
        }
        // Letra v.
        Detects::Vacuum => pen.line(&[at(-0.2, -0.2), at(0.0, 0.2), at(0.2, -0.2)]),
        // Letra p.
        Detects::Pressure => {
            pen.line(&[at(-0.12, -0.25), at(-0.12, 0.25)]);
            pen.circle((cx + 0.04, -0.08), 0.16);
        }
        // Os demais têm caixa própria, em `sensors`.
        Detects::Magnet
        | Detects::Material
        | Detects::Metal
        | Detects::Beam
        | Detects::Reflex
        | Detects::Proximity => {}
    }
}
