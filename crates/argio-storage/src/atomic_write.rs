//! Gravação atômica: o destino contém o conteúdo antigo ou o novo, nunca uma mistura.

use crate::disk::Disk;
use std::fs::Permissions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Substitui o conteúdo de `target`, que já deve ter passado por [`Disk::resolve`].
///
/// Devolve `Ok(Some(erro))` quando o conteúdo novo está no destino, mas o sistema não confirmou que
/// a troca de nome chegou ao dispositivo.
///
/// Um encerramento forçado pode deixar um temporário `.argio-*.tmp` na pasta. O destino não é
/// afetado.
///
/// # Errors
///
/// O destino continua como estava. Um destino somente leitura é recusado com
/// [`io::ErrorKind::PermissionDenied`], pois a troca de nome o substituiria mesmo assim.
pub(crate) fn replace<D: Disk>(
    disk: &D,
    target: &Path,
    bytes: &[u8],
) -> io::Result<Option<io::Error>> {
    put(disk, target, bytes, writable(disk, target)?, D::rename)
}

/// Como [`replace`], com as permissões informadas no lugar das do destino.
pub(crate) fn replace_with<D: Disk>(
    disk: &D,
    target: &Path,
    bytes: &[u8],
    permissions: Option<Permissions>,
) -> io::Result<Option<io::Error>> {
    writable(disk, target)?;
    put(disk, target, bytes, permissions, D::rename)
}

/// Como [`replace`], para um destino que não pode existir.
///
/// # Errors
///
/// [`io::ErrorKind::AlreadyExists`] se ele existir, mesmo que criado durante a gravação.
pub(crate) fn create<D: Disk>(
    disk: &D,
    target: &Path,
    bytes: &[u8],
) -> io::Result<Option<io::Error>> {
    put(disk, target, bytes, None, D::rename_new)
}

/// As permissões de um arquivo que pode ser substituído, ou `None` se ele não existir.
///
/// # Errors
///
/// [`io::ErrorKind::PermissionDenied`] se for somente leitura.
pub(crate) fn writable<D: Disk>(disk: &D, target: &Path) -> io::Result<Option<Permissions>> {
    let permissions = disk.permissions(target)?;
    if permissions.as_ref().is_some_and(Permissions::readonly) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "the file is read-only"));
    }
    Ok(permissions)
}

fn put<D: Disk>(
    disk: &D,
    target: &Path,
    bytes: &[u8],
    permissions: Option<Permissions>,
    rename: impl Fn(&D, &Path, &Path) -> io::Result<()>,
) -> io::Result<Option<io::Error>> {
    let folder = match target.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    let (temporary, mut file) = create_temporary(disk, folder)?;
    let written = (|| {
        // Antes do conteúdo, para que um projeto privado nunca fique legível por outros usuários.
        if let Some(permissions) = permissions {
            disk.set_permissions(&file, permissions)?;
        }
        file.write_all(bytes)?;
        file.flush()?;
        disk.sync(&file)
    })();
    // O Windows não troca o nome de um arquivo aberto.
    drop(file);
    if let Err(error) = written.and_then(|()| rename(disk, &temporary, target)) {
        // A falha original explica o problema melhor que a da limpeza.
        let _ = disk.remove(&temporary);
        return Err(error);
    }
    Ok(disk.sync_folder(folder).err())
}

/// O nome não deriva do destino, que já pode ter o tamanho máximo.
fn create_temporary<D: Disk>(disk: &D, folder: &Path) -> io::Result<(PathBuf, D::File)> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    const ATTEMPTS: usize = 16;
    let mut last = None;
    for _ in 0..ATTEMPTS {
        let count = COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
        let path = folder.join(format!(".argio-{}-{nanos}-{count}.tmp", std::process::id()));
        match disk.create_new(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => last = Some(error),
            Err(error) => return Err(error),
        }
    }
    Err(last.unwrap_or_else(|| io::ErrorKind::AlreadyExists.into()))
}
