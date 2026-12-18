//! Posição e traçado automáticos. As ligações elétricas não mudam: cada rede é desmontada e
//! religada com os mesmos terminais.

use super::draft::{Draft, inner};
use super::layout::{self, Part};
use super::route::Xy;
use super::router::{Canvas, Mark};
use super::{EditError, Selection};
use argio_catalog::{body, find, reach, terminals};
use argio_domain::{
    Component, ComponentId, Endpoint, JunctionId, Point, TerminalKey, Wire, WireId,
};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// Margens tentadas em volta da rede. Se nenhuma servir, o fio sai sem desvio.
pub(super) const MARGINS: [i32; 2] = [12, 48];

/// A rede de cada terminal e de cada junção. Um terminal sem fios tem uma rede só dele.
pub(super) type Nets = BTreeMap<Endpoint, usize>;

impl<F: FnMut() -> Uuid> Draft<'_, F> {
    /// Posiciona os componentes selecionados e refaz os fios deles e os fios selecionados.
    pub(super) fn arrange(&mut self, selection: &Selection) -> Result<(), EditError> {
        self.require(selection)?;
        let nets = self.nets();
        let redrawn = |id: &WireId, wire: &Wire| {
            let moved = |end: &Endpoint| match end {
                Endpoint::Terminal(id, _) => selection.components.contains(id),
                Endpoint::Junction(_) => false,
            };
            selection.wires.contains(id) || wire.ends().into_iter().any(moved)
        };
        let opened = self.take_out(&nets, redrawn);
        self.place(&selection.components, &nets)?;
        self.join_nets(&nets, &opened)
    }

    /// Solta um terminal da rede dele. Os demais continuam ligados entre si.
    pub(super) fn disconnect(
        &mut self,
        id: &ComponentId,
        terminal: &TerminalKey,
    ) -> Result<(), EditError> {
        let end = Endpoint::Terminal(id.clone(), terminal.clone());
        self.position(&end)?;
        let mut nets = self.nets();
        let opened = self.take_out(&nets, |_, wire| wire.ends().contains(&&end));
        nets.remove(&end);
        self.join_nets(&nets, &opened)
    }

    /// Retira os fios indicados e os trechos que ficarem sem saída. Devolve as redes afetadas.
    pub(super) fn take_out(
        &mut self,
        nets: &Nets,
        taken: impl Fn(&WireId, &Wire) -> bool,
    ) -> BTreeSet<usize> {
        let mut at: BTreeMap<&JunctionId, Vec<(&WireId, &Wire)>> = BTreeMap::new();
        let mut pending = Vec::new();
        for (id, wire) in self.wires.iter() {
            for end in wire.ends() {
                if let Endpoint::Junction(junction) = end {
                    at.entry(junction).or_default().push((id, wire));
                }
            }
            if taken(id, wire) {
                pending.push((id, wire));
            }
        }
        let (mut wires, mut junctions) = (BTreeSet::new(), BTreeSet::new());
        let mut opened = BTreeSet::new();
        while let Some((id, wire)) = pending.pop() {
            if !wires.insert(id.clone()) {
                continue;
            }
            opened.extend(nets.get(&wire.from));
            for end in wire.ends() {
                let Endpoint::Junction(junction) = end else { continue };
                let around = &at[junction];
                // Uma ponta que já estava solta foi deixada assim por quem desenhou.
                if around.len() < 2 {
                    continue;
                }
                let mut left = around.iter().filter(|(id, _)| !wires.contains(*id));
                match (left.next(), left.next()) {
                    (_, Some(_)) => {}
                    (last, None) => {
                        junctions.insert(junction.clone());
                        pending.extend(last);
                    }
                }
            }
        }
        for id in &wires {
            let Some(wire) = self.wires.get(id) else { continue };
            if let Some(conductor) = wire.conductor.clone() {
                let ends = [wire.from.clone(), wire.to.clone()];
                self.inherited.extend(ends.map(|end| (end, conductor.clone())));
            }
        }
        wires.iter().for_each(|id| self.wires.remove(id));
        junctions.iter().for_each(|id| self.junctions.remove(id));
        opened
    }

    fn place(&mut self, moved: &BTreeSet<ComponentId>, nets: &Nets) -> Result<(), EditError> {
        if moved.is_empty() {
            return Ok(());
        }
        let mut components: Vec<_> = self.components.iter().collect();
        components.sort_by_cached_key(|(id, c)| (natural(c.label.as_str()), (*id).clone()));
        let mut numbers = BTreeMap::new();
        let mut parts = Vec::with_capacity(components.len());
        for (id, component) in &components {
            let Some(definition) = find(&component.kind) else { continue };
            let mut ends = [(0, (0, 0)); 2];
            let mut filled = 0;
            let extra = terminals(component).count() > 2;
            for (slot, (name, at)) in ends.iter_mut().zip(terminals(component)) {
                let end = Endpoint::Terminal((*id).clone(), name.try_into()?);
                let count = numbers.len();
                // Renumera pela ordem dos rótulos, para não depender dos identificadores.
                *slot = (*numbers.entry(nets.get(&end)).or_insert(count), at);
                filled += 1;
            }
            if filled == 1 {
                ends[1] = ends[0];
            }
            let fixed = (!moved.contains(*id))
                .then(|| ((component.at.x(), component.at.y()), ends.map(|(_, at)| at)));
            let nets = ends.map(|(net, _)| net);
            parts.push(Part { role: definition.role, nets, extra, fixed });
        }
        let wires: Vec<_> =
            self.wires.iter().map(|(_, wire)| self.line(wire)).collect::<Result<_, _>>()?;
        let placed: Vec<_> = layout::place(&parts, &wires)
            .into_iter()
            .map(|(index, (x, y), rotation)| {
                let (id, component) = components[index];
                let at = Point::new(x, y)?;
                Ok((id.clone(), Component { at, rotation, ..component.clone() }))
            })
            .collect::<Result<_, EditError>>()?;
        placed.into_iter().for_each(|(id, component)| self.components.set(id, component));
        Ok(())
    }

    /// Volta a unir cada rede aberta, das menores para as maiores.
    pub(super) fn join_nets(
        &mut self,
        nets: &Nets,
        opened: &BTreeSet<usize>,
    ) -> Result<(), EditError> {
        let mut members: BTreeMap<usize, Vec<Endpoint>> = BTreeMap::new();
        for (end, net) in nets.iter().filter(|(_, net)| opened.contains(net)) {
            let exists = match end {
                Endpoint::Terminal(..) => true,
                Endpoint::Junction(id) => self.junctions.get(id).is_some(),
            };
            if exists {
                members.entry(*net).or_default().push(end.clone());
            }
        }
        let mut order = Vec::with_capacity(members.len());
        for (net, mut ends) in members {
            ends.sort_by_cached_key(|end| self.rank(end));
            let positions =
                ends.iter().map(|end| self.position(end)).collect::<Result<Vec<_>, _>>()?;
            let Some((low, high)) = layout::bounds(positions) else { continue };
            let size = (high.0 - low.0) + (high.1 - low.1);
            order.push(((size, self.rank(&ends[0])), net, ends));
        }
        order.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, net, ends) in order {
            self.join(nets, net, &ends)?;
        }
        Ok(())
    }

    /// Ordem estável entre as pontas de uma rede: por rótulo e terminal, e por fim as junções.
    pub(super) fn rank(&self, end: &Endpoint) -> (bool, Vec<(usize, String)>, Xy, Endpoint) {
        let at = self.position(end).unwrap_or_default();
        let label = match end {
            Endpoint::Terminal(id, _) => self.components.get(id).map(|c| c.label.as_str()),
            Endpoint::Junction(_) => None,
        };
        (label.is_none(), label.map(natural).unwrap_or_default(), at, end.clone())
    }

    /// Une as pontas de uma rede em uma árvore, uma ligação por vez.
    fn join(&mut self, nets: &Nets, net: usize, ends: &[Endpoint]) -> Result<(), EditError> {
        if let [Endpoint::Junction(id)] = ends
            && !self.wires.iter().any(|(_, wire)| wire.ends().contains(&&ends[0]))
        {
            self.junctions.remove(id);
        }
        let mut canvases = [None, None];
        loop {
            let (reached, others) = self.parts_of(ends);
            let Some(other) = others.first() else { return Ok(()) };
            let mut path = None;
            for (slot, margin) in canvases.iter_mut().zip(MARGINS) {
                let canvas = match slot {
                    Some(canvas) => canvas,
                    None => slot.insert(self.canvas_of(nets, net, ends, &reached, margin)?),
                };
                let Some(canvas) = canvas else { continue };
                let mut canvas = canvas.clone();
                self.mark_net(&mut canvas, &reached, Mark::Start)?;
                for group in &others {
                    self.mark_net(&mut canvas, group, Mark::Goal)?;
                }
                path = canvas.path();
                if path.is_some() {
                    break;
                }
            }
            if let Some(path) = path {
                let [.., last] = path[..] else { return Ok(()) };
                let from = self.end_at(&reached, path[0])?;
                let mut goals = others.iter().flat_map(|group| &group.ends);
                let known = goals.find(|end| self.position(end).ok() == Some(last)).cloned();
                let to = match known {
                    Some(end) => end,
                    None => Endpoint::Junction(self.junction_at(Point::new(last.0, last.1)?)?),
                };
                self.add_wire(Wire { from, to, points: inner(&path)?, conductor: None })?;
            } else {
                // Sem caminho livre, a ligação vale mais que o desenho.
                let (from, to) = (reached.ends[0].clone(), other.ends[0].clone());
                let (a, b) = (self.position(&from)?, self.position(&to)?);
                let points = Point::new(b.0, a.1).into_iter().collect();
                self.add_wire(Wire { from, to, points, conductor: None })?;
            }
        }
    }

    fn end_at(&mut self, group: &Group, at: Xy) -> Result<Endpoint, EditError> {
        match group.ends.iter().find(|end| self.position(end).ok() == Some(at)) {
            Some(end) => Ok(end.clone()),
            None => Ok(Endpoint::Junction(self.junction_at(Point::new(at.0, at.1)?)?)),
        }
    }

    /// Os trechos já ligados entre si: o da primeira ponta e os demais.
    fn parts_of(&self, ends: &[Endpoint]) -> (Group, Vec<Group>) {
        let mut around: BTreeMap<&Endpoint, Vec<&Wire>> = BTreeMap::new();
        for (_, wire) in self.wires.iter() {
            wire.ends().into_iter().for_each(|end| around.entry(end).or_default().push(wire));
        }
        let mut seen = BTreeSet::new();
        let mut groups = ends.iter().filter_map(|end| {
            if !seen.insert(end.clone()) {
                return None;
            }
            let mut group = Group { ends: vec![end.clone()], wires: vec![] };
            let mut next = 0;
            while let Some(end) = group.ends.get(next).cloned() {
                next += 1;
                for wire in around.get(&end).into_iter().flatten() {
                    if wire.from == end {
                        group.wires.push((*wire).clone());
                    }
                    for other in wire.ends() {
                        if seen.insert(other.clone()) {
                            group.ends.push(other.clone());
                        }
                    }
                }
            }
            Some(group)
        });
        let first = groups.next().unwrap_or_default();
        (first, groups.collect())
    }

    /// Área em volta de uma rede, com tudo o que pertence às outras.
    fn canvas_of(
        &self,
        nets: &Nets,
        net: usize,
        ends: &[Endpoint],
        reached: &Group,
        margin: i32,
    ) -> Result<Option<Canvas>, EditError> {
        let own: BTreeSet<&Endpoint> = ends.iter().chain(&reached.ends).collect();
        let around = ends.iter().map(|end| self.position(end)).collect::<Result<Vec<_>, _>>()?;
        let others = self.wires.iter().map(|(_, wire)| wire);
        let others =
            others.filter(|wire| !own.contains(&wire.from) && nets.get(&wire.from) != Some(&net));
        let others: Vec<_> = others.map(|wire| self.line(wire)).collect::<Result<_, _>>()?;
        self.canvas(around, margin, |end| own.contains(end), &others)
    }

    /// Área em volta dos pontos, com tudo o que não é da rede: componentes, terminais e junções
    /// alheios, e os fios das outras redes.
    pub(super) fn canvas<'l>(
        &self,
        around: impl IntoIterator<Item = Xy>,
        margin: i32,
        own: impl Fn(&Endpoint) -> bool,
        others: impl IntoIterator<Item = &'l Vec<Xy>>,
    ) -> Result<Option<Canvas>, EditError> {
        let Some(mut canvas) = Canvas::around(around, margin) else { return Ok(None) };
        for (id, component) in self.components.iter() {
            let (x, y) = (component.at.x(), component.at.y());
            let (half_x, half_y) = reach(component);
            let (wide, tall) = (half_x.max(2), half_y.max(2));
            // A maior parte do desenho costuma estar fora da área.
            if !canvas.reaches((x - wide, y - tall), (x + wide + 3, y + tall)) {
                continue;
            }
            for at in body(component) {
                canvas.mark(at, Mark::Blocked);
                canvas.mark((at.0 + half_x + 2, at.1), Mark::Label);
            }
            for (name, at) in terminals(component) {
                if !own(&Endpoint::Terminal(id.clone(), name.try_into()?)) {
                    canvas.mark(at, Mark::Blocked);
                }
            }
        }
        for (id, junction) in self.junctions.iter() {
            if !own(&Endpoint::Junction(id.clone())) {
                canvas.mark((junction.at.x(), junction.at.y()), Mark::Blocked);
            }
        }
        for line in others {
            for pair in line.windows(2) {
                let mark = match (pair[0].0 == pair[1].0, pair[0].1 == pair[1].1) {
                    (_, true) => Mark::Horizontal,
                    (true, false) => Mark::Vertical,
                    (false, false) => Mark::Blocked,
                };
                let mut points = Vec::new();
                canvas.along(pair[0], pair[1], |at| points.push(at));
                points.into_iter().for_each(|at| canvas.mark(at, mark));
            }
            line.iter().for_each(|at| canvas.mark(*at, Mark::Blocked));
        }
        Ok(Some(canvas))
    }

    fn mark_net(
        &self,
        canvas: &mut Canvas,
        group: &Group,
        mark: fn(bool) -> Mark,
    ) -> Result<(), EditError> {
        for wire in &group.wires {
            let mut points = Vec::new();
            for pair in self.line(wire)?.windows(2) {
                canvas.along(pair[0], pair[1], |at| points.push(at));
            }
            points.into_iter().for_each(|at| canvas.mark(at, mark(false)));
        }
        for end in &group.ends {
            canvas.mark(self.position(end)?, mark(true));
        }
        Ok(())
    }

    pub(super) fn connections(&self) -> Vec<Vec<(ComponentId, TerminalKey)>> {
        let mut groups: BTreeMap<usize, Vec<_>> = BTreeMap::new();
        for (end, net) in self.nets() {
            if let Endpoint::Terminal(id, terminal) = end {
                groups.entry(net).or_default().push((id, terminal));
            }
        }
        groups.into_values().collect()
    }

    pub(super) fn nets(&self) -> Nets {
        let mut nets = Nets::new();
        for (id, component) in self.components.iter() {
            for (name, _) in terminals(component) {
                if let Ok(terminal) = name.try_into() {
                    let count = nets.len();
                    nets.insert(Endpoint::Terminal(id.clone(), terminal), count);
                }
            }
        }
        for (id, _) in self.junctions.iter() {
            let count = nets.len();
            nets.insert(Endpoint::Junction(id.clone()), count);
        }
        let mut parents: Vec<_> = (0..nets.len()).collect();
        fn root(parents: &mut [usize], mut net: usize) -> usize {
            while parents[net] != net {
                parents[net] = parents[parents[net]];
                net = parents[net];
            }
            net
        }
        for (_, wire) in self.wires.iter() {
            if let (Some(&a), Some(&b)) = (nets.get(&wire.from), nets.get(&wire.to)) {
                let (a, b) = (root(&mut parents, a), root(&mut parents, b));
                parents[a.max(b)] = a.min(b);
            }
        }
        nets.values_mut().for_each(|net| *net = root(&mut parents, *net));
        nets
    }
}

/// Chave que ordena `S2` antes de `S10`: o texto é dividido em trechos com e sem algarismos, e um
/// número com mais algarismos é maior.
fn natural(label: &str) -> Vec<(usize, String)> {
    let mut parts: Vec<(usize, String)> = Vec::new();
    let mut digits = None;
    for letter in label.chars() {
        let is_digit = letter.is_ascii_digit();
        match parts.last_mut().filter(|_| digits == Some(is_digit)) {
            Some((length, text)) => {
                *length += usize::from(is_digit);
                text.push(letter);
            }
            None => parts.push((usize::from(is_digit), letter.to_string())),
        }
        digits = Some(is_digit);
    }
    parts
}

/// Um trecho ligado de uma rede.
#[derive(Default)]
struct Group {
    ends: Vec<Endpoint>,
    wires: Vec<Wire>,
}

#[cfg(test)]
mod tests {
    use super::natural;

    #[test]
    fn labels_should_be_ordered_as_people_do() {
        let mut labels = ["S10", "K1.10", "S2", "K1.2", "K", "S1"];
        labels.sort_by_key(|label| natural(label));
        assert_eq!(labels, ["K", "K1.2", "K1.10", "S1", "S2", "S10"]);
    }
}
