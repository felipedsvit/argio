//! Símbolos no padrão IEC 60617, desenhados na vertical e girados conforme o componente.

use crate::view::{View, vec};
use argio_app::model::{
    Actuator, BATTERY, Component, ContactState, ElectricalRole, Rotation, SIREN, find,
};
use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2, vec2};

/// Como um símbolo aparece durante a simulação. Cada estado muda a forma, além da cor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    /// Contato ou botão fechado.
    pub closed: bool,
    /// Bobina energizada ou lâmpada acesa.
    pub active: bool,
    /// Botão pressionado.
    pub pressed: bool,
    /// Botão que continua pressionado sozinho.
    pub locked: bool,
}

impl State {
    /// O estado de repouso, mostrado durante a edição.
    pub fn rest(component: &Component) -> Self {
        let rest = match find(&component.kind).map(|definition| definition.role) {
            Some(ElectricalRole::Contact { rest, .. } | ElectricalRole::Button { rest, .. }) => {
                rest
            }
            Some(
                ElectricalRole::Source { .. }
                | ElectricalRole::Coil { .. }
                | ElectricalRole::Lamp { .. }
                | ElectricalRole::Sounder { .. },
            )
            | None => ContactState::Open,
        };
        Self { closed: rest == ContactState::Closed, active: false, pressed: false, locked: false }
    }
}

/// Cores de um símbolo.
#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub line: Color32,
    /// Preenchimento de uma carga ligada.
    pub active: Color32,
}

struct Pen<'a> {
    painter: &'a Painter,
    view: &'a View,
    at: Vec2,
    rotation: Rotation,
    stroke: Stroke,
}

impl Pen<'_> {
    fn place(&self, (x, y): (f32, f32)) -> Pos2 {
        let turned = match self.rotation.degrees() {
            90 => vec2(-y, x),
            180 => vec2(-x, -y),
            270 => vec2(y, -x),
            _ => vec2(x, y),
        };
        self.view.to_screen(self.at + turned)
    }

    fn line(&self, points: &[(f32, f32)]) {
        self.painter.line(points.iter().map(|at| self.place(*at)).collect(), self.stroke);
    }

    fn thick(&self, points: &[(f32, f32)]) {
        let stroke = Stroke::new(self.stroke.width * 2.2, self.stroke.color);
        Self { stroke, ..*self }.line(points);
    }

    fn dashed(&self, from: (f32, f32), to: (f32, f32)) {
        let dash = (self.view.scale() * 0.2).max(2.0);
        let path = [self.place(from), self.place(to)];
        self.painter.extend(Shape::dashed_line(&path, self.stroke, dash, dash));
    }

    fn fill(&self, corners: &[(f32, f32)], color: Color32) {
        let corners = corners.iter().map(|at| self.place(*at)).collect();
        self.painter.add(Shape::convex_polygon(corners, color, Stroke::NONE));
    }
}

/// Desenha um componente.
pub fn draw(painter: &Painter, view: &View, component: &Component, state: State, ink: Ink) {
    let Some(definition) = find(&component.kind) else { return };
    let at = vec((component.at.x(), component.at.y()));
    let stroke = Stroke::new((view.scale() * 0.11).clamp(1.0, 4.0), ink.line);
    let pen = Pen { painter, view, at, rotation: component.rotation, stroke };
    match definition.role {
        ElectricalRole::Source { .. } if definition.key == BATTERY => battery(&pen),
        ElectricalRole::Source { .. } => source(&pen),
        ElectricalRole::Contact { rest, .. } => contact(&pen, rest, state.closed),
        ElectricalRole::Button { rest, actuator, .. } => {
            contact(&pen, rest, state.closed);
            head(&pen, actuator, state.pressed || state.locked);
        }
        ElectricalRole::Coil { .. } => coil(&pen, state.active, ink.active),
        ElectricalRole::Lamp { .. } => lamp(&pen, state.active, ink.active),
        ElectricalRole::Sounder { .. } if definition.key == SIREN => {
            siren(&pen, state.active, ink.active);
        }
        ElectricalRole::Sounder { .. } => buzzer(&pen, state.active, ink.active),
    }
}

/// Dois traços, o maior no positivo, e os sinais ao lado.
fn source(pen: &Pen<'_>) {
    pen.line(&[(0.0, -2.0), (0.0, -0.25)]);
    pen.line(&[(0.0, 2.0), (0.0, 0.25)]);
    pen.line(&[(-1.0, -0.25), (1.0, -0.25)]);
    pen.thick(&[(-0.5, 0.25), (0.5, 0.25)]);
    pen.line(&[(0.4, -1.1), (1.0, -1.1)]);
    pen.line(&[(0.7, -1.4), (0.7, -0.8)]);
    pen.line(&[(0.4, 1.1), (1.0, 1.1)]);
}

/// Duas células em série, ligadas por um tracejado, com o sinal no positivo.
fn battery(pen: &Pen<'_>) {
    pen.line(&[(0.0, -2.0), (0.0, -0.8)]);
    pen.line(&[(0.0, 2.0), (0.0, 0.8)]);
    for y in [-0.8, 0.4] {
        pen.line(&[(-1.0, y), (1.0, y)]);
        pen.thick(&[(-0.5, y + 0.4), (0.5, y + 0.4)]);
    }
    pen.dashed((0.0, -0.4), (0.0, 0.4));
    pen.line(&[(0.4, -1.4), (1.0, -1.4)]);
    pen.line(&[(0.7, -1.7), (0.7, -1.1)]);
}

/// O contato aberto tem a lâmina afastada. O normalmente fechado tem um batente, que a lâmina toca
/// em repouso. Fechada por acionamento, a lâmina do normalmente aberto ficaria igual a um fio, e por
/// isso é mais grossa.
fn contact(pen: &Pen<'_>, rest: ContactState, closed: bool) {
    pen.line(&[(0.0, 2.0), (0.0, 0.8)]);
    let tip = match (rest, closed) {
        (ContactState::Open, false) => (-0.75, -0.8),
        (ContactState::Open, true) => (0.0, -0.8),
        (ContactState::Closed, true) => (0.62, -1.0),
        (ContactState::Closed, false) => (1.15, -0.45),
    };
    let blade = [(0.0, 0.8), tip];
    if rest == ContactState::Open && closed {
        pen.thick(&blade)
    } else {
        pen.line(&blade)
    }
    match rest {
        ContactState::Open => pen.line(&[(0.0, -2.0), (0.0, -0.8)]),
        ContactState::Closed => pen.line(&[(0.0, -2.0), (0.0, -0.8), (0.7, -0.8)]),
    }
}

/// Acionamento à esquerda, ligado à lâmina por uma linha tracejada (UNE 02-13).
fn head(pen: &Pen<'_>, actuator: Actuator, operated: bool) {
    let x = if operated { -1.1 } else { -1.5 };
    pen.dashed((x, 0.0), (-0.1, 0.0));
    match actuator {
        Actuator::Push => pen.line(&[(x + 0.3, -0.5), (x, -0.5), (x, 0.5), (x + 0.3, 0.5)]),
        Actuator::Rotary => pen.line(&[(x - 0.35, 0.5), (x, 0.5), (x, -0.5), (x + 0.35, -0.5)]),
        Actuator::Mushroom => {
            pen.line(&[(x, -0.55), (x, 0.55)]);
            // Cúpula voltada para a esquerda.
            let dome: Vec<_> = (0..=12u8)
                .map(|step| {
                    let angle = f32::from(step).mul_add(15.0, 90.0).to_radians();
                    (0.55f32.mul_add(angle.cos(), x), 0.55 * angle.sin())
                })
                .collect();
            pen.line(&dome);
            // Dente de retenção na haste.
            let middle = f32::midpoint(x, -0.1);
            pen.line(&[(middle - 0.18, 0.0), (middle, 0.25), (middle + 0.18, 0.0)]);
        }
    }
}

fn coil(pen: &Pen<'_>, active: bool, color: Color32) {
    let corners = [(-1.0, -0.6), (1.0, -0.6), (1.0, 0.6), (-1.0, 0.6)];
    if active {
        pen.fill(&corners, color);
    }
    pen.line(&[(0.0, -2.0), (0.0, -0.6)]);
    pen.line(&[(0.0, 2.0), (0.0, 0.6)]);
    pen.line(&[corners[0], corners[1], corners[2], corners[3], corners[0]]);
    if active {
        pen.line(&[(-1.0, 0.6), (1.0, -0.6)]);
    }
}

fn lamp(pen: &Pen<'_>, active: bool, color: Color32) {
    const RADIUS: f32 = 0.85;
    const DIAGONAL: f32 = RADIUS * std::f32::consts::FRAC_1_SQRT_2;
    let center = pen.place((0.0, 0.0));
    let radius = RADIUS * pen.view.scale();
    if active {
        pen.painter.circle_filled(center, radius, color);
        for (x, y) in
            [(1.0, 0.0), (-1.0, 0.0), (0.75, -0.75), (-0.75, -0.75), (0.75, 0.75), (-0.75, 0.75)]
        {
            pen.line(&[(x * 1.1, y * 1.1), (x * 1.5, y * 1.5)]);
        }
    }
    pen.painter.circle_stroke(center, radius, pen.stroke);
    pen.line(&[(0.0, -2.0), (0.0, -RADIUS)]);
    pen.line(&[(0.0, 2.0), (0.0, RADIUS)]);
    pen.line(&[(-DIAGONAL, -DIAGONAL), (DIAGONAL, DIAGONAL)]);
    pen.line(&[(-DIAGONAL, DIAGONAL), (DIAGONAL, -DIAGONAL)]);
}

/// Buzina em trapézio. Tocando, fica preenchida e ganha os traços do som.
fn siren(pen: &Pen<'_>, active: bool, color: Color32) {
    sounder(pen, &[(-0.4, -0.5), (0.8, -0.9), (0.8, 0.9), (-0.4, 0.5)], 0.63, active, color);
}

/// Meia-lua. Tocando, fica preenchida e ganha os traços do som.
fn buzzer(pen: &Pen<'_>, active: bool, color: Color32) {
    let arc =
        [(-0.3, -0.9), (0.2, -0.8), (0.55, -0.5), (0.7, 0.0), (0.55, 0.5), (0.2, 0.8), (-0.3, 0.9)];
    sounder(pen, &arc, 0.84, active, color);
}

/// Corpo convexo entre os dois terminais. `edge` é a distância do centro ao contorno no eixo dos
/// terminais.
fn sounder(pen: &Pen<'_>, outline: &[(f32, f32)], edge: f32, active: bool, color: Color32) {
    if active {
        pen.fill(outline, color);
        for y in [-0.6, 0.0, 0.6] {
            pen.line(&[(1.1, y), (1.6, y * 1.5)]);
        }
    }
    let closed: Vec<_> = outline.iter().chain(outline.first()).copied().collect();
    pen.line(&closed);
    pen.line(&[(0.0, -2.0), (0.0, -edge)]);
    pen.line(&[(0.0, 2.0), (0.0, edge)]);
}
