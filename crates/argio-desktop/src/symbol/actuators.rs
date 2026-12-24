//! Acionamentos (UNE-EN 60617, 02-13): à esquerda da lâmina, ligados a ela por um tracejado.

use super::detectors::detector;
use super::dimensions::{ACTUATOR_HALF_HEIGHT, ACTUATOR_X, DETECTOR_RADIUS, OPERATED_ACTUATOR_X};
use super::pen::Pen;
use super::protection::{Column, Mark, pole};
use argio_app::model::Actuator;

/// Raio do rolete de um fim de curso.
const ROLLER_RADIUS: f32 = 0.3;

/// Cabeça do acionamento e o tracejado até a lâmina, que termina onde ela cruza o eixo.
pub(super) fn head(pen: &Pen<'_>, actuator: Actuator, operated: bool, link: f32) {
    let x = if operated { OPERATED_ACTUATOR_X } else { ACTUATOR_X };
    let half = ACTUATOR_HALF_HEIGHT;
    pen.dashed((x, 0.0), (link, 0.0));
    match actuator {
        // Têm símbolo próprio, sem cabeça de acionamento.
        Actuator::Fuse
        | Actuator::Manual
        | Actuator::Disconnector
        | Actuator::FuseDisconnector
        | Actuator::Breaker
        | Actuator::Residual
        | Actuator::Overload
        | Actuator::Surge => {}
        // O manípulo do seletor é o mesmo do interruptor rotativo, e o desenho pede por ele.
        Actuator::Selector => {}
        Actuator::Limit => {
            // Rolete, acionado pelo movimento (02-13-15).
            pen.circle((x - ROLLER_RADIUS, 0.0), ROLLER_RADIUS);
        }
        Actuator::Detector(detects) => detector(pen, x, detects),
        // Perfil em E aberto para o contato (02-13-05).
        Actuator::Push => pen.line(&[(x + 0.3, -half), (x, -half), (x, half), (x + 0.3, half)]),
        // Manípulo rotativo em degrau (02-13-04).
        Actuator::Rotary => {
            pen.line(&[(x - 0.35, half), (x, half), (x, -half), (x + 0.35, -half)]);
        }
        // Cúpula voltada para a esquerda (02-13-08), com o dente de retenção na haste (02-12-08).
        Actuator::Mushroom => {
            let radius = DETECTOR_RADIUS;
            pen.line(&[(x, -radius), (x, radius)]);
            let dome: Vec<_> = (0..=12u8)
                .map(|step| {
                    let angle = f32::from(step).mul_add(15.0, 90.0).to_radians();
                    (radius.mul_add(angle.cos(), x), radius * angle.sin())
                })
                .collect();
            pen.line(&dome);
            let middle = f32::midpoint(x, link);
            pen.line(&[(middle - 0.18, 0.0), (middle, 0.25), (middle + 0.18, 0.0)]);
        }
    }
}

/// Interruptor manual (07-13-01): polos com o acionamento manual geral (02-13-01) ligado às
/// lâminas por um tracejado.
pub(super) fn manual(pen: &Pen<'_>, columns: &[Column]) {
    for column in columns {
        pole(&pen.shifted(column.x), Mark::Plain, column.closed);
    }
    let (Some(first), Some(last)) = (columns.first(), columns.last()) else { return };
    let x = first.x + ACTUATOR_X;
    pen.dashed((x, 0.0), (last.crossing(), 0.0));
    pen.line(&[(x, -ACTUATOR_HALF_HEIGHT), (x, ACTUATOR_HALF_HEIGHT)]);
}

/// Parada de emergência: o cogumelo com a marca de destravar também junto da cúpula.
pub(super) fn emergency(pen: &Pen<'_>, operated: bool, link: f32) {
    head(pen, Actuator::Mushroom, operated, link);
    let x = if operated { OPERATED_ACTUATOR_X } else { ACTUATOR_X };
    pen.line(&[(x + 0.05, -0.3), (x + 0.3, 0.0), (x + 0.05, 0.3)]);
}

/// Fim de curso de alavanca: a haste inclinada com o rolete na ponta.
pub(super) fn lever(pen: &Pen<'_>, operated: bool, link: f32) {
    let x = if operated { OPERATED_ACTUATOR_X } else { ACTUATOR_X };
    pen.dashed((x, 0.0), (link, 0.0));
    pen.line(&[(x, 0.0), (x - 0.2, -0.65)]);
    pen.circle((x - 0.27, -0.88), 0.24);
}

/// As posições escritas acima do manípulo de um seletor, da esquerda para a direita.
pub(super) fn positions(pen: &Pen<'_>, marks: &[&str]) {
    let mut x = ACTUATOR_X - 0.55 * f32::from(u8::try_from(marks.len()).unwrap_or(1) - 1) / 2.0;
    for mark in marks {
        pen.text((x, -1.1), mark, 0.65);
        x += 0.55;
    }
}
