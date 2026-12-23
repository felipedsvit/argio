//! Cores e formas dos dois temas, no padrão visual do Windows 11: superfícies em cinza neutro,
//! controles com cantos pequenos, cor de destaque azul e aba selecionada com barra. As cores das
//! superfícies e do texto foram escolhidas para passar no contraste pedido pelo PRD.

use eframe::egui::{Color32, Context, CornerRadius, Margin, Stroke, Theme, Ui, Visuals};

/// Raio dos cantos dos controles, das janelas e das tabelas. O Windows 11 usa 4 px; 2 px deixa
/// o desenho mais quadrado, como na referência.
pub const RADIUS: u8 = 2;

/// Espessura da barra que marca a aba selecionada.
pub const TAB_BAR: f32 = 2.0;

/// Cor de destaque de cada tema.
fn accent(theme: Theme) -> Color32 {
    match theme {
        Theme::Dark => Color32::from_rgb(76, 194, 255),
        Theme::Light => Color32::from_rgb(0, 103, 192),
    }
}

/// Ajusta as cores e as formas. Precisa vir antes do primeiro quadro.
pub fn apply(context: &Context) {
    for theme in [Theme::Dark, Theme::Light] {
        context.style_mut_of(theme, |style| {
            let visuals = &mut style.visuals;
            let radius = CornerRadius::same(RADIUS);
            visuals.window_corner_radius = radius;
            visuals.menu_corner_radius = radius;
            for widget in [
                &mut visuals.widgets.noninteractive,
                &mut visuals.widgets.inactive,
                &mut visuals.widgets.hovered,
                &mut visuals.widgets.active,
                &mut visuals.widgets.open,
            ] {
                widget.corner_radius = radius;
            }
            // Abaixo de 0,18 o texto da aba selecionada deixa de passar no contraste do claro.
            let tint = if theme == Theme::Light { 0.08 } else { 0.18 };
            visuals.selection.bg_fill = accent(theme).gamma_multiply(tint);
            // Tabela de propriedades: as linhas usam a cor de borda, que já passa de 3:1.
            let (border, header) = if theme == Theme::Light {
                (Color32::from_rgb(138, 138, 138), Color32::from_rgb(243, 243, 243))
            } else {
                (Color32::from_rgb(133, 133, 133), Color32::from_rgb(55, 55, 55))
            };
            table_style(visuals, Stroke::new(1.0, border), header);
            visuals.selection.stroke = Stroke::new(1.0, accent(theme));
            visuals.hyperlink_color = accent(theme);
            if theme == Theme::Light {
                visuals.panel_fill = Color32::from_rgb(243, 243, 243);
                visuals.window_fill = Color32::from_rgb(255, 255, 255);
                visuals.faint_bg_color = Color32::from_rgb(251, 251, 251);
                visuals.extreme_bg_color = Color32::from_rgb(255, 255, 255);
                visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(251, 251, 251);
                visuals.widgets.inactive.bg_fill = Color32::from_rgb(251, 251, 251);
                // Bordas com 3:1 de contraste sobre o fundo, como pede o PRD para componentes.
                let border = Stroke::new(1.0, Color32::from_rgb(138, 138, 138));
                visuals.widgets.inactive.bg_stroke = border;
                visuals.window_stroke = border;
                visuals.widgets.noninteractive.bg_stroke = border;
                visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(246, 246, 246);
                visuals.widgets.hovered.bg_fill = Color32::from_rgb(246, 246, 246);
                visuals.widgets.active.weak_bg_fill = Color32::from_rgb(232, 232, 232);
                visuals.widgets.active.bg_fill = Color32::from_rgb(232, 232, 232);
                visuals.weak_text_color = Some(Color32::from_rgb(95, 95, 95));
                visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(27, 27, 27);
                visuals.error_fg_color = Color32::from_rgb(196, 43, 28);
            } else {
                visuals.panel_fill = Color32::from_rgb(32, 32, 32);
                visuals.window_fill = Color32::from_rgb(43, 43, 43);
                visuals.faint_bg_color = Color32::from_rgb(43, 43, 43);
                visuals.extreme_bg_color = Color32::from_rgb(28, 28, 28);
                visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(55, 55, 55);
                visuals.widgets.inactive.bg_fill = Color32::from_rgb(55, 55, 55);
                // Bordas com 3:1 de contraste sobre o fundo, como pede o PRD para componentes.
                visuals.widgets.inactive.bg_stroke =
                    Stroke::new(1.0, Color32::from_rgb(133, 133, 133));
                visuals.window_stroke = Stroke::new(1.0, Color32::from_rgb(122, 122, 122));
                visuals.widgets.noninteractive.bg_stroke = visuals.window_stroke;
                visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(61, 61, 61);
                visuals.widgets.hovered.bg_fill = Color32::from_rgb(61, 61, 61);
                visuals.widgets.active.weak_bg_fill = Color32::from_rgb(44, 44, 44);
                visuals.widgets.active.bg_fill = Color32::from_rgb(44, 44, 44);
                let text = Color32::from_rgb(197, 197, 197);
                visuals.weak_text_color = Some(text);
                visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(255, 255, 255);
                visuals.error_fg_color = Color32::from_rgb(255, 99, 97);
            }
        });
    }
}

/// Estilo das tabelas (`TableStyle` do egui). As linhas são desenhadas por `window::property_row`.
fn table_style(visuals: &mut Visuals, border: Stroke, header: Color32) {
    let table = &mut visuals.table;
    table.striped = false;
    table.header_fill = header;
    table.outer_stroke = border;
    table.corner_radius = CornerRadius::same(RADIUS);
    table.header_stroke = border;
    table.row_stroke = border;
    table.column_stroke = border;
    table.cell_margin = Margin::symmetric(4, 2);
}

/// Desenha a barra de destaque sob uma aba selecionada, como no Windows 11.
pub fn tab_bar(ui: &Ui, area: eframe::egui::Rect) {
    let bar = eframe::egui::Rect::from_min_max(
        eframe::egui::pos2(area.left() + 6.0, area.bottom() - TAB_BAR),
        eframe::egui::pos2(area.right() - 6.0, area.bottom()),
    );
    ui.painter().rect_filled(bar, CornerRadius::same(1), accent(ui.ctx().theme()));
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
