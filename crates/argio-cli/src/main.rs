//! Executável `argio`: consulta, verifica, simula e edita projetos sem abrir a janela, e serve as
//! mesmas funções a assistentes de IA por MCP (ADR-014).
//!
//! Códigos de saída: 0 para sucesso, 1 para problema no circuito e 2 para falha de uso ou de
//! arquivo.

mod mcp;
mod text;

use argio_app::Project;
use argio_app::files;
use argio_app::model::CheckedDocument;
use argio_tools::{Code, Moment, Operation, Problem, catalog, check, describe, edit, simulate};
use clap::{Parser, Subcommand};
use serde::Serialize;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use text::Text;
use uuid::Uuid;

/// Maior arquivo de operações aceito.
const MAX_OPERATIONS_BYTES: u64 = 4 * 1024 * 1024;

/// Create, check and simulate electrical command schematics without opening the window.
#[derive(Parser)]
#[command(name = "argio", version, after_help = EXIT_CODES)]
struct Arguments {
    /// Print JSON instead of text.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

const EXIT_CODES: &str =
    "Exit codes: 0 success, 1 problem in the circuit, 2 usage or file failure.";

#[derive(Subcommand)]
enum Command {
    /// List the component types and their terminals.
    Catalog,
    /// Show the components and what is connected to what.
    Describe {
        /// Project file.
        file: PathBuf,
        /// Include positions and rotations.
        #[arg(long)]
        layout: bool,
    },
    /// Tell whether the schematic can be simulated and what prevents it.
    Check {
        /// Project file.
        file: PathBuf,
    },
    /// Simulate from rest and show the state after each event.
    Simulate {
        /// Project file.
        file: PathBuf,
        /// All buttons held down at each moment, such as `S1` or `S0,S1`. Use `-` for none. Add
        /// `:tripped` to a protection that accepts manual trips, as in `Q1:tripped` or
        /// `S1,Q1:tripped`. Put `+` and milliseconds before a moment to let time pass first, as in
        /// `+1500 S1`; `+1500` alone waits with the buttons as they are.
        events: Vec<String>,
    },
    /// Apply a list of operations, all or none, and save.
    Edit {
        /// Project file.
        file: PathBuf,
        /// JSON file with the list of operations. Use `-` to read from the standard input.
        #[arg(long, value_name = "FILE")]
        ops: PathBuf,
        /// Start a new project. The file must not exist.
        #[arg(long)]
        create: bool,
    },
    /// Serve an AI assistant through the Model Context Protocol, over standard input and output.
    ///
    /// Without a folder, the assistant works on the drawing open in the ArgIO window, live, after
    /// the person allows it there.
    Mcp {
        /// Work on the projects of this folder, and only on them, without a window.
        #[arg(long)]
        folder: Option<PathBuf>,
        /// Allow the assistant to save projects.
        #[arg(long)]
        write: bool,
    },
}

fn main() -> ExitCode {
    let Arguments { json, command } = Arguments::parse();
    let result = match command {
        Command::Catalog => Output { json }.show(&catalog(), true),
        Command::Describe { file, layout } => open(&file)
            .and_then(|(document, _)| Output { json }.show(&describe(&document, layout), true)),
        Command::Check { file } => open(&file).and_then(|(document, _)| {
            let report = check(&document);
            Output { json }.show(&report, report.ready)
        }),
        Command::Simulate { file, events } => open(&file).and_then(|(document, _)| {
            let simulated = simulate(&document, &moments(&events)?)?;
            Output { json }.show(&simulated, simulated.problems.is_empty())
        }),
        Command::Edit { file, ops, create } => {
            change(&file, &ops, create).and_then(|changed| Output { json }.show(&changed, true))
        }
        Command::Mcp { folder, write } => {
            mcp::serve(folder.as_deref(), write).map(|()| ExitCode::SUCCESS)
        }
    };
    result.unwrap_or_else(|problem| {
        if json {
            // Se a saída não puder ser escrita, o código de saída ainda informa a falha.
            drop(write_json(&serde_json::json!({ "error": problem })));
        } else {
            eprintln!("{}", text::problem(&problem));
        }
        ExitCode::from(2)
    })
}

struct Output {
    json: bool,
}

impl Output {
    /// Mostra um resultado. `good` separa o sucesso de um problema no circuito.
    fn show<T: Serialize + Text + ?Sized>(
        &self,
        result: &T,
        good: bool,
    ) -> Result<ExitCode, Problem> {
        let written = if self.json {
            write_json(result)
        } else {
            io::stdout().lock().write_all(result.text().as_bytes())
        };
        match written {
            // Quem lê pode fechar a saída antes do fim, como `head`.
            Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
                Err(Problem::new(Code::OutputFailed, "the result could not be written"))
            }
            Ok(()) | Err(_) => Ok(ExitCode::from(u8::from(!good))),
        }
    }
}

fn write_json(result: &(impl Serialize + ?Sized)) -> io::Result<()> {
    let mut output = io::stdout().lock();
    serde_json::to_writer_pretty(&mut output, result)?;
    writeln!(output)
}

fn open(path: &Path) -> Result<(CheckedDocument, files::ProjectFile), Problem> {
    files::open(path).map_err(|error| Problem::open(&error))
}

/// Texto que, depois de um rótulo, indica a proteção disparada.
const TRIPPED: &str = ":tripped";

/// `S0,S1` são dois botões acionados ao mesmo tempo, `Q1:tripped` é uma proteção disparada, e `-` é
/// nada.
fn labels(event: &str) -> Moment {
    let mut moment = Moment::default();
    if event == "-" {
        return moment;
    }
    for label in event.split(',').map(str::trim) {
        match label.strip_suffix(TRIPPED) {
            Some(label) => moment.tripped.push(label.trim_end().to_owned()),
            None => moment.held.push(label.to_owned()),
        }
    }
    moment
}

/// Um momento por evento. `+1500 S1` espera 1500 ms e depois aciona `S1`. `+1500` sozinho espera
/// com os botões e disparos como estavam.
fn moments(events: &[String]) -> Result<Vec<Moment>, Problem> {
    let mut moments: Vec<Moment> = Vec::with_capacity(events.len());
    for event in events {
        let (wait_ms, rest) = match event.strip_prefix('+') {
            Some(text) => {
                let (number, rest) = text.split_once(' ').unwrap_or((text, ""));
                let wait_ms = number.parse::<u64>().map_err(|_| {
                    Problem::new(Code::InvalidArguments, "a wait is +milliseconds, such as +1500")
                })?;
                (wait_ms, rest.trim())
            }
            None => (0, event.as_str()),
        };
        let mut moment = match moments.last() {
            Some(previous) if wait_ms > 0 && rest.is_empty() => previous.clone(),
            _ => labels(rest),
        };
        moment.wait_ms = wait_ms;
        moments.push(moment);
    }
    Ok(moments)
}

fn change(path: &Path, operations: &Path, create: bool) -> Result<argio_tools::Changed, Problem> {
    let operations = read_operations(operations)?;
    let new_id: fn() -> Uuid = Uuid::new_v4;
    let mut project = if create {
        Project::new(CheckedDocument::default(), new_id)
    } else {
        let (document, file) = open(path)?;
        Project::from_file(document, file, new_id)
    };
    let changed = edit(&mut project, &operations)?;
    if create || project.has_unsaved_changes() {
        let expected = project.expected(path, false);
        let saved = files::save(path, project.editor().document(), expected)
            .map_err(|error| Problem::save(&error))?;
        if saved.unconfirmed.is_some() {
            eprintln!("warning: the system did not confirm that the file reached the device");
        }
    }
    Ok(changed)
}

fn read_operations(path: &Path) -> Result<Vec<Operation>, Problem> {
    let source: io::Result<Box<dyn Read>> = if path == Path::new("-") {
        Ok(Box::new(io::stdin().lock()))
    } else {
        std::fs::File::open(path).map(|file| Box::new(file) as Box<dyn Read>)
    };
    let mut bytes = Vec::new();
    source
        .and_then(|source| source.take(MAX_OPERATIONS_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|error| {
            Problem::new(Code::UnreadableOperations, "the operations could not be read")
                .detail(error.kind().to_string())
        })?;
    if bytes.len() as u64 > MAX_OPERATIONS_BYTES {
        return Err(Problem::new(Code::TooManyOperations, "the list of operations is too large"));
    }
    serde_json::from_slice(&bytes).map_err(|error| {
        Problem::new(Code::InvalidArguments, "this is not a valid list of operations")
            .detail(error.to_string())
    })
}
