use crate::TitleBlock;
use crate::{
    Change, Component, ComponentId, DomainError, Endpoint, Junction, JunctionId, Replace, Wire,
    WireId,
};
use std::collections::{BTreeMap, BTreeSet};

/// Quantidade máxima de componentes.
pub const MAX_COMPONENTS: usize = 5_000;
/// Quantidade máxima de junções.
pub const MAX_JUNCTIONS: usize = 10_000;
/// Quantidade máxima de fios.
pub const MAX_WIRES: usize = 20_000;
/// Quantidade máxima de vértices intermediários em um fio.
pub const MAX_POINTS_PER_WIRE: usize = 256;
/// Quantidade máxima de vértices intermediários no documento.
pub const MAX_POINTS: usize = 100_000;

/// Raiz do agregado: componentes, junções e fios, ordenados por identificador.
///
/// Todo `Document` respeita os limites do formato e não tem referências pendentes. A única
/// alteração possível é [`Document::apply`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Document {
    components: BTreeMap<ComponentId, Component>,
    junctions: BTreeMap<JunctionId, Junction>,
    wires: BTreeMap<WireId, Wire>,
    title: TitleBlock,
}

impl Document {
    /// Constrói um documento. Uma referência pode preceder seu alvo.
    ///
    /// # Errors
    ///
    /// Identificador repetido, referência inexistente ou limite excedido.
    pub fn new(
        components: impl IntoIterator<Item = (ComponentId, Component)>,
        junctions: impl IntoIterator<Item = (JunctionId, Junction)>,
        wires: impl IntoIterator<Item = (WireId, Wire)>,
    ) -> Result<Self, DomainError> {
        let document = Self {
            components: index(components, DomainError::DuplicateComponent)?,
            junctions: index(junctions, DomainError::DuplicateJunction)?,
            wires: index(wires, DomainError::DuplicateWire)?,
            title: TitleBlock::default(),
        };
        document.verify()?;
        Ok(document)
    }

    /// Componentes, em ordem de identificador.
    #[must_use]
    pub fn components(&self) -> &BTreeMap<ComponentId, Component> {
        &self.components
    }

    /// Junções, em ordem de identificador.
    #[must_use]
    pub fn junctions(&self) -> &BTreeMap<JunctionId, Junction> {
        &self.junctions
    }

    /// Fios, em ordem de identificador.
    #[must_use]
    pub fn wires(&self) -> &BTreeMap<WireId, Wire> {
        &self.wires
    }

    /// O mesmo documento com o carimbo dado.
    #[must_use]
    pub fn with_title_block(self, title: TitleBlock) -> Self {
        Self { title, ..self }
    }

    /// O carimbo da folha.
    #[must_use]
    pub fn title_block(&self) -> &TitleBlock {
        &self.title
    }

    /// Aplica uma mudança inteira. Em caso de erro, o documento permanece como estava.
    ///
    /// # Errors
    ///
    /// Valor anterior diferente do atual, entidade citada duas vezes, referência inexistente no
    /// resultado ou limite excedido.
    pub fn apply(&mut self, change: &Change) -> Result<(), DomainError> {
        expect(&self.components, &change.components)?;
        expect(&self.junctions, &change.junctions)?;
        expect(&self.wires, &change.wires)?;
        if change.title.as_ref().is_some_and(|(before, _)| *before != self.title) {
            return Err(DomainError::StaleChange);
        }
        self.write(change);
        self.verify().inspect_err(|_| self.write(&change.clone().inverse()))
    }

    fn write(&mut self, change: &Change) {
        write(&mut self.components, &change.components);
        write(&mut self.junctions, &change.junctions);
        write(&mut self.wires, &change.wires);
        if let Some((_, after)) = &change.title {
            self.title.clone_from(after);
        }
    }

    fn verify(&self) -> Result<(), DomainError> {
        limit("components", self.components.len(), MAX_COMPONENTS)?;
        limit("junctions", self.junctions.len(), MAX_JUNCTIONS)?;
        limit("wires", self.wires.len(), MAX_WIRES)?;
        let mut points = 0;
        for wire in self.wires.values() {
            limit("points per wire", wire.points.len(), MAX_POINTS_PER_WIRE)?;
            points += wire.points.len();
            for end in wire.ends() {
                match end {
                    Endpoint::Terminal(id, _) => self.require_component(id)?,
                    Endpoint::Junction(id) => {
                        if !self.junctions.contains_key(id) {
                            return Err(DomainError::UnknownJunction(id.clone()));
                        }
                    }
                }
            }
        }
        limit("points", points, MAX_POINTS)?;
        self.components
            .values()
            .filter_map(|c| c.coil.as_ref())
            .try_for_each(|coil| self.require_component(coil))
    }

    fn require_component(&self, id: &ComponentId) -> Result<(), DomainError> {
        if self.components.contains_key(id) {
            Ok(())
        } else {
            Err(DomainError::UnknownComponent(id.clone()))
        }
    }
}

fn index<K: Ord + Clone, V>(
    items: impl IntoIterator<Item = (K, V)>,
    duplicate: fn(K) -> DomainError,
) -> Result<BTreeMap<K, V>, DomainError> {
    let mut map = BTreeMap::new();
    for (id, value) in items {
        if map.insert(id.clone(), value).is_some() {
            return Err(duplicate(id));
        }
    }
    Ok(map)
}

fn limit(what: &'static str, count: usize, max: usize) -> Result<(), DomainError> {
    if count > max { Err(DomainError::LimitExceeded { what, max }) } else { Ok(()) }
}

fn expect<K: Ord, V: PartialEq>(
    map: &BTreeMap<K, V>,
    items: &[Replace<K, V>],
) -> Result<(), DomainError> {
    let mut seen = BTreeSet::new();
    for item in items {
        if !seen.insert(&item.id) {
            return Err(DomainError::RepeatedEntity);
        }
        if map.get(&item.id) != item.before.as_ref() {
            return Err(DomainError::StaleChange);
        }
    }
    Ok(())
}

fn write<K: Ord + Clone, V: Clone>(map: &mut BTreeMap<K, V>, items: &[Replace<K, V>]) {
    for item in items {
        match &item.after {
            Some(value) => {
                map.insert(item.id.clone(), value.clone());
            }
            None => {
                map.remove(&item.id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Point, Rotation};

    fn cid(text: &str) -> ComponentId {
        text.try_into().unwrap()
    }

    fn component(label: &str, coil: Option<&str>) -> Component {
        Component {
            kind: "any".into(),
            label: label.try_into().unwrap(),
            at: Point::new(0, 0).unwrap(),
            rotation: Rotation::R0,
            coil: coil.map(cid),
            color: None,
            delays: None,
            display: Default::default(),
            numbers: std::collections::BTreeMap::new(),
        }
    }

    fn wire(from: &str, to: &str, points: usize) -> Wire {
        let end = |id: &str| Endpoint::Terminal(cid(id), "1".try_into().unwrap());
        Wire {
            from: end(from),
            to: end(to),
            points: vec![Point::new(0, 0).unwrap(); points],
            conductor: None,
        }
    }

    fn sample() -> Document {
        Document::new(
            [(cid("a"), component("A", None)), (cid("b"), component("B", Some("a")))],
            [],
            [("w".try_into().unwrap(), wire("a", "b", 1))],
        )
        .unwrap()
    }

    fn edit(id: &str, before: Option<Component>, after: Option<Component>) -> Change {
        let components = vec![Replace { id: cid(id), before, after }];
        Change { components, ..Change::default() }
    }

    #[test]
    fn new_should_refuse_duplicates_and_missing_targets() {
        let twice = [(cid("a"), component("A", None)), (cid("a"), component("B", None))];
        assert_eq!(Document::new(twice, [], []), Err(DomainError::DuplicateComponent(cid("a"))));
        let orphan = [(cid("b"), component("B", Some("a")))];
        assert_eq!(Document::new(orphan, [], []), Err(DomainError::UnknownComponent(cid("a"))));
    }

    #[test]
    fn inverse_should_restore_the_original_document() {
        let original = sample();
        let mut document = original.clone();
        let change = edit("a", Some(component("A", None)), Some(component("Z", None)));
        document.apply(&change).unwrap();
        assert_ne!(document, original);
        document.apply(&change.inverse()).unwrap();
        assert_eq!(document, original);
    }

    #[test]
    fn refused_change_should_leave_the_document_intact() {
        let original = sample();
        let mut document = original.clone();
        let refused = [
            (edit("a", Some(component("A", None)), None), DomainError::UnknownComponent(cid("a"))),
            (edit("a", None, None), DomainError::StaleChange),
        ];
        for (change, error) in refused {
            assert_eq!(document.apply(&change), Err(error));
            assert_eq!(document, original);
        }
    }

    #[test]
    fn change_touching_an_entity_twice_should_be_refused() {
        let mut document = sample();
        let mut change = edit("a", Some(component("A", None)), Some(component("Y", None)));
        change
            .components
            .extend(edit("a", Some(component("A", None)), Some(component("Z", None))).components);
        assert_eq!(document.apply(&change), Err(DomainError::RepeatedEntity));
        assert_eq!(document, sample());
    }

    #[test]
    fn limits_should_be_inclusive() {
        let pair = || [(cid("a"), component("A", None)), (cid("b"), component("B", None))];
        let wires = |count: usize, points: usize| {
            (0..count).map(move |i| {
                (WireId::try_from(format!("w{i}").as_str()).unwrap(), wire("a", "b", points))
            })
        };
        assert!(Document::new(pair(), [], wires(MAX_WIRES, 5)).is_ok());
        for (count, points, what) in [
            (MAX_WIRES + 1, 0, "wires"),
            (1, MAX_POINTS_PER_WIRE + 1, "points per wire"),
            (MAX_WIRES, 6, "points"),
        ] {
            let error = Document::new(pair(), [], wires(count, points)).unwrap_err();
            assert!(
                matches!(error, DomainError::LimitExceeded { what: w, .. } if w == what),
                "{error}"
            );
        }
    }
}
