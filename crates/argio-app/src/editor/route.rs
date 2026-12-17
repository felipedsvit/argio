//! Traçado dos fios, como uma linha que inclui as duas extremidades.
//!
//! As posições são pares de `i32` porque um terminal na borda passa dos limites de
//! [`argio_domain::Point`].

pub(super) type Xy = (i32, i32);

/// Divide a linha em um ponto por onde ela passa, e devolve as duas partes com as extremidades.
///
/// `None` se a linha não passar pelo ponto ou já começar ou terminar nele.
pub(super) fn split(line: &[Xy], at: Xy) -> Option<(Vec<Xy>, Vec<Xy>)> {
    if line.first() == Some(&at) || line.last() == Some(&at) {
        return None;
    }
    let index = line.windows(2).position(|pair| on_segment(pair[0], pair[1], at))?;
    let mut before = line[..=index].to_vec();
    before.push(at);
    let mut after = vec![at];
    // Um vértice exatamente no ponto dá lugar à junção.
    after.extend(line[index + 1..].iter().skip_while(|vertex| **vertex == at));
    Some((before, after))
}

/// Adapta a linha a extremidades que mudaram de lugar. Segmentos ortogonais continuam ortogonais.
pub(super) fn reroute(line: &[Xy], from: Xy, to: Xy) -> Vec<Xy> {
    let (Some(&old_from), Some(&old_to)) = (line.first(), line.last()) else {
        return vec![from, to];
    };
    let delta = (from.0 - old_from.0, from.1 - old_from.1);
    if delta == (to.0 - old_to.0, to.1 - old_to.1) {
        return line.iter().map(|(x, y)| (x + delta.0, y + delta.1)).collect();
    }
    let mut line = simplify(line);
    for end in [from, to] {
        if line[0] != end {
            follow(&mut line, end);
            line = simplify(&line);
        }
        line.reverse();
    }
    line
}

/// Leva o início da linha, já simplificada, para outro ponto.
fn follow(line: &mut Vec<Xy>, start: Xy) {
    let (old, next) = (line[0], line[1]);
    line[0] = start;
    let (vertical, horizontal) = (old.0 == next.0, old.1 == next.1);
    if line.len() > 2 {
        if vertical {
            line[1].0 = start.0;
        } else if horizontal {
            line[1].1 = start.1;
        }
    } else if vertical {
        let middle = i32::midpoint(start.1, next.1);
        line.splice(1..1, [(start.0, middle), (next.0, middle)]);
    } else if horizontal {
        let middle = i32::midpoint(start.0, next.0);
        line.splice(1..1, [(middle, start.1), (middle, next.1)]);
    }
}

/// Retira vértices repetidos e os que estão no meio de um trecho reto. Mantém as extremidades.
pub(super) fn simplify(line: &[Xy]) -> Vec<Xy> {
    let mut kept: Vec<Xy> = Vec::with_capacity(line.len());
    for (index, &vertex) in line.iter().enumerate() {
        while let [.., before, last] = kept[..]
            && cross(before, last, vertex) == 0
        {
            kept.pop();
        }
        if kept.last() != Some(&vertex) || index == line.len() - 1 {
            kept.push(vertex);
        }
    }
    kept
}

fn on_segment(a: Xy, b: Xy, at: Xy) -> bool {
    let within = |a: i32, b: i32, at: i32| (a.min(b)..=a.max(b)).contains(&at);
    cross(a, b, at) == 0 && within(a.0, b.0, at.0) && within(a.1, b.1, at.1)
}

/// Zero quando os três pontos estão na mesma reta. Os produtos não cabem em `i32` (ADR-002).
fn cross(a: Xy, b: Xy, c: Xy) -> i64 {
    let delta = |from: i32, to: i32| i64::from(to) - i64::from(from);
    delta(a.0, b.0) * delta(a.1, c.1) - delta(a.1, b.1) * delta(a.0, c.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_should_keep_the_path_and_drop_the_vertex_at_the_point() {
        let line = [(0, 0), (0, 4), (6, 4)];
        assert_eq!(
            split(&line, (0, 2)),
            Some((vec![(0, 0), (0, 2)], vec![(0, 2), (0, 4), (6, 4)]))
        );
        assert_eq!(split(&line, (0, 4)), Some((vec![(0, 0), (0, 4)], vec![(0, 4), (6, 4)])));
        assert_eq!(
            split(&line, (3, 4)),
            Some((vec![(0, 0), (0, 4), (3, 4)], vec![(3, 4), (6, 4)]))
        );
        for outside in [(0, 0), (6, 4), (1, 2), (0, 5), (7, 4)] {
            assert_eq!(split(&line, outside), None, "{outside:?}");
        }
    }

    #[test]
    fn split_should_be_exact_on_long_diagonals() {
        let line = [(-100_000, -100_000), (100_000, 99_999)];
        assert_eq!(split(&line, (0, 0)), None);
        assert!(split(&[(-100_000, -100_000), (100_000, 100_000)], (1, 1)).is_some());
    }

    #[test]
    fn reroute_should_adjust_only_the_neighbour_of_the_end_that_moved() {
        let line = [(0, 0), (0, 4), (6, 4), (6, 9)];
        assert_eq!(reroute(&line, (2, 1), (6, 9)), [(2, 1), (2, 4), (6, 4), (6, 9)]);
        assert_eq!(reroute(&line, (0, 0), (9, 8)), [(0, 0), (0, 4), (9, 4), (9, 8)]);
        assert_eq!(reroute(&line, (1, 1), (7, 10)), [(1, 1), (1, 5), (7, 5), (7, 10)]);
    }

    #[test]
    fn reroute_should_bend_a_straight_wire() {
        assert_eq!(reroute(&[(0, 0), (0, 8)], (5, 0), (0, 8)), [(5, 0), (5, 4), (0, 4), (0, 8)]);
        assert_eq!(reroute(&[(0, 0), (8, 0)], (0, 3), (8, 0)), [(0, 3), (4, 3), (4, 0), (8, 0)]);
        assert_eq!(reroute(&[(0, 0), (0, 8)], (0, 2), (0, 8)), [(0, 2), (0, 8)]);
        assert_eq!(reroute(&[(0, 0), (3, 8)], (1, 0), (3, 8)), [(1, 0), (3, 8)]);
    }

    #[test]
    fn simplify_should_keep_both_ends_even_when_they_meet() {
        assert_eq!(simplify(&[(0, 0), (0, 0)]), [(0, 0), (0, 0)]);
        assert_eq!(simplify(&[(0, 0), (0, 2), (0, 2), (0, 5), (3, 5)]), [(0, 0), (0, 5), (3, 5)]);
        assert_eq!(simplify(&[(0, 0), (4, 0), (0, 0)]), [(0, 0), (0, 0)]);
    }
}
