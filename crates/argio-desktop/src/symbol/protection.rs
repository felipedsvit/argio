//! Proteção e manobra (UNE-EN 60617, 07-13 e 07-21): fusível, seccionadora e disjuntor.

use super::contacts::{contact_tip, link_x};
use super::dimensions::{CONTACT_Y, TERMINAL_Y};
use super::pen::Pen;
use argio_app::model::ContactState;

/// O que distingue o polo de um dispositivo de manobra (UNE-EN 60617-7).
#[derive(Clone, Copy)]
pub(super) enum Mark {
    /// Sem marca: interruptor manual.
    Plain,
    /// Barra no contato fixo: seccionadora (07-13-06).
    Bar,
    /// Corpo do fusível ao longo da lâmina: fusível seccionável (07-21-07).
    Body,
    /// Cruz no contato fixo: disjuntor (07-13-05).
    Cross,
}

/// Fusível (07-21-01): linha dentro de um retângulo. Queimado, a linha se interrompe no meio.
pub(super) fn fuse(pen: &Pen<'_>, intact: bool) {
    pen.line(&[(-0.32, -0.9), (0.32, -0.9), (0.32, 0.9), (-0.32, 0.9), (-0.32, -0.9)]);
    if intact {
        pen.line(&[(0.0, -TERMINAL_Y), (0.0, TERMINAL_Y)]);
    } else {
        pen.line(&[(0.0, -TERMINAL_Y), (0.0, -0.9)]);
        pen.line(&[(0.0, TERMINAL_Y), (0.0, 0.9)]);
        pen.line(&[(-0.2, -0.3), (0.2, -0.1)]);
        pen.line(&[(-0.2, 0.1), (0.2, 0.3)]);
    }
}

/// Um polo de manobra: lâmina que fecha ou se afasta do contato fixo, como a de um contato
/// normalmente aberto.
pub(super) fn pole(pen: &Pen<'_>, mark: Mark, closed: bool) {
    pen.line(&[(0.0, -TERMINAL_Y), (0.0, -CONTACT_Y)]);
    pen.line(&[(0.0, TERMINAL_Y), (0.0, CONTACT_Y)]);
    match mark {
        Mark::Bar => pen.line(&[(-0.28, -CONTACT_Y), (0.28, -CONTACT_Y)]),
        Mark::Cross => {
            pen.line(&[(-0.22, -1.02), (0.22, -0.58)]);
            pen.line(&[(-0.22, -0.58), (0.22, -1.02)]);
        }
        Mark::Body | Mark::Plain => {}
    }
    let tip = contact_tip(ContactState::Open, closed);
    if closed {
        pen.thick(&[(0.0, CONTACT_Y), tip]);
    } else {
        pen.line(&[(0.0, CONTACT_Y), tip]);
    }
    if matches!(mark, Mark::Body) {
        let (dx, dy) = (tip.0, tip.1 - CONTACT_Y);
        let length = dx.hypot(dy);
        let (along, across) =
            ((dx / length, dy / length), (-dy / length * 0.24, dx / length * 0.24));
        let (a, b) = (
            (along.0 * 0.25, CONTACT_Y + along.1 * 0.25),
            (dx - along.0 * 0.15, tip.1 - along.1 * 0.15),
        );
        pen.line(&[
            (a.0 - across.0, a.1 - across.1),
            (b.0 - across.0, b.1 - across.1),
            (b.0 + across.0, b.1 + across.1),
            (a.0 + across.0, a.1 + across.1),
            (a.0 - across.0, a.1 - across.1),
        ]);
    }
}

/// Disjuntor termomagnético (07-13-05): polo com cruz, ligado por um tracejado ao elemento térmico
/// e ao disparador eletromagnético (02-13-25 e 02-13-24).
pub(super) fn breaker(pen: &Pen<'_>, closed: bool) {
    pole(pen, Mark::Cross, closed);
    pen.dashed((-1.35, 0.0), (link_x(contact_tip(ContactState::Open, closed)), 0.0));
    pen.line(&[
        (-1.35, -0.9),
        (-1.35, -0.63),
        (-1.05, -0.63),
        (-1.05, -0.27),
        (-1.35, -0.27),
        (-1.35, 0.0),
    ]);
    let bump: Vec<_> = (0..=10u8)
        .map(|step| {
            let angle = f32::from(step).mul_add(18.0, -90.0).to_radians();
            (0.2f32.mul_add(angle.cos(), -1.35), 0.45 + 0.2 * angle.sin())
        })
        .collect();
    pen.line(&[(-1.35, 0.0), (-1.35, 0.25)]);
    pen.line(&bump);
    pen.line(&[(-1.35, 0.65), (-1.35, 0.9)]);
}
