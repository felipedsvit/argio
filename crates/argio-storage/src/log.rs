//! Registro local do que o aplicativo fez (ADR-011).

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// Quanto o registro pode ocupar, somando o arquivo atual e o anterior.
const MAX_BYTES: u64 = 5 * 1024 * 1024;
const CURRENT: &str = "registro.log";
const PREVIOUS: &str = "registro.anterior.log";

/// Acrescenta linhas ao registro. Quando o arquivo chega à metade do limite, ele passa a ser o
/// anterior, e o que era o anterior é apagado.
///
/// O arquivo é aberto a cada chamada, porque duas janelas podem usar o mesmo registro.
///
/// # Errors
///
/// [`io::Error`] se o registro não puder ser gravado. O que já estava nele continua como estava.
pub fn append_log(folder: &Path, lines: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let mut file = open(folder)?;
    let size = file.metadata()?.len();
    if size > 0 && size + lines.len() as u64 > MAX_BYTES / 2 {
        drop(file);
        fs::rename(folder.join(CURRENT), folder.join(PREVIOUS))?;
        file = open(folder)?;
    }
    file.write_all(lines)
}

fn open(folder: &Path) -> io::Result<fs::File> {
    OpenOptions::new().create(true).append(true).open(folder.join(CURRENT))
}
