//! A caneta dos símbolos. Recebe pontos em unidades de grade, com o símbolo na vertical, e os gira
//! e leva à tela. A mesma caneta mede: em vez de desenhar, guarda os limites do que seria desenhado.

use super::bounds::SymbolBounds;
use super::dimensions::{DASH_LENGTH, LINE_WIDTH, THICK_LINE_FACTOR, THICK_LINE_MAX_PX, line_px};
use crate::view::View;
use argio_app::model::Rotation;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Shape, Stroke, Vec2, vec2};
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
    /// As pontas de cada traço, para os testes conferirem com os terminais.
    #[cfg(test)]
    Trace(&'a std::cell::RefCell<Vec<(f32, f32)>>),
}

/// Menor letra que ainda se lê, em pontos. Abaixo disso o texto não é desenhado.
const SMALLEST_TEXT: f32 = 5.0;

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
        let stroke = Stroke::new(line_px(view.scale()), color);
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

    /// Uma caneta que só guarda as pontas dos traços.
    #[cfg(test)]
    pub(super) fn trace(ends: &'a std::cell::RefCell<Vec<(f32, f32)>>) -> Self {
        Self {
            sink: Sink::Trace(ends),
            at: Vec2::ZERO,
            rotation: Rotation::R0,
            shift: 0.0,
            stroke: Stroke::new(1.0, Color32::TRANSPARENT),
            width: LINE_WIDTH,
        }
    }

    /// Se o componente está deitado, com os terminais dos lados.
    pub(super) fn is_sideways(&self) -> bool {
        matches!(self.rotation, Rotation::R90 | Rotation::R270)
    }

    /// A mesma caneta sem a rotação do componente, para o que precisa ficar de pé no centro do
    /// símbolo, como a letra de um motor e a marca embaixo dela.
    pub(super) fn upright(&self) -> Self {
        Self { rotation: Rotation::R0, ..*self }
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
            #[cfg(test)]
            Sink::Trace(ends) => {
                let both = points.first().into_iter().chain(points.last());
                ends.borrow_mut().extend(both.map(|at| self.moved(*at)));
            }
        }
    }

    pub(super) fn thick(&self, points: &[(f32, f32)]) {
        let width = (self.stroke.width * THICK_LINE_FACTOR).min(THICK_LINE_MAX_PX);
        let stroke = Stroke::new(width, self.stroke.color);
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
            #[cfg(test)]
            Sink::Trace(ends) => ends.borrow_mut().extend([self.moved(from), self.moved(to)]),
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
            #[cfg(test)]
            Sink::Trace(_) => {}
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
            #[cfg(test)]
            Sink::Trace(_) => {}
        }
    }

    pub(super) fn circle_filled(&self, center: (f32, f32), radius: f32, color: Color32) {
        match self.sink {
            Sink::Paint { painter, view } => {
                painter.circle_filled(self.place(view, center), radius * view.scale(), color);
            }
            Sink::Measure(bounds) => Self::reach(bounds, &[self.moved(center)], radius),
            #[cfg(test)]
            Sink::Trace(_) => {}
        }
    }

    /// Preenche com a cor do traço.
    pub(super) fn solid(&self, corners: &[(f32, f32)]) {
        self.fill(corners, self.stroke.color);
    }

    /// Um arco de círculo de `from` a `to` graus. Zero aponta para a direita, e 90, para baixo.
    pub(super) fn arc(&self, (cx, cy): (f32, f32), radius: f32, from: f32, to: f32) {
        let points: Vec<_> = (0..=12u8)
            .map(|step| {
                let angle = (from + (to - from) * f32::from(step) / 12.0).to_radians();
                (radius.mul_add(angle.cos(), cx), radius.mul_add(angle.sin(), cy))
            })
            .collect();
        self.line(&points);
    }

    /// Uma seta de `from` a `to`, com a ponta em `to`.
    pub(super) fn arrow(&self, from: (f32, f32), to: (f32, f32)) {
        const HEAD: f32 = 0.3;
        self.line(&[from, to]);
        let back = (from.1 - to.1).atan2(from.0 - to.0);
        let side = |turn: f32| {
            let angle = back + turn;
            (HEAD.mul_add(angle.cos(), to.0), HEAD.mul_add(angle.sin(), to.1))
        };
        self.line(&[side(-0.5), to, side(0.5)]);
    }

    /// Uma letra ou sigla centrada em `center`, com `size` unidades de grade de altura. Fica de pé
    /// em qualquer rotação. Só entram nomes de terminal e siglas da norma, que não se traduzem.
    pub(super) fn text(&self, center: (f32, f32), text: &str, size: f32) {
        match self.sink {
            Sink::Paint { painter, view } => {
                let height = size * view.scale();
                if height >= SMALLEST_TEXT {
                    let font = FontId::proportional(height);
                    let at = self.place(view, center);
                    painter.text(at, Align2::CENTER_CENTER, text, font, self.stroke.color);
                }
            }
            Sink::Measure(bounds) => {
                let letters = f32::from(u8::try_from(text.chars().count()).unwrap_or(u8::MAX));
                Self::reach(bounds, &[self.moved(center)], size * letters.mul_add(0.3, 0.1));
            }
            #[cfg(test)]
            Sink::Trace(_) => {}
        }
    }
}
