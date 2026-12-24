//! Casos de uso do ArgIO, sem interface gráfica.
//!
//! [`Project`] reúne o projeto aberto, o histórico e a simulação. Toda interface, gráfica ou não,
//! o altera por meio de [`Action`] (ADR-003 e ADR-014).

mod actions;
pub mod editor;
pub mod files;
mod history;
mod project;
mod simulation;
mod worker;
pub mod workspace;

/// Tipos do documento e do catálogo usados pelas interfaces.
pub mod model {
    pub use argio_catalog::{
        Actuator, Axis, BARRIER, BATTERY, BELL, CONDUCTORS, CatalogError, ChangeError,
        CheckedDocument, ContactState, Definition, Detects, EARTH, EMERGENCY, ElectricalRole,
        FLASHING, HORN, LEVER, MotorKind, NEUTRAL, Output, Path, Pin, Polarity, RECTIFIER,
        RECTIFIER_BLOCK, SELECTOR_TWO, SIREN, ThroughSymbol, Timing, Variant, Variation, body,
        check, correspondence, definitions, find, palette_types, reach, terminals, variations,
    };
    pub use argio_domain::{
        Change, Choice, Component, ComponentId, Delays, Designation, DisplayField, DisplayValues,
        Document, DomainError, Endpoint, Junction, JunctionId, Label, MAX_COORDINATE, MAX_DELAY_MS,
        MAX_TITLE_CHARS, Point, Replace, Rotation, TerminalKey, TitleBlock, TitleField, TypeKey,
        Wire, WireId,
    };
}

pub use actions::{Action, ActionError, Origin};
pub use argio_simulation::{Blocker, Connection, Fault, Halt, Motion, Speed, Spin, Warning};
pub use history::Revision;
pub use project::{Project, Version};
pub use simulation::Simulation;
pub use worker::Notify;

/// Versão do ArgIO, a mesma em todos os crates.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
