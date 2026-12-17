//! Preferências da pessoa, que valem para todos os projetos dela.

use crate::atomic_write::replace;
use crate::disk::Disk;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;

const KIND: &str = "argio-preferences";
const CURRENT: u64 = 1;

/// Maior arquivo aceito.
const MAX_BYTES: usize = 4 * 1024;

/// O que a pessoa escolheu. O padrão é não ter escolhido nada.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preferences {
    /// Idioma da interface, como `pt-BR`. `None` segue o sistema. Quem usa decide se o conhece.
    pub language: Option<String>,
}

/// As preferências não puderam ser lidas.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PreferencesError {
    /// O arquivo não existe ou não pôde ser lido.
    #[error("could not read the preferences")]
    Io(#[from] io::Error),
    /// O arquivo passa do tamanho permitido.
    #[error("the preferences have more than the allowed size")]
    TooLarge,
    /// O arquivo não segue o formato.
    #[error("malformed preferences")]
    Malformed(#[from] serde_json::Error),
    /// O arquivo é de outro tipo ou de uma versão mais nova.
    #[error("not preferences that this version understands")]
    Unknown,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Dto {
    format: String,
    version: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    language: Option<String>,
}

impl Preferences {
    /// Interpreta o conteúdo de um arquivo, que pode ter sido escrito por qualquer programa.
    ///
    /// # Errors
    ///
    /// [`PreferencesError`] se o conteúdo não seguir exatamente o formato.
    pub fn parse(bytes: &[u8]) -> Result<Self, PreferencesError> {
        if bytes.len() > MAX_BYTES {
            return Err(PreferencesError::TooLarge);
        }
        let Dto { format, version, language } = serde_json::from_slice(bytes)?;
        if format != KIND || version != CURRENT {
            return Err(PreferencesError::Unknown);
        }
        Ok(Self { language })
    }

    /// Lê o arquivo.
    ///
    /// # Errors
    ///
    /// [`PreferencesError`], inclusive se o arquivo não existir.
    pub fn read<D: Disk>(disk: &D, path: &Path) -> Result<Self, PreferencesError> {
        Self::parse(&disk.read(path, MAX_BYTES + 1)?)
    }

    /// Substitui o arquivo, com gravação atômica. A pasta é criada se não existir.
    ///
    /// # Errors
    ///
    /// O arquivo anterior continua como estava, exceto se o sistema só não confirmou que a troca
    /// chegou ao dispositivo.
    pub fn write<D: Disk>(&self, disk: &D, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let dto =
            Dto { format: KIND.to_owned(), version: CURRENT, language: self.language.clone() };
        let bytes = serde_json::to_vec(&dto)?;
        let target = disk.resolve(path)?;
        replace(disk, &target, &bytes)?.map_or(Ok(()), Err)
    }
}
