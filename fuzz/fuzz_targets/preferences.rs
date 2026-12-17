//! O leitor de preferências.

#![no_main]

use argio_storage::Preferences;
use libfuzzer_sys::Corpus;

argio_fuzz::target!(|bytes| {
    if Preferences::parse(bytes).is_ok() { Corpus::Keep } else { Corpus::Reject }
});
