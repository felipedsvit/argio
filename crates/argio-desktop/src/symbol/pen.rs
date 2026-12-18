//! A caneta dos símbolos. Recebe pontos em unidades de grade, com o símbolo na vertical, e os gira
//! e leva à tela. A mesma caneta mede: em vez de desenhar, guarda os limites do que seria desenhado.

use super::bounds::SymbolBounds;
use super::dimensions::{DASH_LENGTH, LINE_WIDTH, THICK_LINE_FACTOR};
use crate::view::View;
use argio_app::model::Rotation;
use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2, vec2};
use std::cell::Cell;

/// Para onde vão os traços.
#[derive(Clone, Copy)]
enum Sink<'a> {
    Paint {
        painter: &'a Painter,
        view: &'a View,
    },
    /// Só os limites, sem rotação nem posição.
    Measure(&'a Cell<SymbolBounds>),
}

#[derive(Clone, Copy)]
pub(super) struct Pen<'a> {
    sink: Sink<'a>,
    at: Vec2,
    rotation: Rotation,
    /// Deslocamento horizontal do desenho, na unidade de grade, antes de girar.
    shift: f32,
    stroke: Stroke,
    /// Espessura do traço em unidades de grade, para a medida.
    width: f32,
}

impl<'a> Pen<'a> {
    /// Uma caneta que desenha um componente em `at`, girado.
    pub(super) fn paint(
        painter: &'a Painter,
        view: &'a View,
        at: Vec2,
        rotation: Rotation,
        color: Color32,
    ) -> Self {
        let stroke = Stroke::new((view.scale() * LINE_WIDTH).clamp(1.0, 4.0), color);
        Self {
            sink: Sink::Paint { painter, view },
            at,
            rotation,
            shift: 0.0,
            stroke,
            width: LINE_WIDTH,
        }
    }

    /// Uma caneta que só mede.
    pub(super) fn measure(bounds: &'a Cell<SymbolBounds>) -> Self {
        let stroke = Stroke::new(1.0, Color32::TRANSPARENT);
        Self {
            sink: Sink::Measure(bounds),
            at: Vec2::ZERO,
            rotation: Rotation::R0,
            shift: 0.0,
            stroke,
            width: LINE_WIDTH,
        }
    }

    /// A mesma caneta, com o desenho `dx` unidades de grade à direita, para o polo seguinte de um
    /// dispositivo multipolar.
    pub(super) fn shifted(&self, dx: f32) -> Self {
        Self { shift: self.shift + dx, ..*self }
    }

    fn moved(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (x + self.shift, y)
    }

    fn place(&self, view: &View, point: (f32, f32)) -> Pos2 {
        let (x, y) = self.moved(point);
        let turned = match self.rotation {
            Rotation::R0 => vec2(x, y),
            Rotation::R90 => vec2(-y, x),
            Rotation::R180 => vec2(-x, -y),
            Rotation::R270 => vec2(y, -x),
        };
        view.to_screen(self.at + turned)
    }

    /// Inclui os pontos na medida, com a folga de meio traço.
    fn reach(bounds: &Cell<SymbolBounds>, points: &[(f32, f32)], margin: f32) {
        let mut reached = bounds.get();
        for point in points {
            reached.include(*point, margin);
        }
        bounds.set(reached);
    }

    pub(super) fn line(&self, points: &[(f32, f32)]) {
        match self.sink {
            Sink::Paint { painter, view } => {
                let points = points.iter().map(|at| self.place(view, *at)).collect();
                painter.line(points, self.stroke);
            }
            Sink::Measure(bounds) => {
                let moved: Vec<_> = points.iter().map(|at| self.moved(*at)).collect();
                Self::reach(bounds, &moved, self.width / 2.0);
            }
        }
    }

    pub(super) fn thick(&self, points: &[(f32, f32)]) {
        let stroke = Stroke::new(self.stroke.width * THICK_LINE_FACTOR, self.stroke.color);
        Self { stroke, width: self.width * THICK_LINE_FACTOR, ..*self }.line(points);
    }

    pub(super) fn dashed(&self, from: (f32, f32), to: (f32, f32)) {
        match self.sink {
            Sink::Paint { painter, view } => {
                let dash = (view.scale() * DASH_LENGTH).max(2.0);
                let path = [self.place(view, from), self.place(view, to)];
                painter.extend(Shape::dashed_line(&path, self.stroke, dash, dash));
            }
            Sink::Measure(bounds) => {
                Self::reach(bounds, &[self.moved(from), self.moved(to)], self.width / 2.0);
            }
        }
    }

    pub(super) fn fill(&self, corners: &[(f32, f32)], color: Color32) {
        match self.sink {
            Sink::Paint { painter, view } => {
                let corners = corners.iter().map(|at| self.place(view, *at)).collect();
                painter.add(Shape::convex_polygon(corners, color, Stroke::NONE));
            }
            Sink::Measure(bounds) => {
                let moved: Vec<_> = corners.iter().map(|at| self.moved(*at)).collect();
                Self::reach(bounds, &moved, 0.0);
            }
        }
    }

    pub(super) fn circle(&self, center: (f32, f32), radius: f32) {
        match self.sink {
            Sink::Paint { painter, view } => {
                let center = self.place(view, center);
                painter.circle_stroke(center, radius * view.scale(), self.stroke);
            }
            Sink::Measure(bounds) => {
                Self::reach(bounds, &[self.moved(center)], radius + self.width / 2.0);
            }
        }
    }

    pub(super) fn circle_filled(&self, center: (f32, f32), radius: f32, color: Color32) {
        match self.sink {
            Sink::Paint { painter, view } => {
                painter.circle_filled(self.place(view, center), radius * view.scale(), color);
            }
            Sink::Measure(bounds) => Self::reach(bounds, &[self.moved(center)], radius),
        }
    }
}
