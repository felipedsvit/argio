/// Conjuntos disjuntos de redes. O representante é sempre o menor índice do conjunto.
pub(crate) struct Nets(Vec<u32>);

impl Nets {
    pub(crate) fn new(count: u32) -> Self {
        Self((0..count).collect())
    }

    pub(crate) fn find(&mut self, mut net: u32) -> u32 {
        while self.0[net as usize] != net {
            let grandparent = self.0[self.0[net as usize] as usize];
            self.0[net as usize] = grandparent;
            net = grandparent;
        }
        net
    }

    pub(crate) fn union(&mut self, a: u32, b: u32) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a.max(b) as usize] = a.min(b);
    }
}

const NONE: u32 = u32::MAX;

/// Indica, para cada aresta, se ela está em algum caminho simples entre `from` e `to`.
///
/// Equivale a pertencer ao mesmo bloco biconexo de uma aresta virtual entre os dois vértices.
/// A busca é iterativa, para não estourar a pilha, e distingue arestas paralelas.
pub(crate) fn edges_between(nets: u32, edges: &[(u32, u32)], from: u32, to: u32) -> Vec<bool> {
    let (first, adjacent) = adjacency(nets, edges);
    let mut next = first.clone();
    let mut discovered = vec![NONE; nets as usize];
    let mut low = vec![0u32; nets as usize];
    // A aresta virtual é percorrida primeiro: `from` é a raiz e `to`, seu único filho.
    discovered[from as usize] = 0;
    discovered[to as usize] = 1;
    let mut time = 2;
    let mut open: Vec<u32> = Vec::new();
    let mut path = vec![(to, NONE, 0usize)];
    while let Some(&(net, via, mark)) = path.last() {
        let u = net as usize;
        if next[u] < first[u + 1] {
            let (neighbour, edge) = adjacent[next[u]];
            next[u] += 1;
            let v = neighbour as usize;
            if edge == via {
                continue;
            }
            if discovered[v] == NONE {
                discovered[v] = time;
                low[v] = time;
                time += 1;
                path.push((neighbour, edge, open.len()));
                open.push(edge);
            } else if discovered[v] < discovered[u] {
                open.push(edge);
                low[u] = low[u].min(discovered[v]);
            }
        } else {
            path.pop();
            if let Some(&(parent, ..)) = path.last() {
                let p = parent as usize;
                if low[u] >= discovered[p] {
                    // O trecho só se liga ao resto por `parent`: não leva ao outro polo.
                    open.truncate(mark);
                } else {
                    low[p] = low[p].min(low[u]);
                }
            }
        }
    }
    let mut on_path = vec![false; edges.len()];
    for edge in open {
        on_path[edge as usize] = true;
    }
    on_path
}

/// Lista de adjacência compacta: os vizinhos de `n` ficam em `adjacent[first[n]..first[n + 1]]`.
fn adjacency(nets: u32, edges: &[(u32, u32)]) -> (Vec<usize>, Vec<(u32, u32)>) {
    let real = || (0u32..).zip(edges).filter(|(_, (a, b))| a != b);
    let mut first = vec![0usize; nets as usize + 1];
    for (_, &(a, b)) in real() {
        first[a as usize + 1] += 1;
        first[b as usize + 1] += 1;
    }
    for i in 1..first.len() {
        first[i] += first[i - 1];
    }
    let mut free = first.clone();
    let mut adjacent = vec![(0, 0); first[nets as usize]];
    for (edge, &(a, b)) in real() {
        for (u, v) in [(a, b), (b, a)] {
            adjacent[free[u as usize]] = (v, edge);
            free[u as usize] += 1;
        }
    }
    (first, adjacent)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gerador xorshift com semente fixa.
    struct Random(u64);

    impl Random {
        fn below(&mut self, limit: u32) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            u32::try_from(self.0 % u64::from(limit)).unwrap()
        }
    }

    fn walk(
        at: u32,
        edges: &[(u32, u32)],
        nets: &mut Vec<u32>,
        used: &mut Vec<usize>,
        out: &mut [bool],
    ) {
        if at == 1 {
            used.iter().for_each(|&e| out[e] = true);
            return;
        }
        for (i, &(a, b)) in edges.iter().enumerate() {
            let next = if a == at {
                b
            } else if b == at {
                a
            } else {
                continue;
            };
            if !nets.contains(&next) {
                nets.push(next);
                used.push(i);
                walk(next, edges, nets, used, out);
                nets.pop();
                used.pop();
            }
        }
    }

    #[test]
    fn edges_between_should_match_enumeration_of_simple_paths() {
        let mut random = Random(0x9E37_79B9_7F4A_7C15);
        let mut with_path = 0;
        for _ in 0..50_000 {
            let nets = 2 + random.below(6);
            let edges: Vec<_> =
                (0..random.below(11)).map(|_| (random.below(nets), random.below(nets))).collect();
            let mut expected = vec![false; edges.len()];
            walk(0, &edges, &mut vec![0], &mut vec![], &mut expected);
            with_path += usize::from(expected.contains(&true));
            assert_eq!(edges_between(nets, &edges, 0, 1), expected, "{edges:?}");
        }
        assert!(with_path > 10_000, "a amostra quase não tem caminhos: {with_path}");
    }

    #[test]
    fn edges_between_should_handle_a_long_chain() {
        let nets = 200_000;
        let edges: Vec<_> = (1..nets).map(|n| (n, if n + 1 == nets { 0 } else { n + 1 })).collect();
        assert!(edges_between(nets, &edges, 0, 1).iter().all(|&e| e));
    }
}
