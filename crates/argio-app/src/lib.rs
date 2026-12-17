//! Casos de uso do ArgIO, sem interface gráfica.
//!
//! [`Project`] reúne o projeto aberto, o histórico e a simulação. Toda interface, gráfica ou não,
//! o altera por meio de [`Action`] (ADR-003 e ADR-014).

mod actions;
pub mod editor;
mod history;
mod project;
mod simulation;

pub use actions::{Action, ActionError, Origin};
pub use argio_simulation::{Blocker, Halt, Warning};
pub use history::Revision;
pub use project::Project;
pub use simulation::Simulation;
