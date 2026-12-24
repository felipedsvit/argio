//! Limites dos símbolos, medidos pela própria caneta que os desenha. Assim a área sensível
//! acompanha o desenho sem uma tabela à parte.

use super::dimensions::{BODY_HALF_HEIGHT, BODY_HALF_WIDTH};
use super::pen::Pen;
use super::shape;
use super::state::State;
use argio_app::model::{Component, Rotation, definitions};
use eframe::egui::Color32;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Retângulo em unidades de grade, em torno do centro do componente.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SymbolBounds {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl SymbolBounds {
    /// Sem nenhum ponto.
    const EMPTY: Self = Self {
        min_x: f32::INFINITY,
        min_y: f32::INFINITY,
        max_x: f32::NEG_INFINITY,
        max_y: f32::NEG_INFINITY,
    };

    /// Amplia para conter o ponto, com uma folga em volta.
    pub(super) fn include(&mut self, (x, y): (f32, f32), margin: f32) {
        self.min_x = self.min_x.min(x - margin);
        self.min_y = self.min_y.min(y - margin);
        self.max_x = self.max_x.max(x + margin);
        self.max_y = self.max_y.max(y + margin);
    }

    /// O mesmo retângulo, com o componente girado como na caneta.
    #[must_use]
    pub fn turned(self, rotation: Rotation) -> Self {
        let Self { min_x, min_y, max_x, max_y } = self;
        match rotation {
            Rotation::R0 => self,
            Rotation::R90 => Self { min_x: -max_y, min_y: min_x, max_x: -min_y, max_y: max_x },
            Rotation::R180 => Self { min_x: -max_x, min_y: -max_y, max_x: -min_x, max_y: -min_y },
            Rotation::R270 => Self { min_x: min_y, min_y: -max_x, max_x: max_y, max_y: -min_x },
        }
    }
}

/// Tudo o que o símbolo de um tipo pode ocupar, em qualquer estado, sem rotação.
pub fn bounds(kind: &str) -> Option<SymbolBounds> {
    static MEASURED: OnceLock<BTreeMap<&'static str, SymbolBounds>> = OnceLock::new();
    let measured = MEASURED.get_or_init(|| {
        let measure = |definition| {
            let reached = Cell::new(SymbolBounds::EMPTY);
            for state in State::every() {
                shape(&Pen::measure(&reached), definition, state, Color32::TRANSPARENT);
            }
            reached.get()
        };
        definitions().iter().map(|definition| (definition.key, measure(definition))).collect()
    });
    measured.get(kind).copied()
}

/// Área sensível, sem rotação. Na largura, cobre o desenho e o acionamento, com um mínimo. Na
/// altura, para antes dos terminais, que continuam o fio e têm área própria.
pub fn sensitive(component: &Component) -> SymbolBounds {
    let mut drawn = bounds(component.kind.as_str());
    // As marcas de atraso só existem na bobina que tem atraso.
    if let (Some(drawn), Some(delays)) = (&mut drawn, component.delays) {
        let reached = Cell::new(*drawn);
        super::coils::delays(&Pen::measure(&reached), delays.on_ms() > 0, delays.off_ms() > 0);
        *drawn = reached.get();
    }
    SymbolBounds {
        min_x: drawn.map_or(-BODY_HALF_WIDTH, |drawn| drawn.min_x.min(-BODY_HALF_WIDTH)),
        min_y: -BODY_HALF_HEIGHT,
        max_x: drawn.map_or(BODY_HALF_WIDTH, |drawn| drawn.max_x.max(BODY_HALF_WIDTH)),
        max_y: BODY_HALF_HEIGHT,
    }
}
