//! Contatos (UNE-EN 60617, 07-02): lâmina articulada embaixo, contato fixo em cima.

use super::dimensions::{ACTUATOR_X, CONTACT_GAP, CONTACT_Y, TERMINAL_Y};
use super::pen::Pen;
use super::protection::{Column, join};
use argio_app::model::{ContactState, Timing};

/// Ponta da lâmina. Fechada por acionamento, a do normalmente aberto fica vertical, e a do
/// normalmente fechado se afasta do batente.
pub(super) fn contact_tip(rest: ContactState, closed: bool) -> (f32, f32) {
    match (rest, closed) {
        (ContactState::Open, false) => (-CONTACT_GAP, -CONTACT_Y),
        (ContactState::Open, true) => (0.0, -CONTACT_Y),
        (ContactState::Closed, true) => (0.62, -1.0),
        (ContactState::Closed, false) => (1.15, -0.45),
    }
}

/// Onde a lâmina cruza o eixo horizontal do símbolo: é ali que o tracejado do acionamento a toca.
pub(super) fn link_x((tip_x, tip_y): (f32, f32)) -> f32 {
    let along = -CONTACT_Y / (tip_y - CONTACT_Y);
    tip_x * along
}

/// O contato aberto tem a lâmina afastada. O normalmente fechado tem um batente, que a lâmina toca
/// em repouso. Fechada por acionamento, a lâmina do normalmente aberto ficaria igual a um fio, e por
/// isso é mais grossa.
pub(super) fn contact(pen: &Pen<'_>, rest: ContactState, closed: bool) {
    pen.line(&[(0.0, TERMINAL_Y), (0.0, CONTACT_Y)]);
    let blade = [(0.0, CONTACT_Y), contact_tip(rest, closed)];
    if rest == ContactState::Open && closed {
        pen.thick(&blade);
    } else {
        pen.line(&blade);
    }
    match rest {
        ContactState::Open => pen.line(&[(0.0, -TERMINAL_Y), (0.0, -CONTACT_Y)]),
        ContactState::Closed => {
            pen.line(&[(0.0, -TERMINAL_Y), (0.0, -CONTACT_Y), (0.7, -CONTACT_Y)]);
        }
    }
}

/// Os contatos de um componente com um ou mais caminhos, lado a lado e ligados por um tracejado.
pub(super) fn contacts(pen: &Pen<'_>, columns: &[Column]) {
    for column in columns {
        contact(&pen.shifted(column.x), column.rest, column.closed);
    }
    join(pen, columns);
}

/// Contato comutado: o comum embaixo e dois contatos fixos em cima, o da esquerda tocado em
/// repouso. Devolve onde a lâmina cruza o eixo, para o tracejado do acionamento.
pub(super) fn common(pen: &Pen<'_>, to_first: bool) -> f32 {
    pen.line(&[(0.0, TERMINAL_Y), (0.0, CONTACT_Y)]);
    for x in [-1.0, 1.0] {
        pen.line(&[(x, -TERMINAL_Y), (x, -CONTACT_Y)]);
    }
    let tip = if to_first { -1.0 } else { 1.0 };
    pen.line(&[(0.0, CONTACT_Y), (tip, -CONTACT_Y)]);
    tip / 2.0
}

/// Atraso de um contato temporizado (UNE 07-05): um arco por sentido, à esquerda do contato, com
/// hastes horizontais até a lâmina. Os dois sentidos põem um arco de costas para o outro. `at` é o
/// centro do contato e `link` onde a lâmina cruza o eixo.
pub(super) fn delay(pen: &Pen<'_>, timing: Timing, at: f32, link: f32) {
    const RADIUS: f32 = 0.45;
    let head = at + ACTUATOR_X;
    let start = match timing {
        Timing::Instant => return,
        Timing::OnEnergize => {
            arc(pen, (head + RADIUS * 0.6, 0.0), RADIUS, 90.0, 270.0);
            head - RADIUS * 0.4
        }
        Timing::OnDeenergize => {
            arc(pen, (head - RADIUS * 0.6, 0.0), RADIUS, -90.0, 90.0);
            head + RADIUS * 0.4
        }
        Timing::OnBoth => {
            arc(pen, (head - RADIUS, 0.0), RADIUS, -90.0, 90.0);
            arc(pen, (head + RADIUS, 0.0), RADIUS, 90.0, 270.0);
            head
        }
    };
    pen.line(&[(start, -0.10), (link, -0.10)]);
    pen.line(&[(start, 0.10), (link, 0.10)]);
}

/// Um arco de círculo, em segmentos, de `from` a `to` graus.
fn arc(pen: &Pen<'_>, (cx, cy): (f32, f32), radius: f32, from: f32, to: f32) {
    let points: Vec<_> = (0..=12u8)
        .map(|step| {
            let angle = (from + (to - from) * f32::from(step) / 12.0).to_radians();
            (cx + radius * angle.cos(), cy + radius * angle.sin())
        })
        .collect();
    pen.line(&points);
}
