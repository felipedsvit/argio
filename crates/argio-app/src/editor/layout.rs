//! Escolha de posições para os componentes, na forma usual de um esquema de comando: o positivo em
//! cima, o negativo embaixo, um ramo por coluna e as cargas na última linha.

use super::route::Xy;
use super::router::{Canvas, Mark};
use argio_catalog::{ElectricalRole, Polarity};
use argio_domain::{MAX_COORDINATE, Rotation};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Distância entre colunas e entre linhas.
const PITCH: i32 = 8;
/// Itens por linha quando não há ligações que indiquem a posição.
const LOOSE_PER_ROW: i32 = 8;
/// Quanto procurar além dos terminais a que os componentes novos se ligam.
const REACH: i32 = 24;
/// Maior quantidade de posições comparadas.
const MAX_CANDIDATES: i32 = 40_000;

/// Um componente, com as redes dos dois primeiros terminais. Um polo avulso repete a do único
/// terminal.
///
/// A ordem da lista resolve os empates, portanto não deve depender de identificadores aleatórios.
pub(super) struct Part {
    pub(super) role: ElectricalRole,
    pub(super) nets: [usize; 2],
    /// Se tem mais de dois terminais. Esses ficam na fileira dos soltos, e o traçado os liga.
    pub(super) extra: bool,
    /// Posições da origem e dos terminais, se o componente não puder sair do lugar.
    pub(super) fixed: Option<(Xy, [Xy; 2])>,
}

/// Lugar de um componente: índice na lista, origem e rotação.
pub(super) type Place = (usize, Xy, Rotation);

/// Escolhe lugares para os componentes que não são fixos. `wires` são os fios que permanecem.
pub(super) fn place(parts: &[Part], wires: &[Vec<Xy>]) -> Vec<Place> {
    let mut places = sketch(parts);
    let (dx, dy) = offset(parts, wires, &places);
    places.iter_mut().for_each(|(_, at, _)| *at = (at.0 + dx, at.1 + dy));
    places
}

/// Desenha só os componentes que se movem, a partir da origem da área.
fn sketch(parts: &[Part]) -> Vec<Place> {
    let movable = |index: &usize| parts[*index].fixed.is_none();
    let count = parts.iter().flat_map(|part| part.nets).max().map_or(0, |net| net + 1);
    let mut uses = vec![0; count];
    parts.iter().flat_map(|part| part.nets).for_each(|net| uses[net] += 1);
    let source = parts.iter().position(is_source);
    let pole = |sign: Polarity| {
        let found = parts.iter().find(
            |part| matches!(part.role, ElectricalRole::Pole { polarity, .. } if polarity == sign),
        );
        found.map(|part| part.nets[0])
    };
    let (plus, minus) = match source {
        Some(i) => (Some(parts[i].nets[0]), Some(parts[i].nets[1])),
        None => (pole(Polarity::Positive), pole(Polarity::Negative)),
    };
    let poles: Vec<_> =
        (0..parts.len()).filter(|&index| movable(&index) && is_pole(&parts[index])).collect();
    let (wired, loose): (Vec<_>, Vec<_>) = (0..parts.len())
        .filter(|index| movable(index) && Some(*index) != source && !is_pole(&parts[*index]))
        .partition(|&index| {
            !is_source(&parts[index])
                && !parts[index].extra
                && parts[index].nets.iter().any(|&n| uses[n] > 1)
        });

    let order = net_order(parts, count, plus, minus);
    let ends = |index: usize| {
        let [a, b] = parts[index].nets;
        if order[a] <= order[b] { (a, b) } else { (b, a) }
    };
    let mut by_order: Vec<_> = (0..count).collect();
    by_order.sort_unstable_by_key(|&net| order[net]);
    let mut below: Vec<Vec<usize>> = vec![vec![]; count];
    wired.iter().for_each(|&index| below[ends(index).0].push(index));
    below
        .iter_mut()
        .for_each(|list| list.sort_by_key(|&index| (precedence(parts[index].role), index)));
    let mut level = vec![0; count];
    for &net in &by_order {
        for &index in &below[net] {
            let down = ends(index).1;
            if Some(down) != minus {
                level[down] = level[down].max(level[net] + 1);
            }
        }
    }
    let last = wired.iter().map(|&index| level[ends(index).0]).max().unwrap_or(0);
    let row = |index: usize| {
        let (up, down) = ends(index);
        if is_load(parts[index].role) && Some(down) == minus { last } else { level[up] }
    };

    let mut places = Vec::new();
    let mut next_column = 0;
    if let Some(index) = source.filter(&movable) {
        places.push((index, (0, last / 2 * PITCH), Rotation::R0));
        next_column = 1;
    }
    // Os polos avulsos ficam acima do primeiro ramo, os positivos, e abaixo das cargas, os
    // negativos, com o terminal voltado para o circuito.
    let (mut above, mut below_loads) = (0, 0);
    for &index in &poles {
        let ElectricalRole::Pole { polarity, .. } = parts[index].role else { continue };
        let (column, y, rotation) = match polarity {
            Polarity::Positive => (&mut above, -PITCH, Rotation::R0),
            Polarity::Negative => (&mut below_loads, (last + 1) * PITCH, Rotation::R180),
        };
        places.push((index, (*column * PITCH, y), rotation));
        *column += 1;
    }
    let mut taken = BTreeSet::new();
    let mut reached = vec![false; count];
    for &start in &by_order {
        // Cada entrada é um ramo: componentes em paralelo, a coluna do que está acima e a linha
        // desse. Os componentes em paralelo ficam lado a lado.
        let mut pending: Vec<(Vec<usize>, Option<i32>, i32)> = Vec::new();
        let mut descend = |pending: &mut Vec<_>, net: usize, column: Option<i32>, from: i32| {
            if std::mem::replace(&mut reached[net], true) {
                return;
            }
            let mut branches: Vec<(Vec<usize>, Option<i32>, i32)> = Vec::new();
            for &index in &below[net] {
                let parallel = |other: &usize| ends(*other).1 == ends(index).1;
                match branches.iter_mut().find(|(branch, ..)| branch.iter().all(parallel)) {
                    Some((branch, ..)) => branch.push(index),
                    // Só o primeiro ramo continua na mesma coluna.
                    None => {
                        let column = column.filter(|_| branches.is_empty());
                        branches.push((vec![index], column, from));
                    }
                }
            }
            pending.extend(branches.into_iter().rev());
        };
        descend(&mut pending, start, None, -1);
        while let Some((branch, above, from)) = pending.pop() {
            let mut first = None;
            for &index in &branch {
                let (row, down) = (row(index), ends(index).1);
                // Um componente com os dois terminais na mesma rede pode ficar acima do anterior.
                let rows = row.min(from + 1)..=row;
                let free = |column: &i32| rows.clone().all(|r| !taken.contains(&(*column, r)));
                let above = above.filter(|_| first.is_none()).filter(free);
                let column = above.unwrap_or_else(|| {
                    next_column += 1;
                    next_column - 1
                });
                taken.extend(rows.map(|r| (column, r)));
                let [one, other] = parts[index].nets;
                let upside_down = one == down && other != down;
                let rotation = if upside_down { Rotation::R180 } else { Rotation::R0 };
                places.push((index, (column * PITCH, row * PITCH), rotation));
                first = first.or(Some((down, column, row)));
            }
            if let Some((down, column, row)) = first {
                descend(&mut pending, down, Some(column), row);
            }
        }
    }
    let first_row = if wired.is_empty() && places.is_empty() { 0 } else { last + 1 };
    for (position, index) in (0..).zip(loose) {
        let at = (position % LOOSE_PER_ROW * PITCH, (first_row + position / LOOSE_PER_ROW) * PITCH);
        places.push((index, at, Rotation::R0));
    }
    places
}

/// Posição de cada rede entre o positivo e o negativo. A rede que vem antes fica em cima.
fn net_order(
    parts: &[Part],
    count: usize,
    plus: Option<usize>,
    minus: Option<usize>,
) -> Vec<usize> {
    let mut beside: Vec<Vec<usize>> = vec![vec![]; count];
    for part in parts.iter().filter(|part| !is_source(part) && !is_pole(part) && !part.extra) {
        let [a, b] = part.nets;
        beside[a].push(b);
        beside[b].push(a);
    }
    let spread = |distance: &mut Vec<usize>, start: usize, stop: Option<usize>| {
        distance[start] = 0;
        let mut queue = VecDeque::from([start]);
        while let Some(net) = queue.pop_front() {
            if Some(net) == stop {
                continue;
            }
            for &next in &beside[net] {
                if distance[next] == usize::MAX {
                    distance[next] = distance[net] + 1;
                    queue.push_back(next);
                }
            }
        }
    };
    let (mut from_plus, mut from_minus) = (vec![usize::MAX; count], vec![usize::MAX; count]);
    if let Some(plus) = plus {
        spread(&mut from_plus, plus, minus);
    }
    if let Some(minus) = minus {
        spread(&mut from_minus, minus, plus);
    }
    for net in 0..count {
        if from_plus[net] == usize::MAX && Some(net) != minus {
            spread(&mut from_plus, net, minus);
        }
    }
    let mut nets: Vec<_> = (0..count).collect();
    nets.sort_unstable_by_key(|&net| {
        (Some(net) == minus, from_plus[net], Reverse(from_minus[net]), net)
    });
    let mut order = vec![0; count];
    nets.into_iter().enumerate().for_each(|(position, net)| order[net] = position);
    order
}

/// Deslocamento que põe o conjunto em lugar livre e perto do que já está desenhado.
fn offset(parts: &[Part], wires: &[Vec<Xy>], places: &[Place]) -> Xy {
    let fixed: Vec<_> = parts.iter().filter_map(|part| Some((part, part.fixed?))).collect();
    let drawn = || {
        let terminals = fixed.iter().flat_map(|(_, (at, ends))| [*at, ends[0], ends[1]]);
        terminals.chain(wires.iter().flatten().copied())
    };
    let Some((low, high)) = bounds(drawn()) else { return (0, 0) };
    let Some((first, last)) = bounds(places.iter().map(|(_, at, _)| *at)) else { return (0, 0) };
    let fits = |(dx, dy): &Xy| {
        let range = -MAX_COORDINATE..=MAX_COORDINATE;
        [first.0 + dx, last.0 + dx].iter().all(|x| range.contains(x))
            && [first.1 + dy, last.1 + dy].iter().all(|y| range.contains(y))
    };
    // À direita do desenho ou, se não couber na área, abaixo, à esquerda ou acima.
    let beside = [
        (high.0 + PITCH - first.0, low.1 + 2 - first.1),
        (low.0 - first.0, high.1 + PITCH - first.1),
        (low.0 - PITCH - last.0, low.1 + 2 - first.1),
        (low.0 - first.0, low.1 - PITCH - last.1),
    ];
    let beside = beside.into_iter().find(fits).unwrap_or(beside[0]);

    let mut targets: BTreeMap<usize, Vec<(Xy, Xy)>> = BTreeMap::new();
    for (part, (at, ends)) in &fixed {
        for (net, end) in part.nets.iter().zip(ends) {
            targets.entry(*net).or_default().push((*end, (end.0 - at.0, end.1 - at.1)));
        }
    }
    let mut links = Vec::new();
    for (index, at, rotation) in places {
        for (net, side) in parts[*index].nets.iter().zip([(0, -2), (0, 2)]) {
            let facing = rotation.apply(side);
            if let Some(targets) = targets.get(net) {
                links.push(((at.0 + facing.0, at.1 + facing.1), facing, targets));
            }
        }
    }
    let Some((near, far)) = bounds(links.iter().flat_map(|link| link.2).map(|(at, _)| *at)) else {
        return beside;
    };
    let size = (last.0 - first.0 + REACH, last.1 - first.1 + REACH);
    let region = [(near.0 - size.0, near.1 - size.1), (far.0 + size.0, far.1 + size.1)];
    let Some(mut busy) = Canvas::around(region, 0) else { return beside };
    for (_, (at, _)) in &fixed {
        block(&mut busy, *at, (5, 6));
    }
    for line in wires {
        let mut points = Vec::new();
        line.windows(2).for_each(|pair| busy.along(pair[0], pair[1], |at| points.push(at)));
        points.into_iter().for_each(|at| block(&mut busy, at, (2, 3)));
    }
    let x = (near.0 - REACH - last.0, far.0 + REACH - first.0);
    let y = (near.1 - REACH - last.1, far.1 + REACH - first.1);
    let mut step = 1;
    while ((x.1 - x.0) / step + 1).saturating_mul((y.1 - y.0) / step + 1) > MAX_CANDIDATES {
        step *= 2;
    }
    let stepped =
        |range: (i32, i32)| (range.0..=range.1).step_by(usize::try_from(step).unwrap_or(1));
    let candidates = stepped(y).flat_map(|dy| stepped(x).map(move |dx| (dx, dy)));
    let free = candidates.filter(fits).filter(|(dx, dy)| {
        places.iter().all(|(_, at, _)| !busy.is_blocked((at.0 + dx, at.1 + dy)))
    });
    let cost = |(dx, dy): Xy| -> i32 {
        let closest = |(end, facing, targets): &(Xy, Xy, &Vec<(Xy, Xy)>)| {
            let end = (end.0 + dx, end.1 + dy);
            targets.iter().map(|target| distance(end, *facing, *target)).min().unwrap_or(0)
        };
        links.iter().map(closest).sum()
    };
    // Entre lugares equivalentes, prefere o mais alto e depois o mais à direita.
    free.min_by_key(|&(dx, dy)| (cost((dx, dy)), dy, Reverse(dx))).unwrap_or(beside)
}

/// Distância entre um terminal novo e um fixo, menor quando a ligação segue a forma usual: em
/// série, um abaixo do outro; em paralelo, lado a lado.
fn distance(end: Xy, facing: Xy, (target, side): (Xy, Xy)) -> i32 {
    let delta = (end.0 - target.0, end.1 - target.1);
    let side = (side.0.signum(), side.1.signum());
    let along = delta.0 * side.0 + delta.1 * side.1;
    let across = (delta.0 * side.1 - delta.1 * side.0).abs();
    let opposite = (facing.0.signum(), facing.1.signum()) == (-side.0, -side.1);
    match opposite {
        true if along >= 2 => along + 2 * across,
        true => 8 + 3 * along.abs() + 2 * across,
        false => 2 * along.abs() + across,
    }
}

fn block(canvas: &mut Canvas, at: Xy, reach: Xy) {
    for y in -reach.1..=reach.1 {
        for x in -reach.0..=reach.0 {
            canvas.mark((at.0 + x, at.1 + y), Mark::Blocked);
        }
    }
}

/// Cantos do menor retângulo que contém os pontos.
pub(super) fn bounds(points: impl IntoIterator<Item = Xy>) -> Option<(Xy, Xy)> {
    let mut points = points.into_iter();
    let first = points.next()?;
    Some(points.fold((first, first), |(low, high), (x, y)| {
        ((low.0.min(x), low.1.min(y)), (high.0.max(x), high.1.max(y)))
    }))
}

fn is_source(part: &Part) -> bool {
    matches!(part.role, ElectricalRole::Source { .. })
}

fn is_pole(part: &Part) -> bool {
    matches!(part.role, ElectricalRole::Pole { .. })
}

fn is_load(role: ElectricalRole) -> bool {
    matches!(
        role,
        ElectricalRole::Coil { .. }
            | ElectricalRole::Latch { .. }
            | ElectricalRole::Impulse { .. }
            | ElectricalRole::Relay { .. }
            | ElectricalRole::Counter { .. }
            | ElectricalRole::Lamp { .. }
            | ElectricalRole::Sounder { .. }
            | ElectricalRole::Resistor { .. }
            | ElectricalRole::Brake { .. }
            | ElectricalRole::Solenoid { .. }
            | ElectricalRole::Emitter { .. }
    )
}

/// Ordem dos ramos, da esquerda para a direita: primeiro o comando, depois a sinalização.
fn precedence(role: ElectricalRole) -> u8 {
    match role {
        ElectricalRole::Source { .. } | ElectricalRole::Pole { .. } => 0,
        ElectricalRole::Button { .. } => 1,
        ElectricalRole::Contact { .. } | ElectricalRole::Diode { .. } => 2,
        ElectricalRole::Coil { .. }
        | ElectricalRole::Latch { .. }
        | ElectricalRole::Impulse { .. }
        | ElectricalRole::Relay { .. }
        | ElectricalRole::Solenoid { .. } => 3,
        ElectricalRole::Counter { .. } => 4,
        ElectricalRole::Lamp { .. } => 5,
        ElectricalRole::Sounder { .. } => 6,
        ElectricalRole::Resistor { .. } | ElectricalRole::Brake { .. } => 7,
        ElectricalRole::Emitter { .. } => 8,
        ElectricalRole::Block { .. }
        | ElectricalRole::Through { .. }
        | ElectricalRole::Mains { .. }
        | ElectricalRole::Motor { .. }
        | ElectricalRole::Transformer { .. }
        | ElectricalRole::ResistorBank { .. }
        | ElectricalRole::Starter { .. }
        | ElectricalRole::Converter { .. } => 9,
    }
}
