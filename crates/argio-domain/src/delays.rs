use crate::DomainError;

/// Maior atraso aceito, em milissegundos: uma hora.
pub const MAX_DELAY_MS: u32 = 3_600_000;

/// Atrasos de um relé temporizado, em milissegundos inteiros. Ausente vale zero em ambos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delays {
    on_ms: u32,
    off_ms: u32,
}

impl Delays {
    /// Atrasos para energizar e para desenergizar.
    ///
    /// # Errors
    ///
    /// [`DomainError::InvalidDelay`] se algum passar de [`MAX_DELAY_MS`].
    pub fn new(on_ms: u32, off_ms: u32) -> Result<Self, DomainError> {
        if on_ms > MAX_DELAY_MS || off_ms > MAX_DELAY_MS {
            return Err(DomainError::InvalidDelay);
        }
        Ok(Self { on_ms, off_ms })
    }

    /// Atraso para o contato atuar depois de a bobina ser energizada.
    #[must_use]
    pub fn on_ms(self) -> u32 {
        self.on_ms
    }

    /// Atraso para o contato atuar depois de a bobina ser desenergizada.
    #[must_use]
    pub fn off_ms(self) -> u32 {
        self.off_ms
    }
}
