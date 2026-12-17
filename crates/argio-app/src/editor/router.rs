//! Procura de um traçado ortogonal em uma área do desenho.
//!
//! O caminho desvia de símbolos e terminais. Pode cruzar um fio de outra rede em ângulo reto, mas
//! nunca corre sobre ele nem dobra em cima dele, o que pareceria uma ligação.

use super::route::Xy;
use argio_domain::MAX_COORDINATE;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Maior lado da área em que um traçado é procurado.
const MAX_SIDE: i32 = 1_024;

const BEND: u32 = 3;
const CROSSING: u32 = 5;
const LABEL: u32 = 2;
const NEW_JUNCTION: u32 = 1;

/// O que ocupa um ponto da grade.
#[derive(Clone, Copy)]
pub(super) enum Mark {
    /// Símbolo, terminal, junção ou dobra de outra rede.
    Blocked,
    /// Fio horizontal de outra rede.
    Horizontal,
    /// Fio vertical de outra rede.
    Vertical,
    /// Espaço do rótulo de um símbolo. Pode ser usado, mas é evitado.
    Label,
    /// Ponto de partida. `true` se já houver um terminal ou uma junção nele.
    Start(bool),
    /// Ponto de chegada, como em [`Mark::Start`].
    Goal(bool),
}

const HORIZONTAL: u8 = 1;
const VERTICAL: u8 = 1 << 1;
const BLOCKED: u8 = 1 << 2;
const LABELED: u8 = 1 << 3;
const START: u8 = 1 << 4;
const GOAL: u8 = 1 << 5;
const NODE: u8 = 1 << 6;
const FOREIGN: u8 = HORIZONTAL | VERTICAL | BLOCKED;

const STEPS: [Xy; 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

#[derive(Clone)]
/// Área retangular do desenho com o que ocupa cada ponto.
pub(super) struct Canvas {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    cells: Vec<u8>,
}

impl Canvas {
    /// Área que contém os pontos, com margem. `None` se for grande demais para procurar.
    pub(super) fn around(points: impl IntoIterator<Item = Xy>, margin: i32) -> Option<Self> {
        let mut points = points.into_iter();
        let first = points.next()?;
        let (mut low, mut high) = (first, first);
        for (x, y) in points {
            low = (low.0.min(x), low.1.min(y));
            high = (high.0.max(x), high.1.max(y));
        }
        let clamp = |value: i32| value.clamp(-MAX_COORDINATE, MAX_COORDINATE);
        let (left, top) = (clamp(low.0 - margin), clamp(low.1 - margin));
        let width = clamp(high.0 + margin) - left + 1;
        let height = clamp(high.1 + margin) - top + 1;
        if width > MAX_SIDE || height > MAX_SIDE {
            return None;
        }
        let cells = vec![0; usize::try_from(width * height).ok()?];
        Some(Self { left, top, width, height, cells })
    }

    /// Se algum ponto do retângulo está na área.
    pub(super) fn reaches(&self, low: Xy, high: Xy) -> bool {
        low.0 < self.left + self.width
            && high.0 >= self.left
            && low.1 < self.top + self.height
            && high.1 >= self.top
    }

    fn index(&self, (x, y): Xy) -> Option<usize> {
        let (x, y) = (x - self.left, y - self.top);
        let inside = (0..self.width).contains(&x) && (0..self.height).contains(&y);
        if inside { usize::try_from(y * self.width + x).ok() } else { None }
    }

    fn point(&self, index: usize) -> Xy {
        let index = i32::try_from(index).unwrap_or_default();
        (self.left + index % self.width, self.top + index / self.width)
    }

    /// Marca um ponto. Marcar primeiro o que é de outras redes: um ponto ocupado por elas não
    /// serve de partida nem de chegada.
    pub(super) fn mark(&mut self, at: Xy, mark: Mark) {
        let Some(index) = self.index(at) else { return };
        let cell = &mut self.cells[index];
        let end = |flag: u8, node: bool| if node { flag | NODE } else { flag };
        *cell |= match mark {
            Mark::Blocked => BLOCKED,
            Mark::Horizontal => HORIZONTAL,
            Mark::Vertical => VERTICAL,
            Mark::Label => LABELED,
            Mark::Start(_) | Mark::Goal(_) if *cell & FOREIGN != 0 => 0,
            Mark::Start(node) => end(START, node),
            Mark::Goal(node) => end(GOAL, node),
        };
    }

    /// Se o ponto está na área e foi marcado com [`Mark::Blocked`].
    pub(super) fn is_blocked(&self, at: Xy) -> bool {
        self.index(at).is_some_and(|index| self.cells[index] & BLOCKED != 0)
    }

    /// Chama a função para cada ponto da grade por onde o segmento passa dentro da área.
    pub(super) fn along(&self, a: Xy, b: Xy, mut visit: impl FnMut(Xy)) {
        let delta = (b.0 - a.0, b.1 - a.1);
        let steps = gcd(delta.0.unsigned_abs(), delta.1.unsigned_abs());
        let Ok(steps) = i32::try_from(steps) else { return };
        if steps == 0 {
            return visit(a);
        }
        let unit = (delta.0 / steps, delta.1 / steps);
        let (mut first, mut last) = (0, steps);
        let axes = [(a.0, unit.0, self.left, self.width), (a.1, unit.1, self.top, self.height)];
        for (start, unit, low, size) in axes {
            let (low, high) = (low - start, low + size - 1 - start);
            match unit.signum() {
                0 if low > 0 || high < 0 => return,
                0 => {}
                1 => {
                    first = first.max(-(-low).div_euclid(unit));
                    last = last.min(high.div_euclid(unit));
                }
                _ => {
                    first = first.max(-high.div_euclid(-unit));
                    last = last.min((-low).div_euclid(-unit));
                }
            }
        }
        for step in first..=last {
            visit((a.0 + unit.0 * step, a.1 + unit.1 * step));
        }
    }

    /// O melhor caminho entre uma partida e uma chegada, só com os pontos onde muda de direção.
    ///
    /// Entre caminhos equivalentes, a escolha é sempre a mesma.
    pub(super) fn path(&self) -> Option<Vec<Xy>> {
        let estimate = self.estimate()?;
        // Um estado é um ponto e a direção de chegada a ele.
        let mut costs = vec![u32::MAX; self.cells.len() * 4];
        let mut previous = vec![u32::MAX; costs.len()];
        let mut queue = BinaryHeap::new();
        for (index, cell) in self.cells.iter().enumerate().filter(|(_, cell)| **cell & START != 0) {
            let cost = if cell & NODE == 0 { NEW_JUNCTION } else { 0 };
            for (direction, step) in STEPS.iter().enumerate() {
                // A partida não tem direção anterior, então cada saída entra sem custo de dobra.
                self.advance(index, direction, *step, cost, |next, cost| {
                    let state = next * 4 + direction;
                    if cost < costs[state] {
                        costs[state] = cost;
                        previous[state] = u32::try_from(index * 4).unwrap_or(u32::MAX);
                        queue.push(Reverse((cost + estimate(self.point(next)), state)));
                    }
                });
            }
        }
        while let Some(Reverse((total, state))) = queue.pop() {
            let (index, direction) = (state / 4, state % 4);
            let cost = costs[state];
            if total != cost + estimate(self.point(index)) {
                continue;
            }
            if self.cells[index] & GOAL != 0 {
                return Some(self.corners(state, &previous));
            }
            for (turn, step) in
                STEPS.iter().enumerate().filter(|(turn, _)| turn % 4 != (direction + 2) % 4)
            {
                let cost = if turn == direction { cost } else { cost + BEND };
                self.advance(index, turn, *step, cost, |next, cost| {
                    let state_next = next * 4 + turn;
                    if cost < costs[state_next] {
                        costs[state_next] = cost;
                        previous[state_next] = u32::try_from(state).unwrap_or(u32::MAX);
                        queue.push(Reverse((cost + estimate(self.point(next)), state_next)));
                    }
                });
            }
        }
        None
    }

    /// Tenta um passo e informa o ponto seguinte e o custo acumulado.
    fn advance(
        &self,
        index: usize,
        direction: usize,
        step: Xy,
        cost: u32,
        mut reached: impl FnMut(usize, u32),
    ) {
        let (x, y) = self.point(index);
        let Some(next) = self.index((x + step.0, y + step.1)) else { return };
        let (here, there) = (self.cells[index], self.cells[next]);
        let (along, across) = if direction.is_multiple_of(2) {
            (HORIZONTAL, VERTICAL)
        } else {
            (VERTICAL, HORIZONTAL)
        };
        if (here | there) & along != 0 || there & (BLOCKED | START) != 0 {
            return;
        }
        let mut cost = cost + 1;
        if there & across != 0 {
            cost += CROSSING;
        }
        if there & LABELED != 0 {
            cost += LABEL;
        }
        if there & (GOAL | NODE) == GOAL {
            cost += NEW_JUNCTION;
        }
        reached(next, cost);
    }

    /// Distância mínima até o retângulo que contém as chegadas.
    fn estimate(&self) -> Option<impl Fn(Xy) -> u32 + use<>> {
        let goals = self.cells.iter().enumerate().filter(|(_, cell)| **cell & GOAL != 0);
        let mut goals = goals.map(|(index, _)| self.point(index));
        let first = goals.next()?;
        let (low, high) = goals.fold((first, first), |(low, high), (x, y)| {
            ((low.0.min(x), low.1.min(y)), (high.0.max(x), high.1.max(y)))
        });
        let outside = |value: i32, low: i32, high: i32| value.abs_diff(value.clamp(low, high));
        Some(move |(x, y): Xy| outside(x, low.0, high.0) + outside(y, low.1, high.1))
    }

    fn corners(&self, end: usize, previous: &[u32]) -> Vec<Xy> {
        let mut line = vec![self.point(end / 4)];
        let mut state = end;
        while let Ok(before) = usize::try_from(previous[state])
            && previous[state] != u32::MAX
        {
            let at = self.point(before / 4);
            if self.cells[before / 4] & START != 0 {
                line.push(at);
                break;
            }
            if before % 4 != state % 4 {
                line.push(at);
            }
            state = before;
        }
        line.reverse();
        line
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas(start: Xy, goal: Xy, marks: &[(Xy, Mark)]) -> Canvas {
        let mut canvas = Canvas::around([start, goal], 10).unwrap();
        marks.iter().for_each(|(at, mark)| canvas.mark(*at, *mark));
        canvas.mark(start, Mark::Start(true));
        canvas.mark(goal, Mark::Goal(true));
        canvas
    }

    #[test]
    fn path_should_have_as_few_corners_as_possible() {
        assert_eq!(canvas((0, 0), (9, 0), &[]).path().unwrap(), [(0, 0), (9, 0)]);
        assert_eq!(canvas((0, 0), (9, 5), &[]).path().unwrap().len(), 3);
    }

    #[test]
    fn path_should_go_around_symbols() {
        let wall: Vec<_> = (-3..=3).map(|y| ((4, y), Mark::Blocked)).collect();
        let path = canvas((0, 0), (9, 0), &wall).path().unwrap();
        assert_eq!(path.len(), 4);
        assert!(path.iter().any(|(_, y)| y.abs() == 4), "{path:?}");
    }

    #[test]
    fn path_should_cross_another_wire_but_never_follow_or_bend_on_it() {
        let wall: Vec<_> = (-30..=30).map(|y| ((4, y), Mark::Vertical)).collect();
        let path = canvas((0, 0), (9, 5), &wall).path().unwrap();
        assert!(path.iter().all(|(x, _)| *x != 4), "{path:?}");
        let along: Vec<_> = (1..9).map(|x| ((x, 0), Mark::Horizontal)).collect();
        let path = canvas((0, 0), (9, 0), &along).path().unwrap();
        assert!(path.len() > 2, "{path:?}");
    }

    #[test]
    fn closed_area_should_have_no_path() {
        let ring = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|at| (at, Mark::Blocked));
        assert_eq!(canvas((0, 0), (9, 0), &ring).path(), None);
        assert_eq!(canvas((0, 0), (9, 0), &[((9, 0), Mark::Blocked)]).path(), None);
    }

    #[test]
    fn along_should_visit_only_the_points_inside_the_area() {
        let canvas = Canvas::around([(0, 0), (4, 4)], 0).unwrap();
        let visit = |a, b| {
            let mut seen = vec![];
            canvas.along(a, b, |at| seen.push(at));
            seen
        };
        assert_eq!(visit((-100_000, 2), (100_000, 2)).len(), 5);
        assert_eq!(visit((100_000, 2), (-100_000, 2)).len(), 5);
        assert_eq!(visit((3, -9), (3, 2)), [(3, 0), (3, 1), (3, 2)]);
        assert_eq!(visit((-1, 0), (3, 8)), [(0, 2), (1, 4)]);
        assert_eq!(visit((3, 8), (-1, 0)), [(1, 4), (0, 2)]);
        assert!(visit((9, 0), (9, 4)).is_empty());
        assert_eq!(visit((1, 1), (1, 1)), [(1, 1)]);
    }

    #[test]
    fn huge_area_should_not_be_searched() {
        assert!(Canvas::around([(-100_000, 0), (100_000, 0)], 10).is_none());
    }
}
