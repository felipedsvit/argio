//! O leitor de cópias de recuperação, que trabalha sobre uma pasta.

#![no_main]

use argio_storage::{RealDisk, abandoned};
use libfuzzer_sys::Corpus;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::{env, fs, process};

/// Cada processo tem a sua pasta, para duas execuções não misturarem as entradas.
static FOLDER: LazyLock<PathBuf> = LazyLock::new(|| {
    let folder = env::temp_dir().join(format!("argio-fuzz-{}", process::id()));
    fs::create_dir_all(&folder).expect("a temporary folder");
    folder
});

argio_fuzz::target!(|bytes| {
    fs::write(FOLDER.join("a.aio-recovery"), bytes).expect("a copy to read");
    let found = abandoned(&RealDisk, &FOLDER).expect("a folder that can be listed");
    assert_eq!(found.len(), 1, "a damaged copy is still offered, with the reason");
    if found[0].content().is_ok() { Corpus::Keep } else { Corpus::Reject }
});
