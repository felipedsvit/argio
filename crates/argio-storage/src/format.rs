mod detectors;
mod v1;
mod v20;
mod v21;
mod v24;

use argio_domain::{Document, DomainError};
use serde::Deserialize;

/// Maior arquivo aceito, em bytes.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;

/// Versão de formato que este aplicativo grava.
const CURRENT: u64 = 24;

/// Motivo pelo qual um arquivo foi recusado.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ReadError {
    /// O arquivo passa de [`MAX_BYTES`] e nem foi interpretado.
    #[error("file has {0} bytes, more than the limit")]
    TooLarge(usize),
    /// O arquivo não é JSON ou não segue a estrutura da versão indicada.
    #[error("malformed project file")]
    Malformed(#[from] serde_json::Error),
    /// O JSON é válido, mas não é um projeto do ArgIO.
    #[error("not an ArgIO project")]
    NotAProject,
    /// O arquivo foi gravado por uma versão mais nova do aplicativo.
    #[error("format version {0} is newer than this application")]
    FutureVersion(u64),
    /// O documento descrito viola uma regra do domínio.
    #[error(transparent)]
    Domain(#[from] DomainError),
}

/// Falha ao converter um documento em bytes.
#[derive(Debug, thiserror::Error)]
#[error("could not encode the project")]
pub struct WriteError(#[from] serde_json::Error);

/// Lido antes do restante, para que uma versão futura não pareça um arquivo corrompido.
#[derive(Deserialize)]
struct Header {
    format: String,
    version: u64,
}

/// Lê um projeto. O resultado ainda precisa passar pelo catálogo.
///
/// # Errors
///
/// [`ReadError`] indica se o arquivo é grande demais, inválido, de versão futura ou inconsistente.
pub fn read(bytes: &[u8]) -> Result<Document, ReadError> {
    if bytes.len() > MAX_BYTES {
        return Err(ReadError::TooLarge(bytes.len()));
    }
    let header: Header = serde_json::from_slice(bytes)?;
    if header.format != "aio" {
        return Err(ReadError::NotAProject);
    }
    match header.version {
        0 => Err(ReadError::NotAProject),
        // As versões 2 a 19 só acrescentaram tipos e parâmetros, que o DTO da versão 1 lê.
        1..=19 => v1::read(bytes),
        // A versão 20 acrescentou os valores de exibição, e tem DTO próprio.
        20 => v20::read(bytes),
        // A versão 21 mudou o lugar dos terminais dos detectores de três e quatro fios, e a 22 e
        // a 23 só acrescentaram tipos.
        21..=23 => v21::read(bytes),
        // A versão 24 acrescentou o carimbo da folha, e tem DTO próprio.
        24 => v24::read(bytes),
        newer => Err(ReadError::FutureVersion(newer)),
    }
}

/// Grava na forma canônica: uma entidade por linha, em ordem de identificador.
///
/// O mesmo documento produz sempre os mesmos bytes.
///
/// # Errors
///
/// [`WriteError`] se a serialização falhar.
pub fn write(document: &Document) -> Result<Vec<u8>, WriteError> {
    Ok(v24::write(document)?)
}
