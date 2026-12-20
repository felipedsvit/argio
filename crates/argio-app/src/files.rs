//! Abertura e salvamento, já com a verificação do catálogo.
//!
//! As funções bloqueiam a thread que as chama e podem levar segundos (ADR-008).

use argio_catalog::{CatalogError, CheckedDocument, check};
pub use argio_storage::{Disk, RealDisk};
pub use argio_storage::{
    Expected, Fingerprint, OpenError as FileError, Preferences, ReadError, SaveError, Saved,
    append_log,
};
use std::path::{Path, PathBuf};

/// Extensão dos projetos.
pub const EXTENSION: &str = "aio";

/// Pasta dos dados do aplicativo que não são projetos, como as cópias de recuperação.
///
/// `None` se o sistema não informar a pasta do usuário.
#[must_use]
pub fn data_folder() -> Option<PathBuf> {
    let absolute = |path: PathBuf| path.is_absolute().then_some(path);
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).and_then(absolute)?.join("ArgIO")
    } else if cfg!(target_os = "macos") {
        std::env::home_dir().and_then(absolute)?.join("Library/Application Support/ArgIO")
    } else {
        let chosen = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).and_then(absolute);
        let home = || Some(std::env::home_dir().and_then(absolute)?.join(".local/share"));
        chosen.or_else(home)?.join("argio")
    };
    Some(base)
}

/// Onde ficam as preferências dentro da [pasta de dados](data_folder).
pub const PREFERENCES: &str = "preferencias.json";

/// Lê as preferências. Um arquivo ausente, ilegível ou inválido equivale a nenhuma escolha, e não
/// pode impedir o aplicativo de abrir.
#[must_use]
pub fn preferences(path: &Path) -> Preferences {
    Preferences::read(&RealDisk, path).unwrap_or_default()
}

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

/// Identidade de caminho para evitar duas abas para o mesmo arquivo. Chamar na fila de E/S.
pub(crate) fn file_identity(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| {
        path.parent()
            .and_then(|parent| {
                let parent = if parent.as_os_str().is_empty() { Path::new(".") } else { parent };
                parent.canonicalize().ok()
            })
            .zip(path.file_name())
            .map_or_else(|| path.to_owned(), |(parent, leaf)| parent.join(leaf))
    })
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

/// Texto original da licença desta compilação.
pub const NOTICE: &str = include_str!("../../../LICENSES/AVISOS.md");

/// A versão de desenvolvimento ainda contém a minuta.
pub fn draft_license() -> bool {
    NOTICE.contains("(minuta)")
}

/// Avisos instalados ao lado do programa, incluindo os do iniciador portátil.
pub fn notices() -> Option<String> {
    let bin = std::env::current_exe().ok()?;
    let folder = bin.parent()?;
    let path = if cfg!(target_os = "linux") {
        folder.join("../share/licenses/argio")
    } else if cfg!(target_os = "macos") {
        folder.join("../Resources")
    } else {
        folder.to_owned()
    };
    let mut result = String::new();
    for file in ["LICENCAS-DE-TERCEIROS.txt", "LICENCAS-DO-APPIMAGE.txt"] {
        let path = path.join(file);
        if path.metadata().is_ok_and(|m| m.is_file() && m.len() <= 4 * 1024 * 1024)
            && let Ok(text) = std::fs::read_to_string(path)
        {
            result.push_str(&text);
            result.push('\n');
        }
    }
    (!result.is_empty()).then_some(result)
}
