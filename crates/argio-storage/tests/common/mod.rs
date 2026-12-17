//! Apoio aos testes que usam o disco.

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]
#![allow(dead_code, reason = "cada arquivo de teste usa uma parte deste módulo")]

use argio_domain::{Change, Document, Replace};
use argio_storage::{Disk, RealDisk, read};
use std::cell::{Cell, RefCell};
use std::fs::{self, File, Permissions};
use std::io::{self, Write};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

pub const SEAL: &str = include_str!("../../../../docs/exemplos/selo.aio");

/// Pasta vazia, apagada no fim do teste.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let count = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("argio-{}-{count}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    /// Nomes dos arquivos, em ordem.
    pub fn names(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.0).unwrap();
        let mut names: Vec<_> =
            entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }
}

impl Deref for Folder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn seal() -> Document {
    read(SEAL.as_bytes()).unwrap()
}

/// O circuito de selo com menos fios, para ter outro conteúdo válido.
pub fn seal_without_wires(count: usize) -> Document {
    let mut document = seal();
    let mut change = Change::default();
    for (id, wire) in document.wires().iter().take(count) {
        change.wires.push(Replace { id: id.clone(), before: Some(wire.clone()), after: None });
    }
    document.apply(&change).unwrap();
    document
}

/// Disco real em que uma operação, contada a partir de zero, falha.
pub struct FaultyDisk {
    plan: Rc<Plan>,
}

struct Plan {
    remaining: Cell<usize>,
    /// Se as operações seguintes também falham, como em um disco desconectado.
    persistent: bool,
    failed: RefCell<Vec<&'static str>>,
}

impl Plan {
    fn step(&self, name: &'static str) -> io::Result<()> {
        match self.remaining.get() {
            0 if self.persistent || self.failed.borrow().is_empty() => {
                self.failed.borrow_mut().push(name);
                Err(io::Error::other(name))
            }
            0 => Ok(()),
            left => {
                self.remaining.set(left - 1);
                Ok(())
            }
        }
    }
}

impl FaultyDisk {
    pub fn failing_at(operation: usize, persistent: bool) -> Self {
        let plan =
            Plan { remaining: Cell::new(operation), persistent, failed: RefCell::new(Vec::new()) };
        Self { plan: Rc::new(plan) }
    }

    /// A primeira operação que falhou, se alguma falhou.
    pub fn failed(&self) -> Option<&'static str> {
        self.plan.failed.borrow().first().copied()
    }
}

/// Arquivo que, ao falhar, grava só metade do conteúdo.
pub struct FaultyFile {
    file: File,
    plan: Rc<Plan>,
}

impl Write for FaultyFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if let Err(error) = self.plan.step("write") {
            self.file.write_all(&bytes[..bytes.len() / 2])?;
            return Err(error);
        }
        self.file.write_all(bytes)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

impl Disk for FaultyDisk {
    type File = FaultyFile;

    fn resolve(&self, path: &Path) -> io::Result<PathBuf> {
        self.plan.step("resolve")?;
        RealDisk.resolve(path)
    }

    fn permissions(&self, path: &Path) -> io::Result<Option<Permissions>> {
        self.plan.step("permissions")?;
        RealDisk.permissions(path)
    }

    fn read(&self, path: &Path, limit: usize) -> io::Result<Vec<u8>> {
        self.plan.step("read")?;
        RealDisk.read(path, limit)
    }

    fn create_new(&self, path: &Path) -> io::Result<FaultyFile> {
        self.plan.step("create_new")?;
        Ok(FaultyFile { file: RealDisk.create_new(path)?, plan: Rc::clone(&self.plan) })
    }

    fn set_permissions(&self, file: &FaultyFile, permissions: Permissions) -> io::Result<()> {
        self.plan.step("set_permissions")?;
        RealDisk.set_permissions(&file.file, permissions)
    }

    fn sync(&self, file: &FaultyFile) -> io::Result<()> {
        self.plan.step("sync")?;
        RealDisk.sync(&file.file)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.plan.step("rename")?;
        RealDisk.rename(from, to)
    }

    fn rename_new(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.plan.step("rename_new")?;
        RealDisk.rename_new(from, to)
    }

    fn sync_folder(&self, folder: &Path) -> io::Result<()> {
        self.plan.step("sync_folder")?;
        RealDisk.sync_folder(folder)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        self.plan.step("remove")?;
        RealDisk.remove(path)
    }
}
