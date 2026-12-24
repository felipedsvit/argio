//! Tipos de componente da primeira versão, seus papéis elétricos e a validação do documento.

mod checked;
mod definitions;
mod variants;

pub use checked::{CatalogError, ChangeError, CheckedDocument, check};
pub use definitions::{
    Actuator, BARRIER, BATTERY, BELL, CONDUCTORS, ContactState, DRIVE_COMMANDS, Definition,
    Detects, EARTH, EMERGENCY, ElectricalRole, FLASHING, HORN, LEVER, MotorKind, NEUTRAL, Output,
    Path, Pin, Polarity, RECTIFIER, RECTIFIER_BLOCK, SELECTOR_TWO, SIREN, ThroughSymbol, Timing,
    body, definitions, find, reach, terminals,
};
pub use variants::{Axis, Choice as Variant, Variation, correspondence, palette_types, variations};
