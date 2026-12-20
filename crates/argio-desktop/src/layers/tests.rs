use super::*;
use argio_app::model::{Choice, Endpoint, Point, Rotation};

fn component(color: Option<&str>) -> Component {
    Component {
        kind: "lamp.pilot".into(),
        label: "H1".try_into().unwrap(),
        at: Point::new(0, 0).unwrap(),
        rotation: Rotation::R0,
        coil: None,
        color: color.map(|color| Choice::try_from(color).unwrap()),
        delays: None,
        display: Default::default(),
        numbers: std::collections::BTreeMap::new(),
    }
}

fn wire(conductor: Option<&str>) -> Wire {
    let end = |id: &str| Endpoint::Terminal(id.try_into().unwrap(), "1".try_into().unwrap());
    Wire {
        from: end("a"),
        to: end("b"),
        points: vec![],
        conductor: conductor.map(|conductor| Choice::try_from(conductor).unwrap()),
    }
}

#[test]
fn every_conductor_and_color_of_the_catalog_should_be_a_layer() {
    let all = Layers::all();
    for conductor in CONDUCTORS {
        assert!(all.contains(&Layer::Conductor(conductor)), "{conductor}");
    }
    for definition in definitions() {
        for color in definition.role.colors() {
            assert!(all.contains(&Layer::Color(color)), "{color}");
        }
    }
    assert_eq!(all.len(), all.iter().collect::<BTreeSet<_>>().len(), "camada repetida");
}

#[test]
fn hiding_should_hit_only_the_wires_and_components_of_the_layer() {
    let mut layers = Layers::default();
    assert!(!layers.hides_wire(&wire(Some("phase"))));
    layers.toggle(Layer::Conductor("phase"));
    assert!(layers.hides_wire(&wire(Some("phase"))));
    assert!(!layers.hides_wire(&wire(Some("neutral"))));
    // Um fio comum e um componente sem cor escolhida nunca têm camada.
    assert!(!layers.hides_wire(&wire(None)));
    assert!(!layers.hides_component(&component(None)));
    layers.toggle(Layer::Color("red"));
    assert!(layers.hides_component(&component(Some("red"))));
    assert!(!layers.hides_component(&component(Some("green"))));
    assert_eq!(layers.count(), 2);
    layers.toggle(Layer::Color("red"));
    layers.show_all();
    assert_eq!(layers, Layers::default());
}
