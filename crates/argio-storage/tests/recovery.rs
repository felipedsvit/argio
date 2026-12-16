//! Cópias de recuperação, inclusive com processos encerrados à força.

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

mod common;

use argio_storage::{
    Abandoned, Expected, Fingerprint, Origin, ReadError, RealDisk, RecoveryError, RecoverySession,
    SessionId, abandoned, open, save,
};
use common::{FaultyDisk, Folder, SEAL, seal, seal_without_wires};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fs, io, thread};

const NOW: SystemTime = UNIX_EPOCH;

fn id(text: &str) -> SessionId {
    text.try_into().unwrap()
}

fn start(folder: &Path, name: &str) -> RecoverySession {
    RecoverySession::start(folder, id(name)).unwrap()
}

fn ids(found: &[Abandoned]) -> Vec<&str> {
    found.iter().map(|copy| copy.id().as_str()).collect()
}

#[test]
fn abandoned_copy_should_return_everything_that_was_saved() {
    let folder = Folder::new();
    let origin = Origin {
        path: "C:\\projetos\\\"selo\" ção.aio".into(),
        fingerprint: Fingerprint::of(b"x"),
    };
    let now = UNIX_EPOCH + Duration::from_secs(1_797_000_000);
    let session = start(&folder, "a");
    session.save(&RealDisk, &seal(), None, NOW).unwrap();
    session.save(&RealDisk, &seal_without_wires(1), Some(&origin), now).unwrap();
    drop(session);
    let found = abandoned(&RealDisk, &folder).unwrap();
    assert_eq!(ids(&found), ["a"]);
    let copy = found[0].content().unwrap();
    assert_eq!(copy.document, seal_without_wires(1));
    assert_eq!(copy.origin.as_ref(), Some(&origin));
    assert_eq!(copy.saved_at, now);
}

#[test]
fn copy_should_be_offered_until_it_is_discarded() {
    let folder = Folder::new();
    let session = start(&folder, "a");
    session.save(&RealDisk, &seal(), None, NOW).unwrap();
    drop(session);
    let mut found = abandoned(&RealDisk, &folder).unwrap();
    assert!(abandoned(&RealDisk, &folder).unwrap().is_empty(), "outra janela já a oferece");
    drop(found);
    found = abandoned(&RealDisk, &folder).unwrap();
    assert_eq!(ids(&found), ["a"]);
    found.remove(0).discard().unwrap();
    assert!(folder.names().is_empty());
}

#[test]
fn finished_and_cleared_sessions_should_leave_nothing_to_offer() {
    let folder = Folder::new();
    let session = start(&folder, "a");
    session.save(&RealDisk, &seal(), None, NOW).unwrap();
    session.clear().unwrap();
    session.clear().unwrap();
    assert_eq!(folder.names(), ["a.lock"]);
    session.save(&RealDisk, &seal(), None, NOW).unwrap();
    session.finish().unwrap();
    assert!(folder.names().is_empty());
}

#[test]
fn used_id_should_not_start_another_session() {
    let folder = Folder::new();
    let first = start(&folder, "a");
    let error = RecoverySession::start(&folder, id("a")).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    first.save(&RealDisk, &seal(), None, NOW).unwrap();
}

#[test]
fn session_id_should_not_escape_the_folder() {
    for text in ["", "..", "a/b", "a\\b", "a.b", "ç", &"a".repeat(65)] {
        assert!(SessionId::try_from(text).is_err(), "{text}");
    }
    assert!(SessionId::try_from("a".repeat(64).as_str()).is_ok());
}

#[test]
fn missing_folder_should_have_nothing_to_offer() {
    let folder = Folder::new();
    assert!(abandoned(&RealDisk, &folder.join("nova")).unwrap().is_empty());
}

#[test]
fn invalid_copies_should_be_reported_without_hiding_the_good_one() {
    let folder = Folder::new();
    let session = start(&folder, "a-boa");
    session.save(&RealDisk, &seal(), None, NOW).unwrap();
    drop(session);
    let good = fs::read_to_string(folder.join("a-boa.aio-recovery")).unwrap();
    let alter = |name: &str, from: &str, to: &str| {
        let own = good.replacen("a-boa", name, 1);
        assert!(own.contains(from), "{from}");
        let altered = own.replacen(from, to, 1);
        fs::write(folder.join(format!("{name}.aio-recovery")), altered).unwrap();
    };
    alter("b-cortada", &good[good.len() / 2..], "");
    alter("c-futura", r#""version":1"#, r#""version":2,"novo":0"#);
    alter("d-de-outra-sessao", "d-de-outra-sessao", "a-boa");
    alter("e-campo-extra", r#""version":1"#, r#""version":1,"novo":0"#);
    alter("f-projeto", r#""aio","version":1"#, r#""aio","version":9"#);
    let large = fs::File::create(folder.join("g-grande.aio-recovery")).unwrap();
    large.set_len(1 << 32).unwrap();
    fs::write(folder.join("nome inválido.aio-recovery"), "").unwrap();
    fs::write(folder.join("outro.txt"), "").unwrap();

    let found = abandoned(&RealDisk, &folder).unwrap();
    let error = |index: usize| found[index].content().unwrap_err();
    assert_eq!(found.len(), 7, "{:?}", ids(&found));
    assert_eq!(found[0].content().unwrap().document, seal());
    assert!(matches!(error(1), RecoveryError::Malformed(_)));
    assert!(matches!(error(2), RecoveryError::FutureVersion(2)));
    assert!(matches!(error(3), RecoveryError::NotACopy));
    assert!(matches!(error(4), RecoveryError::Malformed(_)));
    assert!(matches!(error(5), RecoveryError::Content(ReadError::FutureVersion(9))));
    assert!(matches!(error(6), RecoveryError::TooLarge));
}

#[test]
fn failed_copy_should_keep_the_previous_one() {
    for operation in 0.. {
        let folder = Folder::new();
        let session = start(&folder, "a");
        session.save(&RealDisk, &seal(), None, NOW).unwrap();
        let disk = FaultyDisk::failing_at(operation, false);
        let result = session.save(&disk, &seal_without_wires(1), None, NOW);
        assert_eq!(result.is_err(), disk.failed().is_some());
        drop(session);
        let found = abandoned(&RealDisk, &folder).unwrap();
        let document = &found[0].content().unwrap().document;
        let replaced = matches!(disk.failed(), None | Some("sync_folder"));
        assert_eq!(*document, if replaced { seal_without_wires(1) } else { seal() });
        if disk.failed().is_none() {
            break;
        }
    }
}

#[test]
fn path_that_does_not_fit_should_be_omitted_but_the_document_is_kept() {
    let folder = Folder::new();
    let origin =
        |length| Origin { path: "\u{1}".repeat(length).into(), fingerprint: Fingerprint::of(b"") };
    for (name, length, kept) in [("a", 8 * 1024, true), ("b", 8 * 1024 + 1, false)] {
        let session = start(&folder, name);
        session.save(&RealDisk, &seal(), Some(&origin(length)), NOW).unwrap();
        drop(session);
        let found = abandoned(&RealDisk, &folder).unwrap();
        assert_eq!(found.last().unwrap().content().unwrap().origin.is_some(), kept);
    }
    let overhead = fs::metadata(folder.join("a.aio-recovery")).unwrap().len();
    assert!(overhead < 64 * 1024 + SEAL.len() as u64);
}

/// Em Unix, um processo filho em criação herda por instantes os arquivos abertos, inclusive a trava.
#[test]
fn ended_session_should_be_offered_even_while_processes_are_created() {
    let folder = Folder::new();
    let spawning = thread::spawn(|| {
        for _ in 0..60 {
            let mut list = Command::new(env::current_exe().unwrap());
            list.arg("--list").stdout(Stdio::null()).status().unwrap();
        }
    });
    for round in 0.. {
        let session = start(&folder, &format!("s{round}"));
        session.save(&RealDisk, &seal(), None, NOW).unwrap();
        drop(session);
        let mut found = abandoned(&RealDisk, &folder).unwrap();
        assert_eq!(found.len(), 1, "rodada {round}");
        found.remove(0).discard().unwrap();
        if spawning.is_finished() {
            break;
        }
    }
    spawning.join().unwrap();
}

/// Executa `child_process` em outro processo, encerrado à força ao sair de escopo.
struct Victim(Child);

impl Victim {
    fn spawn(task: &str, folder: &Path) -> Self {
        let child = Command::new(env::current_exe().unwrap())
            .args(["child_process", "--exact"])
            .env("ARGIO_TEST_TASK", task)
            .env("ARGIO_TEST_FOLDER", folder)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        Self(child)
    }
}

impl Drop for Victim {
    fn drop(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}

fn wait_for(path: &Path) {
    for _ in 0..1000 {
        if path.exists() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    unreachable!("{} não apareceu", path.display());
}

/// Corpo dos processos auxiliares. Em uma execução comum, não faz nada.
#[test]
fn child_process() {
    let Ok(task) = env::var("ARGIO_TEST_TASK") else { return };
    let folder = PathBuf::from(env::var_os("ARGIO_TEST_FOLDER").unwrap());
    if task == "save" {
        for count in (0..4).cycle() {
            let path = folder.join("selo.aio");
            let _ = save(&RealDisk, &path, &seal_without_wires(count), Expected::Anything);
        }
    }
    let session = start(&folder, &task);
    session.save(&RealDisk, &seal_without_wires(1), None, NOW).unwrap();
    thread::sleep(Duration::from_secs(600));
}

/// Falta a parte da aplicação: gravar a cada 60 segundos e oferecer a cópia ao iniciar.
#[test]
fn ca_12_copy_of_a_killed_process_should_be_offered() {
    let folder = Folder::new();
    let saved = folder.join("selo.aio");
    fs::write(&saved, SEAL).unwrap();
    let victim = Victim::spawn("sessao", &folder);
    wait_for(&folder.join("sessao.aio-recovery"));
    assert!(abandoned(&RealDisk, &folder).unwrap().is_empty(), "o processo ainda está ativo");
    drop(victim);
    let found = abandoned(&RealDisk, &folder).unwrap();
    assert_eq!(found[0].content().unwrap().document, seal_without_wires(1));
    assert_eq!(fs::read_to_string(&saved).unwrap(), SEAL);
}

#[test]
fn ca_21_only_the_killed_instance_should_be_offered() {
    let folder = Folder::new();
    let active = Victim::spawn("ativa", &folder);
    let killed = Victim::spawn("encerrada", &folder);
    wait_for(&folder.join("ativa.aio-recovery"));
    wait_for(&folder.join("encerrada.aio-recovery"));
    let before = fs::read(folder.join("ativa.aio-recovery")).unwrap();
    drop(killed);
    let mut found = abandoned(&RealDisk, &folder).unwrap();
    assert_eq!(ids(&found), ["encerrada"]);
    found.remove(0).discard().unwrap();
    assert_eq!(fs::read(folder.join("ativa.aio-recovery")).unwrap(), before);
    assert_eq!(folder.names(), ["ativa.aio-recovery", "ativa.lock"]);
    drop(active);
}

/// Encerrar o processo não equivale a uma queda de energia, que este teste não cobre.
#[test]
fn process_killed_while_saving_should_leave_a_complete_file() {
    let folder = Folder::new();
    let path = folder.join("selo.aio");
    fs::write(&path, SEAL).unwrap();
    for round in 0..25 {
        let victim = Victim::spawn("save", &folder);
        wait_for(&folder.join("selo.aio.bak"));
        thread::sleep(Duration::from_millis(round * 3 % 40));
        drop(victim);
        let (document, _) = open(&RealDisk, &path).unwrap();
        assert!((0..4).any(|count| document == seal_without_wires(count)));
        open(&RealDisk, &folder.join("selo.aio.bak")).unwrap();
        fs::remove_file(folder.join("selo.aio.bak")).unwrap();
    }
}
