//! Cores de componente e de condutor. Cada lista segue a ordem do catálogo, e a cor nunca é a única
//! diferença: a sigla do texto vai junto.

use argio_app::model::CONDUCTORS;
use eframe::egui::Color32;

/// Preenchimento de um sinalizador aceso: vermelho, verde e âmbar, na ordem do catálogo.
const LAMPS: [[Color32; 2]; 3] = [
    [Color32::from_rgb(170, 30, 30), Color32::from_rgb(255, 110, 110)],
    [Color32::from_rgb(20, 120, 50), Color32::from_rgb(90, 210, 120)],
    [Color32::from_rgb(150, 95, 0), Color32::from_rgb(255, 190, 40)],
];

/// Traço de cada condutor, na ordem de `CONDUCTORS`: o escuro e o claro de cada tema.
const CONDUCTOR_LINES: [[Color32; 2]; 5] = [
    [Color32::from_rgb(205, 140, 95), Color32::from_rgb(130, 65, 15)],
    [Color32::from_rgb(90, 160, 255), Color32::from_rgb(0, 80, 200)],
    [Color32::from_rgb(60, 200, 90), Color32::from_rgb(0, 120, 40)],
    [Color32::from_rgb(255, 100, 100), Color32::from_rgb(190, 0, 0)],
    [Color32::from_rgb(150, 150, 255), Color32::from_rgb(60, 40, 170)],
];

fn pick(pair: [Color32; 2], dark: bool) -> Color32 {
    pair[usize::from(!dark)]
}

/// Preenchimento de uma carga ligada que tem a cor de posição `index` na lista do tipo.
pub fn lamp(index: usize, dark: bool) -> Option<Color32> {
    LAMPS.get(index).map(|pair| pick(*pair, dark))
}

/// Traço do condutor de posição `index` em `CONDUCTORS`.
pub fn conductor(index: usize, dark: bool) -> Option<Color32> {
    CONDUCTOR_LINES.get(index).map(|pair| pick(*pair, dark))
}

/// Posição de um condutor em `CONDUCTORS`.
pub fn conductor_index(key: &str) -> Option<usize> {
    CONDUCTORS.iter().position(|known| *known == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use argio_app::model::definitions;

    /// Cada cor do catálogo tem preenchimento, e cada condutor tem traço.
    #[test]
    fn every_color_and_conductor_should_have_a_tint() {
        assert_eq!(CONDUCTOR_LINES.len(), CONDUCTORS.len());
        for definition in definitions() {
            assert!(definition.role.colors().len() <= LAMPS.len(), "{}", definition.key);
        }
    }
}
