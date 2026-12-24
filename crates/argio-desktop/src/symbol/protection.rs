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
    /// Se é o polo do neutro, que abre junto e não tem proteção.
    pub(super) neutral: bool,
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

/// Os polos de uma seccionadora, fusível seccionável ou disjuntor, ligados por um tracejado. O do
/// neutro leva a letra `N` e não tem a marca da proteção.
pub(super) fn poles(pen: &Pen<'_>, columns: &[Column], mark: Mark) {
    for column in columns {
        let at = pen.shifted(column.x);
        pole(&at, if column.neutral { mark.unprotected() } else { mark }, column.closed);
        if column.neutral {
            at.text((0.5, 0.0), "N", 0.7);
        }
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
    /// Barra e corpo do fusível ao longo da lâmina: fusível seccionável (07-21-08).
    Body,
    /// Cruz no contato fixo: disjuntor (07-13-05).
    Cross,
}

impl Mark {
    /// A marca do polo de neutro do mesmo dispositivo.
    fn unprotected(self) -> Self {
        match self {
            Self::Body | Self::Bar => Self::Bar,
            Self::Cross | Self::Plain => Self::Plain,
        }
    }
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
        Mark::Bar | Mark::Body => pen.line(&[(-0.28, -CONTACT_Y), (0.28, -CONTACT_Y)]),
        Mark::Cross => cross(pen, -CONTACT_Y),
        Mark::Plain => {}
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

/// A cruz do disjuntor, no contato fixo à altura `y`.
fn cross(pen: &Pen<'_>, y: f32) {
    pen.line(&[(-0.22, y - 0.22), (0.22, y + 0.22)]);
    pen.line(&[(-0.22, y + 0.22), (0.22, y - 0.22)]);
}

/// Polo curto, com o contato entre `y - half` e `y + half`, para os dispositivos que têm mais
/// alguma coisa embaixo. Devolve onde a lâmina cruza a altura `y`.
fn short_pole(pen: &Pen<'_>, column: Column, y: f32, half: f32, next: f32) -> f32 {
    let at = pen.shifted(column.x);
    let scale = half / CONTACT_Y;
    let tip = contact_tip(ContactState::Open, column.closed);
    at.line(&[(0.0, -TERMINAL_Y), (0.0, y - half)]);
    at.line(&[(0.0, y + half), (0.0, next)]);
    let blade = [(0.0, y + half), (tip.0 * scale, tip.1.mul_add(scale, y))];
    if column.closed {
        at.thick(&blade);
    } else {
        at.line(&blade);
    }
    link_x(tip).mul_add(scale, column.x)
}

/// Disjuntor-motor: polos com cruz e, embaixo, os disparadores térmico (02-13-25) e magnético
/// (`I>`), ligados ao acionamento manual por um tracejado.
pub(super) fn motor_breaker(pen: &Pen<'_>, columns: &[Column]) {
    const POLE_Y: f32 = -1.05;
    const HALF: f32 = 0.45;
    let (top, middle, bottom) = (-0.25, 0.5, 1.3);
    let mut links = Vec::new();
    for column in columns {
        links.push(short_pole(pen, *column, POLE_Y, HALF, top));
        let at = pen.shifted(column.x);
        if column.neutral {
            at.line(&[(0.0, top), (0.0, TERMINAL_Y)]);
            at.text((0.5, POLE_Y), "N", 0.7);
            continue;
        }
        cross(&at, POLE_Y - HALF);
        at.line(&[(0.0, top), (0.0, -0.05), (0.3, -0.05), (0.3, 0.3), (0.0, 0.3), (0.0, middle)]);
        at.text((0.0, 0.9), "I>", 0.65);
        at.line(&[(0.0, bottom), (0.0, TERMINAL_Y)]);
    }
    let mut guarded = columns.iter().filter(|column| !column.neutral);
    let Some(first) = guarded.next() else { return };
    let last = guarded.next_back().unwrap_or(first);
    let (left, right) = (first.x - 0.5, last.x + 0.55);
    for (above, below) in [(top, middle), (middle, bottom)] {
        pen.line(&[(left, above), (right, above), (right, below), (left, below), (left, above)]);
    }
    let x = first.x - 1.3;
    let end = links.last().copied().unwrap_or(first.x);
    pen.dashed((x, POLE_Y), (end, POLE_Y));
    pen.line(&[(x, POLE_Y - 0.4), (x, POLE_Y + 0.4)]);
    pen.dashed((x, POLE_Y + 0.4), (x, 0.9));
    pen.dashed((x, 0.9), (left, 0.9));
}

/// Diferencial residual: os polos e, embaixo, o anel em volta de todos os condutores, que comanda
/// o disparador `IΔ`.
pub(super) fn residual(pen: &Pen<'_>, columns: &[Column]) {
    const POLE_Y: f32 = -0.75;
    const RING_Y: f32 = 0.95;
    const RING: f32 = 0.33;
    let mut links = Vec::new();
    for column in columns {
        links.push(short_pole(pen, *column, POLE_Y, 0.6, TERMINAL_Y));
        if column.neutral {
            pen.shifted(column.x).text((0.5, POLE_Y), "N", 0.7);
        }
    }
    let (Some(first), Some(last)) = (columns.first(), columns.last()) else { return };
    oval(pen, (first.x, last.x), RING_Y, RING);
    let (left, right) = (first.x - 1.75, first.x - 0.85);
    let (above, below) = (RING_Y - 0.42, RING_Y + 0.42);
    pen.line(&[(left, above), (right, above), (right, below), (left, below), (left, above)]);
    let x = f32::midpoint(left, right);
    pen.text((x, RING_Y), "IΔ", 0.6);
    pen.dashed((right, RING_Y), (first.x - RING, RING_Y));
    pen.dashed((x, above), (x, POLE_Y));
    pen.dashed((x, POLE_Y), (links.last().copied().unwrap_or(first.x), POLE_Y));
}

/// Um anel achatado em volta dos condutores de `from` a `to`.
pub(super) fn oval(pen: &Pen<'_>, (from, to): (f32, f32), y: f32, radius: f32) {
    pen.arc((from, y), radius, 90.0, 270.0);
    pen.arc((to, y), radius, -90.0, 90.0);
    pen.line(&[(from, y - radius), (to, y - radius)]);
    pen.line(&[(from, y + radius), (to, y + radius)]);
}

/// Relé térmico: uma caixa com um elemento térmico por fase (02-13-25) e dois contatos auxiliares,
/// com acionamento mecânico comum. Disparado, os elementos aparecem interrompidos.
pub(super) fn overload(pen: &Pen<'_>, columns: &[Column]) {
    let [first, second, third, nc, no] = columns else { return };
    let (bend, half) = (0.35, 0.35);
    for column in [first, second, third] {
        let at = pen.shifted(column.x);
        let gap = if column.closed { 0.0 } else { 0.2 };
        at.line(&[(0.0, -TERMINAL_Y), (0.0, -half), (bend, -half), (bend, -gap)]);
        at.line(&[(0.0, TERMINAL_Y), (0.0, half), (bend, half), (bend, gap)]);
    }
    let (left, right) = (first.x - 0.35, third.x + 0.6);
    pen.line(&[(left, -0.75), (right, -0.75), (right, 0.75), (left, 0.75), (left, -0.75)]);
    for column in [nc, no] {
        contact(&pen.shifted(column.x), column.rest, column.closed);
    }
    pen.dashed((right, 0.0), (no.crossing(), 0.0));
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
