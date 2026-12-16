use argio_domain::TypeKey;

/// Posição de um contato sem acionamento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactState {
    /// Normalmente aberto (NA).
    Open,
    /// Normalmente fechado (NF).
    Closed,
}

/// O que um componente faz no circuito.
///
/// O motor decide por este papel e nunca compara chaves de tipo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElectricalRole {
    /// Fonte ideal de dois polos.
    Source {
        /// Terminal positivo.
        positive: &'static str,
        /// Terminal negativo.
        negative: &'static str,
    },
    /// Contato comandado por uma bobina.
    Contact {
        /// Os dois terminais.
        poles: [&'static str; 2],
        /// Posição com a bobina desenergizada.
        rest: ContactState,
    },
    /// Botão momentâneo.
    Button {
        /// Os dois terminais.
        poles: [&'static str; 2],
        /// Posição com o botão solto.
        rest: ContactState,
    },
    /// Bobina de relé.
    Coil {
        /// Os dois terminais.
        poles: [&'static str; 2],
    },
    /// Lâmpada piloto.
    Lamp {
        /// Os dois terminais.
        poles: [&'static str; 2],
    },
}

impl ElectricalRole {
    /// Os terminais, na ordem da definição. Todos são obrigatórios para simular.
    #[must_use]
    pub fn terminals(&self) -> [&'static str; 2] {
        match *self {
            Self::Source { positive, negative } => [positive, negative],
            Self::Contact { poles, .. }
            | Self::Button { poles, .. }
            | Self::Coil { poles }
            | Self::Lamp { poles } => poles,
        }
    }
}

/// Definição de um tipo de componente.
#[derive(Debug)]
pub struct Definition {
    /// Chave gravada no arquivo, como `coil.relay`.
    pub key: &'static str,
    /// Papel elétrico.
    pub role: ElectricalRole,
}

use ContactState::{Closed, Open};

static DEFINITIONS: [Definition; 7] = [
    Definition { key: "source.dc2", role: ElectricalRole::Source { positive: "+", negative: "-" } },
    Definition {
        key: "contact.aux.no",
        role: ElectricalRole::Contact { poles: ["1", "2"], rest: Open },
    },
    Definition {
        key: "contact.aux.nc",
        role: ElectricalRole::Contact { poles: ["1", "2"], rest: Closed },
    },
    Definition {
        key: "button.momentary.no",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Open },
    },
    Definition {
        key: "button.momentary.nc",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Closed },
    },
    Definition { key: "coil.relay", role: ElectricalRole::Coil { poles: ["A1", "A2"] } },
    Definition { key: "lamp.pilot", role: ElectricalRole::Lamp { poles: ["X1", "X2"] } },
];

/// Todos os tipos, na ordem de apresentação.
#[must_use]
pub fn definitions() -> &'static [Definition] {
    &DEFINITIONS
}

/// Procura um tipo pela chave.
#[must_use]
pub fn find(key: &TypeKey) -> Option<&'static Definition> {
    DEFINITIONS.iter().find(|d| d.key == key.as_str())
}
