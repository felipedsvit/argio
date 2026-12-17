//! O que acontece a um arquivo `.aio` qualquer quando a pessoa o abre.

#![no_main]

use argio_storage::{read, write};
use libfuzzer_sys::Corpus;

argio_fuzz::target!(|bytes| {
    let Ok(document) = read(bytes) else { return Corpus::Reject };
    let saved = write(&document).expect("an accepted project can be saved");
    assert_eq!(read(&saved).expect("a saved project can be opened"), document);
    let _ = argio_catalog::check(document);
    Corpus::Keep
});
