use crate::{Component, ComponentId, Junction, JunctionId, TitleBlock, Wire, WireId};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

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
    /// O carimbo, antes e depois.
    pub title: Option<(TitleBlock, TitleBlock)>,
}

impl Change {
    /// Se a mudança não altera nada.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
            && self.junctions.is_empty()
            && self.wires.is_empty()
            && self.title.is_none()
    }

    /// A mudança que equivale a aplicar esta e depois a outra.
    ///
    /// Uma entidade alterada pelas duas aparece uma única vez. Se voltar ao valor inicial, não
    /// aparece.
    #[must_use]
    pub fn then(self, next: Self) -> Self {
        fn join<K: Ord + Clone, V: PartialEq>(
            first: Vec<Replace<K, V>>,
            next: Vec<Replace<K, V>>,
        ) -> Vec<Replace<K, V>> {
            let mut all: BTreeMap<K, (Option<V>, Option<V>)> =
                first.into_iter().map(|r| (r.id, (r.before, r.after))).collect();
            for Replace { id, before, after } in next {
                match all.entry(id) {
                    Entry::Occupied(mut entry) => entry.get_mut().1 = after,
                    Entry::Vacant(entry) => drop(entry.insert((before, after))),
                }
            }
            let changed = all.into_iter().filter(|(_, (before, after))| before != after);
            changed.map(|(id, (before, after))| Replace { id, before, after }).collect()
        }
        Self {
            components: join(self.components, next.components),
            junctions: join(self.junctions, next.junctions),
            wires: join(self.wires, next.wires),
            title: match (self.title, next.title) {
                (Some((before, _)), Some((_, after))) => {
                    (before != after).then_some((before, after))
                }
                (first, next) => first.or(next),
            },
        }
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
            title: self.title.map(|(before, after)| (after, before)),
        }
    }
}
