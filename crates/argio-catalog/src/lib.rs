//! Tipos de componente da primeira versão, seus papéis elétricos e a validação do documento.

mod checked;
mod definitions;
mod variants;

pub use checked::{CatalogError, ChangeError, CheckedDocument, check};
pub use definitions::{
    Actuator, BATTERY, CONDUCTORS, ContactState, Definition, Detects, EARTH, ElectricalRole,
    MotorKind, NEUTRAL, Path, Pin, Polarity, SIREN, ThroughSymbol, Timing, body, definitions, find,
    reach, terminals,
};
pub use variants::{Axis, Choice as Variant, Variation, correspondence, palette_types, variations};
