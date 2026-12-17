//! Medidas de desempenho do núcleo no projeto de referência (PRD, CA-13).
//!
//! Abrir e salvar usam o disco real, com a confirmação de gravação. O projeto fica em
//! `target/tmp/referencia.aio`, para medir a janela com ele (ver `docs/FERRAMENTAS.md`).

#![expect(clippy::unwrap_used, reason = "uma medida que falha precisa parar")]

#[path = "../tests/common/reference.rs"]
mod reference;

use argio_app::files::{self, Expected};
use argio_app::{Action, Origin, Project};
use criterion::{BatchSize, Criterion};
use std::fs;
use std::path::Path;
use uuid::Uuid;

fn measure(criterion: &mut Criterion) {
    // A pasta temporária do sistema pode ficar na memória, e gravar nela não mediria o disco.
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("referencia.aio");
    fs::write(&path, reference::reference()).unwrap();

    criterion.bench_function("abrir", |run| run.iter(|| files::open(&path).unwrap()));

    let (document, _) = files::open(&path).unwrap();
    criterion.bench_function("salvar", |run| {
        run.iter(|| files::save(&path, &document, Expected::Anything).unwrap());
    });

    let button = document.document().components().iter();
    let mut button = button.filter(|(_, found)| found.label.as_str() == reference::START);
    let button = button.next().unwrap().0.clone();
    let running = || {
        let mut project = Project::new(document.clone(), Uuid::new_v4);
        project.perform(&Action::Start).unwrap();
        project
    };
    criterion.bench_function("iniciar a simulação", |run| {
        run.iter_batched(
            || Project::new(document.clone(), Uuid::new_v4),
            |mut project| {
                project.perform(&Action::Start).unwrap();
                project
            },
            BatchSize::SmallInput,
        );
    });
    criterion.bench_function("acionar um botão", |run| {
        let press = Action::Press(button.clone(), Origin::Pointer);
        run.iter_batched(
            running,
            |mut project| {
                project.perform(&press).unwrap();
                project
            },
            BatchSize::SmallInput,
        );
    });
}

fn main() {
    let mut criterion = Criterion::default().configure_from_args();
    measure(&mut criterion);
    criterion.final_summary();
}
