//! Abertura e salvamento, já com a verificação do catálogo.
//!
//! As funções bloqueiam a thread que as chama e podem levar segundos (ADR-008).

use argio_catalog::{CatalogError, CheckedDocument, check};
pub use argio_storage::{Disk, RealDisk};
pub use argio_storage::{
    Expected, Fingerprint, OpenError as FileError, ReadError, SaveError, Saved,
};
use std::path::{Path, PathBuf};

/// Extensão dos projetos.
pub const EXTENSION: &str = "aio";

/// Falha ao abrir um projeto.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum OpenError {
    /// O arquivo não pôde ser lido ou interpretado.
    #[error(transparent)]
    File(#[from] argio_storage::OpenError),
    /// O documento foi recusado pelo catálogo.
    #[error(transparent)]
    Catalog(#[from] CatalogError),
}

/// O arquivo a que um projeto corresponde.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectFile {
    /// Caminho.
    pub path: PathBuf,
    /// Conteúdo lido ou gravado por último, para perceber alterações de outro programa.
    pub fingerprint: Fingerprint,
}

/// Lê um projeto e o verifica.
///
/// # Errors
///
/// [`OpenError`] se o arquivo não puder ser lido ou se o conteúdo for recusado.
pub fn open(path: &Path) -> Result<(CheckedDocument, ProjectFile), OpenError> {
    open_on(&RealDisk, path)
}

pub(crate) fn open_on<D: Disk>(
    disk: &D,
    path: &Path,
) -> Result<(CheckedDocument, ProjectFile), OpenError> {
    let (document, fingerprint) = argio_storage::open(disk, path)?;
    Ok((check(document)?, ProjectFile { path: path.to_owned(), fingerprint }))
}

/// Grava um projeto.
///
/// # Errors
///
/// [`SaveError`]. O arquivo continua como estava.
pub fn save(
    path: &Path,
    document: &CheckedDocument,
    expected: Expected,
) -> Result<Saved, SaveError> {
    save_on(&RealDisk, path, document, expected)
}

pub(crate) fn save_on<D: Disk>(
    disk: &D,
    path: &Path,
    document: &CheckedDocument,
    expected: Expected,
) -> Result<Saved, SaveError> {
    argio_storage::save(disk, path, document.document(), expected)
}
