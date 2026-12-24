//! Diodo, eletroválvula, retificador, fontes de alimentação, partida eletrônica e variadores.

use super::coils::coil;
use super::dimensions::TERMINAL_Y;
use super::pen::Pen;
use argio_app::model::{Output, Pin};
use eframe::egui::Color32;

/// Meia altura do corpo de um conversor.
const HALF_HEIGHT: f32 = 1.2;

/// Meia base e meia altura do triângulo de um diodo.
const DIODE: f32 = 0.55;

/// O que o corpo de um conversor mostra.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Face {
    /// Retificador: um diodo entre a corrente alternada e a contínua.
    Rectifier,
    /// Fonte de alimentação: só as duas correntes.
    Supply,
    /// Partida eletrônica: um tiristor.
    Starter,
    /// Variador: um transistor.
    Drive,
    /// Bloco retificador: só o diodo, sem as marcas das correntes.
    Block,
}

/// Diodo: um triângulo que aponta para o catodo, embaixo, e uma barra.
pub(super) fn diode(pen: &Pen<'_>) {
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, TERMINAL_Y)]);
    pen.line(&[(-DIODE, -DIODE), (DIODE, -DIODE), (0.0, DIODE), (-DIODE, -DIODE)]);
    pen.line(&[(-DIODE, DIODE), (DIODE, DIODE)]);
}

/// Bobina de eletroválvula (07-15-01): a bobina com o corpo de uma válvula à direita.
pub(super) fn solenoid(pen: &Pen<'_>, active: bool, color: Color32) {
    coil(pen, active, color);
    pen.dashed((1.0, 0.0), (1.5, 0.0));
    pen.line(&[(1.5, -0.5), (2.1, 0.5), (1.5, 0.5), (2.1, -0.5), (1.5, -0.5)]);
}

/// Um retângulo com a entrada em cima, a saída embaixo e os comandos ao lado. Com saída, fica
/// preenchido.
pub(super) fn converter(
    pen: &Pen<'_>,
    pins: &[Pin],
    output: Option<Output>,
    face: Face,
    (active, color): (bool, Color32),
) {
    let place = |pin: &Pin| {
        let number = |value: i32| f32::from(i16::try_from(value).unwrap_or(0));
        (number(pin.at.0), number(pin.at.1))
    };
    let poles = pins.iter().map(place).filter(|(_, y)| y.abs() >= TERMINAL_Y);
    let x = poles.map(|(x, _)| x.abs()).fold(1.0_f32, f32::max) + 0.45;
    let y = HALF_HEIGHT;
    let corners = [(-x, -y), (x, -y), (x, y), (-x, y)];
    if active {
        pen.fill(&corners, color);
    }
    for (at_x, at_y) in pins.iter().map(place) {
        if at_y.abs() >= TERMINAL_Y {
            pen.line(&[(at_x, at_y), (at_x, y.copysign(at_y))]);
        } else {
            pen.line(&[(at_x, at_y), (x, at_y)]);
        }
    }
    pen.line(&[corners[0], corners[1], corners[2], corners[3], corners[0]]);
    // A corrente que entra, em cima à esquerda, e a que sai, embaixo à direita.
    if face != Face::Block {
        wave(pen, (0.45 - x, -0.8));
    }
    match output.filter(|_| face != Face::Block) {
        Some(Output::Direct(_)) => {
            pen.line(&[(x - 0.75, 0.7), (x - 0.15, 0.7)]);
            pen.line(&[(x - 0.75, 0.9), (x - 0.5, 0.9)]);
            pen.line(&[(x - 0.4, 0.9), (x - 0.15, 0.9)]);
        }
        Some(Output::Three(_)) => wave(pen, (x - 0.45, 0.8)),
        None if face != Face::Block => wave(pen, (x - 0.45, 0.8)),
        None => {}
    }
    match face {
        Face::Supply => pen.line(&[(-x, y), (x, -y)]),
        Face::Rectifier | Face::Starter | Face::Block => {
            pen.line(&[(-0.75, 0.0), (0.75, 0.0)]);
            pen.line(&[(-0.35, -0.45), (0.35, 0.0), (-0.35, 0.45), (-0.35, -0.45)]);
            pen.line(&[(0.35, -0.45), (0.35, 0.45)]);
            if face == Face::Starter {
                pen.line(&[(0.35, 0.2), (0.7, 0.55)]);
            }
        }
        Face::Drive => {
            pen.line(&[(-0.6, 0.0), (-0.15, 0.0)]);
            pen.line(&[(-0.15, -0.5), (-0.15, 0.5)]);
            pen.line(&[(-0.15, -0.2), (0.45, -0.6)]);
            pen.arrow((-0.15, 0.2), (0.45, 0.6));
        }
    }
}

/// Um período de onda, a corrente alternada.
fn wave(pen: &Pen<'_>, (x, y): (f32, f32)) {
    pen.arc((x - 0.15, y), 0.15, 180.0, 360.0);
    pen.arc((x + 0.15, y), 0.15, 180.0, 0.0);
}

/// Controlador: um bloco sem terminais, com a corrente que ele controla.
pub(super) fn controller(pen: &Pen<'_>, direct: bool) {
    let (x, y) = (2.0, 1.2);
    pen.line(&[(-x, -y), (x, -y), (x, y), (-x, y), (-x, -y)]);
    pen.text((0.0, -0.45), "CONT", 0.8);
    if direct {
        pen.line(&[(-0.75, 0.45), (0.75, 0.45)]);
        pen.dashed((-0.75, 0.8), (0.75, 0.8));
    } else {
        wave(pen, (0.0, 0.6));
    }
}
