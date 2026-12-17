//! Cores dos dois temas. As do `egui` ficam abaixo do contraste pedido pelo PRD em alguns textos e
//! no foco do tema claro.

use eframe::egui::{Color32, Context, Theme};

/// Ajusta as cores. Precisa vir antes do primeiro quadro.
pub fn apply(context: &Context) {
    for theme in [Theme::Dark, Theme::Light] {
        context.style_mut_of(theme, |style| {
            style.visuals.weak_text_color = Some(style.visuals.text_color());
            if theme == Theme::Light {
                style.visuals.hyperlink_color = Color32::from_rgb(0, 78, 155);
                style.visuals.error_fg_color = Color32::from_rgb(200, 0, 0);
            }
        });
    }
}
