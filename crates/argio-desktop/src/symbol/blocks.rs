//! Bornes: um círculo ou um quadrado, com um traço até cada conexão.

use argio_app::model::{EARTH, Pin, ThroughSymbol};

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
            ThroughSymbol::Autotransformer => {}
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
            // A tomada não tem vias, e tem o próprio desenho em `socket`.
            ThroughSymbol::Socket => {}
        }
    }
}

/// Tomada: um encaixe fêmea por condutor, com o PE marcado por um traço, e um tracejado que as
/// une como um só componente.
pub(super) fn socket(pen: &Pen<'_>, pins: &[Pin]) {
    let mut xs = Vec::new();
    for pin in pins {
        let x = f32::from(i16::try_from(pin.at.0).unwrap_or(0));
        xs.push(x);
        let at = pen.shifted(x);
        at.line(&[(0.0, 2.0), (0.0, 0.5)]);
        at.line(&[(-0.45, -0.3), (-0.3, 0.5), (0.3, 0.5), (0.45, -0.3)]);
        if pin.name == EARTH {
            at.line(&[(-0.6, -0.55), (0.6, -0.55)]);
        }
    }
    if let (Some(&first), Some(&last)) = (xs.first(), xs.last()) {
        pen.dashed((first, -1.1), (last, -1.1));
    }
}
