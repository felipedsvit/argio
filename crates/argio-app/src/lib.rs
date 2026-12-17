//! Casos de uso do ArgIO, sem interface gráfica.
//!
//! Por enquanto, contém a edição do documento com histórico (ADR-003).

pub mod editor;
mod history;

pub use history::Revision;
