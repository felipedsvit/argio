//! O registro local não pode dizer nada do projeto da pessoa nem atrapalhar o uso (ADR-011).

use super::*;
use crate::log::Log;
use argio_tools::Code;
use std::collections::BTreeSet;
use std::panic;
use std::sync::atomic::{AtomicBool, Ordering};

/// Um valor do registro: número, `true` ou um texto fixo do programa.
fn is_fixed(name: &str, value: &str, texts: &BTreeSet<String>) -> bool {
    value.parse::<u128>().is_ok()
        || value == "true"
        || texts.contains(value)
        // Outros testes do mesmo processo também podem ter um pânico de propósito.
        || (name == "panic" && value.ends_with(".rs\"") && !value.contains(['/', '\\']))
}

/// As linhas do registro, sem a hora, depois de conferir que só têm valores fixos.
fn lines(folder: &Path) -> Vec<String> {
    let codes = Code::ALL.iter().map(|code| code.as_str());
    let operations = [
        "open",
        "save",
        "start_recovery",
        "release_file",
        "save_copy",
        "clear_copy",
        "find_copies",
        "finish",
    ];
    let others = ["save_preferences", "discard_copy", "export"];
    let texts: BTreeSet<_> =
        codes.chain(operations).chain(others).map(|text| format!("\"{text}\"")).collect();
    let log = fs::read_to_string(folder.join("registro.log")).unwrap();
    log.lines()
        .map(|line| {
            let (time, line) = line.split_once(' ').unwrap();
            assert!(time.ends_with('Z') && !time.contains(char::is_whitespace), "{time}");
            let (place, values) = line.split_once(": ").unwrap();
            let place: Vec<_> = place.split_whitespace().collect();
            assert!(["INFO", "WARN", "ERROR"].contains(&place[0]), "{line}");
            assert!(place.len() == 2 && place[1].starts_with("argio_"), "{line}");
            for pair in values.split(' ') {
                let (name, value) = pair.split_once('=').unwrap_or_else(|| panic!("{line}"));
                assert!(is_fixed(name, value, &texts), "valor que não é fixo: {line}");
            }
            values.to_owned()
        })
        .collect()
}

/// Usa a janela com nomes fáceis de achar e confere, linha por linha, o que foi registrado.
#[test]
fn log_should_have_nothing_from_the_project() {
    let mut screen = Screen::empty();
    let place = screen.path("registro");
    let log = Log::new(place.clone());
    // A thread de entrada e saída também registra, e por isso o registro vale para o processo.
    tracing::subscriber::set_global_default(log.subscriber()).unwrap();
    // O que já mostrava o pânico, como o terminal, continua funcionando.
    let (shown, before) = (Arc::new(AtomicBool::new(false)), panic::take_hook());
    let seen = Arc::clone(&shown);
    panic::set_hook(Box::new(move |panic| {
        seen.fetch_or(panic.payload().is::<String>(), Ordering::Relaxed);
        before(panic);
    }));
    log.watch_panics();

    let secret = screen.path("cliente sigiloso.aio");
    fs::write(&secret, SEAL.replace("\"K1\"", "\"Sigilo\"")).unwrap();
    screen.open(secret.clone());
    let coil = screen.symbol("Sigilo");
    screen.click(coil);
    screen.key(Modifiers::NONE, Key::Delete);
    screen.key(Modifiers::NONE, Key::F5);
    assert!(screen.shows("Contato sem bobina"));
    screen.key(COMMAND, Key::S);
    screen.settle();
    let damaged = screen.path("outro sigiloso.aio");
    fs::write(&damaged, "{\"sigilo\": 1").unwrap();
    screen.open(damaged);
    screen.press("Fechar");
    fs::write(&secret, SEAL).unwrap();
    screen.key(COMMAND, Key::Z);
    screen.key(COMMAND, Key::S);
    screen.settle();
    tracing::error!(target: "outra_biblioteca", "sigilo");
    // Uma fila que a gravação não consegue acompanhar.
    (0..2_000).for_each(|_| crate::log::problem(Code::UserBusy));
    let failure = std::thread::spawn(|| panic::panic_any("sigilo".to_owned()));
    assert!(failure.join().is_err());
    assert!(shown.load(Ordering::Relaxed));

    // Um pânico pode encerrar o programa, e por isso ele já precisa estar gravado.
    let text = fs::read_to_string(place.join("registro.log")).unwrap();
    assert!(!text.to_lowercase().contains("sigil"), "{text}");
    assert!(!text.contains(screen.folder.to_str().unwrap()), "{text}");
    let lines = lines(&place);
    let codes = [Code::UnlinkedContact, Code::ChangedOutside, Code::DamagedFile]
        .map(|code| format!("code=\"{}\"", code.as_str()));
    let others = ["operation=\"open\" ms=", "operation=\"save\" ms=", "panic=\"log.rs\" line="];
    for expected in codes.iter().map(String::as_str).chain(others) {
        assert!(lines.iter().any(|line| line.starts_with(expected)), "{expected}: {lines:?}");
    }
}

/// Sem lugar para o registro, o aplicativo funciona igual.
#[test]
fn log_that_cannot_be_written_should_not_get_in_the_way() {
    let mut screen = Screen::empty();
    let place = screen.path("ocupado");
    fs::write(&place, "outro arquivo").unwrap();
    let log = Log::new(place.clone());
    tracing::subscriber::with_default(log.subscriber(), || {
        let start = Instant::now();
        let seal = screen.path("selo.aio");
        fs::write(&seal, SEAL).unwrap();
        screen.open(seal);
        screen.press("Simular");
        crate::log::problem(Code::UserBusy);
        log.flush();
        assert_eq!(screen.active(), labels(&[]));
        assert!(start.elapsed() < Duration::from_secs(15));
    });
    assert_eq!(fs::read_to_string(place).unwrap(), "outro arquivo");
}
