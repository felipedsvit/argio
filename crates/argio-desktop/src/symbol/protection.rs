//! Proteção e manobra (UNE-EN 60617, 07-13 e 07-21): fusível, seccionadora e disjuntor.

use super::contacts::{contact, contact_tip, link_x};
use super::dimensions::{CONTACT_Y, TERMINAL_Y};
use super::pen::Pen;
use argio_app::model::ContactState;

/// Um polo de um dispositivo, na posição horizontal dele, com a posição em repouso e o estado.
#[derive(Clone, Copy)]
pub(super) struct Column {
    pub(super) x: f32,
    pub(super) rest: ContactState,
    pub(super) closed: bool,
}

impl Column {
    /// Onde a lâmina cruza o eixo horizontal do símbolo.
    pub(super) fn crossing(self) -> f32 {
        self.x + link_x(contact_tip(self.rest, self.closed))
    }
}

/// Tracejado que une as lâminas, do primeiro ao último polo. Sem efeito em um polo só.
pub(super) fn join(pen: &Pen<'_>, columns: &[Column]) {
    if let ([first, ..], [.., last]) = (columns, columns)
        && columns.len() > 1
    {
        pen.dashed((first.crossing(), 0.0), (last.crossing(), 0.0));
    }
}

/// Os polos de uma seccionadora ou fusível seccionável, ligados por um tracejado.
pub(super) fn poles(pen: &Pen<'_>, columns: &[Column], mark: Mark) {
    for column in columns {
        pole(&pen.shifted(column.x), mark, column.closed);
    }
    join(pen, columns);
}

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

/// Disjuntor termomagnético (07-13-05): polos com cruz, ligados por um tracejado ao elemento
/// térmico e ao disparador eletromagnético (02-13-25 e 02-13-24). O diferencial residual leva
/// ainda um anel em volta de cada condutor.
pub(super) fn breaker(pen: &Pen<'_>, columns: &[Column], residual: bool) {
    for column in columns {
        pole(&pen.shifted(column.x), Mark::Cross, column.closed);
        if residual {
            pen.circle((column.x, -1.5), 0.3);
        }
    }
    let (Some(first), Some(last)) = (columns.first(), columns.last()) else { return };
    let x = first.x - 1.35;
    pen.dashed((x, 0.0), (last.crossing(), 0.0));
    pen.line(&[(x, -0.9), (x, -0.63), (x + 0.3, -0.63), (x + 0.3, -0.27), (x, -0.27), (x, 0.0)]);
    let bump: Vec<_> = (0..=10u8)
        .map(|step| {
            let angle = f32::from(step).mul_add(18.0, -90.0).to_radians();
            (0.2f32.mul_add(angle.cos(), x), 0.45 + 0.2 * angle.sin())
        })
        .collect();
    pen.line(&[(x, 0.0), (x, 0.25)]);
    pen.line(&bump);
    pen.line(&[(x, 0.65), (x, 0.9)]);
}

/// Três elementos térmicos e dois contatos auxiliares, com acionamento mecânico comum.
pub(super) fn overload(pen: &Pen<'_>, columns: &[Column]) {
    let [first, second, third, nc, no] = columns else { return };
    for column in [first, second, third] {
        let at = pen.shifted(column.x);
        pole(&at, Mark::Plain, column.closed);
        at.line(&[(-0.2, -1.58), (0.32, -1.58), (0.32, -1.18), (-0.2, -1.18)]);
    }
    for column in [nc, no] {
        contact(&pen.shifted(column.x), column.rest, column.closed);
    }
    join(pen, &[Column { rest: ContactState::Open, ..*first }, *no]);
}

/// Limitador de sobretensão: um varistor por condutor, cada um entre o terminal e uma barra ligada
/// ao PE. Com a sobretensão indicada, o varistor conduz e vira um traço cheio.
pub(super) fn surge(pen: &Pen<'_>, columns: &[Column]) {
    let (Some(first), Some(last)) = (columns.first(), columns.last()) else { return };
    for column in columns {
        let at = pen.shifted(column.x);
        at.line(&[(0.0, -2.0), (0.0, -0.8)]);
        at.line(&[(-0.3, -0.8), (0.3, -0.8), (0.3, 0.2), (-0.3, 0.2), (-0.3, -0.8)]);
        if column.closed {
            at.thick(&[(0.0, -0.8), (0.0, 0.2)]);
        } else {
            at.line(&[(-0.3, 0.2), (0.3, -0.8)]);
        }
        at.line(&[(0.0, 0.2), (0.0, 1.0)]);
    }
    pen.line(&[(first.x, 1.0), (last.x, 1.0)]);
    pen.line(&[(0.0, 1.0), (0.0, 2.0)]);
}
