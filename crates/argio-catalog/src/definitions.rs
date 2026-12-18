use argio_domain::{Component, TypeKey};

/// Posição de um contato sem acionamento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactState {
    /// Normalmente aberto (NA).
    Open,
    /// Normalmente fechado (NF).
    Closed,
}

/// Como a pessoa aciona ou atua um dispositivo. Muda o símbolo, e se ele fica na posição ao ser
/// solto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actuator {
    /// Botão momentâneo, que volta ao repouso quando solto.
    Push,
    /// Interruptor, que fica na posição até ser acionado de novo.
    Rotary,
    /// Botão cogumelo com retenção, que fica acionado até ser destravado.
    Mushroom,
    /// Fusível: íntegro em repouso, e queimado depois de atuar.
    Fuse,
    /// Seccionadora: aberta em repouso, fechada depois de acionada.
    Disconnector,
    /// Fusível seccionável. Só a manobra é simulada, e não a atuação do fusível.
    FuseDisconnector,
    /// Disjuntor: desligado em repouso, ligado depois de acionado. O disparo não é simulado.
    Breaker,
    /// Interruptor manual de um polo: aberto em repouso, e fica na posição escolhida.
    Manual,
    /// Chave fim de curso: muda de posição quando o movimento a alcança, indicado pela pessoa.
    Limit,
    /// Detector de dois fios, ou de grandeza com ajuste: muda quando detecta, indicado pela pessoa.
    Detector(Detects),
}

/// O que um detector percebe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detects {
    /// Temperatura, do termostato.
    Temperature,
    /// Vácuo, do vacuostato.
    Vacuum,
    /// Pressão, do pressostato.
    Pressure,
    /// Ímã.
    Magnet,
    /// Material, pelo efeito capacitivo.
    Material,
    /// Metal, pelo efeito indutivo.
    Metal,
    /// Interrupção do feixe de luz.
    Beam,
}

impl Actuator {
    /// Se cada acionamento alterna a posição.
    #[must_use]
    pub fn retains(self) -> bool {
        match self {
            Self::Push => false,
            Self::Rotary
            | Self::Mushroom
            | Self::Fuse
            | Self::Disconnector
            | Self::FuseDisconnector
            | Self::Breaker
            | Self::Manual
            | Self::Limit
            | Self::Detector(_) => true,
        }
    }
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
    /// Comando acionado pela pessoa.
    Button {
        /// Os dois terminais.
        poles: [&'static str; 2],
        /// Posição sem acionamento.
        rest: ContactState,
        /// Como é acionado.
        actuator: Actuator,
    },
    /// Bobina de relé.
    Coil {
        /// Os dois terminais.
        poles: [&'static str; 2],
    },
    /// Aviso sonoro, como sirene ou cigarra.
    Sounder {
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
            | Self::Lamp { poles }
            | Self::Sounder { poles } => poles,
        }
    }

    /// Letra usada nos rótulos sugeridos, como o `K` de `K1`.
    #[must_use]
    pub fn label_prefix(&self) -> &'static str {
        match self {
            Self::Source { .. } => "G",
            Self::Contact { .. } => "C",
            Self::Button { actuator: Actuator::Fuse, .. } => "F",
            Self::Button {
                actuator: Actuator::Disconnector | Actuator::FuseDisconnector | Actuator::Breaker,
                ..
            } => "Q",
            Self::Button { actuator: Actuator::Detector(_), .. } => "B",
            Self::Button { .. } => "S",
            Self::Coil { .. } => "K",
            Self::Lamp { .. } | Self::Sounder { .. } => "H",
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

use Actuator::{
    Breaker, Detector, Disconnector, FuseDisconnector, Limit, Manual, Mushroom, Push, Rotary,
};
use ContactState::{Closed, Open};

/// Chave da bateria: uma fonte como a `source.dc2`, com outro símbolo.
pub const BATTERY: &str = "source.battery";
/// Chave da sirene, que tem símbolo diferente do da cigarra.
pub const SIREN: &str = "signal.siren";

static DEFINITIONS: [Definition; 36] = [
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
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Open, actuator: Push },
    },
    Definition {
        key: "button.momentary.nc",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Closed, actuator: Push },
    },
    Definition { key: "coil.relay", role: ElectricalRole::Coil { poles: ["A1", "A2"] } },
    Definition { key: "lamp.pilot", role: ElectricalRole::Lamp { poles: ["X1", "X2"] } },
    Definition { key: BATTERY, role: ElectricalRole::Source { positive: "+", negative: "-" } },
    Definition {
        key: "switch.maintained.no",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Open, actuator: Rotary },
    },
    Definition {
        key: "switch.maintained.nc",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Closed, actuator: Rotary },
    },
    Definition {
        key: "button.mushroom.no",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Open, actuator: Mushroom },
    },
    Definition {
        key: "button.mushroom.nc",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Closed, actuator: Mushroom },
    },
    Definition {
        key: "protection.fuse.i",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Closed, actuator: Actuator::Fuse },
    },
    Definition {
        key: "switch.disconnector.i",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Open, actuator: Disconnector },
    },
    Definition {
        key: "protection.fuse_disconnector.i",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Open, actuator: FuseDisconnector },
    },
    Definition {
        key: "protection.mcb.i",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Open, actuator: Breaker },
    },
    Definition {
        key: "protection.motor_breaker.i",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Open, actuator: Breaker },
    },
    Definition {
        key: "switch.manual.i",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Open, actuator: Manual },
    },
    Definition {
        key: "switch.limit.no",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Open, actuator: Limit },
    },
    Definition {
        key: "switch.limit.nc",
        role: ElectricalRole::Button { poles: ["1", "2"], rest: Closed, actuator: Limit },
    },
    Definition {
        key: "detector.thermostat.no",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Open,
            actuator: Detector(Detects::Temperature),
        },
    },
    Definition {
        key: "detector.thermostat.nc",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Closed,
            actuator: Detector(Detects::Temperature),
        },
    },
    Definition {
        key: "detector.vacuum.no",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Open,
            actuator: Detector(Detects::Vacuum),
        },
    },
    Definition {
        key: "detector.vacuum.nc",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Closed,
            actuator: Detector(Detects::Vacuum),
        },
    },
    Definition {
        key: "detector.pressure.no",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Open,
            actuator: Detector(Detects::Pressure),
        },
    },
    Definition {
        key: "detector.pressure.nc",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Closed,
            actuator: Detector(Detects::Pressure),
        },
    },
    Definition {
        key: "detector.magnetic.2w.no",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Open,
            actuator: Detector(Detects::Magnet),
        },
    },
    Definition {
        key: "detector.magnetic.2w.nc",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Closed,
            actuator: Detector(Detects::Magnet),
        },
    },
    Definition {
        key: "detector.capacitive.2w.no",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Open,
            actuator: Detector(Detects::Material),
        },
    },
    Definition {
        key: "detector.capacitive.2w.nc",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Closed,
            actuator: Detector(Detects::Material),
        },
    },
    Definition {
        key: "detector.inductive.2w.no",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Open,
            actuator: Detector(Detects::Metal),
        },
    },
    Definition {
        key: "detector.inductive.2w.nc",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Closed,
            actuator: Detector(Detects::Metal),
        },
    },
    Definition {
        key: "detector.photo.2w.no",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Open,
            actuator: Detector(Detects::Beam),
        },
    },
    Definition {
        key: "detector.photo.2w.nc",
        role: ElectricalRole::Button {
            poles: ["1", "2"],
            rest: Closed,
            actuator: Detector(Detects::Beam),
        },
    },
    Definition { key: SIREN, role: ElectricalRole::Sounder { poles: ["X1", "X2"] } },
    Definition { key: "signal.buzzer", role: ElectricalRole::Sounder { poles: ["X1", "X2"] } },
];

/// Posição dos terminais em relação à origem, na ordem de [`ElectricalRole::terminals`]. É a mesma
/// em todos os tipos desta versão (ADR-002).
const OFFSETS: [(i32, i32); 2] = [(0, -2), (0, 2)];

/// Nome e posição no desenho de cada terminal, em unidades de grade. Vazio se o tipo não existir.
///
/// A posição pode passar um pouco dos limites de [`argio_domain::Point`] se o componente estiver na
/// borda.
pub fn terminals(component: &Component) -> impl Iterator<Item = (&'static str, (i32, i32))> {
    let names = find(&component.kind).map(|definition| definition.role.terminals());
    names.into_iter().flatten().zip(OFFSETS).map(|(name, offset)| {
        let (x, y) = component.rotation.apply(offset);
        (name, (component.at.x() + x, component.at.y() + y))
    })
}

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
