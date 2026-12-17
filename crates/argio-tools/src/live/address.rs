//! Onde a janela espera por um assistente.
//!
//! Cada janela tem um endereço ao acaso. Um arquivo, na mesma pasta, diz qual é o da última janela
//! usada. Em Windows, qualquer programa pode criar um pipe com um nome conhecido, e por isso o nome
//! só pode ser lido na pasta do usuário.

use interprocess::local_socket::{ListenerOptions, Name, prelude::*};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Arquivo com o endereço da última janela usada.
const CURRENT: &str = "janela";

/// Dígitos do endereço. O caminho de um socket não pode passar de cerca de 100 bytes.
const DIGITS: usize = 16;

#[derive(Clone)]
pub(super) struct Address {
    folder: PathBuf,
    id: String,
}

impl Address {
    /// Prepara a pasta e sorteia um endereço.
    pub(super) fn new(folder: &Path) -> io::Result<Self> {
        make_private(folder)?;
        let mut id = Uuid::new_v4().simple().to_string();
        id.truncate(DIGITS);
        Ok(Self { folder: folder.to_owned(), id })
    }

    /// O endereço da última janela usada.
    pub(super) fn current(folder: &Path) -> io::Result<Self> {
        let id = fs::read_to_string(folder.join(CURRENT))?;
        if id.len() != DIGITS || !id.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self { folder: folder.to_owned(), id })
    }

    /// Faz deste o endereço da última janela usada.
    pub(super) fn announce(&self) -> io::Result<()> {
        let written = self.folder.join(format!("{}.tmp", self.id));
        fs::write(&written, &self.id)?;
        fs::rename(written, self.folder.join(CURRENT))
    }

    pub(super) fn connect(&self) -> io::Result<LocalSocketStream> {
        LocalSocketStream::connect(self.name()?)
    }
}

#[cfg(unix)]
impl Address {
    fn path(&self) -> PathBuf {
        self.folder.join(format!("{}.{SOCKET}", self.id))
    }

    fn name(&self) -> io::Result<Name<'static>> {
        self.path().to_fs_name::<interprocess::local_socket::GenericFilePath>()
    }

    /// A pasta impede o acesso de outros usuários.
    pub(super) fn listen(&self) -> io::Result<LocalSocketListener> {
        ListenerOptions::new().name(self.name()?).create_sync()
    }

    pub(super) fn remove(&self) {
        // Se falhar, a próxima janela o apaga.
        drop(fs::remove_file(self.path()));
    }

    /// Apaga os sockets de janelas que terminaram sem fechar.
    pub(super) fn remove_abandoned(&self) -> io::Result<()> {
        for entry in fs::read_dir(&self.folder)? {
            let path = entry?.path();
            let name = path.file_stem().and_then(|name| name.to_str());
            let Some(id) = name.filter(|_| path.extension().is_some_and(|e| e == SOCKET)) else {
                continue;
            };
            let other = Self { folder: self.folder.clone(), id: id.to_owned() };
            let refused = |error: io::Error| error.kind() == io::ErrorKind::ConnectionRefused;
            if other.connect().err().is_some_and(refused) {
                other.remove();
            }
        }
        Ok(())
    }
}

#[cfg(unix)]
const SOCKET: &str = "sock";

#[cfg(unix)]
fn make_private(folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    // A pasta pode já existir com outra permissão. Se for de outro usuário, isto falha.
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700))
}

#[cfg(windows)]
impl Address {
    fn name(&self) -> io::Result<Name<'static>> {
        let name = format!("argio-{}", self.id);
        name.to_ns_name::<interprocess::local_socket::GenericNamespaced>()
    }

    /// Sem esta regra, outros usuários do computador poderiam ler do pipe.
    pub(super) fn listen(&self) -> io::Result<LocalSocketListener> {
        use interprocess::os::windows::local_socket::ListenerOptionsExt;
        use interprocess::os::windows::security_descriptor::SecurityDescriptor;
        let only_the_owner = widestring::U16CString::from_str("D:P(A;;GA;;;OW)")
            .map_err(|_| io::ErrorKind::InvalidInput)?;
        ListenerOptions::new()
            .name(self.name()?)
            .security_descriptor(SecurityDescriptor::deserialize(&only_the_owner)?)
            .create_sync()
    }

    /// O sistema apaga o pipe quando o processo termina.
    pub(super) fn remove(&self) {}

    pub(super) fn remove_abandoned(&self) -> io::Result<()> {
        Ok(())
    }
}

/// A pasta de dados do usuário já é só dele.
#[cfg(windows)]
fn make_private(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)
}
