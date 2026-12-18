//! Motor lógico de eventos discretos (ADR-004).
//!
//! [`compile`] transforma um documento verificado em um [`Circuit`]. [`Session`] executa o
//! circuito, um evento por vez, sem relógio e sem acesso a disco.

mod compiler;
mod diagnostics;
mod engine;
mod network;
mod session;

pub use compiler::{Circuit, compile};
pub use diagnostics::{Blocker, Connection, Fault, Halt, Motion, Speed, Spin, Warning};
pub use session::Session;
