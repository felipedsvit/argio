//! Abertura e salvamento de um arquivo de projeto.

use crate::atomic_write::{self, create, replace, replace_with, writable};
use crate::disk::Disk;
use crate::fingerprint::Fingerprint;
use crate::format::{self, MAX_BYTES, ReadError, WriteError};
use argio_domain::Document;
use std::io;
use std::path::{Path, PathBuf};

/// Falha ao abrir um projeto.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum OpenError {
    /// O arquivo não pôde ser lido.
    #[error("could not read the file")]
    Io(#[from] io::Error),
    /// O arquivo foi lido, mas o conteúdo foi recusado.
    #[error(transparent)]
    Content(#[from] ReadError),
}

/// Falha ao salvar. O arquivo do usuário continua como estava.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SaveError {
    /// Outro projeto da janela já usa o destino.
    #[error("the file is open in another tab")]
    OpenInAnotherTab,
    /// O documento não pôde ser convertido.
    #[error(transparent)]
    Encode(#[from] WriteError),
    /// Outro programa alterou o arquivo. Perguntar antes de repetir com [`Expected::Anything`].
    #[error("the file was changed by another program")]
    Changed,
    /// O arquivo sumiu. Perguntar antes de repetir com [`Expected::Anything`].
    #[error("the file no longer exists")]
    Missing,
    /// Já existe um arquivo onde se esperava criar um. Perguntar antes de repetir com
    /// [`Expected::Anything`].
    #[error("the file already exists")]
    Exists,
    /// A versão anterior não pôde ser guardada, e por isso o arquivo não foi substituído.
    #[error("could not keep the previous version")]
    Backup(#[source] io::Error),
    /// O arquivo não pôde ser lido ou substituído.
    #[error("could not write the file")]
    Io(#[from] io::Error),
}

/// Grava um arquivo que não é um projeto, como o PDF de um esquema. Não guarda a versão anterior.
///
/// `replace` diz que a pessoa já confirmou a substituição do que houver no destino. Devolve
/// `Some` se o conteúdo está lá, mas o sistema não confirmou que chegou ao dispositivo.
///
/// # Errors
///
/// [`SaveError::Exists`] sem `replace`, se o destino existir, e [`SaveError::Io`] nas outras falhas.
/// O arquivo continua como estava.
pub fn export<D: Disk>(
    disk: &D,
    path: &Path,
    bytes: &[u8],
    replace: bool,
) -> Result<Option<io::Error>, SaveError> {
    let target = disk.resolve(path)?;
    if replace {
        return Ok(atomic_write::replace(disk, &target, bytes)?);
    }
    create(disk, &target, bytes).map_err(|error| {
        let taken = error.kind() == io::ErrorKind::AlreadyExists;
        if taken { SaveError::Exists } else { error.into() }
    })
}

/// O que o destino deve conter para ser substituído sem perguntar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expected {
    /// O conteúdo que o aplicativo leu ou gravou por último.
    Content(Fingerprint),
    /// Nada: o arquivo será criado.
    Absent,
    /// Qualquer conteúdo, ou nenhum: o usuário escolheu o destino ou confirmou a substituição.
    Anything,
}

/// Resultado de um salvamento em que o conteúdo novo já está no destino.
#[derive(Debug)]
#[must_use]
pub struct Saved {
    /// Valor para o próximo [`Expected::Content`].
    pub fingerprint: Fingerprint,
    /// Presente se o sistema não confirmou a gravação no dispositivo. O projeto continua pendente.
    pub unconfirmed: Option<io::Error>,
}

/// Abre um projeto. O documento ainda precisa passar pelo catálogo.
///
/// # Errors
///
/// [`OpenError`] separa a falha de leitura do conteúdo recusado.
pub fn open<D: Disk>(disk: &D, path: &Path) -> Result<(Document, Fingerprint), OpenError> {
    // Um byte além do limite basta para que o leitor recuse o tamanho.
    let bytes = disk.read(path, MAX_BYTES + 1)?;
    Ok((format::read(&bytes)?, Fingerprint::of(&bytes)))
}

/// Salva um projeto com gravação atômica.
///
/// Se o destino contiver um projeto válido, ele é guardado antes em [`backup_path`]. Uma alteração
/// feita por outro programa entre a comparação e a substituição não é percebida. Com
/// [`Expected::Absent`], um arquivo criado nesse intervalo não é substituído.
///
/// # Errors
///
/// Em qualquer [`SaveError`], o destino continua como estava.
pub fn save<D: Disk>(
    disk: &D,
    path: &Path,
    document: &Document,
    expected: Expected,
) -> Result<Saved, SaveError> {
    let bytes = format::write(document)?;
    let target = disk.resolve(path)?;
    let previous = match disk.read(&target, MAX_BYTES + 1) {
        Ok(previous) => Some(previous),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    match (expected, &previous) {
        (Expected::Content(_), None) => return Err(SaveError::Missing),
        (Expected::Content(expected), Some(previous)) if Fingerprint::of(previous) != expected => {
            return Err(SaveError::Changed);
        }
        (Expected::Absent, Some(_)) => return Err(SaveError::Exists),
        (Expected::Content(_), Some(_))
        | (Expected::Absent, None)
        | (Expected::Anything, None | Some(_)) => {}
    }
    let mut unconfirmed = None;
    // Um destino corrompido não pode tomar o lugar da última cópia boa.
    if let Some(previous) = previous.filter(|previous| format::read(previous).is_ok()) {
        // Um link no lugar da cópia é substituído, e não seguido: ele poderia levar a gravação para
        // fora da pasta do projeto.
        let backup = backup_path(&target);
        // Com as permissões do projeto: um que seja privado não pode ter uma cópia legível.
        let permissions = writable(disk, &target)?;
        unconfirmed =
            replace_with(disk, &backup, &previous, permissions).map_err(SaveError::Backup)?;
    }
    let target_unconfirmed = if expected == Expected::Absent {
        create(disk, &target, &bytes).map_err(|error| {
            let taken = error.kind() == io::ErrorKind::AlreadyExists;
            if taken { SaveError::Exists } else { error.into() }
        })?
    } else {
        replace(disk, &target, &bytes)?
    };
    Ok(Saved {
        fingerprint: Fingerprint::of(&bytes),
        unconfirmed: target_unconfirmed.or(unconfirmed),
    })
}

/// Onde fica a versão anterior de um projeto: `selo.aio` é guardado em `selo.aio.bak`.
#[must_use]
pub fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".bak");
    name.into()
}
