//! Leitura e gravação do formato `.aio`.

use argio_domain::{
    Component, Delays, Document, DomainError, Endpoint, Junction, MAX_COMPONENTS, MAX_COORDINATE,
    MAX_DELAY_MS, MAX_JUNCTIONS, MAX_WIRES, Point, Rotation, TitleBlock, TitleField, Wire,
};
use argio_storage::{MAX_BYTES, ReadError, read, write};

const SEAL: &str = include_str!("../../../docs/exemplos/selo.aio");

/// Troca a primeira ocorrência e falha se o texto não existir no exemplo.
fn altered(from: &str, to: &str) -> String {
    assert!(SEAL.contains(from), "{from} não está no exemplo");
    SEAL.replacen(from, to, 1)
}

/// Como [`altered`], sobre um texto qualquer.
fn altered_in(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "{from} não está no texto");
    text.replacen(from, to, 1)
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
        altered(r#""version": 24"#, r#""version": 24, "extra": 0"#),
        altered(r#""params": {}"#, r#""params": {"volts": 24}"#),
        altered(r#""terminal": "+""#, r#""terminal": "+", "junction": "x""#),
    ] {
        assert!(matches!(read(text.as_bytes()), Err(ReadError::Malformed(_))));
    }
}

#[test]
fn display_values_should_be_read_since_version_20() {
    let values = include_str!("../../../fuzz/seeds/aio-v20-values.aio");
    assert!(read(values.as_bytes()).is_ok());
    for version in 1..=19 {
        let old = altered_in(values, r#""version":20"#, &format!(r#""version":{version}"#));
        assert!(matches!(read(old.as_bytes()), Err(ReadError::Malformed(_))), "version {version}");
    }
}

#[test]
fn future_version_should_not_look_like_a_corrupted_file() {
    let future = altered(r#""version": 24"#, r#""version": 25, "novo": {}"#);
    assert!(matches!(read(future.as_bytes()), Err(ReadError::FutureVersion(25))));
}

#[test]
fn older_projects_should_open_and_be_written_as_version_24() {
    let expected = read(SEAL.as_bytes()).unwrap();
    for version in 1..=20 {
        let old = altered(r#""version": 24"#, &format!(r#""version": {version}"#));
        let document = read(old.as_bytes()).unwrap();
        assert_eq!(document, expected);
        let bytes = write(&document).unwrap();
        assert!(bytes.starts_with(br#"{"format":"aio","version":24,"#));
        assert_eq!(read(&bytes).unwrap(), document);
    }
}

#[test]
fn ca_82_detector_project_should_round_trip_in_version_23() {
    let seed = include_bytes!("../../../fuzz/seeds/aio-v19-detector.aio");
    let project = read(seed).unwrap();
    assert!(
        project
            .components()
            .values()
            .any(|part| part.kind == "detector.inductive.npn.no_nc".into())
    );
    let saved = write(&project).unwrap();
    assert!(saved.starts_with(br#"{"format":"aio","version":24,"#));
    assert_eq!(read(&saved).unwrap(), project);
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

/// A cor de um componente e o tipo de condutor de um fio entram na versão 8.
#[test]
fn color_and_conductor_should_be_read_and_written_back() {
    let colored = altered(r#""params": {}"#, r#""params": {"color": "red"}"#);
    let colored =
        altered_in(&colored, "\"points\": []", "\"points\": [], \"conductor\": \"phase\"");
    let document = read(colored.as_bytes()).unwrap();
    let colors = document.components().values().filter_map(|c| c.color.as_ref());
    assert_eq!(colors.map(|color| color.as_str()).collect::<Vec<_>>(), ["red"]);
    let conductors = document.wires().values().filter_map(|wire| wire.conductor.as_ref());
    assert_eq!(conductors.map(|conductor| conductor.as_str()).collect::<Vec<_>>(), ["phase"]);
    let bytes = write(&document).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(text.contains(r#""params":{"color":"red"}"#), "{text}");
    assert!(text.contains(r#""conductor":"phase""#), "{text}");
    assert_eq!(read(&bytes).unwrap(), document);
    // Sem cor nem condutor, o arquivo é o de antes.
    let plain = String::from_utf8(write(&read(SEAL.as_bytes()).unwrap()).unwrap()).unwrap();
    assert!(!plain.contains("color") && !plain.contains("conductor"));
}

#[test]
fn malformed_color_and_conductor_should_be_refused() {
    let null_color = altered(r#""params": {}"#, r#""params": {"color": null}"#);
    let spaced = altered(r#""params": {}"#, r#""params": {"color": "dark red"}"#);
    let null_conductor = altered("\"points\": []", "\"points\": [], \"conductor\": null");
    let long = "c".repeat(33);
    let long = altered("\"points\": []", &format!("\"points\": [], \"conductor\": \"{long}\""));
    assert!(matches!(read(null_color.as_bytes()), Err(ReadError::Malformed(_))));
    assert!(matches!(read(null_conductor.as_bytes()), Err(ReadError::Malformed(_))));
    for text in [spaced, long] {
        assert!(matches!(
            read(text.as_bytes()),
            Err(ReadError::Domain(DomainError::InvalidChoice))
        ));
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
            color: Some("c".repeat(32).as_str().try_into().unwrap()),
            delays: Some(Delays::new(MAX_DELAY_MS, MAX_DELAY_MS).unwrap()),
            display: Default::default(),
            numbers: [(
                "ABCDEFGHIJKLMNOP".try_into().unwrap(),
                "\u{10FFFF}".repeat(8).as_str().try_into().unwrap(),
            )]
            .into(),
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
        let conductor = Some("c".repeat(32).as_str().try_into().unwrap());
        let wire = Wire { from: end.clone(), to: end.clone(), points: vec![corner; 5], conductor };
        (long("w", i).as_str().try_into().unwrap(), wire)
    });
    let document = Document::new(components, junctions, wires).unwrap();
    let bytes = write(&document).unwrap();
    assert!(bytes.len() <= MAX_BYTES, "{} bytes", bytes.len());
    println!("pior caso: {} bytes", bytes.len());
    assert_eq!(read(&bytes).unwrap(), document);
}

#[test]
fn delays_should_be_read_and_written_back_and_refused_when_null_or_too_long() {
    let timed = altered(r#""params": {}"#, r#""params": {"on_ms": 1500, "off_ms": 0}"#);
    let document = read(timed.as_bytes()).unwrap();
    let coil = document.components().iter().find_map(|(_, c)| c.delays);
    assert_eq!(coil, Some(Delays::new(1500, 0).unwrap()));
    let bytes = write(&document).unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains(r#""on_ms":1500,"off_ms":0"#));
    assert_eq!(read(&bytes).unwrap(), document);

    let only_on = altered(r#""params": {}"#, r#""params": {"on_ms": 7}"#);
    let found = read(only_on.as_bytes()).unwrap();
    assert!(found.components().iter().any(|(_, c)| c.delays == Some(Delays::new(7, 0).unwrap())));

    let null = altered(r#""params": {}"#, r#""params": {"on_ms": null}"#);
    assert!(matches!(read(null.as_bytes()), Err(ReadError::Malformed(_))));
    let long = altered(r#""params": {}"#, r#""params": {"off_ms": 3600001}"#);
    assert!(read(long.as_bytes()).is_err());
}

/// Um detector em (10, 10), girado, com um fio de `terminal` até uma junção.
fn detector_file(version: u8, kind: &str, rotation: u16, terminal: &str, rest: &str) -> String {
    format!(
        r#"{{"format":"aio","version":{version},"components":[{{"id":"b","type":"{kind}","label":"B1","x":10,"y":10,"rotation":{rotation},"params":{{}}}}],"junctions":[{rest}],"wires":[{{"id":"w","from":{{"component":"b","terminal":"{terminal}"}},"to":{{"junction":"j"}},"points":[]}}]}}"#
    )
}

/// Os vértices do único fio, depois de ler o arquivo.
#[expect(clippy::unwrap_used, reason = "função auxiliar de teste")]
fn vertices(text: &str) -> Vec<(i32, i32)> {
    let document = read(text.as_bytes()).unwrap();
    let wire = document.wires().values().next().unwrap();
    wire.points.iter().map(|at| (at.x(), at.y())).collect()
}

#[test]
fn ca_86_old_detector_wires_should_keep_their_path_to_the_moved_terminal() {
    let (npn, pnp) = ("detector.inductive.npn.no", "detector.photo.pnp.nc");
    for (kind, rotation, terminal, junction, expected) in [
        // O fio sobe do lugar antigo: ganha o vértice.
        (npn, 0, "BN", (9, 0), vec![(9, 8)]),
        (npn, 0, "BU", (9, 20), vec![(9, 12)]),
        (npn, 0, "BK", (20, 9), vec![(12, 9)]),
        (pnp, 0, "BK", (20, 11), vec![(12, 11)]),
        (npn, 90, "BK", (11, 20), vec![(11, 12)]),
        (npn, 180, "BK", (0, 11), vec![(8, 11)]),
        (npn, 270, "BK", (9, 0), vec![(9, 8)]),
        // O fio já segue pela reta que une os dois lugares: nada a acrescentar.
        (npn, 0, "BN", (0, 8), vec![]),
        (npn, 0, "BN", (20, 8), vec![]),
        (npn, 0, "BK", (12, 20), vec![]),
        // O que não mudou de lugar fica como estava.
        ("detector.magnetic.npn.no_nc", 0, "BK", (20, 9), vec![]),
        ("detector.magnetic.2w.no", 0, "1", (20, 9), vec![]),
    ] {
        let at = format!(r#"{{"id":"j","x":{},"y":{}}}"#, junction.0, junction.1);
        let case = format!("{kind} {rotation} {terminal} {junction:?}");
        for version in [19, 20] {
            let old = detector_file(version, kind, rotation, terminal, &at);
            assert_eq!(vertices(&old), expected, "{case} v{version}");
        }
        assert_eq!(vertices(&detector_file(21, kind, rotation, terminal, &at)), [], "{case}");
    }
}

#[test]
fn ca_86_a_full_wire_should_open_without_the_extra_vertex() {
    let at = r#"{"id":"j","x":9,"y":0}"#;
    let old = detector_file(20, "detector.inductive.npn.no", 0, "BN", at);
    let points = vec![r#"{"x":9,"y":5}"#; argio_domain::MAX_POINTS_PER_WIRE].join(",");
    let full = altered_in(&old, r#""points":[]"#, &format!(r#""points":[{points}]"#));
    assert_eq!(vertices(&full).len(), argio_domain::MAX_POINTS_PER_WIRE);
}

#[test]
fn ca_96_title_block_should_be_saved_and_read_back() {
    let mut title = TitleBlock::default();
    title.set(TitleField::Designer, " Ana ").unwrap();
    title.set(TitleField::Date, "24/12/2026").unwrap();
    let document = Document::default().with_title_block(title);
    let bytes = write(&document).unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(text.contains(r#""title_block":{"date":"24/12/2026","designer":"Ana"}"#), "{text}");
    assert_eq!(read(&bytes).unwrap(), document);
    // Sem nada preenchido, o campo não aparece.
    assert!(!String::from_utf8(write(&Document::default()).unwrap()).unwrap().contains("title"));
}
