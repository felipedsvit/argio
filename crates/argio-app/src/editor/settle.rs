//! Acerto do desenho ao fim de cada edição.
//!
//! Um fio só tem trechos horizontais e verticais, não passa sobre componentes e não encosta em
//! fios de outra rede. O que a edição deixou fora dessa regra é retraçado. Se não houver caminho,
//! a edição é recusada. O resto do desenho não muda, mesmo que já estivesse fora da regra.

use super::EditError;
use super::arrange::Nets;
use super::draft::{Draft, inner};
use super::route::{Xy, conflict, on_segment, simplify};
use super::router::Mark;
use argio_catalog::{body, reach, terminals};
use argio_domain::{Component, ComponentId, Endpoint, JunctionId, Wire, WireId};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// A maior distância, em uma direção, entre o centro de um componente e um terminal dele. Há
/// terminais laterais além da largura do símbolo, como o `PE` de um motor.
const FARTHEST_TERMINAL: i32 = 3;

/// O traçado de cada fio, com a rede dele.
type Lines = BTreeMap<WireId, (Option<usize>, Vec<Xy>)>;

/// O que deixa um fio fora da regra.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Fault {
    Slanted,
    /// Passa sobre o símbolo ou sobre um terminal de outra rede.
    Component(ComponentId),
    Junction(JunctionId),
    Wire(WireId),
}

impl<F: FnMut() -> Uuid> Draft<'_, F> {
    /// Retraça os fios que a edição deixou fora da regra.
    pub(super) fn settle(&mut self) -> Result<(), EditError> {
        let place = |component: &Component| (component.at, component.rotation);
        let components: BTreeSet<_> = self
            .components
            .changes()
            .filter(|(_, before, after)| after.is_some() && before.map(place) != after.map(place))
            .map(|(id, ..)| id.clone())
            .collect();
        let junctions: BTreeSet<_> = self
            .junctions
            .changes()
            .filter(|(_, before, after)| after.is_some() && before != after)
            .map(|(id, ..)| id.clone())
            .collect();
        let drawn: BTreeSet<_> = self
            .wires
            .changes()
            .filter(|(_, before, after)| after.is_some() && before != after)
            .map(|(id, ..)| id.clone())
            .collect();
        let nets = self.nets();
        // Uma rede dividida pode deixar, uma sobre a outra, linhas que antes eram da mesma rede.
        let divided: BTreeSet<_> = self
            .wires
            .changes()
            .filter_map(|(_, before, after)| before.map(|before| (before, after)))
            .filter(|(before, after)| after.is_none_or(|after| after.ends() != before.ends()))
            .flat_map(|(before, _)| before.ends())
            .filter_map(|end| nets.get(end).copied())
            .collect();
        if [components.is_empty(), junctions.is_empty(), drawn.is_empty(), divided.is_empty()]
            == [true; 4]
        {
            return Ok(());
        }
        self.require_room(&components)?;
        let covered = self.covered(&nets, &components, &junctions)?;
        let opened = self.take_out(&nets, |_, wire| {
            wire.ends()
                .into_iter()
                .any(|end| matches!(end, Endpoint::Junction(id) if covered.contains(id)))
        });
        self.straighten(&nets, &components, &junctions, &drawn, &divided)?;
        self.join_nets(&nets, &opened)?;
        self.require_clear(&nets, &opened)
    }

    /// Recusa um componente colocado sobre outro. Os que já estavam sobrepostos podem ficar.
    fn require_room(&self, moved: &BTreeSet<ComponentId>) -> Result<(), EditError> {
        for id in moved {
            let Some(component) = self.components.get(id) else { continue };
            for (other_id, other) in self.components.iter() {
                if other_id == id || !overlap(component, other) {
                    continue;
                }
                let before = (self.components.before(id), self.components.before(other_id));
                if !matches!(before, (Some(a), Some(b)) if overlap(a, b)) {
                    return Err(EditError::Occupied(other_id.clone()));
                }
            }
        }
        Ok(())
    }

    /// As junções que ficaram em um lugar ocupado por um componente ou por outra rede. A rede é
    /// refeita sem elas. Uma ponta solta não pode ser refeita, então a edição é recusada.
    fn covered(
        &self,
        nets: &Nets,
        components: &BTreeSet<ComponentId>,
        junctions: &BTreeSet<JunctionId>,
    ) -> Result<BTreeSet<JunctionId>, EditError> {
        let mut degree: BTreeMap<&JunctionId, usize> = BTreeMap::new();
        for (_, wire) in self.wires.iter() {
            for end in wire.ends() {
                if let Endpoint::Junction(id) = end {
                    *degree.entry(id).or_default() += 1;
                }
            }
        }
        let mut covered = BTreeSet::new();
        for (id, junction) in self.junctions.iter() {
            let at = (junction.at.x(), junction.at.y());
            let end = Endpoint::Junction(id.clone());
            let net = nets.get(&end);
            let moved = junctions.contains(id);
            let mut near =
                self.components.iter().filter(|(id, _)| moved || components.contains(*id));
            let mut taken = near.any(|(_, component)| cells(component).any(|cell| cell == at));
            let loose = degree.get(id).is_none_or(|degree| *degree < 2);
            if moved && !taken {
                let mut others =
                    self.junctions.iter().filter(|(other, j)| *other != id && j.at == junction.at);
                // Uma ponta solta pode ficar sobre a própria rede.
                taken = others
                    .any(|(id, _)| !loose || nets.get(&Endpoint::Junction(id.clone())) != net);
                for (_, wire) in self.wires.iter().filter(|(_, wire)| nets.get(&wire.from) != net) {
                    let line = self.line(wire)?;
                    taken |= line.windows(2).any(|pair| on_segment(pair[0], pair[1], at));
                }
            }
            if taken {
                if loose {
                    return Err(EditError::NoRoute(end.clone(), end));
                }
                covered.insert(id.clone());
            }
        }
        Ok(covered)
    }

    /// Retraça, entre as mesmas extremidades, cada fio alterado ou coberto que está fora da regra.
    fn straighten(
        &mut self,
        nets: &Nets,
        components: &BTreeSet<ComponentId>,
        junctions: &BTreeSet<JunctionId>,
        drawn: &BTreeSet<WireId>,
        divided: &BTreeSet<usize>,
    ) -> Result<(), EditError> {
        let mut lines = self.lines(nets)?;
        let mut pending = Vec::new();
        for (id, wire) in self.wires.iter() {
            let changed = drawn.contains(id)
                || wire.ends().into_iter().any(|end| match end {
                    Endpoint::Terminal(id, _) => components.contains(id),
                    Endpoint::Junction(id) => junctions.contains(id),
                });
            let (net, line) = &lines[id];
            let wrong = if changed {
                !self.is_free(nets, &lines, *net, line)
            } else {
                let mut moved =
                    components.iter().filter_map(|id| Some((id, self.components.get(id)?)));
                moved.any(|(id, component)| is_over(nets, *net, line, id, component))
                    || net.is_some_and(|net| divided.contains(&net))
                        && self.touches_others(nets, &lines, *net, line)
            };
            if wrong {
                let size: u32 = line.windows(2).map(|pair| length(pair[0], pair[1])).sum();
                let [from, to] = wire.ends().map(|end| self.rank(end));
                pending.push(((size, from, to), id.clone(), wire.clone()));
            }
        }
        // A ordem não depende dos identificadores, que são aleatórios.
        pending.sort_by(|a, b| a.0.cmp(&b.0));
        let old: BTreeMap<_, _> =
            pending.iter().filter_map(|(_, id, _)| Some((id.clone(), lines.remove(id)?))).collect();
        for (_, id, wire) in pending {
            let net = nets.get(&wire.from).copied();
            let line = match self.route(nets, &lines, &wire)? {
                Some(line) => line,
                // O que já estava fora da regra pode continuar, para não impedir a correção, mas só se
                // a edição não acrescentou nada.
                None => {
                    let Some((net, line)) = old.get(&id) else { continue };
                    if !self.faults(nets, &lines, *net, line).is_subset(&self.faults_before(&id)?) {
                        return Err(EditError::NoRoute(wire.from, wire.to));
                    }
                    lines.insert(id, (*net, line.clone()));
                    continue;
                }
            };
            self.wires.set(id.clone(), Wire { points: inner(&line)?, ..wire });
            lines.insert(id, (net, line));
        }
        Ok(())
    }

    /// Os fios criados ao refazer uma rede também precisam seguir a regra.
    fn require_clear(&self, nets: &Nets, opened: &BTreeSet<usize>) -> Result<(), EditError> {
        if opened.is_empty() {
            return Ok(());
        }
        let nets_now = self.nets();
        let lines = self.lines(&nets_now)?;
        for (id, before, wire) in self.wires.changes() {
            let Some(wire) = wire.filter(|_| before.is_none()) else { continue };
            let known = wire.ends().into_iter().filter_map(|end| nets.get(end));
            if known.into_iter().any(|net| opened.contains(net))
                && !self.is_clear(&nets_now, &lines, id)?
            {
                return Err(EditError::NoRoute(wire.from.clone(), wire.to.clone()));
            }
        }
        Ok(())
    }

    fn lines(&self, nets: &Nets) -> Result<Lines, EditError> {
        let wires = self.wires.iter();
        wires
            .map(|(id, wire)| Ok((id.clone(), (nets.get(&wire.from).copied(), self.line(wire)?))))
            .collect()
    }

    fn is_clear(&self, nets: &Nets, lines: &Lines, id: &WireId) -> Result<bool, EditError> {
        let Some((net, line)) = lines.get(id) else { return Ok(true) };
        Ok(self.is_free(nets, lines, *net, line))
    }

    /// Se o traçado segue a regra.
    fn is_free(&self, nets: &Nets, lines: &Lines, net: Option<usize>, line: &[Xy]) -> bool {
        let straight = |pair: &[Xy]| pair[0].0 == pair[1].0 || pair[0].1 == pair[1].1;
        line.windows(2).all(straight)
            && !self.components.iter().any(|(id, c)| is_over(nets, net, line, id, c))
            && !self.touches_others(nets, lines, net, line)
    }

    /// Se a linha parece ligada a um terminal, uma junção ou um fio de outra rede.
    fn touches_others(&self, nets: &Nets, lines: &Lines, net: Option<usize>, line: &[Xy]) -> bool {
        let passes = |at: Xy| line.windows(2).any(|pair| on_segment(pair[0], pair[1], at));
        self.junctions.iter().any(|(id, junction)| {
            passes((junction.at.x(), junction.at.y()))
                && nets.get(&Endpoint::Junction(id.clone())).copied() != net
        }) || lines.values().any(|(other, drawn)| *other != net && conflict(line, drawn))
            || self.components.iter().any(|(id, c)| is_on_terminal(nets, net, line, id, c))
    }

    /// Tudo o que deixa o traçado fora da regra. Vazio quando [`is_free`](Self::is_free).
    fn faults(
        &self,
        nets: &Nets,
        lines: &Lines,
        net: Option<usize>,
        line: &[Xy],
    ) -> BTreeSet<Fault> {
        let slanted = line.windows(2).any(|pair| pair[0].0 != pair[1].0 && pair[0].1 != pair[1].1);
        let passes = |at: Xy| line.windows(2).any(|pair| on_segment(pair[0], pair[1], at));
        let components = self.components.iter().filter(|(id, c)| is_over(nets, net, line, id, c));
        let junctions = self.junctions.iter().filter(|(id, junction)| {
            passes((junction.at.x(), junction.at.y()))
                && nets.get(&Endpoint::Junction((*id).clone())).copied() != net
        });
        let wires =
            lines.iter().filter(|(_, (other, drawn))| *other != net && conflict(line, drawn));
        slanted
            .then_some(Fault::Slanted)
            .into_iter()
            .chain(components.map(|(id, _)| Fault::Component(id.clone())))
            .chain(junctions.map(|(id, _)| Fault::Junction(id.clone())))
            .chain(wires.map(|(id, _)| Fault::Wire(id.clone())))
            .collect()
    }

    /// O que já deixava o fio fora da regra antes da edição.
    fn faults_before(&mut self, id: &WireId) -> Result<BTreeSet<Fault>, EditError> {
        let before = self.original();
        let nets = before.nets();
        let lines = before.lines(&nets)?;
        let Some((net, line)) = lines.get(id) else { return Ok(BTreeSet::new()) };
        Ok(before.faults(&nets, &lines, *net, line))
    }

    /// O melhor traçado entre as extremidades do fio.
    fn route(&self, nets: &Nets, lines: &Lines, wire: &Wire) -> Result<Option<Vec<Xy>>, EditError> {
        let (from, to) = (self.position(&wire.from)?, self.position(&wire.to)?);
        let net = nets.get(&wire.from).copied();
        let own = |end: &Endpoint| nets.get(end).copied() == net;
        for margin in super::arrange::MARGINS {
            let others = lines.values().filter(|(other, _)| *other != net).map(|(_, line)| line);
            let Some(mut canvas) = self.canvas([from, to], margin, own, others)? else { continue };
            // Sobre a própria rede o fio pode passar, mas é melhor que se veja cada um.
            for (_, line) in lines.values().filter(|(other, _)| *other == net) {
                let mut points = Vec::new();
                for pair in line.windows(2) {
                    canvas.along(pair[0], pair[1], |at| points.push(at));
                }
                points.into_iter().for_each(|at| canvas.mark(at, Mark::Label));
            }
            canvas.mark(from, Mark::Start(true));
            canvas.mark(to, Mark::Goal(true));
            if let Some(path) = canvas.path() {
                return Ok(Some(path));
            }
        }
        // Longe demais para procurar: tenta as formas mais simples.
        let (starts, ends) = (self.stubs(&wire.from)?, self.stubs(&wire.to)?);
        let pairs = starts.iter().flat_map(|start| ends.iter().map(move |end| (*start, *end)));
        let shapes = pairs.flat_map(|(start, end)| {
            through(start.0, end.0)
                .map(|x| [(x, start.1), (x, end.1)])
                .into_iter()
                .chain(through(start.1, end.1).map(|y| [(start.0, y), (end.0, y)]))
                .map(move |[a, b]| simplify(&[from, start, a, b, end, to]))
        });
        let mut free = shapes.filter(|line| self.is_free(nets, lines, net, line));
        Ok(free.find(|line| inner(line).is_ok()))
    }

    /// Pontos por onde um fio pode sair da extremidade.
    fn stubs(&self, end: &Endpoint) -> Result<Vec<Xy>, EditError> {
        let at = self.position(end)?;
        let directions = match end {
            Endpoint::Junction(_) => vec![(1, 0), (0, 1), (-1, 0), (0, -1)],
            Endpoint::Terminal(id, _) => {
                let center = self.component(id)?.at;
                let (dx, dy) = (at.0 - center.x(), at.1 - center.y());
                // Sai pelo lado a que o terminal está mais longe do centro.
                vec![if dx.abs() > dy.abs() { (dx.signum(), 0) } else { (0, dy.signum()) }]
            }
        };
        let further = (1..=3).flat_map(|distance| {
            directions.iter().map(move |(x, y)| (at.0 + x * distance, at.1 + y * distance))
        });
        Ok([at].into_iter().chain(further).collect())
    }
}

/// Os pontos que um componente ocupa: o símbolo e os terminais.
fn cells(component: &Component) -> impl Iterator<Item = Xy> {
    body(component).chain(terminals(component).map(|(_, at)| at))
}

fn overlap(a: &Component, b: &Component) -> bool {
    let (one, other) = (reach(a), reach(b));
    let near = i64::from(a.at.x().abs_diff(b.at.x())) <= i64::from(one.0 + other.0 + 2)
        && i64::from(a.at.y().abs_diff(b.at.y())) <= i64::from(one.1 + other.1 + 2);
    near && cells(a).any(|cell| cells(b).any(|other| other == cell))
}

/// Se a linha passa sobre o símbolo, ou sobre um terminal de outra rede.
fn is_over(
    nets: &Nets,
    net: Option<usize>,
    line: &[Xy],
    id: &ComponentId,
    component: &Component,
) -> bool {
    let (x, y) = (component.at.x(), component.at.y());
    let (half_x, half_y) = reach(component);
    let touches = |(rx, ry): (i32, i32)| {
        line.windows(2).any(|pair| {
            let (a, b) = (pair[0], pair[1]);
            a.0.min(b.0) <= x + rx
                && a.0.max(b.0) >= x - rx
                && a.1.min(b.1) <= y + ry
                && a.1.max(b.1) >= y - ry
        })
    };
    // A maioria dos componentes está longe da linha.
    let far = half_x.max(half_y).max(FARTHEST_TERMINAL);
    if !touches((far, far)) {
        return false;
    }
    let slanted = |pair: &[Xy]| pair[0].0 != pair[1].0 && pair[0].1 != pair[1].1;
    let over_body = if line.windows(2).any(slanted) {
        let mut cells = body(component);
        cells.any(|at| line.windows(2).any(|pair| on_segment(pair[0], pair[1], at)))
    } else {
        touches((half_x, half_y))
    };
    over_body || is_on_terminal(nets, net, line, id, component)
}

/// Se a linha passa sobre um terminal de outra rede.
fn is_on_terminal(
    nets: &Nets,
    net: Option<usize>,
    line: &[Xy],
    id: &ComponentId,
    component: &Component,
) -> bool {
    terminals(component).any(|(name, at)| {
        let passes = line.windows(2).any(|pair| on_segment(pair[0], pair[1], at));
        let end = || name.try_into().map(|name| Endpoint::Terminal(id.clone(), name));
        passes && end().is_ok_and(|end| nets.get(&end).copied() != net)
    })
}

/// Onde fica o trecho do meio de um fio que sai de `a` e chega a `b`.
fn through(a: i32, b: i32) -> [i32; 7] {
    [a, b, i32::midpoint(a, b), a - 3, a + 3, b - 3, b + 3]
}

fn length(a: Xy, b: Xy) -> u32 {
    a.0.abs_diff(b.0) + a.1.abs_diff(b.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use argio_catalog::definitions;

    /// Um terminal mais longe que isto escaparia do atalho de `is_over`, e um fio poderia ficar
    /// sobre ele.
    #[test]
    fn every_terminal_should_be_within_the_shortcut_distance() {
        for definition in definitions() {
            for pin in definition.role.pins() {
                let distance = pin.at.0.abs().max(pin.at.1.abs());
                assert!(distance <= FARTHEST_TERMINAL, "{}.{}", definition.key, pin.name);
            }
        }
    }
}
