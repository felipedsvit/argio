//! Bornes: um círculo ou um quadrado, com um traço até cada conexão.

use argio_app::model::Pin;

use super::pen::Pen;

/// Desenha o borne com as conexões dadas. O traço vai de cada terminal à borda, em linha reta.
pub(super) fn block(pen: &Pen<'_>, pins: &[Pin], round: bool, size: f32) {
    for pin in pins {
        let (x, y) = (
            f32::from(i16::try_from(pin.at.0).unwrap_or(0)),
            f32::from(i16::try_from(pin.at.1).unwrap_or(0)),
        );
        let scale = size / (x.abs() + y.abs()).max(1.0);
        pen.line(&[(x, y), (x * scale, y * scale)]);
    }
    if round {
        pen.circle((0.0, 0.0), size);
    } else {
        pen.line(&[(-size, -size), (size, -size), (size, size), (-size, size), (-size, -size)]);
    }
}
