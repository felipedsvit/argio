//! Liga os requisitos e cenários do PRD aos testes do projeto inteiro (ADR-011).

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Cenários sem teste automatizado, e por quê. A lista só pode diminuir.
const WITHOUT_TEST: &[(&str, &str)] = &[
    ("CA-11", "o uso completo pelo teclado ainda não foi implementado"),
    ("CA-13", "as medições de desempenho ainda não foram feitas"),
    ("CA-14", "os três idiomas ainda não foram implementados"),
    ("CA-15", "os três idiomas ainda não foram implementados"),
    ("CA-16", "os três idiomas ainda não foram implementados"),
    ("CA-29", "ainda não há pacotes para conferir"),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// As linhas de tabela de uma seção, sem o cabeçalho, separadas em colunas.
fn rows<'a>(text: &'a str, title: &str) -> Vec<Vec<&'a str>> {
    let mut lines = text.lines().skip_while(|line| line.trim_start_matches('#').trim() != title);
    lines.next();
    let section = lines.take_while(|line| !line.starts_with('#'));
    let rows = section.filter(|line| line.starts_with('|'));
    rows.skip(2).map(|row| row.trim_matches('|').split('|').map(str::trim).collect()).collect()
}

/// Os testes de cenário de um arquivo: `CA-17` para `#[test] fn ca_17_…`.
fn scenarios_tested(source: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut is_test = false;
    for line in source.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("fn ca_") {
            let number: String = name.chars().take_while(char::is_ascii_digit).collect();
            if is_test {
                found.insert(format!("CA-{number}"));
            }
        }
        // Um teste ignorado não confere nada.
        is_test = match line {
            "#[test]" => true,
            _ if line.starts_with("#[ignore") => false,
            _ => is_test && (line.starts_with("#[") || line.starts_with("//")),
        };
    }
    found
}

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// O que está errado entre o PRD, os testes e as exceções.
fn faults(prd: &str, tested: &BTreeSet<String>, exceptions: &[(&str, &str)]) -> Vec<String> {
    let first = |rows: Vec<Vec<&str>>| rows.iter().map(|row| row[0].to_owned()).collect::<Vec<_>>();
    let requirements = first(rows(prd, "Requisitos funcionais"));
    let scenarios = first(rows(prd, "Cenários de aceite"));
    let matrix: BTreeMap<_, BTreeSet<_>> = rows(prd, "Rastreabilidade")
        .iter()
        .map(|row| (row[0].to_owned(), row[1].split(", ").map(str::to_owned).collect()))
        .collect();
    let exceptions: BTreeMap<_, _> = exceptions.iter().copied().collect();
    let mut faults = vec![];
    let mut check = |good: bool, fault: String| {
        if !good {
            faults.push(fault);
        }
    };
    for (kind, ids) in [("requisitos", &requirements), ("cenários", &scenarios)] {
        check(!ids.is_empty(), format!("o PRD não tem {kind}"));
        let unique: BTreeSet<_> = ids.iter().collect();
        check(unique.len() == ids.len(), format!("há {kind} com o mesmo número"));
    }
    for requirement in &requirements {
        let covered = matrix.get(requirement).is_some_and(|row| !row.is_empty());
        check(covered, format!("{requirement} não tem cenário na matriz"));
    }
    for scenario in &scenarios {
        let traced = matrix.values().any(|row| row.contains(scenario));
        check(traced, format!("{scenario} não aparece na matriz"));
        let reason = exceptions.get(scenario.as_str()).filter(|reason| !reason.is_empty());
        match (tested.contains(scenario), reason) {
            (false, None) => check(false, format!("{scenario} não tem teste nem exceção")),
            (true, Some(_)) => check(false, format!("{scenario} já tem teste; retirar a exceção")),
            (true, None) | (false, Some(_)) => {}
        }
    }
    let cited = matrix.values().flatten().map(String::as_str);
    let named = cited.chain(tested.iter().map(String::as_str)).chain(exceptions.keys().copied());
    for unknown in named.filter(|id| !scenarios.iter().any(|known| known == id)) {
        check(false, format!("{unknown} não existe no PRD"));
    }
    faults
}

#[test]
fn every_scenario_should_have_a_test_or_a_reason() {
    let prd = fs::read_to_string(root().join("docs/PRD.md")).unwrap();
    let mut files = vec![];
    sources(&root().join("crates"), &mut files);
    let tested = files.iter().flat_map(|path| scenarios_tested(&fs::read_to_string(path).unwrap()));
    let faults = faults(&prd, &tested.collect(), WITHOUT_TEST);
    assert!(faults.is_empty(), "{faults:#?}");
}

const SAMPLE: &str = "\
## Requisitos funcionais

| ID | O usuário deve conseguir | Critério de aceite |
| --- | --- | --- |
| RF-01 | Abrir | Abre |
| RF-02 | Salvar | Salva |

## Cenários de aceite

| ID | Ação | Resultado esperado |
| --- | --- | --- |
| CA-01 | Abrir | Abre |
| CA-02 | Salvar | Salva |

### Rastreabilidade

| Requisito | Cenários |
| --- | --- |
| RF-01 | CA-01 |
| RF-02 | CA-01, CA-02 |
";

/// O próprio verificador não pode deixar passar uma falha.
#[test]
fn each_kind_of_fault_should_be_found() {
    let tested = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<BTreeSet<_>>();
    let both = tested(&["CA-01", "CA-02"]);
    let none: &[(&str, &str)] = &[];
    assert_eq!(faults(SAMPLE, &both, none), [""; 0]);
    let reason = [("CA-02", "ainda não existe")];
    assert_eq!(faults(SAMPLE, &tested(&["CA-01"]), &reason), [""; 0]);

    let without = |text: &str| SAMPLE.replace(text, "");
    for (prd, tested, exceptions, expected) in [
        (SAMPLE.to_owned(), tested(&["CA-01"]), none, "CA-02 não tem teste nem exceção"),
        (
            SAMPLE.to_owned(),
            tested(&["CA-01"]),
            &[("CA-02", "")],
            "CA-02 não tem teste nem exceção",
        ),
        (SAMPLE.to_owned(), both.clone(), &reason, "CA-02 já tem teste; retirar a exceção"),
        (SAMPLE.to_owned(), tested(&["CA-01", "CA-02", "CA-03"]), none, "CA-03 não existe no PRD"),
        (SAMPLE.to_owned(), both.clone(), &[("CA-04", "nada")], "CA-04 não existe no PRD"),
        (without("| RF-01 | CA-01 |\n"), both.clone(), none, "RF-01 não tem cenário na matriz"),
        (without(", CA-02"), both.clone(), none, "CA-02 não aparece na matriz"),
        (
            without("| CA-02 | Salvar | Salva |\n"),
            tested(&["CA-01"]),
            none,
            "CA-02 não existe no PRD",
        ),
        (SAMPLE.replace("CA-02 | S", "CA-01 | S"), both, none, "há cenários com o mesmo número"),
    ] {
        let found = faults(&prd, &tested, exceptions);
        assert!(found.iter().any(|fault| fault == expected), "{expected}: {found:?}");
    }
    assert_eq!(faults("", &BTreeSet::new(), none).len(), 2);
}

#[test]
fn only_tests_that_run_should_count() {
    let source = "
        /// Texto.
        #[test]
        #[cfg(unix)]
        fn ca_01_runs() {}
        fn ca_02_helper() {}
        #[test]
        #[ignore = \"demorado\"]
        fn ca_03_ignored() {}
        #[test]
        fn other() {}
        fn ca_04_after_a_test() {}
    ";
    assert_eq!(scenarios_tested(source), ["CA-01".to_owned()].into());
}
