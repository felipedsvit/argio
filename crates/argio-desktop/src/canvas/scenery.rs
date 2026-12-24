//! O que cerca o desenho: a bússola, os eixos e a mira do ponteiro. Fica atrás dos símbolos.

use super::Canvas;
use crate::i18n::Texts;
use crate::theme::{RADIUS, skin};
use argio_app::model::Document;
use eframe::egui::{
    Align2, Color32, FontId, Id, Painter, Pos2, Rect, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, vec2,
};

/// Espaço da bússola, no canto de cima à direita.
const COMPASS: Vec2 = vec2(148.0, 168.0);
/// Menor área em que a bússola e os eixos não tomam o lugar do desenho.
const ROOM: Vec2 = vec2(520.0, 320.0);

impl Canvas {
    pub(super) fn scenery(&mut self, ui: &Ui, document: &Document, texts: Texts) {
        let area = self.view.area();
        if area.width() < ROOM.x || area.height() < ROOM.y {
            return;
        }
        let painter = ui.painter_at(area);
        axes(&painter, area, skin(ui.visuals()).text, texts);
        let place = Rect::from_min_size(area.right_top() - vec2(COMPASS.x, 0.0), COMPASS);
        // O cubo recebe cliques: não pode ficar sobre algo que a pessoa queira pegar.
        let (from, to) = (self.view.to_drawing(place.min), self.view.to_drawing(place.max));
        let corner = Rect::from_min_max(from.to_pos2(), to.to_pos2());
        if !crate::view::touches(document, corner) && self.compass(ui, &painter, place, texts) {
            self.fit();
        }
    }

    /// Devolve se o cubo foi clicado.
    fn compass(&self, ui: &Ui, painter: &Painter, place: Rect, texts: Texts) -> bool {
        let skin = skin(ui.visuals());
        let center = place.min + vec2(74.0, 78.0);
        painter.circle_stroke(center, 38.0, Stroke::new(6.0, skin.ring));
        for (text, side) in [
            (texts.north(), Vec2::UP),
            (texts.south(), Vec2::DOWN),
            (texts.east(), Vec2::RIGHT),
            (texts.west(), Vec2::LEFT),
        ] {
            let at = center + side * 46.0;
            painter.circle_filled(at, 9.0, skin.viewport);
            painter.text(at, Align2::CENTER_CENTER, text, FontId::proportional(13.0), skin.dim);
        }
        // Sem foco: pelo teclado, o mesmo comando está no menu e na barra de estado.
        let cube = Rect::from_center_size(center, vec2(48.0, 36.0));
        let response = ui.interact(cube, Id::unique("bussola"), Sense::CLICK);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, texts.view_top_fit()));
        painter.rect_filled(cube, RADIUS, if response.hovered() { skin.hover } else { skin.panel });
        let font = FontId::proportional(11.5);
        painter.text(center, Align2::CENTER_CENTER, texts.view_top(), font, skin.text);
        let system = Rect::from_center_size(center + vec2(0.0, 70.0), vec2(48.0, 18.0));
        painter.rect_filled(system, 3, skin.panel);
        let font = FontId::proportional(11.0);
        painter.text(system.center(), Align2::CENTER_CENTER, texts.world_axes(), font, skin.text);
        response.on_hover_text(texts.view_top_fit()).clicked()
    }
}

/// Os eixos da grade: `x` cresce para a direita e `y`, para baixo, como nas coordenadas mostradas.
fn axes(painter: &Painter, area: Rect, color: Color32, texts: Texts) {
    let origin = area.left_bottom() + vec2(28.0, -98.0);
    let stroke = Stroke::new(1.2, color);
    for (side, name) in [(Vec2::RIGHT, texts.axis_x()), (Vec2::DOWN, texts.axis_y())] {
        painter.line_segment([origin, origin + side * 52.0], stroke);
        let at = origin + side * 64.0;
        painter.text(at, Align2::CENTER_CENTER, name, FontId::proportional(14.0), color);
    }
    let corner = Rect::from_center_size(origin, Vec2::splat(9.0));
    painter.rect_stroke(corner, 0, stroke, StrokeKind::Middle);
}

/// A mira do ponteiro: dois traços e um quadrado, sem tapar o ponto exato.
pub(super) fn crosshair(painter: &Painter, at: Pos2, color: Color32) {
    let stroke = Stroke::new(1.0, color);
    for side in [Vec2::UP, Vec2::DOWN, Vec2::LEFT, Vec2::RIGHT] {
        painter.line_segment([at + side * 4.0, at + side * 28.0], stroke);
    }
    painter.rect_stroke(
        Rect::from_center_size(at, Vec2::splat(8.0)),
        0,
        stroke,
        StrokeKind::Middle,
    );
}
