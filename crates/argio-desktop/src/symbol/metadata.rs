//! De onde vem o desenho de cada símbolo e se ele já foi conferido.
//!
//! As referências anteriores são a numeração da UNE-EN 60617, a adoção espanhola da edição antiga
//! da IEC 60617, citada nos comentários dos desenhos. Não se presume que correspondam aos
//! identificadores atuais da base oficial, que ficam pendentes até alguém conferir.

use argio_app::model::{
    Actuator, ContactState, ElectricalRole, ThroughSymbol, Timing, TypeKey, find,
};

/// Até onde o desenho de um símbolo foi conferido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValidationStatus {
    /// Desenhado aqui, sem referência normativa.
    Draft,
    /// Segue uma referência anterior, ainda não comparada com a base oficial atual.
    UnderReview,
    /// Comparado com a base oficial atual.
    #[expect(dead_code, reason = "nenhum símbolo foi comparado com a base oficial ainda")]
    Verified,
}

/// Norma que o desenho procura seguir. O nome aparece pelas traduções.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standard {
    Iec60617,
}

/// Referências de um símbolo. O identificador é a chave do tipo, e o nome vem das traduções.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SymbolMetadata {
    /// A norma que o desenho procura seguir.
    pub standard: Standard,
    /// Numeração anterior, como `07-21-01`.
    pub legacy_reference: Option<&'static str>,
    /// Identificador na base oficial atual.
    pub iec_reference: Option<&'static str>,
    pub validation: ValidationStatus,
}

const fn draft() -> SymbolMetadata {
    SymbolMetadata {
        standard: Standard::Iec60617,
        legacy_reference: None,
        iec_reference: None,
        validation: ValidationStatus::Draft,
    }
}

const fn reviewing(legacy: &'static str) -> SymbolMetadata {
    SymbolMetadata {
        standard: Standard::Iec60617,
        legacy_reference: Some(legacy),
        iec_reference: None,
        validation: ValidationStatus::UnderReview,
    }
}

/// As referências do símbolo de um tipo. Decididas pelo papel, como o desenho, para que um
/// acionamento novo não fique sem decisão.
pub fn metadata(kind: &TypeKey) -> Option<SymbolMetadata> {
    let role = find(kind)?.role;
    let rest = role.rest().unwrap_or(ContactState::Open);
    let by_rest = |rest, open, closed| match rest {
        ContactState::Open => reviewing(open),
        ContactState::Closed => reviewing(closed),
    };
    Some(match role {
        ElectricalRole::Source { .. }
        | ElectricalRole::Mains { .. }
        | ElectricalRole::Pole { .. }
        | ElectricalRole::Sounder { .. }
        | ElectricalRole::Block { .. }
        | ElectricalRole::Resistor { .. }
        | ElectricalRole::Transformer { .. }
        | ElectricalRole::ResistorBank { .. }
        | ElectricalRole::Brake { .. }
        | ElectricalRole::Diode { .. }
        | ElectricalRole::Starter { .. }
        | ElectricalRole::Converter { .. }
        | ElectricalRole::Impulse { .. }
        | ElectricalRole::Relay { .. }
        | ElectricalRole::Emitter { .. } => draft(),
        ElectricalRole::Through { symbol, .. } => match symbol {
            ThroughSymbol::Cable => reviewing("03-01-05"),
            ThroughSymbol::CableEntry => draft(),
            ThroughSymbol::ConnectorIn => reviewing("03-03-01"),
            ThroughSymbol::ConnectorOut => reviewing("03-03-03"),
            ThroughSymbol::Socket
            | ThroughSymbol::Autotransformer
            | ThroughSymbol::ControllerAc
            | ThroughSymbol::ControllerDc => draft(),
        },
        ElectricalRole::Contact { timing: Timing::Instant, .. } => {
            by_rest(rest, "07-02-01", "07-02-03")
        }
        ElectricalRole::Contact { timing: Timing::OnEnergize, .. } => {
            by_rest(rest, "07-05-01", "07-05-03")
        }
        ElectricalRole::Contact { timing: Timing::OnDeenergize, .. } => {
            by_rest(rest, "07-05-02", "07-05-04")
        }
        ElectricalRole::Contact { timing: Timing::OnBoth, .. } => {
            by_rest(rest, "07-05-05", "07-05-05")
        }
        ElectricalRole::Button { actuator, .. } => match actuator {
            Actuator::Push => by_rest(rest, "07-02-01, 02-13-05", "07-02-03, 02-13-05"),
            Actuator::Rotary => by_rest(rest, "07-02-01, 02-13-04", "07-02-03, 02-13-04"),
            Actuator::Mushroom => {
                by_rest(rest, "07-02-01, 02-13-08, 02-12-08", "07-02-03, 02-13-08, 02-12-08")
            }
            Actuator::Fuse => reviewing("07-21-01"),
            Actuator::Disconnector => reviewing("07-13-06"),
            Actuator::FuseDisconnector => reviewing("07-21-07"),
            Actuator::Breaker => reviewing("07-13-05, 02-13-24, 02-13-25"),
            Actuator::Residual | Actuator::Overload | Actuator::Surge => draft(),
            Actuator::Manual => reviewing("07-13-01, 02-13-04"),
            Actuator::Limit | Actuator::Selector | Actuator::Detector(_) => draft(),
        },
        ElectricalRole::Coil { .. } | ElectricalRole::Solenoid { .. } => reviewing("07-15-01"),
        ElectricalRole::Latch { .. } => reviewing("07-15-04"),
        ElectricalRole::Counter { .. } | ElectricalRole::Motor { .. } => draft(),
        ElectricalRole::Lamp { .. } => reviewing("11-15-03"),
    })
}
