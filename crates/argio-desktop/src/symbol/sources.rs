//! Fontes de corrente contínua e alimentações de corrente alternada.

use super::dimensions::TERMINAL_Y;
use super::pen::Pen;
use argio_app::model::{Pin, Polarity};

/// Raio do círculo de um condutor de alimentação.
const HEAD_RADIUS: f32 = 0.5;

/// Altura do centro desse círculo.
const HEAD_Y: f32 = -0.1;

/// Altura do nome ou do sinal, acima do círculo.
const NAME_Y: f32 = -1.3;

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

/// Alimentação de corrente alternada: um círculo por condutor, com o nome dele em cima e o
/// terminal embaixo. Com cinco condutores a fileira é mais apertada, e os círculos diminuem.
pub(super) fn mains(pen: &Pen<'_>, pins: &[Pin]) {
    let (radius, letters) = if pins.len() > 4 { (0.36, 0.62) } else { (HEAD_RADIUS, 0.8) };
    for pin in pins {
        let at = pen.shifted(f32::from(i16::try_from(pin.at.0).unwrap_or(0)));
        at.line(&[(0.0, TERMINAL_Y), (0.0, HEAD_Y + radius)]);
        at.circle((0.0, HEAD_Y), radius);
        at.text((0.0, NAME_Y), pin.name, letters);
    }
}

/// Polo avulso: o terminal embaixo, um círculo e o sinal acima dele. Girado meia volta, fica com
/// o terminal em cima, como o negativo abaixo do circuito.
pub(super) fn single_pole(pen: &Pen<'_>, polarity: Polarity) {
    pen.line(&[(0.0, TERMINAL_Y), (0.0, HEAD_Y + HEAD_RADIUS)]);
    pen.circle((0.0, HEAD_Y), HEAD_RADIUS);
    pen.line(&[(-0.32, NAME_Y), (0.32, NAME_Y)]);
    match polarity {
        Polarity::Positive => pen.line(&[(0.0, NAME_Y - 0.32), (0.0, NAME_Y + 0.32)]),
        Polarity::Negative => {}
    }
}

/// Proteção (terra) vista de cima: o fio chega de cima a três traços cada vez menores.
pub(super) fn earth(pen: &Pen<'_>) {
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, 0.0)]);
    for (y, half) in [(0.0, 1.1), (0.6, 0.72), (1.2, 0.35)] {
        pen.line(&[(-half, y), (half, y)]);
    }
}
