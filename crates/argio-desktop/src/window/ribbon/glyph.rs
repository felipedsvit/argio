//! Ícones da faixa e da barra rápida. São os ícones Fluent (Microsoft, licença MIT, ver
//! `assets/icons/LICENSE.txt`), convertidos em máscaras de transparência de 48 × 48 pixels. O tema
//! só os tinge, então funcionam nos dois temas. O texto ao lado continua sendo o nome que se lê e
//! se anuncia.

use eframe::egui::{
    Color32, ColorImage, Context, Id, Rect, TextureHandle, TextureOptions, Ui, pos2,
};

/// Lado de cada máscara, em pixels.
const SIDE: usize = 48;

/// Um ícone. Cada variante aponta para um arquivo de `assets/icons`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    Play,
    Stop,
    New,
    Open,
    Save,
    Undo,
    Redo,
}

impl Glyph {
    /// A máscara de transparência, `SIDE` × `SIDE` bytes por linha.
    fn mask(self) -> &'static [u8] {
        match self {
            Self::Rotate => include_bytes!("../../../assets/icons/arrow_rotate_clockwise.a"),
            Self::Remove => include_bytes!("../../../assets/icons/delete.a"),
            Self::Reroute => include_bytes!("../../../assets/icons/arrow_routing.a"),
            Self::Arrange => include_bytes!("../../../assets/icons/grid.a"),
            Self::Wire => include_bytes!("../../../assets/icons/branch.a"),
            Self::Junction => include_bytes!("../../../assets/icons/record.a"),
            Self::Catalog => include_bytes!("../../../assets/icons/library.a"),
            Self::ShowAll => include_bytes!("../../../assets/icons/eye.a"),
            Self::Advance => include_bytes!("../../../assets/icons/next.a"),
            Self::Properties => include_bytes!("../../../assets/icons/panel_right.a"),
            Self::Play => include_bytes!("../../../assets/icons/play.a"),
            Self::Stop => include_bytes!("../../../assets/icons/stop.a"),
            Self::New => include_bytes!("../../../assets/icons/add.a"),
            Self::Open => include_bytes!("../../../assets/icons/folder_open.a"),
            Self::Save => include_bytes!("../../../assets/icons/save.a"),
            Self::Undo => include_bytes!("../../../assets/icons/arrow_undo.a"),
            Self::Redo => include_bytes!("../../../assets/icons/arrow_redo.a"),
        }
    }
}

/// Pinta o ícone dentro de `area`, na cor dada. A textura é criada uma vez por ícone.
pub fn paint(ui: &Ui, glyph: Glyph, area: Rect, color: Color32) {
    let texture = texture(ui.ctx(), glyph);
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture.id(), area, whole, color);
}

fn texture(context: &Context, glyph: Glyph) -> TextureHandle {
    let id = Id::unique(glyph);
    if let Some(handle) = context.data(|data| data.get_temp::<TextureHandle>(id)) {
        return handle;
    }
    let mask = glyph.mask();
    let rgba: Vec<u8> = mask.iter().flat_map(|&alpha| [255, 255, 255, alpha]).collect();
    let image = ColorImage::from_rgba_unmultiplied([SIDE, SIDE], &rgba);
    let handle = context.load_texture(format!("{glyph:?}"), image, TextureOptions::LINEAR);
    context.data_mut(|data| data.insert_temp(id, handle.clone()));
    handle
}
