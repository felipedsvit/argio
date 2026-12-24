//! Documento do ArgIO: identidades, geometria, conexões e integridade.
//!
//! Este crate trata tipos de componente e nomes de terminal como texto opaco. Quem conhece o
//! significado elétrico deles é `argio-catalog`.

mod change;
mod component;
mod connection;
mod delays;
mod display;
mod document;
mod error;
mod geometry;
mod identity;
mod title;

pub use change::{Change, Replace};
pub use component::Component;
pub use connection::{Endpoint, Junction, Wire};
pub use delays::{Delays, MAX_DELAY_MS};
pub use display::{DisplayField, DisplayValues};
pub use document::{
    Document, MAX_COMPONENTS, MAX_JUNCTIONS, MAX_POINTS, MAX_POINTS_PER_WIRE, MAX_WIRES,
};
pub use error::DomainError;
pub use geometry::{MAX_COORDINATE, Point, Rotation};
pub use identity::{
    Choice, ComponentId, Designation, JunctionId, Label, TerminalKey, TypeKey, WireId,
};
pub use title::{MAX_TITLE_CHARS, TitleBlock, TitleField};
