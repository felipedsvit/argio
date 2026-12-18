//! Leitura e gravação do formato `.aio`.

use argio_domain::{
    Component, Document, DomainError, Endpoint, Junction, MAX_COMPONENTS, MAX_COORDINATE,
    MAX_JUNCTIONS, MAX_WIRES, Point, Rotation, Wire,
};
use argio_storage::{MAX_BYTES, ReadError, read, write};

const SEAL: &str = include_str!("../../../docs/exemplos/selo.aio");

/// Troca a primeira ocorrência e falha se o texto não existir no exemplo.
fn altered(from: &str, to: &str) -> String {
    assert!(SEAL.contains(from), "{from} não está no exemplo");
    SEAL.replacen(from, to, 1)
}

#[test]
fn written_project_should_read_back_equal_and_with_the_same_bytes() {
    let document = read(SEAL.as_bytes()).unwrap();
    let bytes = write(&document).unwrap();
    let again = read(&bytes).unwrap();
    assert_eq!(again, document);
    assert_eq!(write(&again).unwrap(), bytes);
}

#[test]
fn explicit_null_coil_should_be_malformed_but_absent_coil_is_accepted() {
    let null = altered(r#""coil": "k1""#, r#""coil": null"#);
    assert!(matches!(read(null.as_bytes()), Err(ReadError::Malformed(_))));
    let absent = altered("\"params\": {},\n      \"coil\": \"k1\"", "\"params\": {}");
    assert!(read(absent.as_bytes()).is_ok());
}

#[test]
fn unknown_fields_and_parameters_should_be_malformed() {
    for text in [
        altered(r#""version": 5"#, r#""version": 5, "extra": 0"#),
        altered(r#""params": {}"#, r#""params": {"volts": 24}"#),
        altered(r#""terminal": "+""#, r#""terminal": "+", "junction": "x""#),
    ] {
        assert!(matches!(read(text.as_bytes()), Err(ReadError::Malformed(_))));
    }
}

#[test]
fn future_version_should_not_look_like_a_corrupted_file() {
    let future = altered(r#""version": 5"#, r#""version": 6, "novo": {}"#);
    assert!(matches!(read(future.as_bytes()), Err(ReadError::FutureVersion(6))));
}

#[test]
fn version_1_project_should_open_and_be_written_as_version_5() {
    let old = altered(r#""version": 5"#, r#""version": 1"#);
    let document = read(old.as_bytes()).unwrap();
    assert_eq!(document, read(SEAL.as_bytes()).unwrap());
    let bytes = write(&document).unwrap();
    assert!(bytes.starts_with(br#"{"format":"aio","version":5,"#));
}

#[test]
fn other_json_and_truncated_files_should_be_refused() {
    let other = altered(r#""format": "aio""#, r#""format": "outro""#);
    assert!(matches!(read(other.as_bytes()), Err(ReadError::NotAProject)));
    assert!(matches!(read(&SEAL.as_bytes()[..SEAL.len() / 2]), Err(ReadError::Malformed(_))));
}

#[test]
fn values_outside_the_domain_should_name_the_cause() {
    let cases = [
        (altered(r#""rotation": 0"#, r#""rotation": 45"#), DomainError::InvalidRotation(45)),
        (altered(r#""label": "K1""#, r#""label": "K1 ""#), DomainError::InvalidLabel),
        (altered(r#""x": 0"#, r#""x": 100001"#), DomainError::OutOfRange),
    ];
    for (text, expected) in cases {
        match read(text.as_bytes()) {
            Err(ReadError::Domain(error)) => assert_eq!(error, expected),
            other => panic!("esperado {expected:?}, veio {other:?}"),
        }
    }
}

#[test]
fn size_limit_should_be_checked_before_parsing() {
    let mut bytes = SEAL.as_bytes().to_vec();
    bytes.resize(MAX_BYTES, b' ');
    assert!(read(&bytes).is_ok());
    bytes.push(b' ');
    assert!(matches!(read(&bytes), Err(ReadError::TooLarge(n)) if n == MAX_BYTES + 1));
}

/// CA-28, parte do formato: todas as contagens e textos no máximo.
#[test]
fn ca_28_largest_project_should_fit_and_read_back_equal() {
    let long = |prefix: &str, i: usize| format!("{prefix}{i:0>63}");
    let corner = Point::new(-MAX_COORDINATE, -MAX_COORDINATE).unwrap();
    let coil = long("c", 0);
    let components = (0..MAX_COMPONENTS).map(|i| {
        let component = Component {
            kind: "button.momentary.nc".into(),
            label: "\u{10FFFF}".repeat(64).as_str().try_into().unwrap(),
            at: corner,
            rotation: Rotation::R270,
            coil: Some(coil.as_str().try_into().unwrap()),
        };
        (long("c", i).as_str().try_into().unwrap(), component)
    });
    let junctions = (0..MAX_JUNCTIONS)
        .map(|i| (long("j", i).as_str().try_into().unwrap(), Junction { at: corner }));
    let end = Endpoint::Terminal(
        coil.as_str().try_into().unwrap(),
        "ABCDEFGHIJKLMNOP".try_into().unwrap(),
    );
    let wires = (0..MAX_WIRES).map(|i| {
        let wire = Wire { from: end.clone(), to: end.clone(), points: vec![corner; 5] };
        (long("w", i).as_str().try_into().unwrap(), wire)
    });
    let document = Document::new(components, junctions, wires).unwrap();
    let bytes = write(&document).unwrap();
    assert!(bytes.len() <= MAX_BYTES, "{} bytes", bytes.len());
    println!("pior caso: {} bytes", bytes.len());
    assert_eq!(read(&bytes).unwrap(), document);
}
