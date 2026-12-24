use super::bounds::{SymbolBounds, bounds};
use super::contacts::{contact_tip, link_x};
use super::dimensions::{
    BODY_HALF_WIDTH, CONTACT_Y, DETECTOR_RADIUS, LINE_WIDTH, TERMINAL_Y, THICK_LINE_FACTOR,
    THICK_LINE_MAX_PX, line_px,
};
use super::pen::Pen;
use super::state::State;
use super::{ValidationStatus, metadata, sensitive, shape};
use argio_app::model::{
    Component, ContactState, Label, Point, Rotation, TypeKey, definitions, terminals,
};
use eframe::egui::Color32;
use std::cell::RefCell;

fn sample(key: &str, rotation: Rotation) -> Component {
    let label = Label::try_from("X").unwrap();
    Component {
        kind: TypeKey::from(key),
        label,
        at: Point::default(),
        rotation,
        coil: None,
        color: None,
        delays: None,
        display: Default::default(),
        numbers: std::collections::BTreeMap::new(),
    }
}

/// Todo terminal fica sobre o desenho, e dois terminais nunca ficam no mesmo ponto.
#[test]
fn every_terminal_should_be_on_the_drawing() {
    for definition in definitions() {
        let drawn = bounds(definition.key).unwrap();
        let found: Vec<_> = terminals(&sample(definition.key, Rotation::R0)).collect();
        for (name, (x, y)) in &found {
            #[expect(clippy::cast_precision_loss, reason = "o deslocamento do catálogo é pequeno")]
            let (x, y) = (*x as f32, *y as f32);
            let inside = (drawn.min_x..=drawn.max_x).contains(&x)
                && (drawn.min_y..=drawn.max_y).contains(&y);
            assert!(inside, "{}.{name}: {drawn:?}", definition.key);
        }
        let mut places: Vec<_> = found.iter().map(|(_, at)| *at).collect();
        places.sort_unstable();
        places.dedup();
        assert_eq!(places.len(), found.len(), "{}", definition.key);
    }
}

/// Cada terminal do catálogo tem um traço que acaba exatamente nele, em qualquer estado, e nenhum
/// traço que chega à altura dos terminais acaba fora de um. É o que alinha o fio ao símbolo.
#[test]
fn every_lead_should_end_on_a_terminal() {
    for definition in definitions() {
        #[expect(clippy::cast_precision_loss, reason = "o deslocamento do catálogo é pequeno")]
        let places: Vec<_> = terminals(&sample(definition.key, Rotation::R0))
            .map(|(name, (x, y))| (name, (x as f32, y as f32)))
            .collect();
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1e-4;
        for state in State::every() {
            let ends = RefCell::new(Vec::new());
            shape(&Pen::trace(&ends), definition, state, Color32::TRANSPARENT);
            let ends = ends.into_inner();
            for (name, place) in &places {
                assert!(ends.iter().any(|end| near(*end, *place)), "{}.{name}", definition.key);
            }
            for end in ends.iter().filter(|(_, y)| (y.abs() - TERMINAL_Y).abs() < 1e-4) {
                let found = places.iter().any(|(_, place)| near(*end, *place));
                assert!(found, "{}: ponta solta em {end:?}", definition.key);
            }
        }
    }
}

/// O tracejado do acionamento termina sobre a lâmina, em qualquer posição.
#[test]
fn actuator_link_should_touch_the_blade() {
    for rest in [ContactState::Open, ContactState::Closed] {
        for closed in [false, true] {
            let tip = contact_tip(rest, closed);
            let link = link_x(tip);
            // O ponto (link, 0) está na reta entre o pivô (0, CONTACT_Y) e a ponta.
            let cross = tip.0.mul_add(0.0 - CONTACT_Y, -((tip.1 - CONTACT_Y) * link));
            assert!(cross.abs() < 1e-5, "{rest:?} {closed}: {link}");
            assert!(link >= tip.0.min(0.0) && link <= tip.0.max(0.0), "{rest:?} {closed}");
        }
    }
}

#[test]
fn every_type_should_have_symbol_metadata() {
    for definition in definitions() {
        let found = metadata(&TypeKey::from(definition.key));
        assert!(found.is_some(), "{}", definition.key);
    }
    assert_eq!(metadata(&TypeKey::from("tipo.inexistente")), None);
}

/// Só um símbolo com referência anterior pode estar em revisão, e nenhum foi conferido ainda.
#[test]
fn validation_should_follow_the_references() {
    for definition in definitions() {
        let Some(found) = metadata(&TypeKey::from(definition.key)) else { continue };
        let expected = if found.legacy_reference.is_some() {
            ValidationStatus::UnderReview
        } else {
            ValidationStatus::Draft
        };
        assert_eq!(found.validation, expected, "{}", definition.key);
        assert_eq!(found.iec_reference, None, "{}", definition.key);
    }
}

/// A área sensível cobre tudo o que o símbolo desenha na largura, em qualquer estado.
#[test]
fn sensitive_area_should_cover_the_drawing() {
    for definition in definitions() {
        let drawn = bounds(definition.key).unwrap();
        assert!(drawn.min_x.is_finite() && drawn.max_x.is_finite(), "{}", definition.key);
        let area = sensitive(&sample(definition.key, Rotation::R0));
        assert!(area.min_x <= drawn.min_x && area.max_x >= drawn.max_x, "{}", definition.key);
        assert!(area.min_x <= -BODY_HALF_WIDTH && area.max_x >= BODY_HALF_WIDTH);
    }
}

#[test]
fn line_width_should_grow_with_zoom_within_limits() {
    // Cabos e símbolos usam esta função. Abaixo e acima dos limites, a espessura para de mudar.
    assert!((line_px(18.0) - 18.0 * LINE_WIDTH).abs() < 1e-4);
    assert_eq!(line_px(1.0), 1.0);
    assert_eq!(line_px(100.0), 4.0);
    // A lâmina grossa, no zoom máximo, fica no teto e não cresce sem limite.
    let thick = (THICK_LINE_FACTOR * line_px(100.0)).min(THICK_LINE_MAX_PX);
    assert_eq!(thick, THICK_LINE_MAX_PX);
}

/// A medida vem do desenho: o detector vai até a ponta esquerda do losango.
#[test]
fn measured_bounds_should_follow_the_drawing() {
    let drawn = bounds("detector.pressure.no").unwrap();
    let corner = super::dimensions::ACTUATOR_X - 2.0 * DETECTOR_RADIUS;
    assert!((drawn.min_x - (corner - LINE_WIDTH / 2.0)).abs() < 1e-4, "{drawn:?}");
    // A lâmpada acesa ganha raios dos dois lados.
    let lamp = bounds("lamp.pilot").unwrap();
    assert!(lamp.max_x > 1.5 && lamp.min_x < -1.5, "{lamp:?}");
}

/// Girar os limites dá o mesmo que girar cada ponto, como faz o catálogo com os terminais.
#[test]
fn turned_bounds_should_follow_the_rotation() {
    let local = SymbolBounds { min_x: -3.0, min_y: -1.0, max_x: 2.0, max_y: 4.0 };
    let corners = [(-3, -1), (2, -1), (2, 4), (-3, 4)];
    for rotation in [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270] {
        let turned = local.turned(rotation);
        for corner in corners {
            let (x, y) = rotation.apply(corner);
            #[expect(clippy::cast_precision_loss, reason = "coordenadas pequenas")]
            let (x, y) = (x as f32, y as f32);
            assert!(turned.min_x <= x && x <= turned.max_x, "{rotation:?} {corner:?}");
            assert!(turned.min_y <= y && y <= turned.max_y, "{rotation:?} {corner:?}");
        }
        assert!(
            ((turned.max_x - turned.min_x) * (turned.max_y - turned.min_y) - 25.0).abs() < 1e-4
        );
    }
}
