//! Gravação de um arquivo que não é um projeto.

mod common;

use argio_storage::{RealDisk, SaveError, export};
use common::{FaultyDisk, Folder};
use std::fs;

#[test]
fn ca_91_export_should_only_replace_when_confirmed() {
    let folder = Folder::new();
    let path = folder.join("folha.pdf");
    assert!(export(&RealDisk, &path, b"um", false).unwrap().is_none());
    assert!(matches!(export(&RealDisk, &path, b"dois", false), Err(SaveError::Exists)));
    assert_eq!(fs::read(&path).unwrap(), b"um");
    assert!(export(&RealDisk, &path, b"dois", true).unwrap().is_none());
    assert_eq!(fs::read(&path).unwrap(), b"dois");
    assert_eq!(folder.names(), ["folha.pdf"]);
}

#[test]
fn ca_91_failure_at_any_step_should_keep_a_complete_file() {
    for replace in [true, false] {
        for operation in 0.. {
            let folder = Folder::new();
            let path = folder.join("folha.pdf");
            if replace {
                fs::write(&path, "um").unwrap();
            }
            let disk = FaultyDisk::failing_at(operation, true);
            let result = export(&disk, &path, b"dois", replace);
            let Some(step) = disk.failed() else {
                assert!(result.unwrap().is_none());
                break;
            };
            let found = fs::read(&path).ok();
            if step == "sync_folder" {
                assert!(result.unwrap().is_some());
                assert_eq!(found.unwrap(), b"dois");
            } else {
                assert!(result.is_err(), "{step}");
                assert_eq!(found, replace.then(|| b"um".to_vec()), "{step}");
            }
        }
    }
}
