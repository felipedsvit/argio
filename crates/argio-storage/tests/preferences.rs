//! As preferências, que são entrada não confiável.

mod common;

use argio_storage::{Preferences, PreferencesError, RealDisk};
use common::{FaultyDisk, Folder};
use std::fs;

fn preferring(language: &str) -> Preferences {
    Preferences { language: Some(language.to_owned()), ..Preferences::default() }
}

#[test]
fn choice_should_be_read_back() {
    let folder = Folder::new();
    // A pasta de dados pode ainda não existir.
    let path = folder.join("dados/preferencias.json");
    for preferences in [preferring("pt-BR"), preferring("es"), Preferences::default()] {
        preferences.write(&RealDisk, &path).unwrap();
        assert_eq!(Preferences::read(&RealDisk, &path).unwrap(), preferences);
    }
    assert_eq!(folder.names(), ["dados"]);
    assert_eq!(fs::read_dir(folder.join("dados")).unwrap().count(), 1);
}

#[test]
fn anything_out_of_the_format_should_be_refused() {
    let good = r#"{"format":"argio-preferences","version":1,"language":"es"}"#;
    assert_eq!(Preferences::parse(good.as_bytes()).unwrap(), preferring("es"));
    for bad in [
        "",
        "es",
        "null",
        "[]",
        "{}",
        r#"{"format":"argio-preferences"}"#,
        r#"{"format":"argio-preferences","version":1,"language":7}"#,
        r#"{"format":"argio-preferences","version":1,"language":"es","unexpected":"dark"}"#,
        r#"{"format":"argio-preferences","version":1,"language":"es","language":"en"}"#,
        r#"{"format":"argio-preferences","version":1} {}"#,
    ] {
        let error = Preferences::parse(bad.as_bytes()).unwrap_err();
        assert!(matches!(error, PreferencesError::Malformed(_)), "{bad}: {error}");
    }
    assert!(Preferences::parse(b"{\"format\":\"\xff\"}").is_err());
    for other in [good.replace("argio-preferences", "outro"), good.replace(":1", ":3")] {
        let error = Preferences::parse(other.as_bytes()).unwrap_err();
        assert!(matches!(error, PreferencesError::Unknown), "{other}");
    }
}

#[test]
fn size_should_be_limited() {
    let folder = Folder::new();
    let path = folder.join("preferencias.json");
    let good = r#"{"format":"argio-preferences","version":1}"#;
    fs::write(&path, good.to_owned() + &" ".repeat(64 * 1024 - good.len())).unwrap();
    assert_eq!(Preferences::read(&RealDisk, &path).unwrap(), Preferences::default());
    fs::write(&path, good.to_owned() + &" ".repeat(64 * 1024 + 1 - good.len())).unwrap();
    assert!(matches!(Preferences::read(&RealDisk, &path), Err(PreferencesError::TooLarge)));
    // Um arquivo enorme não é lido inteiro.
    fs::File::create(&path).unwrap().set_len(1 << 32).unwrap();
    assert!(matches!(Preferences::read(&RealDisk, &path), Err(PreferencesError::TooLarge)));
}

#[test]
fn failure_at_any_step_should_keep_complete_preferences() {
    let mut steps = vec![];
    for operation in 0.. {
        let folder = Folder::new();
        let path = folder.join("preferencias.json");
        preferring("es").write(&RealDisk, &path).unwrap();
        let disk = FaultyDisk::failing_at(operation, true);
        let result = preferring("en").write(&disk, &path);
        let Some(step) = disk.failed() else {
            result.unwrap();
            break;
        };
        assert!(result.is_err(), "{step}");
        let expected = if step == "sync_folder" { "en" } else { "es" };
        assert_eq!(Preferences::read(&RealDisk, &path).unwrap(), preferring(expected), "{step}");
        steps.push(step);
    }
    let expected = [
        "resolve",
        "permissions",
        "create_new",
        "set_permissions",
        "write",
        "sync",
        "rename",
        "sync_folder",
    ];
    assert_eq!(steps, expected);
}
