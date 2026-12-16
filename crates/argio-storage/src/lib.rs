//! Formato de projeto `.aio` (ADR-005).
//!
//! Por enquanto, converte entre bytes e [`argio_domain::Document`]. A gravação atômica e a
//! recuperação ainda não foram implementadas.

mod format;

pub use format::{MAX_BYTES, ReadError, WriteError, read, write};
