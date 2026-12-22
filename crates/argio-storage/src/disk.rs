//! Acesso ao disco, separado em operações que os testes podem fazer falhar uma a uma.

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// Operações de disco usadas para abrir e gravar.
///
/// O aplicativo usa [`RealDisk`]. Os testes usam uma implementação que falha em cada etapa.
pub trait Disk {
    /// Arquivo aberto para escrita.
    type File: Write;

    /// Devolve o arquivo apontado, se `path` for um link simbólico, ou o próprio `path`.
    ///
    /// # Errors
    ///
    /// Falha se o link não levar a um arquivo existente.
    fn resolve(&self, path: &Path) -> io::Result<PathBuf>;

    /// Permissões do arquivo, ou `None` se ele não existir.
    ///
    /// # Errors
    ///
    /// Falha se o caminho existir e não for um arquivo comum, ou se não puder ser consultado.
    fn permissions(&self, path: &Path) -> io::Result<Option<Permissions>>;

    /// Lê no máximo `limit` bytes.
    ///
    /// # Errors
    ///
    /// Falha se o arquivo não existir ou não puder ser lido.
    fn read(&self, path: &Path, limit: usize) -> io::Result<Vec<u8>>;

    /// Cria um arquivo novo.
    ///
    /// # Errors
    ///
    /// Falha com [`io::ErrorKind::AlreadyExists`] se o nome já estiver em uso.
    fn create_new(&self, path: &Path) -> io::Result<Self::File>;

    /// Aplica permissões a um arquivo aberto.
    ///
    /// # Errors
    ///
    /// Falha se o sistema recusar a mudança.
    fn set_permissions(&self, file: &Self::File, permissions: Permissions) -> io::Result<()>;

    /// Espera o conteúdo do arquivo chegar ao dispositivo.
    ///
    /// # Errors
    ///
    /// Depois de uma falha, o conteúdo não deve ser considerado gravado.
    fn sync(&self, file: &Self::File) -> io::Result<()>;

    /// Dá a um arquivo o nome de outro, que é substituído se existir.
    ///
    /// # Errors
    ///
    /// Em caso de falha, o arquivo de destino continua como estava.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Dá a um arquivo um nome que ainda não está em uso.
    ///
    /// # Errors
    ///
    /// Falha com [`io::ErrorKind::AlreadyExists`] se o nome estiver em uso, mesmo que outro programa
    /// acabe de criá-lo. O arquivo que está lá continua como estava.
    fn rename_new(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Espera a troca de nomes dentro da pasta chegar ao dispositivo, onde o sistema permite.
    ///
    /// # Errors
    ///
    /// Falha se a pasta não puder ser aberta ou sincronizada.
    fn sync_folder(&self, folder: &Path) -> io::Result<()>;

    /// Apaga um arquivo.
    ///
    /// # Errors
    ///
    /// Falha se o arquivo não existir ou não puder ser apagado.
    fn remove(&self, path: &Path) -> io::Result<()>;
}

/// O sistema de arquivos do computador.
#[derive(Debug, Clone, Copy, Default)]
pub struct RealDisk;

impl Disk for RealDisk {
    type File = File;

    fn resolve(&self, path: &Path) -> io::Result<PathBuf> {
        match fs::symlink_metadata(path) {
            Ok(found) if found.is_symlink() => fs::canonicalize(path),
            Ok(_) => Ok(path.to_owned()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(path.to_owned()),
            Err(error) => Err(error),
        }
    }

    fn permissions(&self, path: &Path) -> io::Result<Option<Permissions>> {
        match fs::metadata(path) {
            Ok(found) if found.is_file() => Ok(Some(found.permissions())),
            Ok(_) => Err(not_a_file()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn read(&self, path: &Path, limit: usize) -> io::Result<Vec<u8>> {
        // Abrir um arquivo especial, como um FIFO, poderia bloquear para sempre.
        if !fs::metadata(path)?.is_file() {
            return Err(not_a_file());
        }
        let mut bytes = Vec::new();
        let limit = u64::try_from(limit).unwrap_or(u64::MAX);
        File::open(path)?.take(limit).read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    fn create_new(&self, path: &Path) -> io::Result<File> {
        OpenOptions::new().write(true).create_new(true).open(path)
    }

    fn set_permissions(&self, file: &File, permissions: Permissions) -> io::Result<()> {
        file.set_permissions(permissions)
    }

    fn sync(&self, file: &File) -> io::Result<()> {
        file.sync_all()
    }

    #[cfg(not(windows))]
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    /// Antivírus e indexadores abrem arquivos recém-gravados por instantes. Vale insistir.
    #[cfg(windows)]
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        use std::time::{Duration, Instant};
        const ACCESS_DENIED: i32 = 5;
        const SHARING_VIOLATION: i32 = 32;
        let start = Instant::now();
        loop {
            match fs::rename(from, to) {
                Err(error)
                    if matches!(error.raw_os_error(), Some(ACCESS_DENIED | SHARING_VIOLATION))
                        && start.elapsed() < Duration::from_secs(2) =>
                {
                    std::thread::sleep(Duration::from_millis(50));
                }
                result => return result,
            }
        }
    }

    fn rename_new(&self, from: &Path, to: &Path) -> io::Result<()> {
        match fs::hard_link(from, to) {
            Ok(()) => {
                // O conteúdo já está no destino. Se o temporário sobrar, não o afeta.
                let _ = fs::remove_file(from);
                Ok(())
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(error),
            // Nem todo sistema de arquivos tem links físicos (exFAT, algumas redes).
            Err(_) => self.reserve_then_rename(from, to),
        }
    }

    #[cfg(unix)]
    fn sync_folder(&self, folder: &Path) -> io::Result<()> {
        File::open(folder)?.sync_all()
    }

    /// O Windows não oferece essa operação para pastas sem código `unsafe`.
    #[cfg(not(unix))]
    fn sync_folder(&self, _folder: &Path) -> io::Result<()> {
        Ok(())
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        fs::remove_file(path)
    }
}

impl RealDisk {
    /// Caminho sem link físico: a criação exclusiva reserva o nome antes da troca. Ela falha se
    /// qualquer arquivo já estiver lá, inclusive um link quebrado. A troca então só substitui essa
    /// reserva. Ainda sobra uma janela: outro programa precisaria apagar a reserva e criar o seu
    /// arquivo no mesmo instante, o que este caminho não impede.
    fn reserve_then_rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        drop(self.create_new(to)?);
        match self.rename(from, to) {
            Ok(()) => Ok(()),
            Err(error) => {
                let _ = fs::remove_file(to);
                Err(error)
            }
        }
    }
}

fn not_a_file() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "the path is not a regular file")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// Pasta temporária própria de cada teste deste módulo.
    fn folder() -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let count = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("argio-disk-{}-{count}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn reserve_should_replace_only_its_own_reservation() {
        let folder = folder();
        let [from, to] = ["novo", "destino"].map(|name| folder.join(name));
        fs::write(&from, "novo").unwrap();
        RealDisk.reserve_then_rename(&from, &to).unwrap();
        assert_eq!(fs::read_to_string(&to).unwrap(), "novo");
        assert!(!from.exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn reserve_should_refuse_a_name_in_use_and_keep_its_content() {
        let folder = folder();
        let [from, to] = ["novo", "antigo"].map(|name| folder.join(name));
        fs::write(&from, "novo").unwrap();
        fs::write(&to, "de outro programa").unwrap();
        let error = RealDisk.reserve_then_rename(&from, &to).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&to).unwrap(), "de outro programa");
        assert!(from.exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn reserve_should_refuse_a_dangling_link_instead_of_replacing_it() {
        let folder = folder();
        let [from, to] = ["novo", "link"].map(|name| folder.join(name));
        fs::write(&from, "novo").unwrap();
        std::os::unix::fs::symlink(folder.join("inexistente"), &to).unwrap();
        let error = RealDisk.reserve_then_rename(&from, &to).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert!(fs::symlink_metadata(&to).unwrap().is_symlink());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn failed_swap_should_remove_the_reservation() {
        let folder = folder();
        let [from, to] = ["ausente", "destino"].map(|name| folder.join(name));
        let error = RealDisk.reserve_then_rename(&from, &to).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(!to.exists());
        fs::remove_dir_all(&folder).unwrap();
    }
}
