//! Contraste do que aparece na tela, nos dois temas (PRD, "Teclado e acessibilidade").

use super::languages::tour;
use super::*;
use crate::i18n::Language;
use eframe::egui::epaint::ColorMode;
use eframe::egui::{Color32, Rect, Stroke, Theme, vec2};
use std::collections::BTreeSet;

/// Um fundo já pintado.
struct Fill {
    area: Rect,
    round: bool,
    color: Color32,
}

/// O que foi pintado, na ordem, com o fundo que havia embaixo de cada coisa.
#[derive(Default)]
struct Paint {
    fills: Vec<Fill>,
    /// Descrição, contraste e lugar.
    texts: Vec<(String, f32, Rect)>,
    lines: Vec<(String, f32, Rect)>,
}

impl Paint {
    fn of(screen: &Screen) -> Self {
        let mut paint = Self::default();
        for clipped in &screen.harness.output().shapes {
            paint.add(&clipped.shape, clipped.clip_rect);
        }
        paint
    }

    fn below(&self, at: Pos2) -> Color32 {
        let mut color = Color32::BLACK;
        for Fill { area, round, color: fill } in &self.fills {
            let radius = area.width() / 2.0;
            if area.contains(at) && (!round || area.center().distance(at) <= radius) {
                color = color.blend(*fill);
            }
        }
        color
    }

    fn fill(&mut self, area: Rect, round: bool, color: Color32) {
        if color != Color32::TRANSPARENT {
            self.fills.push(Fill { area, round, color });
        }
    }

    fn line(&mut self, what: &str, stroke: Color32, width: f32, area: Rect, at: Pos2) {
        if width > 0.0 && stroke != Color32::TRANSPARENT {
            let below = self.below(at);
            let found = contrast(below.blend(stroke), below);
            self.lines.push((format!("{what} {stroke:?} em {below:?} {area:?}"), found, area));
        }
    }

    fn add(&mut self, shape: &Shape, clip: Rect) {
        if let Shape::Vec(shapes) = shape {
            shapes.iter().for_each(|shape| self.add(shape, clip));
        } else if let Shape::Rect(frame) = shape {
            self.fill(frame.rect.intersect(clip), false, frame.fill);
            let Stroke { color, width } = frame.stroke;
            // Dos dois lados: o comando em foco tem fundo próprio.
            for at in [frame.rect.left_center(), frame.rect.left_center() - vec2(3.0, 0.0)] {
                self.line("moldura", color, width, frame.rect, at);
            }
        } else if let Shape::Circle(circle) = shape {
            let area = Rect::from_center_size(circle.center, Vec2::splat(circle.radius * 2.0));
            self.fill(area.intersect(clip), true, circle.fill);
            let edge = circle.center + vec2(circle.radius + 1.0, 0.0);
            self.line("círculo", circle.stroke.color, circle.stroke.width, area, edge);
        } else if let Shape::Text(text) = shape {
            let area = text.visual_bounding_rect();
            if text.galley.text().trim().is_empty() || !clip.contains(area.center()) {
                return;
            }
            let below = self.below(area.center());
            for section in &text.galley.job.sections {
                let color = match section.format.color {
                    Color32::PLACEHOLDER => text.fallback_color,
                    color => color,
                };
                let color = text.override_text_color.unwrap_or(color);
                let color = color.gamma_multiply(text.opacity_factor);
                let found = contrast(below.blend(color), below);
                let what = format!("“{}” {color:?} em {below:?}", text.galley.text());
                self.texts.push((what, found, area));
            }
        } else if let Shape::Path(path) = shape
            && let ColorMode::Solid(color) = path.stroke.color
        {
            // Os fios e os símbolos são linhas de vários pontos.
            for pair in path.points.windows(2) {
                let area = Rect::from_two_pos(pair[0], pair[1]);
                // No meio do trecho, longe das bolinhas dos terminais.
                self.line("fio", color, path.stroke.width, area, pair[0].lerp(pair[1], 0.5));
            }
        } else if let Shape::LineSegment { points, stroke } = shape {
            let area = Rect::from_two_pos(points[0], points[1]);
            self.line("traço", stroke.color, stroke.width, area, points[0]);
        }
    }
}

/// Razão de contraste da WCAG 2.2.
fn contrast(one: Color32, other: Color32) -> f32 {
    let luminance = |color: Color32| {
        let [r, g, b] = [color.r(), color.g(), color.b()].map(|channel| {
            let channel = f32::from(channel) / 255.0;
            if channel <= 0.04045 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

#[test]
fn contrast_should_follow_the_definition() {
    assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
    assert!((contrast(Color32::from_gray(119), Color32::WHITE) - 4.48).abs() < 0.01);
}

/// Lugares ocupados por comandos desativados, que a WCAG dispensa.
fn disabled(screen: &Screen) -> Vec<Rect> {
    screen.harness.ctx.viewport(|viewport| {
        let widgets = viewport.prev_pass.widgets.layers().flat_map(|(_, widgets)| widgets);
        widgets.filter(|widget| !widget.enabled).map(|widget| widget.rect).collect()
    })
}

#[test]
fn texts_and_symbols_should_have_enough_contrast_in_both_themes() {
    let mut low = BTreeSet::new();
    for theme in [Theme::Dark, Theme::Light] {
        tour(Language::Portuguese, vec2(1100.0, 720.0), 1.0, |screen, place| {
            screen.harness.ctx.set_theme(theme);
            screen.harness.run();
            let paint = Paint::of(screen);
            let disabled = disabled(screen);
            let mut texts = paint.texts;
            texts.retain(|(_, _, area)| !disabled.iter().any(|off| off.contains(area.center())));
            assert!(texts.len() > 10, "{place}");
            for (what, found, _) in texts {
                if found < 4.5 {
                    low.insert(format!("{theme:?} {place}: {what}: {found:.2}"));
                }
            }
            // A grade é só um apoio: o lugar do cursor também aparece nele mesmo. A borda de um
            // diálogo também, porque o fundo escurece atrás dele.
            let border = screen.harness.ctx.style_of(theme).visuals.window_stroke.color;
            let border = format!("moldura {border:?}");
            let canvas = screen.harness.state().canvas().area();
            for (what, found, area) in paint.lines {
                let grid = area.width() >= canvas.width() || area.height() >= canvas.height();
                // A logo é uma marca, com o nome do programa ao lado.
                let logo = what.starts_with(&format!("fio {:?}", crate::icons::LOGO_EDGE));
                let exempt = grid || logo || what.starts_with(&border);
                if canvas.contains_rect(area) && !exempt && found < 3.0 {
                    low.insert(format!("{theme:?} {place}: {what}: {found:.2}"));
                }
            }
        });
    }
    assert!(low.is_empty(), "{low:#?}");
}

/// CA-58, parte da janela: as cores dos sinalizadores acesos e dos condutores, e as siglas que as
/// acompanham, têm contraste nos dois temas.
#[test]
fn ca_58_colors_and_marks_should_have_enough_contrast_in_both_themes() {
    for theme in [Theme::Dark, Theme::Light] {
        for running in [false, true] {
            let mut screen = colored();
            screen.harness.ctx.set_theme(theme);
            if running {
                screen.press("Simular");
            }
            screen.harness.run();
            let paint = Paint::of(&screen);
            let canvas = screen.harness.state().canvas().area();
            let texts = screen.harness.state().texts();
            let marks = ["phase", "plus", "minus"].map(|kind| texts.conductor_mark(kind));
            let seen =
                paint.texts.iter().filter(|(what, ..)| marks.iter().any(|m| what.contains(m)));
            assert!(seen.count() >= 2, "{theme:?} {running}: as siglas dos fios não aparecem");
            for (what, found, area) in &paint.texts {
                if canvas.contains_rect(*area) {
                    assert!(*found >= 4.5, "{theme:?} {running}: {what}: {found:.2}");
                }
            }
            let mut lines = 0;
            for (what, found, area) in &paint.lines {
                let grid = area.width() >= canvas.width() || area.height() >= canvas.height();
                if canvas.contains_rect(*area) && !grid {
                    lines += 1;
                    assert!(*found >= 3.0, "{theme:?} {running}: {what}: {found:.2}");
                }
            }
            assert!(lines > 0, "{theme:?} {running}");
            // Os fios com tipo aparecem na cor do tipo.
            for kind in ["plus", "minus"] {
                let index = crate::tint::conductor_index(kind).unwrap();
                let tint = crate::tint::conductor(index, theme == Theme::Dark).unwrap();
                let wanted = format!("{tint:?}");
                let drawn = paint.lines.iter().any(|(what, ..)| what.contains(&wanted));
                assert!(drawn, "{theme:?} {running}: {kind}");
            }
        }
    }
}

/// O foco aparece contra o fundo de cada painel, e o desenho, o terminal e o cursor se distinguem
/// dele do mesmo jeito.
#[test]
fn focus_should_have_enough_contrast_in_both_themes() {
    for theme in [Theme::Dark, Theme::Light] {
        let mut screen = Screen::seal();
        screen.harness.ctx.set_theme(theme);
        screen.key(Modifiers::NONE, Key::Tab);
        screen.key(Modifiers::NONE, Key::Tab);
        screen.key(Modifiers::NONE, Key::C);
        let mut seen = 0;
        for _ in 0..6 {
            let accent = crate::canvas::accent(&screen.harness.ctx.style_of(theme).visuals);
            let wanted = format!("{accent:?}");
            let lines = Paint::of(&screen).lines;
            let marks: Vec<_> = lines.iter().filter(|(what, ..)| what.contains(&wanted)).collect();
            assert!(!marks.is_empty(), "{theme:?}");
            for (what, found, _) in &marks {
                assert!(*found >= 3.0, "{theme:?}: {what}: {found:.2}");
            }
            seen = seen.max(marks.len());
            screen.key(Modifiers::NONE, Key::F6);
        }
        // Moldura do desenho, terminal em foco e os quatro braços do cursor.
        assert!(seen >= 6, "{theme:?}: {seen}");
    }
}
