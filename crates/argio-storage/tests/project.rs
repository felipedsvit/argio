//! Abertura e salvamento com gravação atômica.

mod common;

use argio_storage::{
    Disk, Expected, Fingerprint, MAX_BYTES, OpenError, ReadError, RealDisk, SaveError, Saved,
    backup_path, open, save, write,
};
use common::{FaultyDisk, Folder, SEAL, seal, seal_without_wires};
use std::collections::BTreeSet;
use std::{fs, io};

#[test]
fn ca_06_saved_project_should_reopen_equal_and_a_corrupted_one_is_refused() {
    let folder = Folder::new();
    let path = folder.join("selo.aio");
    let saved = save(&RealDisk, &path, &seal(), Expected::Anything).unwrap();
    assert!(saved.unconfirmed.is_none());
    assert_eq!(folder.names(), ["selo.aio"], "sem versão anterior não há o que guardar");
    let (document, fingerprint) = open(&RealDisk, &path).unwrap();
    assert_eq!(document, seal());
    assert_eq!(fingerprint, saved.fingerprint);
    fs::write(&path, &SEAL[..SEAL.len() / 2]).unwrap();
    assert!(matches!(open(&RealDisk, &path), Err(OpenError::Content(ReadError::Malformed(_)))));
}

#[test]
fn file_over_the_limit_should_be_refused_without_reading_it_all() {
    let folder = Folder::new();
    let path = folder.join("grande.aio");
    fs::File::create(&path).unwrap().set_len(1 << 32).unwrap();
    let error = open(&RealDisk, &path).unwrap_err();
    assert!(
        matches!(error, OpenError::Content(ReadError::TooLarge(size)) if size == MAX_BYTES + 1)
    );
}

#[test]
fn ca_22_change_by_another_program_should_not_be_overwritten() {
    let folder = Folder::new();
    let path = folder.join("selo.aio");
    let Saved { fingerprint, .. } = save(&RealDisk, &path, &seal(), Expected::Anything).unwrap();
    let external = write(&seal_without_wires(1)).unwrap();
    fs::write(&path, &external).unwrap();
    let expected = Expected::Content(fingerprint);
    let edited = seal_without_wires(2);
    assert!(matches!(save(&RealDisk, &path, &edited, expected), Err(SaveError::Changed)));
    assert_eq!(fs::read(&path).unwrap(), external);
    fs::remove_file(&path).unwrap();
    assert!(matches!(save(&RealDisk, &path, &edited, expected), Err(SaveError::Missing)));
    assert!(folder.names().is_empty());
    fs::write(&path, &external).unwrap();
    let _ = save(&RealDisk, &path, &edited, Expected::Anything).unwrap();
    assert_eq!(open(&RealDisk, &path).unwrap().0, edited);
    assert_eq!(fs::read(backup_path(&path)).unwrap(), external);
}

/// A outra parte do cenário, com as contagens no limite, está em `format.rs`.
#[test]
fn ca_28_read_only_file_should_be_refused() {
    let folder = Folder::new();
    let path = folder.join("selo.aio");
    fs::write(&path, SEAL).unwrap();
    let writable = fs::metadata(&path).unwrap().permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&path, read_only).unwrap();
    let error = save(&RealDisk, &path, &seal_without_wires(1), Expected::Anything).unwrap_err();
    assert!(
        matches!(&error, SaveError::Io(error) if error.kind() == io::ErrorKind::PermissionDenied)
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), SEAL);
    assert_eq!(folder.names(), ["selo.aio"]);
    // O Windows não apaga arquivos somente leitura junto com a pasta.
    fs::set_permissions(&path, writable).unwrap();
}

#[test]
fn successive_saves_should_keep_exactly_one_previous_version() {
    let folder = Folder::new();
    let path = folder.join("selo.aio");
    let mut expected = Expected::Anything;
    for count in 0..4 {
        let saved = save(&RealDisk, &path, &seal_without_wires(count), expected).unwrap();
        expected = Expected::Content(saved.fingerprint);
    }
    assert_eq!(folder.names(), ["selo.aio", "selo.aio.bak"]);
    assert_eq!(open(&RealDisk, &path).unwrap().0, seal_without_wires(3));
    assert_eq!(open(&RealDisk, &backup_path(&path)).unwrap().0, seal_without_wires(2));
}

#[test]
fn corrupted_target_should_not_replace_the_last_good_backup() {
    let folder = Folder::new();
    let path = folder.join("selo.aio");
    fs::write(backup_path(&path), SEAL).unwrap();
    fs::write(&path, "lixo").unwrap();
    let _ = save(&RealDisk, &path, &seal_without_wires(1), Expected::Anything).unwrap();
    assert_eq!(fs::read_to_string(backup_path(&path)).unwrap(), SEAL);
    assert_eq!(open(&RealDisk, &path).unwrap().0, seal_without_wires(1));
}

/// Falha em cada operação, uma por vez, até que nenhuma seja atingida.
#[test]
fn failure_at_any_step_should_keep_a_complete_file() {
    for persistent in [false, true] {
        let mut steps = BTreeSet::new();
        for operation in 0.. {
            let folder = Folder::new();
            let path = folder.join("selo.aio");
            let (older, old, new) = (seal(), seal_without_wires(1), seal_without_wires(2));
            let [older, old_bytes, new_bytes] =
                [&older, &old, &new].map(|document| write(document).unwrap());
            fs::write(backup_path(&path), &older).unwrap();
            fs::write(&path, &old_bytes).unwrap();
            let disk = FaultyDisk::failing_at(operation, persistent);
            let expected = Expected::Content(Fingerprint::of(&old_bytes));
            let result = save(&disk, &path, &new, expected);
            let target = fs::read(&path).unwrap();
            let backup = fs::read(backup_path(&path)).unwrap();
            let context = format!("operação {operation}: {:?}", disk.failed());
            assert!(backup == older || backup == old_bytes, "{context}");
            let Some(step) = disk.failed() else {
                assert!(result.unwrap().unconfirmed.is_none());
                assert_eq!((target, backup), (new_bytes, old_bytes));
                break;
            };
            steps.insert(step);
            match result {
                Ok(saved) => {
                    assert_eq!(step, "sync_folder", "{context}");
                    assert!(saved.unconfirmed.is_some(), "{context}");
                    assert_eq!(saved.fingerprint, Fingerprint::of(&new_bytes), "{context}");
                    assert_eq!(target, new_bytes, "{context}");
                }
                Err(_) => assert_eq!(target, old_bytes, "{context}"),
            }
            if !persistent {
                assert_eq!(folder.names(), ["selo.aio", "selo.aio.bak"], "{context}");
            }
        }
        let expected = [
            "create_new",
            "permissions",
            "read",
            "rename",
            "resolve",
            "set_permissions",
            "sync",
            "sync_folder",
            "write",
        ];
        assert_eq!(steps, BTreeSet::from(expected));
    }
}

/// Um arquivo novo aparece inteiro ou não aparece.
#[test]
fn failure_while_creating_should_leave_nothing_behind() {
    let mut steps = BTreeSet::new();
    for operation in 0.. {
        let folder = Folder::new();
        let path = folder.join("selo.aio");
        let disk = FaultyDisk::failing_at(operation, false);
        let result = save(&disk, &path, &seal(), Expected::Absent);
        let Some(step) = disk.failed() else {
            assert!(result.unwrap().unconfirmed.is_none());
            break;
        };
        steps.insert(step);
        if step == "sync_folder" {
            assert!(result.unwrap().unconfirmed.is_some());
            assert_eq!(fs::read(&path).unwrap(), write(&seal()).unwrap());
        } else {
            assert!(result.is_err(), "{step}");
            assert!(folder.names().is_empty(), "{step}: {:?}", folder.names());
        }
    }
    let expected = ["create_new", "read", "rename_new", "resolve", "sync", "sync_folder", "write"];
    assert_eq!(steps, BTreeSet::from(expected));
}

#[test]
fn name_already_taken_should_not_be_given_to_another_file() {
    let folder = Folder::new();
    let [from, to] = ["novo", "antigo"].map(|name| folder.join(name));
    fs::write(&from, "novo").unwrap();
    fs::write(&to, "antigo").unwrap();
    let error = RealDisk.rename_new(&from, &to).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(&to).unwrap(), "antigo");
    fs::remove_file(&to).unwrap();
    RealDisk.rename_new(&from, &to).unwrap();
    assert_eq!(
        (folder.names(), fs::read_to_string(&to).unwrap()),
        (vec!["antigo".into()], "novo".into())
    );
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn saving_through_a_link_should_keep_the_link_and_change_the_target() {
        let folder = Folder::new();
        let real = folder.join("real");
        fs::create_dir(&real).unwrap();
        fs::write(real.join("selo.aio"), SEAL).unwrap();
        let link = folder.join("atalho.aio");
        symlink("real/selo.aio", &link).unwrap();
        let _ = save(&RealDisk, &link, &seal_without_wires(1), Expected::Anything).unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(open(&RealDisk, &real.join("selo.aio")).unwrap().0, seal_without_wires(1));
        assert_eq!(fs::read_to_string(real.join("selo.aio.bak")).unwrap(), SEAL);
    }

    #[test]
    fn link_in_the_place_of_the_previous_version_should_not_be_followed() {
        let folder = Folder::new();
        let path = folder.join("selo.aio");
        for outside in ["outro.txt", "nada.txt"] {
            fs::write(&path, SEAL).unwrap();
            fs::write(folder.join("outro.txt"), "x").unwrap();
            symlink(outside, backup_path(&path)).unwrap();
            let _ = save(&RealDisk, &path, &seal_without_wires(1), Expected::Anything).unwrap();
            assert_eq!(folder.names(), ["outro.txt", "selo.aio", "selo.aio.bak"]);
            assert_eq!(fs::read_to_string(folder.join("outro.txt")).unwrap(), "x");
            assert!(!fs::symlink_metadata(backup_path(&path)).unwrap().is_symlink());
            assert_eq!(fs::read_to_string(backup_path(&path)).unwrap(), SEAL);
            fs::remove_file(backup_path(&path)).unwrap();
        }
    }

    #[test]
    fn saving_should_keep_the_permissions() {
        let folder = Folder::new();
        let path = folder.join("selo.aio");
        fs::write(&path, SEAL).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        let _ = save(&RealDisk, &path, &seal_without_wires(1), Expected::Anything).unwrap();
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o640);
    }

    /// A versão anterior também é o projeto da pessoa.
    #[test]
    fn previous_version_should_be_as_private_as_the_project() {
        let folder = Folder::new();
        let path = folder.join("selo.aio");
        let backup = backup_path(&path);
        let mode =
            |path: &std::path::Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        fs::write(&path, SEAL).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let _ = save(&RealDisk, &path, &seal_without_wires(1), Expected::Anything).unwrap();
        assert_eq!(mode(&backup), 0o600);
        // Uma cópia feita antes de o projeto se tornar privado também deixa de ser legível.
        fs::set_permissions(&backup, fs::Permissions::from_mode(0o644)).unwrap();
        let _ = save(&RealDisk, &path, &seal_without_wires(2), Expected::Anything).unwrap();
        assert_eq!(mode(&backup), 0o600);
    }

    #[test]
    fn folder_as_target_should_be_refused() {
        let folder = Folder::new();
        let path = folder.join("pasta.aio");
        fs::create_dir(&path).unwrap();
        assert!(save(&RealDisk, &path, &seal(), Expected::Anything).is_err());
        assert_eq!(folder.names(), ["pasta.aio"]);
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;
    use std::thread;
    use std::time::{Duration, Instant};

    /// Abre sem compartilhar, como um antivírus faria.
    #[expect(clippy::unwrap_used, reason = "função auxiliar de teste")]
    fn hold(path: &std::path::Path) -> fs::File {
        fs::OpenOptions::new().read(true).share_mode(0).open(path).unwrap()
    }

    #[test]
    fn rename_should_wait_for_a_file_held_for_a_moment() {
        let folder = Folder::new();
        let [from, to] = ["novo", "antigo"].map(|name| folder.join(name));
        fs::write(&from, "novo").unwrap();
        fs::write(&to, "antigo").unwrap();
        let held = hold(&to);
        let release = thread::spawn(move || {
            thread::sleep(Duration::from_millis(400));
            drop(held);
        });
        RealDisk.rename(&from, &to).unwrap();
        release.join().unwrap();
        assert_eq!(fs::read_to_string(&to).unwrap(), "novo");
    }

    #[test]
    fn rename_should_give_up_after_two_seconds() {
        let folder = Folder::new();
        let [from, to] = ["novo", "antigo"].map(|name| folder.join(name));
        fs::write(&from, "novo").unwrap();
        fs::write(&to, "antigo").unwrap();
        let held = hold(&to);
        let start = Instant::now();
        assert!(RealDisk.rename(&from, &to).is_err());
        assert!((2..5).contains(&start.elapsed().as_secs()));
        drop(held);
        assert_eq!(fs::read_to_string(&to).unwrap(), "antigo");
    }
}

#[test]
fn new_file_should_not_replace_an_existing_one() {
    let folder = Folder::new();
    let path = folder.join("selo.aio");
    let _ = save(&RealDisk, &path, &seal(), Expected::Absent).unwrap();
    let before = fs::read(&path).unwrap();
    let error = save(&RealDisk, &path, &seal_without_wires(1), Expected::Absent).unwrap_err();
    assert!(matches!(error, SaveError::Exists), "{error}");
    assert_eq!(fs::read(&path).unwrap(), before);
}
