#![no_main]
//! O catálogo estável pode conter dados inválidos mesmo depois da autenticação.
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let _ = argio_update::validate_manifest(bytes);
});
