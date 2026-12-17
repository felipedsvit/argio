//! O disco dos testes, que pode demorar ou falhar quando o teste mandar.

use argio_app::files::{Disk, RealDisk};
use std::fs::{File, Permissions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Free,
    /// Ler e substituir arquivos espera a liberação.
    Held,
    /// A próxima substituição derruba a thread de entrada e saída.
    Broken,
    /// O arquivo é substituído, mas a confirmação da pasta falha.
    Unconfirmed,
}

#[derive(Clone, Default)]
pub struct TestDisk(Arc<(Mutex<Mode>, Condvar)>);

impl TestDisk {
    /// A partir daqui, ler e substituir arquivos espera por [`release`](Self::release).
    pub fn hold(&self) {
        *self.0.0.lock().unwrap() = Mode::Held;
    }

    pub fn release(&self) {
        *self.0.0.lock().unwrap() = Mode::Free;
        self.0.1.notify_all();
    }

    /// Derruba a thread de entrada e saída na próxima gravação.
    pub fn break_once(&self) {
        *self.0.0.lock().unwrap() = Mode::Broken;
    }

    pub fn skip_confirmation_once(&self) {
        *self.0.0.lock().unwrap() = Mode::Unconfirmed;
    }

    fn pass(&self) {
        let held = |mode: &mut Mode| *mode == Mode::Held;
        let mode = self.0.0.lock().unwrap();
        // O limite só evita que um teste que falhou deixe a thread presa.
        drop(self.0.1.wait_timeout_while(mode, Duration::from_secs(60), held).unwrap());
    }
}

impl Disk for TestDisk {
    type File = File;

    fn resolve(&self, path: &Path) -> io::Result<PathBuf> {
        RealDisk.resolve(path)
    }

    fn permissions(&self, path: &Path) -> io::Result<Option<Permissions>> {
        RealDisk.permissions(path)
    }

    fn read(&self, path: &Path, limit: usize) -> io::Result<Vec<u8>> {
        self.pass();
        RealDisk.read(path, limit)
    }

    fn create_new(&self, path: &Path) -> io::Result<File> {
        RealDisk.create_new(path)
    }

    fn set_permissions(&self, file: &File, permissions: Permissions) -> io::Result<()> {
        RealDisk.set_permissions(file, permissions)
    }

    fn sync(&self, file: &File) -> io::Result<()> {
        RealDisk.sync(file)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.pass();
        let broken = {
            let mut mode = self.0.0.lock().unwrap();
            let broken = *mode == Mode::Broken;
            if broken {
                *mode = Mode::Free;
            }
            broken
        };
        assert!(!broken, "pânico provocado pelo teste");
        RealDisk.rename(from, to)
    }

    fn rename_new(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.pass();
        RealDisk.rename_new(from, to)
    }

    fn sync_folder(&self, folder: &Path) -> io::Result<()> {
        let mut mode = self.0.0.lock().unwrap();
        if *mode == Mode::Unconfirmed {
            *mode = Mode::Free;
            return Err(io::Error::other("sync failed"));
        }
        drop(mode);
        RealDisk.sync_folder(folder)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        RealDisk.remove(path)
    }
}
