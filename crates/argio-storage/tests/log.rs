//! O registro local tem tamanho limitado e pode falhar sem consequências.

mod common;

use argio_storage::append_log;
use common::Folder;
use std::fs;

#[test]
fn log_should_keep_the_latest_lines_within_five_mebibytes() {
    let folder = Folder::new();
    let place = folder.join("dados");
    let line = |number: usize| format!("{number:08} {}\n", "x".repeat(54));
    // Cerca de 8 MiB, em blocos que enchem os dois arquivos quase até o fim.
    let count = 128_000;
    let lines: Vec<_> = (0..count).map(line).collect();
    for block in lines.chunks(8_191) {
        append_log(&place, block.concat().as_bytes()).unwrap();
        let sizes =
            fs::read_dir(&place).unwrap().map(|file| file.unwrap().metadata().unwrap().len());
        let sizes: Vec<_> = sizes.collect();
        assert!(sizes.len() <= 2 && sizes.iter().sum::<u64>() <= 5 * 1024 * 1024, "{sizes:?}");
    }
    let read = |name: &str| fs::read_to_string(place.join(name)).unwrap();
    let kept = read("registro.anterior.log") + &read("registro.log");
    assert!(kept.len() > 2 * 1024 * 1024);
    let first: usize = kept[..8].parse().unwrap();
    assert_eq!(kept, lines[first..].concat(), "o fim do registro não pode ter falhas");
}

#[test]
fn log_without_a_place_should_only_return_an_error() {
    let folder = Folder::new();
    fs::write(folder.join("dados"), "outro arquivo").unwrap();
    assert!(append_log(&folder.join("dados"), b"linha\n").is_err());
    assert_eq!(fs::read_to_string(folder.join("dados")).unwrap(), "outro arquivo");
}
