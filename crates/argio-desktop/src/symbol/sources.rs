//! Fontes de corrente contínua.

use super::dimensions::TERMINAL_Y;
use super::pen::Pen;
use argio_app::model::{EARTH, NEUTRAL, Pin, Polarity};

/// Célula (dois traços, o maior no positivo) e os sinais ao lado. É a forma da célula
/// eletroquímica, usada aqui para a fonte CC ideal; a fonte de alimentação genérica ainda não existe.
pub(super) fn source(pen: &Pen<'_>) {
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, -0.25)]);
    pen.line(&[(0.0, TERMINAL_Y), (0.0, 0.25)]);
    pen.line(&[(-1.0, -0.25), (1.0, -0.25)]);
    pen.thick(&[(-0.5, 0.25), (0.5, 0.25)]);
    pen.line(&[(0.4, -1.1), (1.0, -1.1)]);
    pen.line(&[(0.7, -1.4), (0.7, -0.8)]);
    pen.line(&[(0.4, 1.1), (1.0, 1.1)]);
}

/// Duas células em série, ligadas por um tracejado, com o sinal no positivo.
pub(super) fn battery(pen: &Pen<'_>) {
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, -0.8)]);
    pen.line(&[(0.0, TERMINAL_Y), (0.0, 0.8)]);
    for y in [-0.8, 0.4] {
        pen.line(&[(-1.0, y), (1.0, y)]);
        pen.thick(&[(-0.5, y + 0.4), (0.5, y + 0.4)]);
    }
    pen.dashed((0.0, -0.4), (0.0, 0.4));
    pen.line(&[(0.4, -1.4), (1.0, -1.4)]);
    pen.line(&[(0.7, -1.7), (0.7, -1.1)]);
}

/// Alimentação de corrente alternada: uma fileira de condutores, cada um com o terminal embaixo.
/// A fase é um círculo vazio, o neutro um círculo cheio e o PE o símbolo de terra. A senoide
/// acima da fileira marca a corrente alternada. Os nomes ficam por conta do leitor de tela e do
/// rótulo do terminal.
pub(super) fn mains(pen: &Pen<'_>, pins: &[Pin]) {
    let xs = pins.iter().map(|pin| f32::from(i16::try_from(pin.at.0).unwrap_or(0)));
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for (pin, x) in pins.iter().zip(xs) {
        low = low.min(x);
        high = high.max(x);
        let at = pen.shifted(x);
        match pin.name {
            EARTH => {
                at.line(&[(0.0, TERMINAL_Y), (0.0, -0.1)]);
                at.line(&[(-0.4, -0.1), (0.4, -0.1)]);
                at.line(&[(-0.25, -0.35), (0.25, -0.35)]);
                at.line(&[(-0.1, -0.6), (0.1, -0.6)]);
            }
            NEUTRAL => {
                at.line(&[(0.0, TERMINAL_Y), (0.0, 0.2)]);
                at.circle((0.0, 0.0), 0.25);
                at.thick(&[(-0.12, 0.0), (0.12, 0.0)]);
            }
            _ => {
                at.line(&[(0.0, TERMINAL_Y), (0.0, 0.25)]);
                at.circle((0.0, 0.0), 0.25);
            }
        }
    }
    let middle = f32::midpoint(low, high);
    let wave: Vec<_> = (0..=12u8)
        .map(|step| {
            let t = f32::from(step) / 12.0;
            (t.mul_add(1.2, middle - 0.6), -1.3 - 0.22 * (std::f32::consts::TAU * t).sin())
        })
        .collect();
    pen.line(&wave);
}

/// Polo avulso: o terminal embaixo, um círculo e o sinal acima dele. Girado meia volta, fica com
/// o terminal em cima, como o negativo abaixo do circuito.
pub(super) fn single_pole(pen: &Pen<'_>, polarity: Polarity) {
    pen.line(&[(0.0, TERMINAL_Y), (0.0, 0.0)]);
    pen.circle((0.0, -0.35), 0.35);
    pen.line(&[(-0.32, -1.2), (0.32, -1.2)]);
    match polarity {
        Polarity::Positive => pen.line(&[(0.0, -1.52), (0.0, -0.88)]),
        Polarity::Negative => {}
    }
}
