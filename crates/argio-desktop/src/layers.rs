//! Camadas: o que a pessoa escolheu esconder na janela, pelo tipo de condutor do fio e pela cor
//! do componente (ADR-028).
//!
//! O estado vale só para a janela aberta. Esconder não apaga nada, não muda o projeto e não muda a
//! simulação: só deixa de desenhar e de responder ao mouse. O teclado e o leitor de tela seguem
//! alcançando o que está escondido, que é anunciado como oculto.

use argio_app::model::{CONDUCTORS, Component, Document, Endpoint, JunctionId, Wire, definitions};
use std::collections::BTreeSet;

/// Uma camada: um tipo de condutor ou uma cor de componente.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// Os fios desse tipo de condutor, como `phase`.
    Conductor(&'static str),
    /// Os componentes dessa cor, como `red`. Um componente sem cor escolhida não tem camada.
    Color(&'static str),
}

/// O que está escondido.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layers {
    hidden: BTreeSet<Layer>,
}

impl Layers {
    /// Todas as camadas, na ordem do catálogo: primeiro os condutores, depois as cores.
    pub fn all() -> Vec<Layer> {
        let mut colors: Vec<&'static str> = Vec::new();
        for definition in definitions() {
            for color in definition.role.colors() {
                if !colors.contains(color) {
                    colors.push(color);
                }
            }
        }
        let conductors = CONDUCTORS.iter().map(|key| Layer::Conductor(key));
        conductors.chain(colors.into_iter().map(Layer::Color)).collect()
    }

    /// Se a camada está escondida.
    pub fn is_hidden(&self, layer: Layer) -> bool {
        self.hidden.contains(&layer)
    }

    /// Esconde a camada, ou a mostra de novo.
    pub fn toggle(&mut self, layer: Layer) {
        if !self.hidden.remove(&layer) {
            self.hidden.insert(layer);
        }
    }

    /// Mostra tudo.
    pub fn show_all(&mut self) {
        self.hidden.clear();
    }

    /// Quantas camadas estão escondidas.
    pub fn count(&self) -> usize {
        self.hidden.len()
    }

    /// Se o fio está escondido pelo condutor.
    pub fn hides_wire(&self, wire: &Wire) -> bool {
        wire.conductor.as_ref().is_some_and(|conductor| {
            CONDUCTORS
                .iter()
                .find(|key| **key == conductor.as_str())
                .is_some_and(|key| self.is_hidden(Layer::Conductor(key)))
        })
    }

    /// Se a junção está escondida: tem fios, e todos estão escondidos.
    pub fn hides_junction(&self, document: &Document, id: &JunctionId) -> bool {
        let end = Endpoint::Junction(id.clone());
        let mut touching = document.wires().values().filter(|wire| wire.ends().contains(&&end));
        let first = touching.next();
        first.is_some_and(|first| self.hides_wire(first) && touching.all(|w| self.hides_wire(w)))
    }

    /// Se o componente está escondido pela cor.
    pub fn hides_component(&self, component: &Component) -> bool {
        let Some(color) = &component.color else { return false };
        self.hidden.iter().any(|layer| matches!(layer, Layer::Color(key) if *key == color.as_str()))
    }
}

#[cfg(test)]
mod tests;
