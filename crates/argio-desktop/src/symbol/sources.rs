//! Fontes de corrente contínua.

use super::dimensions::TERMINAL_Y;
use super::pen::Pen;
use argio_app::model::Polarity;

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
