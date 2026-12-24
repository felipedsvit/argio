use crate::{CONDUCTORS, ElectricalRole, find};
use argio_domain::{
    Change, Choice, Component, ComponentId, Document, DomainError, Endpoint, TerminalKey, TypeKey,
    WireId,
};

/// Motivo pelo qual o catálogo recusou um documento.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CatalogError {
    /// O tipo do componente não existe nesta versão.
    #[error("component {id} has unknown type {kind:?}")]
    UnknownType {
        /// Componente afetado.
        id: ComponentId,
        /// Tipo informado.
        kind: TypeKey,
    },
    /// Um fio usa um terminal que o tipo não tem.
    #[error("component {id} has no terminal {terminal}")]
    UnknownTerminal {
        /// Componente afetado.
        id: ComponentId,
        /// Terminal informado.
        terminal: TerminalKey,
    },
    /// A cor não existe para o tipo do componente.
    #[error("component {id} has no color {color}")]
    UnknownColor {
        /// Componente afetado.
        id: ComponentId,
        /// Cor informada.
        color: Choice,
    },
    /// O tipo de condutor não existe.
    #[error("wire {id} has unknown conductor {conductor}")]
    UnknownConductor {
        /// Fio afetado.
        id: WireId,
        /// Tipo informado.
        conductor: Choice,
    },
    /// Um componente que não é contato informa uma bobina.
    #[error("component {0} is not a contact and cannot be linked to a coil")]
    NotAContact(ComponentId),
    /// O componente informa atrasos, mas o tipo não os aceita.
    #[error("component {0} does not accept delays")]
    DelayNotAccepted(ComponentId),
    /// O componente não aceita o campo de exibição.
    #[error("display field is not accepted by {0}")]
    DisplayNotAccepted(ComponentId),
    /// O contato aponta para algo que não é bobina.
    #[error("contact {contact} is linked to {target}, which is not a coil")]
    NotACoil {
        /// Contato afetado.
        contact: ComponentId,
        /// Alvo do vínculo.
        target: ComponentId,
    },
}

/// Motivo pelo qual uma mudança foi recusada.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ChangeError {
    /// O domínio recusou a mudança.
    #[error(transparent)]
    Domain(#[from] DomainError),
    /// O catálogo recusou o resultado da mudança.
    #[error(transparent)]
    Catalog(#[from] CatalogError),
}

/// Documento que passou pelo catálogo. Só [`check`] o constrói, exceto um documento vazio.
///
/// Garante tipos, terminais e vínculos corretos. Pendências que só impedem a simulação, como um
/// contato sem bobina, continuam permitidas.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckedDocument(Document);

impl CheckedDocument {
    /// O documento verificado.
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.0
    }

    /// Componentes com o papel elétrico de cada um, em ordem de identificador.
    pub fn roles(&self) -> impl Iterator<Item = (&ComponentId, &Component, ElectricalRole)> {
        // Nenhum componente fica de fora: um tipo desconhecido não chega a um `CheckedDocument`.
        self.0.components().iter().filter_map(|(id, c)| Some((id, c, find(&c.kind)?.role)))
    }

    /// Aplica uma mudança inteira. Em caso de erro, o documento permanece como estava.
    ///
    /// # Errors
    ///
    /// Recusa do domínio ou do catálogo.
    pub fn apply(&mut self, change: &Change) -> Result<(), ChangeError> {
        self.0.apply(change)?;
        if let Err(error) = verify(&self.0) {
            self.0.apply(&change.clone().inverse())?;
            return Err(error.into());
        }
        Ok(())
    }
}

/// Verifica tipos, terminais e vínculos.
///
/// # Errors
///
/// O primeiro problema encontrado, em ordem de identificador.
pub fn check(document: Document) -> Result<CheckedDocument, CatalogError> {
    verify(&document)?;
    Ok(CheckedDocument(document))
}

fn verify(document: &Document) -> Result<(), CatalogError> {
    let role = |id: &ComponentId| {
        document.components().get(id).and_then(|c| find(&c.kind)).map(|d| d.role)
    };
    for (id, component) in document.components() {
        let Some(definition) = find(&component.kind) else {
            return Err(CatalogError::UnknownType { id: id.clone(), kind: component.kind.clone() });
        };
        let own = definition.role;
        if component.display.iter().any(|(field, _)| !definition.accepts_display(field)) {
            return Err(CatalogError::DisplayNotAccepted(id.clone()));
        }
        if let Some(color) = &component.color
            && !own.colors().contains(&color.as_str())
        {
            return Err(CatalogError::UnknownColor { id: id.clone(), color: color.clone() });
        }
        for terminal in component.numbers.keys() {
            if !own.terminals().any(|name| name == terminal.as_str()) {
                return Err(CatalogError::UnknownTerminal {
                    id: id.clone(),
                    terminal: terminal.clone(),
                });
            }
        }
        if component.delays.is_some() && !own.accepts_delays() {
            return Err(CatalogError::DelayNotAccepted(id.clone()));
        }
        let Some(target) = &component.coil else { continue };
        if !matches!(own, ElectricalRole::Contact { .. }) {
            return Err(CatalogError::NotAContact(id.clone()));
        }
        if !matches!(
            role(target),
            Some(
                ElectricalRole::Coil { .. }
                    | ElectricalRole::Latch { .. }
                    | ElectricalRole::Impulse { .. }
            )
        ) {
            return Err(CatalogError::NotACoil { contact: id.clone(), target: target.clone() });
        }
    }
    for (id, wire) in document.wires() {
        if let Some(conductor) = &wire.conductor
            && !CONDUCTORS.contains(&conductor.as_str())
        {
            let (id, conductor) = (id.clone(), conductor.clone());
            return Err(CatalogError::UnknownConductor { id, conductor });
        }
    }
    for end in document.wires().values().flat_map(|w| w.ends()) {
        if let Endpoint::Terminal(id, terminal) = end
            && !role(id).is_some_and(|r| r.terminals().any(|name| name == terminal.as_str()))
        {
            return Err(CatalogError::UnknownTerminal {
                id: id.clone(),
                terminal: terminal.clone(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use argio_domain::{Point, Replace, Rotation, Wire};

    fn cid(text: &str) -> ComponentId {
        text.try_into().unwrap()
    }

    fn component(kind: &str, coil: Option<&str>) -> Component {
        Component {
            kind: kind.into(),
            label: "X".try_into().unwrap(),
            at: Point::new(0, 0).unwrap(),
            rotation: Rotation::R0,
            coil: coil.map(cid),
            color: None,
            delays: None,
            display: Default::default(),
            numbers: std::collections::BTreeMap::new(),
        }
    }

    fn document(parts: &[(&str, &str, Option<&str>)]) -> Document {
        let parts = parts.iter().map(|(id, kind, coil)| (cid(id), component(kind, *coil)));
        Document::new(parts, [], []).unwrap()
    }

    #[test]
    fn check_should_refuse_wrong_types_and_links() {
        let kind = "motor".into();
        assert_eq!(
            check(document(&[("m", "motor", None)])),
            Err(CatalogError::UnknownType { id: cid("m"), kind })
        );
        assert_eq!(
            check(document(&[("h", "lamp.pilot", Some("k")), ("k", "coil.relay", None)])),
            Err(CatalogError::NotAContact(cid("h")))
        );
        assert_eq!(
            check(document(&[("c", "contact.aux.no", Some("h")), ("h", "lamp.pilot", None)])),
            Err(CatalogError::NotACoil { contact: cid("c"), target: cid("h") })
        );
    }

    #[test]
    fn check_should_refuse_a_number_for_a_terminal_the_type_does_not_have() {
        let mut coil = component("coil.relay", None);
        coil.numbers.insert("A1".try_into().unwrap(), "7".try_into().unwrap());
        let ok = Document::new([(cid("k"), coil.clone())], [], []).unwrap();
        assert!(check(ok).is_ok());
        coil.numbers.insert("X9".try_into().unwrap(), "8".try_into().unwrap());
        let bad = Document::new([(cid("k"), coil)], [], []).unwrap();
        let terminal = "X9".try_into().unwrap();
        assert_eq!(check(bad), Err(CatalogError::UnknownTerminal { id: cid("k"), terminal }));
    }

    #[test]
    fn check_should_refuse_a_terminal_the_type_does_not_have() {
        let end = |t: &str| Endpoint::Terminal(cid("k"), t.try_into().unwrap());
        let wire = Wire { from: end("A1"), to: end("X1"), points: vec![], conductor: None };
        let document = Document::new(
            [(cid("k"), component("coil.relay", None))],
            [],
            [("w".try_into().unwrap(), wire)],
        );
        assert_eq!(
            check(document.unwrap()),
            Err(CatalogError::UnknownTerminal { id: cid("k"), terminal: "X1".try_into().unwrap() })
        );
    }

    #[test]
    fn change_refused_by_the_catalog_should_leave_the_document_intact() {
        let parts = [
            ("c", "contact.aux.no", Some("k")),
            ("h", "lamp.pilot", None),
            ("k", "coil.relay", None),
        ];
        let original = check(document(&parts)).unwrap();
        let mut edited = original.clone();
        let change = Change {
            components: vec![Replace {
                id: cid("c"),
                before: Some(component("contact.aux.no", Some("k"))),
                after: Some(component("contact.aux.no", Some("h"))),
            }],
            ..Change::default()
        };
        assert!(matches!(edited.apply(&change), Err(ChangeError::Catalog(_))));
        assert_eq!(edited, original);
    }
}
