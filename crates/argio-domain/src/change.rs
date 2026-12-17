use crate::{Component, ComponentId, Junction, JunctionId, Wire, WireId};

/// Valor anterior e posterior de uma entidade.
///
/// Inserir é `before: None`, remover é `after: None` e editar preenche os dois.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replace<K, V> {
    /// Entidade alterada.
    pub id: K,
    /// Valor que o documento deve ter antes da mudança.
    pub before: Option<V>,
    /// Valor que o documento terá depois.
    pub after: Option<V>,
}

/// Uma edição completa e reversível do documento.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    /// Componentes alterados.
    pub components: Vec<Replace<ComponentId, Component>>,
    /// Junções alteradas.
    pub junctions: Vec<Replace<JunctionId, Junction>>,
    /// Fios alterados.
    pub wires: Vec<Replace<WireId, Wire>>,
}

impl Change {
    /// Se a mudança não altera nada.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.components.is_empty() && self.junctions.is_empty() && self.wires.is_empty()
    }

    /// A mudança que desfaz esta.
    #[must_use]
    pub fn inverse(self) -> Self {
        fn swap<K, V>(items: Vec<Replace<K, V>>) -> Vec<Replace<K, V>> {
            items
                .into_iter()
                .map(|r| Replace { id: r.id, before: r.after, after: r.before })
                .collect()
        }
        Self {
            components: swap(self.components),
            junctions: swap(self.junctions),
            wires: swap(self.wires),
        }
    }
}
