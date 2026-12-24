//! Bornes: um círculo ou um quadrado, com um traço até cada conexão.

use argio_app::model::{Pin, ThroughSymbol};

use super::pen::Pen;
use super::protection::oval;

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
    let column = |pin: &Pin| f32::from(i16::try_from(pin.at.0).unwrap_or(0));
    if let (ThroughSymbol::Cable, Some(first), Some(last)) = (symbol, pins.first(), pins.last()) {
        // O anel reúne as vias em um só cabo (03-01-07).
        oval(pen, (column(first), column(last)), 0.0, 0.4);
    }
    for pair in pins.as_chunks::<2>().0 {
        let x = f32::from(i16::try_from(pair[0].at.0).unwrap_or(0));
        let at = pen.shifted(x);
        match symbol {
            ThroughSymbol::Autotransformer => {}
            ThroughSymbol::Cable => {
                at.line(&[(0.0, -2.0), (0.0, 2.0)]);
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
                // A base envolve o pino.
                at.line(&[(0.0, -2.0), (0.0, -0.4)]);
                at.arc((0.0, 0.02), 0.42, 180.0, 360.0);
                at.line(&[(0.0, 0.0), (0.0, 2.0)]);
            }
            ThroughSymbol::ConnectorOut => {
                at.line(&[(0.0, -2.0), (0.0, 2.0)]);
                at.solid(&[(-0.2, -0.45), (0.2, -0.45), (0.2, 0.45), (-0.2, 0.45)]);
            }
            // A tomada não tem vias, e tem o próprio desenho em `socket`. Os controladores não
            // têm terminais.
            ThroughSymbol::Socket | ThroughSymbol::ControllerAc | ThroughSymbol::ControllerDc => {}
        }
    }
}

/// Tomada: um corpo redondo com um furo por condutor, cada um ligado ao seu terminal.
pub(super) fn socket(pen: &Pen<'_>, pins: &[Pin]) {
    const Y: f32 = -0.35;
    const RADIUS: f32 = 1.25;
    pen.circle((0.0, Y), RADIUS);
    for (x, y) in [(-0.45, Y - 0.45), (-0.45, Y + 0.45), (0.55, Y)] {
        pen.circle((x, y), 0.18);
    }
    for pin in pins {
        let x = f32::from(i16::try_from(pin.at.0).unwrap_or(0));
        if x.abs() < RADIUS {
            pen.line(&[(x, 2.0), (x, Y + (RADIUS * RADIUS - x * x).sqrt())]);
        } else {
            pen.line(&[(x, 2.0), (x, Y), (x.signum() * RADIUS, Y)]);
        }
    }
}
