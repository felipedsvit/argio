//! Como um componente é citado: pelo rótulo ou, se o rótulo se repete, pelo identificador.

use crate::Problem;
use argio_app::model::{ComponentId, Document, Endpoint, TerminalKey, terminals};
use std::collections::BTreeMap;

/// Procura um componente por rótulo ou identificador.
pub(crate) fn component(document: &Document, text: &str) -> Result<ComponentId, Problem> {
    let same = |id: &ComponentId| id.as_str() == text;
    let found: Vec<_> = document
        .components()
        .iter()
        .filter(|(id, component)| component.label.as_str() == text || same(id))
        .map(|(id, _)| id)
        .collect();
    match found[..] {
        [id] => Ok(id.clone()),
        [] => {
            Err(Problem::new("unknown_component", "there is no component with this label")
                .detail(text))
        }
        _ => Err(Problem::new("ambiguous_label", "more than one component matches; use the id")
            .about(document, found)
            .detail(text)),
    }
}

/// Procura um terminal escrito como `K1.A1`. O rótulo pode conter pontos.
pub(crate) fn terminal(document: &Document, text: &str) -> Result<Endpoint, Problem> {
    let Some((label, name)) = text.rsplit_once('.') else {
        return Err(Problem::new(
            "invalid_terminal",
            "write a terminal as label.terminal, for example K1.A1",
        )
        .detail(text));
    };
    let id = component(document, label)?;
    let known = terminals(&document.components()[&id]).any(|(known, _)| known == name);
    match TerminalKey::try_from(name) {
        Ok(terminal) if known => Ok(Endpoint::Terminal(id, terminal)),
        _ => Err(Problem::new("unknown_terminal", "this component has no such terminal")
            .about(document, [&id])
            .detail(text)),
    }
}

/// Nome com que cada componente pode ser citado de volta.
pub(crate) struct Names<'a> {
    document: &'a Document,
    uses: BTreeMap<&'a str, usize>,
}

impl<'a> Names<'a> {
    pub(crate) fn new(document: &'a Document) -> Self {
        let mut uses = BTreeMap::new();
        for (id, component) in document.components() {
            *uses.entry(component.label.as_str()).or_default() += 1;
            // Um rótulo igual ao identificador de outro componente também é ambíguo.
            if id.as_str() != component.label.as_str() {
                *uses.entry(id.as_str()).or_default() += 1;
            }
        }
        Self { document, uses }
    }

    pub(crate) fn of(&self, id: &ComponentId) -> String {
        let label = self.document.components().get(id).map(|c| c.label.as_str());
        label.filter(|label| self.uses[label] == 1).unwrap_or(id.as_str()).to_owned()
    }
}
