//! O desenho inteiro para a folha impressa: as mesmas formas da tela, sem grade, seleção nem marcas
//! de edição, no tema claro (ADR-036).

use super::{Canvas, Palette};
use crate::i18n::Texts;
use crate::view::{self, View};
use argio_app::model::Document;
use eframe::egui::{Color32, Context, RawInput, Rect, Shape, Vec2};

/// Pontos por unidade de grade. É grande para que nenhum texto suma por falta de espaço, e o PDF
/// reduz tudo junto.
pub const UNIT: f32 = 24.0;

impl Canvas {
    /// As formas do desenho e a área que elas ocupam. `None` se não houver o que mostrar.
    ///
    /// Valem as escolhas da pessoa: camadas ocultas ficam de fora, e os números e valores aparecem
    /// se estiverem ligados.
    pub fn sheet(&self, document: &Document, texts: Texts) -> Option<(Vec<Shape>, Rect)> {
        let bounds = view::bounds(document)?.expand(4.0);
        let area = Rect::from_min_size(eframe::egui::Pos2::ZERO, bounds.size() * UNIT);
        let mut view = View::default();
        view.set_area(area);
        view.show_box(bounds, UNIT);
        let canvas = Self {
            view,
            layers: self.layers.clone(),
            numbers: self.numbers,
            show_values: self.show_values,
            technical: true,
            ..Self::default()
        };
        let black = Color32::BLACK;
        let palette = Palette {
            line: black,
            weak: Color32::from_gray(70),
            grid: Color32::TRANSPARENT,
            grid_major: Color32::TRANSPARENT,
            accent: black,
            problem: black,
            active: black,
            dark: false,
        };
        // Um contexto à parte: as formas não vão para a tela, e só ele sabe medir os textos.
        let input = RawInput { screen_rect: Some(area), ..RawInput::default() };
        let mut output = Context::default().run_ui(input, |ui| {
            let painter = ui.painter().with_clip_rect(Rect::EVERYTHING);
            canvas.paint_wires(&painter, &palette, document, texts);
            canvas.paint_components(&painter, &palette, document, None, texts);
        });
        // Os textos vão para o PDF como letras, e não como imagem.
        output.textures_delta.clear();
        let shapes: Vec<_> = output.shapes.into_iter().map(|clipped| clipped.shape).collect();
        let drawn = shapes.iter().map(Shape::visual_bounding_rect).filter(|area| area.is_finite());
        let drawn = drawn.reduce(Rect::union)?;
        Some((shapes, drawn.expand2(Vec2::splat(1.0))))
    }
}
