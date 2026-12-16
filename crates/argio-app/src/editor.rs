//! Operações de edição. Cada uma lê o documento e planeja um [`Change`], sem aplicá-lo.

use argio_domain::{Change, Component, ComponentId, Document, Endpoint, JunctionId, Replace, Wire};
use std::collections::BTreeMap;

/// Planeja a remoção de um componente e de tudo o que depende dele.
///
/// Inclui os fios incidentes, as junções que ficariam sem fios e os vínculos dos contatos que ele
/// comanda. Devolve `None` se o componente não existir.
#[must_use]
pub fn remove_component(document: &Document, id: &ComponentId) -> Option<Change> {
    let removed = document.components().get(id)?;
    let mut change = Change::default();
    change.components.push(Replace { id: id.clone(), before: Some(removed.clone()), after: None });
    for (other, component) in document.components() {
        if other != id && component.coil.as_ref() == Some(id) {
            change.components.push(Replace {
                id: other.clone(),
                before: Some(component.clone()),
                after: Some(Component { coil: None, ..component.clone() }),
            });
        }
    }
    let touches = |wire: &Wire| {
        wire.ends().into_iter().any(|end| matches!(end, Endpoint::Terminal(c, _) if c == id))
    };
    // Para cada junção que perde fios, indica se algum outro fio permanece nela.
    let mut keeps_wire: BTreeMap<&JunctionId, bool> = BTreeMap::new();
    for (wire_id, wire) in document.wires().iter().filter(|(_, w)| touches(w)) {
        change.wires.push(Replace { id: wire_id.clone(), before: Some(wire.clone()), after: None });
        keeps_wire.extend(junctions(wire).map(|j| (j, false)));
    }
    for wire in document.wires().values().filter(|w| !touches(w)) {
        for junction in junctions(wire) {
            keeps_wire.entry(junction).and_modify(|keeps| *keeps = true);
        }
    }
    for (junction, _) in keeps_wire.into_iter().filter(|(_, keeps)| !keeps) {
        change.junctions.push(Replace {
            id: junction.clone(),
            before: document.junctions().get(junction).copied(),
            after: None,
        });
    }
    Some(change)
}

fn junctions(wire: &Wire) -> impl Iterator<Item = &JunctionId> {
    wire.ends().into_iter().filter_map(|end| match end {
        Endpoint::Junction(id) => Some(id),
        Endpoint::Terminal(..) => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use argio_domain::{Junction, Point, Rotation};

    fn cid(text: &str) -> ComponentId {
        text.try_into().unwrap()
    }

    /// `a` liga-se a `b` pela junção `shared` e tem um fio só seu até a junção `own`.
    fn document() -> Document {
        let at = Point::new(0, 0).unwrap();
        let component = |id: &str| {
            let label = id.try_into().unwrap();
            let component =
                Component { kind: "any".into(), label, at, rotation: Rotation::R0, coil: None };
            (cid(id), component)
        };
        let wire = |id: &str, component: &str, junction: &str| {
            let from = Endpoint::Terminal(cid(component), "1".try_into().unwrap());
            let to = Endpoint::Junction(junction.try_into().unwrap());
            (id.try_into().unwrap(), Wire { from, to, points: vec![] })
        };
        let junction = |id: &str| (id.try_into().unwrap(), Junction { at });
        Document::new(
            [component("a"), component("b")],
            [junction("own"), junction("shared"), junction("unrelated")],
            [wire("w1", "a", "own"), wire("w2", "a", "shared"), wire("w3", "b", "shared")],
        )
        .unwrap()
    }

    #[test]
    fn removing_should_take_only_the_junctions_left_without_wires() {
        let mut edited = document();
        let change = remove_component(&edited, &cid("a")).unwrap();
        edited.apply(&change).unwrap();
        let left: Vec<_> = edited.junctions().keys().map(JunctionId::as_str).collect();
        assert_eq!(left, ["shared", "unrelated"]);
        assert_eq!(edited.wires().len(), 1);
        edited.apply(&change.inverse()).unwrap();
        assert_eq!(edited, document());
    }

    #[test]
    fn removing_an_unknown_component_should_plan_nothing() {
        assert_eq!(remove_component(&document(), &cid("z")), None);
    }
}
