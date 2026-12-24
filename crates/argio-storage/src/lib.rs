//! Projetos `.aio` em disco (ADR-005).
//!
//! - [`read`] e [`write()`] convertem entre bytes e [`argio_domain::Document`].
//! - [`open`] e [`save`] trabalham com arquivos. A gravação é atômica, guarda a versão anterior em
//!   `.bak` e percebe alterações feitas por outro programa.
//! - [`RecoverySession`] e [`abandoned`] cuidam das cópias de recuperação.
//! - [`Preferences`] guarda o que a pessoa escolheu para a interface.
//! - [`append_log`] guarda o que ajuda a entender uma falha.
//!
//! As funções deste crate bloqueiam a thread que as chama e podem levar segundos (ADR-008).

mod atomic_write;
mod disk;
mod fingerprint;
mod format;
mod log;
mod preferences;
mod project;
mod recovery;

pub use disk::{Disk, RealDisk};
pub use fingerprint::Fingerprint;
pub use format::{MAX_BYTES, ReadError, WriteError, read, write};
pub use log::append_log;
pub use preferences::{Preferences, PreferencesError};
pub use project::{Expected, OpenError, SaveError, Saved, backup_path, export, open, save};
pub use recovery::{
    Abandoned, Origin, RecoveredCopy, RecoveryError, RecoverySession, SessionId, SessionIdError,
    abandoned,
};
