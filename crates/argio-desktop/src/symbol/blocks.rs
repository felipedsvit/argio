//! Bornes: um círculo ou um quadrado, com um traço até cada conexão.

use argio_app::model::{Pin, ThroughSymbol};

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

/// Desenha cada via entre seus terminais, com a marca do cabo ou do conector.
pub(super) fn through(pen: &Pen<'_>, pins: &[Pin], symbol: ThroughSymbol) {
    for pair in pins.as_chunks::<2>().0 {
        let x = f32::from(i16::try_from(pair[0].at.0).unwrap_or(0));
        let at = pen.shifted(x);
        match symbol {
            ThroughSymbol::Cable => {
                at.line(&[(0.0, -2.0), (0.0, 2.0)]);
                at.line(&[(-0.24, 0.24), (0.24, -0.24)]);
            }
            ThroughSymbol::CableEntry => {
                at.line(&[
                    (0.0, -2.0),
                    (0.0, -0.65),
                    (0.28, -0.2),
                    (0.28, 0.2),
                    (0.0, 0.65),
                    (0.0, 2.0),
                ]);
                at.line(&[(-0.18, -0.98), (0.18, -1.32)]);
            }
            ThroughSymbol::ConnectorIn => {
                at.line(&[(0.0, -2.0), (0.0, -0.32)]);
                at.line(&[
                    (-0.30, 0.18),
                    (-0.30, -0.10),
                    (0.0, -0.32),
                    (0.30, -0.10),
                    (0.30, 0.18),
                ]);
                at.line(&[(0.0, -0.05), (0.0, 2.0)]);
            }
            ThroughSymbol::ConnectorOut => {
                at.line(&[(0.0, -2.0), (0.0, 2.0)]);
                at.thick(&[(0.0, -0.38), (0.0, 0.38)]);
                at.line(&[(-0.22, 0.38), (0.22, 0.38)]);
            }
        }
    }
}
