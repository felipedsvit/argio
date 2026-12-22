//! Ícones desenhados dos comandos da faixa. O `egui` não tem símbolos gráficos suficientes, então
//! cada ícone é um traço ou uma forma pintada. O texto ao lado continua sendo o que se lê e se
//! anuncia, e o ícone é só uma ajuda visual.

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use std::f32::consts::PI;

/// Um comando da faixa. Cada variante tem um desenho em [`paint`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Rotate,
    Remove,
    Reroute,
    Arrange,
    Wire,
    Junction,
    Catalog,
    ShowAll,
    Advance,
    Properties,
}

/// Pinta o ícone centrado em `area`, na cor dada.
pub fn paint(painter: &Painter, glyph: Glyph, area: Rect, color: Color32) {
    let at = area.center();
    let pen = Stroke::new(1.3, color);
    let line = |points: &[(f32, f32)]| {
        Shape::line(points.iter().map(|&(x, y)| at + vec2(x, y)).collect(), pen)
    };
    let closed = |points: &[(f32, f32)]| {
        Shape::closed_line(points.iter().map(|&(x, y)| at + vec2(x, y)).collect(), pen)
    };
    let dot = |x: f32, y: f32, radius: f32| {
        painter.circle_filled(at + vec2(x, y), radius, color);
    };
    match glyph {
        Glyph::Rotate => {
            let arc = arc(at, 5.5, -0.6, 4.4);
            let end = arc[arc.len() - 1];
            let before = arc[arc.len() - 3];
            painter.add(Shape::line(arc.clone(), pen));
            // Ponta da seta no fim do arco, apontando para o sentido do giro.
            let head = (end - before).normalized();
            let side = vec2(-head.y, head.x);
            painter.add(Shape::line(
                vec![end - head * 3.0 + side * 2.5, end, end - head * 3.0 - side * 2.5],
                pen,
            ));
        }
        Glyph::Remove => {
            painter.add(line(&[(-4.5, -4.5), (4.5, 4.5)]));
            painter.add(line(&[(4.5, -4.5), (-4.5, 4.5)]));
        }
        Glyph::Reroute => {
            painter.add(line(&[(-6.0, -4.0), (0.0, -4.0), (0.0, 4.0), (6.0, 4.0)]));
            dot(-6.0, -4.0, 1.6);
            dot(6.0, 4.0, 1.6);
        }
        Glyph::Arrange => {
            for (x, y) in [(-3.0, -3.0), (3.0, -3.0), (-3.0, 3.0), (3.0, 3.0)] {
                painter.add(closed(&[
                    (x - 2.5, y - 2.5),
                    (x + 2.5, y - 2.5),
                    (x + 2.5, y + 2.5),
                    (x - 2.5, y + 2.5),
                ]));
            }
        }
        Glyph::Wire => {
            painter.add(line(&[(-6.0, -5.0), (-6.0, 0.0), (6.0, 0.0), (6.0, 5.0)]));
            dot(-6.0, -5.0, 1.6);
            dot(6.0, 5.0, 1.6);
        }
        Glyph::Junction => dot(0.0, 0.0, 3.2),
        Glyph::Catalog => {
            for (x, y) in [(-3.5, -3.5), (3.5, -3.5), (-3.5, 3.5), (3.5, 3.5)] {
                painter.add(closed(&[
                    (x - 2.5, y - 2.5),
                    (x + 2.5, y - 2.5),
                    (x + 2.5, y + 2.5),
                    (x - 2.5, y + 2.5),
                ]));
            }
        }
        Glyph::ShowAll => {
            let eye: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let t = i as f32 / 24.0 * 2.0 * PI;
                    at + vec2(6.5 * t.cos(), 4.0 * t.sin())
                })
                .collect();
            painter.add(Shape::closed_line(eye, pen));
            dot(0.0, 0.0, 1.8);
        }
        Glyph::Advance => {
            painter.add(Shape::convex_polygon(
                vec![at + vec2(-5.0, -5.0), at + vec2(2.5, 0.0), at + vec2(-5.0, 5.0)],
                color,
                Stroke::NONE,
            ));
            painter.add(line(&[(5.0, -5.0), (5.0, 5.0)]));
        }
        Glyph::Properties => {
            for y in [-4.5, 0.0, 4.5] {
                painter.add(closed(&[
                    (-6.0, y - 1.5),
                    (-3.0, y - 1.5),
                    (-3.0, y + 1.5),
                    (-6.0, y + 1.5),
                ]));
                painter.add(line(&[(-1.0, y), (6.0, y)]));
            }
        }
    }
}

/// Pontos de um arco de `from` a `to`, em radianos, com centro em `at`.
fn arc(at: Pos2, radius: f32, from: f32, to: f32) -> Vec<Pos2> {
    const STEPS: u16 = 20;
    (0..=STEPS)
        .map(|step| {
            let t = from + (to - from) * f32::from(step) / f32::from(STEPS);
            pos2(at.x + radius * t.cos(), at.y + radius * t.sin())
        })
        .collect()
}
