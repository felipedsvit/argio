//! Cores, medidas e formas dos dois temas: um programa de CAD industrial, com barras em
//! azul-carvão, painéis em cinza-azulado e realce em ciano. As cores do texto e dos controles foram
//! escolhidas para passar no contraste pedido pelo PRD.

use eframe::egui::{
    Color32, Context, CornerRadius, Frame, Margin, Stroke, Theme, ThemePreference, Visuals,
};

/// Raio dos cantos dos controles, das janelas e das tabelas.
pub const RADIUS: u8 = 2;

/// Alturas das barras e dos painéis fixos, em pontos.
pub const TITLE_HEIGHT: f32 = 32.0;
pub const RIBBON_TAB_HEIGHT: f32 = 24.0;
pub const DOCUMENTS_HEIGHT: f32 = 28.0;

/// As cores de um tema.
pub struct Skin {
    /// Barra de título, menus e barra de estado.
    pub title: Color32,
    /// Atrás das abas de documento.
    pub background: Color32,
    pub panel: Color32,
    /// Fundo recuado, como o das abas que não estão selecionadas.
    pub sunken: Color32,
    pub viewport: Color32,
    pub grid_minor: Color32,
    pub grid_major: Color32,
    /// Divisória discreta, que não é a única marca de nada.
    pub border: Color32,
    /// Contorno de campo, com 3:1 de contraste sobre o painel.
    pub outline: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub hover: Color32,
    /// Fundo do que está ligado ou selecionado.
    pub active: Color32,
    pub accent: Color32,
    /// O anel da bússola.
    pub ring: Color32,
    pub field: Color32,
    pub error: Color32,
}

const DARK: Skin = Skin {
    title: Color32::from_rgb(30, 35, 45),
    background: Color32::from_rgb(34, 40, 49),
    panel: Color32::from_rgb(58, 66, 81),
    sunken: Color32::from_rgb(44, 51, 63),
    viewport: Color32::from_rgb(33, 40, 49),
    grid_minor: Color32::from_rgb(41, 49, 60),
    grid_major: Color32::from_rgb(52, 61, 74),
    border: Color32::from_rgb(75, 84, 100),
    outline: Color32::from_rgb(140, 150, 167),
    text: Color32::from_rgb(225, 229, 236),
    dim: Color32::from_rgb(178, 186, 198),
    hover: Color32::from_rgb(72, 84, 104),
    active: Color32::from_rgb(52, 98, 148),
    accent: Color32::from_rgb(40, 205, 235),
    ring: Color32::from_rgb(118, 126, 140),
    field: Color32::from_rgb(24, 28, 36),
    error: Color32::from_rgb(255, 140, 130),
};

const LIGHT: Skin = Skin {
    title: Color32::from_rgb(214, 220, 229),
    background: Color32::from_rgb(204, 211, 221),
    panel: Color32::from_rgb(238, 241, 245),
    sunken: Color32::from_rgb(226, 230, 237),
    viewport: Color32::from_rgb(252, 253, 254),
    grid_minor: Color32::from_rgb(237, 240, 244),
    grid_major: Color32::from_rgb(218, 223, 230),
    border: Color32::from_rgb(188, 196, 207),
    outline: Color32::from_rgb(120, 128, 141),
    text: Color32::from_rgb(25, 29, 36),
    dim: Color32::from_rgb(76, 84, 96),
    hover: Color32::from_rgb(203, 214, 229),
    active: Color32::from_rgb(171, 204, 238),
    accent: Color32::from_rgb(0, 92, 175),
    ring: Color32::from_rgb(128, 136, 148),
    field: Color32::from_rgb(255, 255, 255),
    error: Color32::from_rgb(180, 30, 20),
};

/// O console é claro nos dois temas, como na referência.
pub const CONSOLE: Color32 = Color32::from_rgb(200, 202, 206);
pub const CONSOLE_INPUT: Color32 = Color32::from_rgb(245, 246, 248);
pub const CONSOLE_TEXT: Color32 = Color32::from_rgb(25, 28, 34);
pub const CONSOLE_DIM: Color32 = Color32::from_rgb(78, 84, 94);
pub const CONSOLE_FOCUS: Color32 = Color32::from_rgb(0, 78, 150);

/// As cores do tema em uso.
pub fn skin(visuals: &Visuals) -> &'static Skin {
    if visuals.dark_mode { &DARK } else { &LIGHT }
}

/// Um painel sem borda, só com o fundo.
pub fn frame(fill: Color32, margin: i8) -> Frame {
    Frame::new().fill(fill).inner_margin(Margin::same(margin))
}

/// Ajusta as cores e as formas. Precisa vir antes do primeiro quadro.
pub fn apply(context: &Context) {
    for theme in [Theme::Dark, Theme::Light] {
        context.style_mut_of(theme, |style| dress(&mut style.visuals));
    }
}

fn dress(visuals: &mut Visuals) {
    let skin = skin(visuals);
    let radius = CornerRadius::same(RADIUS);
    visuals.window_corner_radius = radius;
    visuals.menu_corner_radius = radius;
    visuals.panel_fill = skin.panel;
    visuals.window_fill = skin.sunken;
    visuals.window_stroke = Stroke::new(1.0, skin.outline);
    visuals.faint_bg_color = skin.sunken;
    visuals.extreme_bg_color = skin.field;
    visuals.weak_text_color = Some(skin.dim);
    visuals.hyperlink_color = skin.accent;
    visuals.error_fg_color = skin.error;
    visuals.selection.bg_fill = skin.active;
    visuals.selection.stroke = Stroke::new(1.0, skin.text);
    let widgets = &mut visuals.widgets;
    for (widget, fill) in [
        (&mut widgets.noninteractive, skin.panel),
        (&mut widgets.inactive, skin.sunken),
        (&mut widgets.hovered, skin.hover),
        (&mut widgets.active, skin.active),
        (&mut widgets.open, skin.hover),
    ] {
        widget.corner_radius = radius;
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.fg_stroke.color = skin.text;
        widget.bg_stroke = Stroke::new(1.0, skin.outline);
    }
    table_style(visuals, Stroke::new(1.0, skin.border), skin.sunken);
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

/// Carrega a opção local de tema.
pub fn choose(context: &Context, theme: Option<&str>) {
    let preference = match theme {
        Some("light") => ThemePreference::Light,
        Some("system") => ThemePreference::System,
        _ => ThemePreference::Dark,
    };
    context.set_theme(preference);
}
