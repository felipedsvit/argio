//! Abertura, salvamento e recuperação com a thread de entrada e saída.

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

use argio_app::Action;
use argio_app::editor::Edit;
use argio_app::files::{self, Disk, PREFERENCES, Preferences, RealDisk, SaveError};
use argio_app::workspace::{COPY_INTERVAL, Event, RecoverError, Workspace};
use std::fs::{self, File, Permissions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

const SEAL: &str = include_str!("../../../docs/exemplos/selo.aio");
const LIMIT: Duration = Duration::from_secs(20);

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("argio-workspace-{}", Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        // Os eventos trazem o caminho canônico, que difere em macOS e Windows.
        let path = path.canonicalize().unwrap();
        fs::write(path.join("selo.aio"), SEAL).unwrap();
        Self(path)
    }

    fn seal(&self) -> PathBuf {
        self.0.join("selo.aio")
    }

    fn recovery(&self) -> PathBuf {
        self.0.join("recuperacao")
    }

    /// Quantas cópias de recuperação existem.
    fn copies(&self) -> usize {
        let files = fs::read_dir(self.recovery()).into_iter().flatten();
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        names.filter(|name| name.ends_with(".aio-recovery")).count()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

/// O que o disco de teste faz antes de substituir um arquivo.
type BeforeRename = Box<dyn FnMut(&Path) + Send>;

#[derive(Clone)]
struct TestDisk(Arc<Mutex<BeforeRename>>);

impl TestDisk {
    fn new(before_rename: impl FnMut(&Path) + Send + 'static) -> Self {
        Self(Arc::new(Mutex::new(Box::new(before_rename))))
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
        (self.0.lock().unwrap())(to);
        RealDisk.rename(from, to)
    }

    fn rename_new(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.0.lock().unwrap()(to);
        RealDisk.rename_new(from, to)
    }

    fn sync_folder(&self, folder: &Path) -> io::Result<()> {
        RealDisk.sync_folder(folder)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        RealDisk.remove(path)
    }
}

/// Uma janela de teste. Só consulta os resultados depois de um aviso.
struct Window<D> {
    workspace: Workspace<D>,
    notices: Receiver<()>,
    now: Instant,
}

impl<D: Disk + Send + Sync + 'static> Window<D> {
    fn new(disk: D, folder: &Folder) -> Self {
        let (sender, notices) = channel::<()>();
        let sender = Mutex::new(sender);
        let notify = Arc::new(move || {
            let _ = sender.lock().unwrap().send(());
        });
        let now = Instant::now();
        let (workspace, error) = Workspace::new(disk, Some(&folder.recovery()), now, notify);
        assert!(error.is_none(), "{error:?}");
        let mut window = Self { workspace, notices, now };
        // A busca por cópias interrompidas é o primeiro pedido.
        window.settle();
        window
    }

    /// Espera um aviso e devolve os eventos.
    fn wait(&mut self) -> Vec<Event> {
        self.notices.recv_timeout(LIMIT).unwrap();
        self.workspace.poll(self.now)
    }

    /// Espera todos os pedidos terminarem.
    fn settle(&mut self) -> Vec<Event> {
        let mut events = self.workspace.poll(self.now);
        while !self.workspace.is_idle() {
            events.extend(self.wait());
        }
        events
    }

    fn open(&mut self, path: PathBuf) {
        self.workspace.open(path);
        let events = self.settle();
        assert!(matches!(events[..], [Event::Opened]), "{events:?}");
    }

    fn rename(&mut self, label: &str) {
        let edit = Edit::Rename { id: "k1".try_into().unwrap(), label: label.try_into().unwrap() };
        self.workspace.project_mut().perform(&Action::Edit(edit)).unwrap();
    }

    fn label(&self) -> String {
        let id = "k1".try_into().unwrap();
        let document = self.workspace.project().editor().document().document();
        document.components()[&id].label.as_str().to_owned()
    }

    fn pending(&self) -> bool {
        self.workspace.project().has_unsaved_changes()
    }

    /// Avança o relógio e espera a cópia de recuperação.
    fn pass(&mut self, time: Duration) {
        self.now += time;
        let events = self.settle();
        assert!(events.is_empty(), "{events:?}");
    }
}

/// Disco que espera permissão para substituir um arquivo `.aio`.
fn slow_disk() -> (TestDisk, Sender<()>) {
    let (allow, permission) = channel::<()>();
    let disk = TestDisk::new(move |to| {
        if to.extension().is_some_and(|extension| extension == "aio") {
            permission.recv_timeout(LIMIT).unwrap();
        }
    });
    (disk, allow)
}

#[test]
fn ca_20_editing_during_a_slow_save_should_keep_the_project_pending() {
    let folder = Folder::new();
    let (disk, allow) = slow_disk();
    let mut window = Window::new(disk, &folder);
    window.open(folder.seal());
    window.rename("K2");
    window.workspace.save(folder.seal(), false);
    assert!(window.workspace.poll(window.now).is_empty(), "a janela não espera o disco");
    assert!(window.workspace.is_saving());
    window.rename("K3");
    allow.send(()).unwrap();
    let events = window.settle();
    assert!(matches!(events[..], [Event::Saved(true)]), "{events:?}");
    assert!(window.pending(), "K3 não foi gravado");
    assert!(fs::read_to_string(folder.seal()).unwrap().contains("\"K2\""));
}

#[test]
fn save_requested_during_another_should_include_the_last_change() {
    let folder = Folder::new();
    let (disk, allow) = slow_disk();
    let mut window = Window::new(disk, &folder);
    window.open(folder.seal());
    window.rename("K2");
    window.workspace.save(folder.seal(), false);
    window.rename("K3");
    window.workspace.save(folder.seal(), false);
    allow.send(()).unwrap();
    allow.send(()).unwrap();
    let events = window.settle();
    // O segundo não pode tomar o primeiro por uma alteração de outro programa.
    assert!(matches!(events[..], [Event::Saved(true), Event::Saved(true)]), "{events:?}");
    assert!(!window.pending());
    assert!(fs::read_to_string(folder.seal()).unwrap().contains("\"K3\""));
}

#[test]
fn ca_22_change_by_another_program_should_wait_for_confirmation() {
    let folder = Folder::new();
    let mut window = Window::new(RealDisk, &folder);
    window.open(folder.seal());
    window.rename("K2");
    let external = SEAL.replacen("\"H1\"", "\"H9\"", 1);
    fs::write(folder.seal(), &external).unwrap();
    window.workspace.save(folder.seal(), false);
    let events = window.settle();
    assert!(
        matches!(&events[..], [Event::SaveFailed(path, SaveError::Changed, true)] if *path == folder.seal())
    );
    assert!(window.pending());
    assert_eq!(fs::read_to_string(folder.seal()).unwrap(), external);
    window.workspace.save(folder.seal(), true);
    window.settle();
    assert!(!window.pending());
}

#[test]
fn ca_27_lost_thread_should_be_reported_and_replaced() {
    let folder = Folder::new();
    let mut broken = true;
    let disk = TestDisk::new(move |_| {
        assert!(!std::mem::take(&mut broken), "pânico provocado pelo teste");
    });
    let shared = Arc::clone(&disk.0);
    let mut window = Window::new(disk, &folder);
    window.open(folder.seal());
    window.rename("K2");
    window.workspace.save(folder.seal(), false);
    window.workspace.save(folder.seal(), false);
    let events = window.settle();
    assert!(matches!(events[..], [Event::Interrupted]), "{events:?}");
    assert!(window.pending() && !window.workspace.is_saving());
    assert_eq!(fs::read_to_string(folder.seal()).unwrap(), SEAL);
    // O pânico deixou o `Mutex` do teste marcado, e não o aplicativo.
    shared.clear_poison();
    window.workspace.save(folder.seal(), false);
    let events = window.settle();
    assert!(matches!(events[..], [Event::Saved(true)]), "{events:?}");
    assert!(!window.pending());
}

/// O encerramento à força é testado em `argio-storage`. Aqui, a janela some sem se despedir.
#[test]
fn ca_12_unsaved_work_should_be_offered_after_an_interruption() {
    let folder = Folder::new();
    let mut window = Window::new(RealDisk, &folder);
    window.open(folder.seal());
    window.rename("K2");
    window.pass(COPY_INTERVAL - Duration::from_secs(1));
    assert_eq!(folder.copies(), 0);
    assert_eq!(window.workspace.next_copy_in(window.now), Some(Duration::from_secs(1)));
    window.pass(Duration::from_secs(1));
    assert_eq!(folder.copies(), 1);
    assert_eq!(window.workspace.next_copy_in(window.now), None, "nada mudou desde a cópia");
    assert_eq!(fs::read_to_string(folder.seal()).unwrap(), SEAL);
    let other = Window::new(RealDisk, &folder);
    assert!(other.workspace.recoverable().is_empty(), "a sessão ainda está aberta");
    drop(window);

    let mut window = Window::new(RealDisk, &folder);
    assert_eq!(window.workspace.recoverable().len(), 1);
    window.workspace.recover(0).unwrap();
    assert_eq!((window.label().as_str(), window.pending()), ("K2", true));
    // A cópia antiga só é apagada depois de a nova existir.
    window.pass(Duration::ZERO);
    assert_eq!(folder.copies(), 1);
    window.pass(COPY_INTERVAL);
    assert_eq!(folder.copies(), 1);
    window.workspace.save(folder.seal(), false);
    let events = window.settle();
    assert!(matches!(events[..], [Event::Saved(true)]), "a origem é conhecida: {events:?}");
    assert_eq!(folder.copies(), 0);
    assert!(fs::read_to_string(folder.seal()).unwrap().contains("\"K2\""));
}

#[test]
fn recovered_work_should_survive_a_second_interruption() {
    let folder = Folder::new();
    let mut window = Window::new(RealDisk, &folder);
    window.open(folder.seal());
    window.rename("K2");
    window.pass(COPY_INTERVAL);
    drop(window);
    for _ in 0..2 {
        let mut window = Window::new(RealDisk, &folder);
        window.workspace.recover(0).unwrap();
        // Termina sem dar tempo de gravar a cópia nova.
        drop(window);
        assert_eq!(folder.copies(), 1);
    }
    let mut window = Window::new(RealDisk, &folder);
    window.workspace.recover(0).unwrap();
    window.pass(COPY_INTERVAL);
    drop(window);
    let window = Window::new(RealDisk, &folder);
    assert_eq!(window.workspace.recoverable().len(), 1);
}

/// Um disco mais lento que o intervalo não pode acumular pedidos.
#[test]
fn copies_should_not_pile_up_on_a_slow_disk() {
    let folder = Folder::new();
    let (allow, permission) = channel::<()>();
    let copies = Arc::new(Mutex::new(0));
    let counter = Arc::clone(&copies);
    let disk = TestDisk::new(move |_| {
        *counter.lock().unwrap() += 1;
        permission.recv_timeout(LIMIT).unwrap();
    });
    let mut window = Window::new(disk, &folder);
    window.open(folder.seal());
    for label in ["K2", "K3", "K4"] {
        window.rename(label);
        window.now += COPY_INTERVAL;
        assert!(window.workspace.poll(window.now).is_empty());
    }
    for _ in 0..3 {
        allow.send(()).unwrap();
    }
    window.settle();
    assert_eq!(*copies.lock().unwrap(), 2, "a primeira e a mais recente");
}

#[test]
fn copy_should_disappear_when_there_is_nothing_to_recover() {
    let folder = Folder::new();
    let mut window = Window::new(RealDisk, &folder);
    window.open(folder.seal());
    window.rename("K2");
    window.pass(COPY_INTERVAL);
    window.workspace.project_mut().perform(&Action::Undo).unwrap();
    window.pass(Duration::ZERO);
    assert_eq!(folder.copies(), 0, "o projeto voltou ao que está no arquivo");
    window.workspace.project_mut().perform(&Action::Redo).unwrap();
    window.pass(COPY_INTERVAL);
    assert_eq!(folder.copies(), 1);
    window.workspace.close();
    window.settle();
    assert_eq!(fs::read_dir(folder.recovery()).unwrap().count(), 0, "o usuário descartou tudo");
}

#[test]
fn damaged_copy_should_be_reported_and_discarded() {
    let folder = Folder::new();
    fs::create_dir(folder.recovery()).unwrap();
    fs::write(folder.recovery().join("antiga.aio-recovery"), "{").unwrap();
    let mut window = Window::new(RealDisk, &folder);
    assert!(matches!(window.workspace.recover(0), Err(RecoverError::Damaged)));
    assert_eq!(window.workspace.recoverable().len(), 1);
    window.workspace.discard(0);
    window.settle();
    assert_eq!(folder.copies(), 0);
}

#[test]
fn opening_should_not_discard_changes_made_in_the_meantime() {
    let folder = Folder::new();
    let mut window = Window::new(RealDisk, &folder);
    window.open(folder.seal());
    window.workspace.open(folder.seal());
    window.rename("K2");
    let events = window.settle();
    assert!(matches!(events[..], [Event::OpenCancelled]), "{events:?}");
    assert_eq!(window.label(), "K2");
    window.workspace.open(folder.0.join("nada.aio"));
    let events = window.settle();
    assert!(matches!(events[..], [Event::OpenFailed(..)]), "{events:?}");
    assert_eq!(window.label(), "K2");
}

/// Quem pede um segundo arquivo antes de o primeiro chegar quer o segundo.
#[test]
fn last_file_asked_for_should_be_the_one_opened() {
    let folder = Folder::new();
    let other = folder.0.join("outro.aio");
    fs::write(&other, SEAL.replacen("\"K1\"", "\"K7\"", 1)).unwrap();
    for first in [folder.seal(), folder.0.join("nada.aio")] {
        let mut window = Window::new(RealDisk, &folder);
        window.workspace.open(first);
        window.workspace.open(other.clone());
        assert!(window.workspace.is_opening());
        let events = window.settle();
        assert!(matches!(events[..], [Event::Opened]), "{events:?}");
        assert_eq!(window.workspace.project().file().unwrap().path, other);
        assert_eq!(window.label(), "K7");
        assert!(!window.workspace.is_opening());
    }
}

#[test]
fn late_failure_should_tell_that_the_project_is_no_longer_the_active_one() {
    let folder = Folder::new();
    let (disk, allow) = slow_disk();
    let mut window = Window::new(disk, &folder);
    window.open(folder.seal());
    window.rename("K2");
    window.workspace.save(folder.seal(), false);
    // O segundo salvamento esperaria o primeiro, mas é do projeto que saiu.
    window.workspace.save(folder.seal(), false);
    window.workspace.new_project();
    fs::remove_file(folder.seal()).unwrap();
    fs::create_dir(folder.seal()).unwrap();
    allow.send(()).unwrap();
    let events = window.settle();
    assert!(matches!(&events[..], [Event::SaveFailed(_, _, false)]), "{events:?}");
}

/// Salvar por um link do próprio arquivo não é um arquivo novo, então não pede substituição.
#[cfg(unix)]
#[test]
fn saving_through_a_link_should_not_ask_to_replace_the_same_file() {
    let folder = Folder::new();
    let mut window = Window::new(RealDisk, &folder);
    window.open(folder.seal());
    let link = folder.0.join("atalho.aio");
    std::os::unix::fs::symlink(folder.seal(), &link).unwrap();
    window.rename("K2");
    window.workspace.save(link, false);
    let events = window.settle();
    assert!(matches!(&events[..], [Event::Saved(true)]), "{events:?}");
    assert!(!window.pending());
    assert!(fs::read_to_string(folder.seal()).unwrap().contains("\"K2\""));
}

/// Outro programa cria o arquivo depois de conferido que ele não existia.
#[test]
fn file_created_during_the_save_should_not_be_replaced() {
    let folder = Folder::new();
    let path = folder.0.join("novo.aio");
    let target = path.clone();
    let disk = TestDisk::new(move |to| {
        if to == target && !to.exists() {
            fs::write(to, "de outro programa").unwrap();
        }
    });
    let mut window = Window::new(disk, &folder);
    window.workspace.save(path.clone(), false);
    let events = window.settle();
    assert!(
        matches!(&events[..], [Event::SaveFailed(found, SaveError::Exists, true)] if *found == path),
        "{events:?}"
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "de outro programa");
    let names = fs::read_dir(&folder.0).unwrap().map(|entry| entry.unwrap().file_name());
    assert!(!names.into_iter().any(|name| name.to_string_lossy().contains(".tmp")));
}

#[test]
fn missing_recovery_folder_should_not_stop_the_application() {
    let folder = Folder::new();
    let now = Instant::now();
    let (mut workspace, error) =
        Workspace::new(RealDisk, Some(&folder.seal()), now, Arc::new(|| {}));
    assert!(error.is_some(), "o caminho é de um arquivo");
    workspace.save(folder.0.join("novo.aio"), false);
    let start = Instant::now();
    while !workspace.is_idle() && start.elapsed() < LIMIT {
        workspace.poll(now);
    }
    assert!(files::open(&folder.0.join("novo.aio")).is_ok());
}

#[test]
fn preferences_should_be_saved_without_touching_the_project() {
    let folder = Folder::new();
    let path = folder.0.join("dados").join(PREFERENCES);
    assert_eq!(files::preferences(&path), Preferences::default());
    let mut window = Window::new(RealDisk, &folder);
    window.open(folder.seal());
    let version = window.workspace.project().version();
    let chosen = |language: &str| Preferences {
        language: Some(language.to_owned()),
        ..Preferences::default()
    };
    window.workspace.save_preferences(path.clone(), chosen("es"));
    window.workspace.save_preferences(path.clone(), chosen("en"));
    let events = window.settle();
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(files::preferences(&path), chosen("en"));
    assert!(!window.pending() && window.workspace.project().version() == version);

    // Uma pasta no lugar do arquivo impede a gravação e a leitura, mas não o aplicativo.
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    window.workspace.save_preferences(path.clone(), chosen("es"));
    let events = window.settle();
    assert!(matches!(events[..], [Event::PreferencesFailed(_)]), "{events:?}");
    assert_eq!(files::preferences(&path), Preferences::default());
}

#[test]
fn ca_84_parallel_projects_should_have_distinct_recovery_and_reserve_their_files() {
    let folder = Folder::new();
    let mut window = Window::new(RealDisk, &folder);
    window.open(folder.seal());
    let other_path = folder.0.join("outro.aio");
    fs::write(&other_path, SEAL).unwrap();
    let (mut other, failure) = window.workspace.sibling(window.now);
    assert!(failure.is_none());
    other.open(other_path);
    let settle = |workspace: &mut Workspace, now| {
        let mut events = workspace.poll(now);
        while !workspace.is_idle() {
            window.notices.recv_timeout(LIMIT).unwrap();
            events.extend(workspace.poll(now));
        }
        events
    };
    assert!(matches!(settle(&mut other, window.now)[..], [Event::Opened]));
    let change = |label: &str| {
        Action::Edit(Edit::Rename {
            id: "k1".try_into().unwrap(),
            label: label.try_into().unwrap(),
        })
    };
    window.workspace.project_mut().perform(&change("K10")).unwrap();
    other.project_mut().perform(&change("K20")).unwrap();
    let then = window.now + COPY_INTERVAL;
    settle(&mut window.workspace, then);
    settle(&mut other, then);
    assert_eq!(folder.copies(), 2);

    other.save(folder.seal(), true);
    assert!(matches!(
        settle(&mut other, then)[..],
        [Event::SaveFailed(_, SaveError::OpenInAnotherTab, _)]
    ));
    assert_eq!(fs::read_to_string(folder.seal()).unwrap(), SEAL);
}
