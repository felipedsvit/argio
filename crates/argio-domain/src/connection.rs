use crate::{Choice, ComponentId, JunctionId, Point, TerminalKey};

/// Ponto que une fios.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Junction {
    /// Posição no desenho.
    pub at: Point,
}

/// Onde um fio termina.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Endpoint {
    /// Um terminal de um componente.
    Terminal(ComponentId, TerminalKey),
    /// Uma junção.
    Junction(JunctionId),
}

/// Ligação entre duas extremidades. Só elas formam a rede elétrica.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wire {
    /// Primeira extremidade.
    pub from: Endpoint,
    /// Segunda extremidade.
    pub to: Endpoint,
    /// Vértices intermediários do traçado. Não afetam a conectividade.
    pub points: Vec<Point>,
    /// Tipo de condutor, como fase ou neutro. `None` é um fio comum.
    pub conductor: Option<Choice>,
}

impl Wire {
    /// As duas extremidades.
    #[must_use]
    pub fn ends(&self) -> [&Endpoint; 2] {
        [&self.from, &self.to]
    }
}
