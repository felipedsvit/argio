//! Rascunho de uma edição: guarda as diferenças em relação ao documento, sem copiá-lo.
//!
//! Uma entidade alterada mais de uma vez aparece uma única vez no [`Change`] final.

use super::route::{Xy, reroute, simplify, split};
use super::{Anchor, EditError, Selection};
use argio_catalog::{CatalogError, correspondence, find, terminals};
use argio_domain::{
    Change, Choice, Component, ComponentId, Delays, Designation, Document, DomainError, Endpoint,
    Junction, JunctionId, Label, Point, Replace, TerminalKey, TitleBlock, TypeKey, Wire, WireId,
};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// Uma coleção do documento com as alterações do rascunho por cima.
pub(super) struct Layer<'a, K, V> {
    base: &'a BTreeMap<K, V>,
    changed: BTreeMap<K, Option<V>>,
}

impl<'a, K: Ord + Clone, V: Clone + PartialEq> Layer<'a, K, V> {
    fn new(base: &'a BTreeMap<K, V>) -> Self {
        Self { base, changed: BTreeMap::new() }
    }

    pub(super) fn get(&self, id: &K) -> Option<&V> {
        match self.changed.get(id) {
            Some(changed) => changed.as_ref(),
            None => self.base.get(id),
        }
    }

    pub(super) fn set(&mut self, id: K, value: V) {
        self.changed.insert(id, Some(value));
    }

    pub(super) fn remove(&mut self, id: &K) {
        self.changed.insert(id.clone(), None);
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        let kept = self.base.iter().filter(|(id, _)| !self.changed.contains_key(id));
        kept.chain(self.changed.iter().filter_map(|(id, value)| Some((id, value.as_ref()?))))
    }

    /// O valor antes da edição.
    pub(super) fn before(&self, id: &K) -> Option<&V> {
        self.base.get(id)
    }

    /// Cada entidade alterada, com o valor anterior e o atual.
    pub(super) fn changes(&self) -> impl Iterator<Item = (&K, Option<&V>, Option<&V>)> {
        let changed = self.changed.iter();
        changed.map(|(id, after)| (id, self.base.get(id), after.as_ref()))
    }

    fn finish(self) -> Vec<Replace<K, V>> {
        let Self { base, changed } = self;
        let replace = |(id, after): (K, Option<V>)| {
            let before = base.get(&id).cloned();
            (before != after).then_some(Replace { id, before, after })
        };
        changed.into_iter().filter_map(replace).collect()
    }
}

pub(super) struct Draft<'a, F> {
    pub(super) components: Layer<'a, ComponentId, Component>,
    pub(super) junctions: Layer<'a, JunctionId, Junction>,
    pub(super) wires: Layer<'a, WireId, Wire>,
    /// Tipo de condutor dos fios retirados, por ponta. O fio que religa a rede o herda.
    pub(super) inherited: BTreeMap<Endpoint, Choice>,
    /// O carimbo, antes e depois, se a edição o mudou.
    pub(super) title: Option<(TitleBlock, TitleBlock)>,
    new_id: &'a mut F,
}

impl<'a, F: FnMut() -> Uuid> Draft<'a, F> {
    pub(super) fn new(document: &'a Document, new_id: &'a mut F) -> Self {
        Self {
            components: Layer::new(document.components()),
            junctions: Layer::new(document.junctions()),
            wires: Layer::new(document.wires()),
            inherited: BTreeMap::new(),
            title: None,
            new_id,
        }
    }

    /// Retoma um rascunho já aplicado a uma cópia do documento.
    pub(super) fn resume(document: &'a Document, change: Change, new_id: &'a mut F) -> Self {
        let mut draft = Self::new(document, new_id);
        let Change { components, junctions, wires, title } = change;
        draft.title = title;
        draft.components.changed =
            components.into_iter().map(|item| (item.id, item.after)).collect();
        draft.junctions.changed = junctions.into_iter().map(|item| (item.id, item.after)).collect();
        draft.wires.changed = wires.into_iter().map(|item| (item.id, item.after)).collect();
        draft
    }

    /// O documento antes da edição.
    pub(super) fn original(&mut self) -> Draft<'_, F> {
        Draft {
            components: Layer::new(self.components.base),
            junctions: Layer::new(self.junctions.base),
            wires: Layer::new(self.wires.base),
            inherited: BTreeMap::new(),
            title: None,
            new_id: self.new_id,
        }
    }

    pub(super) fn finish(self) -> Change {
        Change {
            components: self.components.finish(),
            junctions: self.junctions.finish(),
            wires: self.wires.finish(),
            title: self.title,
        }
    }

    /// Se o rascunho alterou algum fio.
    pub(super) fn joins_wires(&self) -> bool {
        !self.wires.changed.is_empty()
    }

    fn id(&mut self) -> String {
        (self.new_id)().to_string()
    }

    pub(super) fn require_free_label(
        &self,
        label: &Label,
        owner: Option<&ComponentId>,
    ) -> Result<(), EditError> {
        match self.components.iter().find(|(id, c)| c.label == *label && Some(*id) != owner) {
            Some((id, _)) => Err(EditError::LabelInUse(id.clone())),
            None => Ok(()),
        }
    }

    pub(super) fn insert(&mut self, component: Component) -> Result<(), EditError> {
        let id: ComponentId = self.id().as_str().try_into()?;
        if find(&component.kind).is_none() {
            return Err(CatalogError::UnknownType { id, kind: component.kind }.into());
        }
        self.components.set(id, component);
        Ok(())
    }

    pub(super) fn update(
        &mut self,
        id: &ComponentId,
        change: impl FnOnce(&mut Component),
    ) -> Result<(), EditError> {
        let mut component = self.component(id)?.clone();
        change(&mut component);
        self.components.set(id.clone(), component);
        Ok(())
    }

    /// Troca a cor de um componente. `None` volta à cor padrão do tipo.
    pub(super) fn paint(
        &mut self,
        id: &ComponentId,
        color: Option<Choice>,
    ) -> Result<(), EditError> {
        self.update(id, |component| component.color = color)
    }

    /// Troca o tipo por uma variação. Os fios dos terminais que correspondem seguem para o terminal
    /// novo, e os dos que não têm correspondente são desligados.
    pub(super) fn retype(&mut self, id: &ComponentId, kind: &TypeKey) -> Result<(), EditError> {
        let old = self.component(id)?.clone();
        let pairs =
            correspondence(&old.kind, kind).ok_or_else(|| EditError::NotAVariation(id.clone()))?;
        let moved = |name: &str| pairs.iter().find(|(from, _)| *from == name).map(|(_, to)| *to);
        // Primeiro solta o que não tem para onde ir, com o tipo antigo ainda no lugar.
        for name in terminals(&old).map(|(name, _)| name) {
            if moved(name).is_none() {
                self.disconnect(id, &TerminalKey::try_from(name)?)?;
            }
        }
        let attached: Vec<_> = self
            .wires
            .iter()
            .filter(|(_, wire)| wire.ends().iter().any(|end| owns(end, id)))
            .map(|(wire_id, wire)| Ok((wire_id.clone(), wire.clone(), self.line(wire)?)))
            .collect::<Result<_, EditError>>()?;
        let renamed = |terminal: &TerminalKey| {
            moved(terminal.as_str()).and_then(|name| TerminalKey::try_from(name).ok())
        };
        let colors = find(kind).map_or(&[][..], |definition| definition.role.colors());
        self.update(id, |component| {
            component.kind = kind.clone();
            component.display.retain(|field| find(kind).is_some_and(|d| d.accepts_display(field)));
            // O que o tipo novo não admite volta ao padrão.
            if component.color.as_ref().is_some_and(|color| !colors.contains(&color.as_str())) {
                component.color = None;
            }
            component.numbers = std::mem::take(&mut component.numbers)
                .into_iter()
                .filter_map(|(terminal, number)| Some((renamed(&terminal)?, number)))
                .collect();
        })?;
        for (wire_id, wire, line) in attached {
            let rename = |end: Endpoint| match end {
                Endpoint::Terminal(owner, terminal) if owner == *id => {
                    renamed(&terminal).map(|terminal| Endpoint::Terminal(owner, terminal))
                }
                other @ (Endpoint::Terminal(..) | Endpoint::Junction(_)) => Some(other),
            };
            let (Some(from), Some(to)) = (rename(wire.from.clone()), rename(wire.to.clone()))
            else {
                continue;
            };
            let wire = Wire { from, to, ..wire };
            let line = reroute(&line, self.position(&wire.from)?, self.position(&wire.to)?);
            self.wires.set(wire_id, Wire { points: inner(&line)?, ..wire });
        }
        Ok(())
    }

    /// Troca o número de exibição de um terminal. `None` o devolve ao nome do catálogo.
    pub(super) fn number(
        &mut self,
        id: &ComponentId,
        terminal: &TerminalKey,
        number: Option<Designation>,
    ) -> Result<(), EditError> {
        self.update(id, |component| match number {
            Some(number) => {
                component.numbers.insert(terminal.clone(), number);
            }
            None => {
                component.numbers.remove(terminal);
            }
        })
    }

    /// Troca os atrasos de um componente. `None` os remove.
    pub(super) fn delay(
        &mut self,
        id: &ComponentId,
        delays: Option<Delays>,
    ) -> Result<(), EditError> {
        self.update(id, |component| component.delays = delays)
    }

    /// Troca o tipo de condutor de um fio. `None` o torna um fio comum.
    pub(super) fn conduct(
        &mut self,
        id: &WireId,
        conductor: Option<Choice>,
    ) -> Result<(), EditError> {
        let wire = self.wires.get(id).ok_or_else(|| EditError::UnknownWire(id.clone()))?;
        self.wires.set(id.clone(), Wire { conductor, ..wire.clone() });
        Ok(())
    }

    pub(super) fn remove(&mut self, selection: &Selection) -> Result<(), EditError> {
        self.require(selection)?;
        let wires: Vec<_> = self
            .wires
            .iter()
            .filter(|(id, wire)| selection.wires.contains(*id) || touches(wire, selection))
            .map(|(id, wire)| (id.clone(), wire.clone()))
            .collect();
        wires.iter().for_each(|(id, _)| self.wires.remove(id));
        selection.components.iter().for_each(|id| self.components.remove(id));
        selection.junctions.iter().for_each(|id| self.junctions.remove(id));
        let unlinked: Vec<_> = self
            .components
            .iter()
            .filter(|(_, c)| {
                c.coil.as_ref().is_some_and(|coil| selection.components.contains(coil))
            })
            .map(|(id, c)| (id.clone(), Component { coil: None, ..c.clone() }))
            .collect();
        unlinked.into_iter().for_each(|(id, component)| self.components.set(id, component));
        // Só as junções que perderam fios agora. Uma que já estava solta permanece.
        let mut orphans: BTreeSet<_> = wires.iter().flat_map(|(_, wire)| junctions(wire)).collect();
        self.wires.iter().flat_map(|(_, wire)| junctions(wire)).for_each(|id| {
            orphans.remove(id);
        });
        orphans.into_iter().for_each(|id| self.junctions.remove(id));
        Ok(())
    }

    pub(super) fn translate(
        &mut self,
        selection: &Selection,
        dx: i32,
        dy: i32,
    ) -> Result<(), EditError> {
        let shift = |at: Point| match (at.x().checked_add(dx), at.y().checked_add(dy)) {
            (Some(x), Some(y)) => Point::new(x, y),
            _ => Err(DomainError::OutOfRange),
        };
        self.relocate(selection, |draft| {
            for id in &selection.components {
                let at = shift(draft.component(id)?.at)?;
                draft.update(id, |component| component.at = at)?;
            }
            for id in &selection.junctions {
                let at = shift(draft.junction(id)?.at)?;
                draft.junctions.set(id.clone(), Junction { at });
            }
            Ok(())
        })
    }

    pub(super) fn rotate(&mut self, components: &BTreeSet<ComponentId>) -> Result<(), EditError> {
        let selection = Selection { components: components.clone(), ..Selection::default() };
        self.relocate(&selection, |draft| {
            components.iter().try_for_each(|id| {
                draft.update(id, |component| component.rotation = component.rotation.clockwise())
            })
        })
    }

    /// Muda a seleção de lugar e refaz o traçado dos fios ligados a ela.
    fn relocate(
        &mut self,
        selection: &Selection,
        change: impl FnOnce(&mut Self) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        self.require(selection)?;
        let attached: Vec<_> = self
            .wires
            .iter()
            .filter(|(_, wire)| touches(wire, selection))
            .map(|(id, wire)| Ok((id.clone(), wire.clone(), self.line(wire)?)))
            .collect::<Result<_, EditError>>()?;
        change(self)?;
        for (id, wire, line) in attached {
            let line = reroute(&line, self.position(&wire.from)?, self.position(&wire.to)?);
            self.wires.set(id, Wire { points: inner(&line)?, ..wire });
        }
        Ok(())
    }

    pub(super) fn connect(
        &mut self,
        from: &Anchor,
        to: &Anchor,
        points: &[Point],
    ) -> Result<(), EditError> {
        let from = self.anchor(from)?;
        let to = self.anchor(to)?;
        if from == to {
            return Err(EditError::SameEnd);
        }
        self.add_wire(Wire { from, to, points: points.to_vec(), conductor: None })
    }

    pub(super) fn reshape(&mut self, id: &WireId, points: &[Point]) -> Result<(), EditError> {
        let wire = self.wires.get(id).ok_or_else(|| EditError::UnknownWire(id.clone()))?;
        let wire = self.tidy(Wire { points: points.to_vec(), ..wire.clone() })?;
        self.wires.set(id.clone(), wire);
        Ok(())
    }

    fn anchor(&mut self, anchor: &Anchor) -> Result<Endpoint, EditError> {
        match anchor {
            Anchor::Existing(end) => Ok(end.clone()),
            Anchor::At(at) => Ok(Endpoint::Junction(self.junction_at(*at)?)),
        }
    }

    /// Devolve a junção do ponto, criada se não existir, com todos os fios que passam por ele.
    pub(super) fn junction_at(&mut self, at: Point) -> Result<JunctionId, EditError> {
        let xy = (at.x(), at.y());
        if let Some(id) = self.terminal_owner(xy) {
            return Err(EditError::OnTerminal(id));
        }
        let mut here: Vec<_> =
            self.junctions.iter().filter(|(_, j)| j.at == at).map(|(id, _)| id.clone()).collect();
        here.sort_unstable();
        let mut here = here.into_iter();
        let junction = match here.next() {
            Some(id) => id,
            None => {
                let id: JunctionId = self.id().as_str().try_into()?;
                self.junctions.set(id.clone(), Junction { at });
                id
            }
        };
        self.merge_junctions(&here.collect(), &junction);
        let wires: Vec<_> = self.wires.iter().map(|(id, w)| (id.clone(), w.clone())).collect();
        for (id, wire) in wires {
            let Some((before, after)) = split(&self.line(&wire)?, xy) else { continue };
            self.wires.remove(&id);
            let middle = Endpoint::Junction(junction.clone());
            let conductor = wire.conductor;
            let (from, to) = (wire.from, wire.to);
            let first = Wire {
                from,
                to: middle.clone(),
                points: inner(&before)?,
                conductor: conductor.clone(),
            };
            self.add_wire(first)?;
            self.add_wire(Wire { from: middle, to, points: inner(&after)?, conductor })?;
        }
        Ok(junction)
    }

    /// Junções sobrepostas viram uma só. Um fio que ligava duas delas deixa de existir.
    fn merge_junctions(&mut self, others: &BTreeSet<JunctionId>, kept: &JunctionId) {
        if others.is_empty() {
            return;
        }
        let moved = |end: &Endpoint| match end {
            Endpoint::Junction(id) if others.contains(id) => Endpoint::Junction(kept.clone()),
            Endpoint::Junction(_) | Endpoint::Terminal(..) => end.clone(),
        };
        let wires: Vec<_> = self
            .wires
            .iter()
            .filter(|(_, wire)| junctions(wire).any(|id| others.contains(id)))
            .map(|(id, w)| {
                (
                    id.clone(),
                    Wire {
                        from: moved(&w.from),
                        to: moved(&w.to),
                        points: w.points.clone(),
                        conductor: w.conductor.clone(),
                    },
                )
            })
            .collect();
        for (id, wire) in wires {
            if wire.from == wire.to { self.wires.remove(&id) } else { self.wires.set(id, wire) }
        }
        others.iter().for_each(|id| self.junctions.remove(id));
    }

    pub(super) fn add_wire(&mut self, mut wire: Wire) -> Result<(), EditError> {
        if wire.conductor.is_none() {
            let known = |end: &Endpoint| self.inherited.get(end).cloned();
            wire.conductor = known(&wire.from).or_else(|| known(&wire.to));
        }
        let wire = self.tidy(wire)?;
        let id = self.id().as_str().try_into()?;
        self.wires.set(id, wire);
        Ok(())
    }

    fn tidy(&self, wire: Wire) -> Result<Wire, EditError> {
        let points = inner(&simplify(&self.line(&wire)?))?;
        Ok(Wire { points, ..wire })
    }

    pub(super) fn line(&self, wire: &Wire) -> Result<Vec<Xy>, EditError> {
        let mut line = Vec::with_capacity(wire.points.len() + 2);
        line.push(self.position(&wire.from)?);
        line.extend(wire.points.iter().map(|point| (point.x(), point.y())));
        line.push(self.position(&wire.to)?);
        Ok(line)
    }

    pub(super) fn position(&self, end: &Endpoint) -> Result<Xy, EditError> {
        match end {
            Endpoint::Junction(id) => self.junction(id).map(|j| (j.at.x(), j.at.y())),
            Endpoint::Terminal(id, terminal) => {
                let mut terminals = terminals(self.component(id)?);
                let found = terminals.find(|(name, _)| *name == terminal.as_str());
                found.map(|(_, at)| at).ok_or_else(|| {
                    let (id, terminal) = (id.clone(), terminal.clone());
                    CatalogError::UnknownTerminal { id, terminal }.into()
                })
            }
        }
    }

    fn terminal_owner(&self, at: Xy) -> Option<ComponentId> {
        let owner = self.components.iter().find(|(_, c)| terminals(c).any(|(_, xy)| xy == at));
        owner.map(|(id, _)| id.clone())
    }

    pub(super) fn component(&self, id: &ComponentId) -> Result<&Component, EditError> {
        Ok(self.components.get(id).ok_or_else(|| DomainError::UnknownComponent(id.clone()))?)
    }

    fn junction(&self, id: &JunctionId) -> Result<&Junction, EditError> {
        Ok(self.junctions.get(id).ok_or_else(|| DomainError::UnknownJunction(id.clone()))?)
    }

    pub(super) fn require(&self, selection: &Selection) -> Result<(), EditError> {
        selection.components.iter().try_for_each(|id| self.component(id).map(drop))?;
        selection.junctions.iter().try_for_each(|id| self.junction(id).map(drop))?;
        match selection.wires.iter().find(|id| self.wires.get(id).is_none()) {
            Some(id) => Err(EditError::UnknownWire(id.clone())),
            None => Ok(()),
        }
    }
}

/// Se a ponta é um terminal do componente.
fn owns(end: &Endpoint, id: &ComponentId) -> bool {
    matches!(end, Endpoint::Terminal(owner, _) if owner == id)
}

fn touches(wire: &Wire, selection: &Selection) -> bool {
    wire.ends().into_iter().any(|end| match end {
        Endpoint::Terminal(id, _) => selection.components.contains(id),
        Endpoint::Junction(id) => selection.junctions.contains(id),
    })
}

fn junctions(wire: &Wire) -> impl Iterator<Item = &JunctionId> {
    wire.ends().into_iter().filter_map(|end| match end {
        Endpoint::Junction(id) => Some(id),
        Endpoint::Terminal(..) => None,
    })
}

/// Os vértices que o documento guarda: a linha sem as extremidades.
pub(super) fn inner(line: &[Xy]) -> Result<Vec<Point>, DomainError> {
    let last = line.len().saturating_sub(1).max(1);
    line[1..last].iter().map(|&(x, y)| Point::new(x, y)).collect()
}
