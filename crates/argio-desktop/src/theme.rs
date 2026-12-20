//! Cores dos dois temas. As do `egui` ficam abaixo do contraste pedido pelo PRD em alguns textos e
//! no foco do tema claro.

use eframe::egui::{Color32, Context, Theme};

/// Ajusta as cores. Precisa vir antes do primeiro quadro.
pub fn apply(context: &Context) {
    for theme in [Theme::Dark, Theme::Light] {
        context.style_mut_of(theme, |style| {
            style.visuals.weak_text_color = Some(style.visuals.text_color());
            if theme == Theme::Light {
                style.visuals.panel_fill = Color32::from_rgb(231, 238, 246);
                style.visuals.window_fill = Color32::from_rgb(244, 248, 252);
                style.visuals.extreme_bg_color = Color32::from_rgb(248, 250, 254);
                style.visuals.hyperlink_color = Color32::from_rgb(0, 78, 155);
                style.visuals.error_fg_color = Color32::from_rgb(200, 0, 0);
            } else {
                let text = Color32::from_rgb(180, 191, 204);
                style.visuals.weak_text_color = Some(text);
                style.visuals.widgets.noninteractive.fg_stroke.color = text;
                style.visuals.error_fg_color = Color32::from_rgb(255, 95, 95);
                style.visuals.panel_fill = Color32::from_rgb(40, 51, 65);
                style.visuals.window_fill = Color32::from_rgb(34, 44, 58);
                style.visuals.extreme_bg_color = Color32::from_rgb(22, 30, 40);
            }
        });
    }
}

/// Carrega a opção local de tema.
pub fn choose(context: &Context, theme: Option<&str>) {
    use eframe::egui::ThemePreference;
    let preference = match theme {
        Some("light") => ThemePreference::Light,
        Some("system") => ThemePreference::System,
        _ => ThemePreference::Dark,
    };
    context.set_theme(preference);
}
