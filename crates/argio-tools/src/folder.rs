use crate::assistant::{New, Open, Save};
use crate::{Assistant, Code, Problem, Request, Scope, Tool, tools};
use argio_app::Project;
use argio_app::files::{self, EXTENSION};
use argio_app::model::CheckedDocument;
use serde_json::{Value, json};
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

/// Maior quantidade de projetos listados.
const MAX_LISTED: usize = 1_000;

/// Projeto em memória de um assistente que trabalha nos arquivos de uma pasta, sem janela.
pub struct Desk {
    folder: PathBuf,
    write: bool,
    project: Project<fn() -> Uuid>,
    assistant: Assistant,
}

impl Desk {
    /// Começa com um projeto vazio. Nada fora da pasta é lido nem gravado.
    ///
    /// # Errors
    ///
    /// Falha ao localizar a pasta.
    pub fn new(folder: &Path, write: bool) -> io::Result<Self> {
        let folder = folder.canonicalize()?;
        if !folder.is_dir() {
            return Err(io::ErrorKind::NotADirectory.into());
        }
        Ok(Self { folder, write, project: empty(), assistant: Assistant::default() })
    }

    /// As ferramentas oferecidas.
    #[must_use]
    pub fn tools(&self) -> Vec<Tool> {
        tools(self.scope())
    }

    fn scope(&self) -> Scope {
        Scope::Folder { write: self.write }
    }

    /// Atende uma chamada.
    ///
    /// # Errors
    ///
    /// [`Problem`] com o motivo da recusa. O projeto e os arquivos continuam como estavam.
    pub fn call(&mut self, name: &str, arguments: Value) -> Result<Value, Problem> {
        match Request::parse(self.scope(), name, arguments)? {
            Request::List => self.list(),
            Request::New(New { discard_changes }) => {
                self.require_saved(discard_changes)?;
                self.replace(empty())
            }
            Request::Open(Open { path, discard_changes }) => {
                self.require_saved(discard_changes)?;
                let path = self.existing(&path)?;
                let (document, file) = files::open(&path).map_err(|error| Problem::open(&error))?;
                self.replace(Project::from_file(document, file, Uuid::new_v4))
            }
            Request::Save(request) => self.save(&request),
            request @ (Request::Catalog
            | Request::Describe(_)
            | Request::Check
            | Request::Simulate(_)
            | Request::Edit(_)
            | Request::Undo(_)
            | Request::Redo(_)
            | Request::Press(_)
            | Request::Stop) => self.assistant.call(&mut self.project, &request),
        }
    }

    fn replace(&mut self, project: Project<fn() -> Uuid>) -> Result<Value, Problem> {
        self.project = project;
        self.assistant = Assistant::default();
        self.assistant.call(&mut self.project, &Request::Describe(Default::default()))
    }

    fn require_saved(&self, discard_changes: bool) -> Result<(), Problem> {
        if self.project.has_unsaved_changes() && !discard_changes {
            return Err(Problem::new(
                Code::UnsavedChanges,
                "the current project has changes that were not saved; save them or discard them",
            ));
        }
        Ok(())
    }

    fn list(&self) -> Result<Value, Problem> {
        let unreadable = |error: io::Error| {
            Problem::new(Code::UnreadableFile, "the folder could not be read")
                .detail(error.kind().to_string())
        };
        let mut names = Vec::new();
        for entry in fs::read_dir(&self.folder).map_err(unreadable)? {
            let path = entry.map_err(unreadable)?.path();
            if is_project(&path) && self.allowed(&path).is_some_and(|path| is_project(&path)) {
                names.extend(path.file_name().map(|name| name.to_string_lossy().into_owned()));
            }
        }
        names.sort_unstable();
        let complete = names.len() <= MAX_LISTED;
        names.truncate(MAX_LISTED);
        Ok(json!({ "projects": names, "complete": complete }))
    }

    fn save(&mut self, Save { path, replace }: &Save) -> Result<Value, Problem> {
        let file = self.project.file();
        let path = match (path, file) {
            (Some(path), _) => self.destination(path)?,
            // O caminho guardado é conferido de novo: ele pode ter virado um link para fora.
            (None, Some(file)) => {
                let path = file.path.strip_prefix(&self.folder).map_err(|_| outside())?;
                self.destination(path.to_str().ok_or_else(outside)?)?
            }
            (None, None) => {
                return Err(Problem::new(
                    Code::NoPath,
                    "this project was never saved; give a path",
                ));
            }
        };
        let expected = self.project.expected(&path, *replace);
        let (document, version) =
            (self.project.editor().document().clone(), self.project.version());
        let saved =
            files::save(&path, &document, expected).map_err(|error| Problem::save(&error))?;
        let name = path.strip_prefix(&self.folder).unwrap_or(&path).to_string_lossy().into_owned();
        self.project.record_save(version, path, &saved);
        Ok(crate::assistant::saved(&name, saved.unconfirmed.is_none()))
    }

    /// Caminho real de um projeto que já existe dentro da pasta.
    fn existing(&self, text: &str) -> Result<PathBuf, Problem> {
        let path = self.folder.join(relative(text)?);
        if fs::symlink_metadata(&path).is_err() {
            return Err(Problem::new(
                Code::FileMissing,
                "there is no such file in the allowed folder",
            ));
        }
        self.allowed(&path).filter(|path| is_project(path)).ok_or_else(outside)
    }

    /// Caminho de um projeto a gravar. A pasta precisa existir.
    fn destination(&self, text: &str) -> Result<PathBuf, Problem> {
        let path = self.folder.join(relative(text)?);
        if fs::symlink_metadata(&path).is_ok() {
            return self.existing(text);
        }
        let Some(parent) = path.parent() else {
            return Err(outside());
        };
        match (self.allowed(parent), path.file_name()) {
            (Some(parent), Some(name)) => Ok(parent.join(name)),
            (None, Some(_)) if fs::symlink_metadata(parent).is_err() => Err(Problem::new(
                Code::FileMissing,
                "the folder of this path does not exist in the allowed folder",
            )),
            _ => Err(outside()),
        }
    }

    /// O caminho com links resolvidos, se continuar dentro da pasta.
    fn allowed(&self, path: &Path) -> Option<PathBuf> {
        path.canonicalize().ok().filter(|path| path.starts_with(&self.folder))
    }
}

fn empty() -> Project<fn() -> Uuid> {
    Project::new(CheckedDocument::default(), Uuid::new_v4)
}

fn is_project(path: &Path) -> bool {
    path.extension().and_then(OsStr::to_str).is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

/// Aceita só um caminho relativo, sem `..`, de um arquivo `.aio`.
fn relative(text: &str) -> Result<&Path, Problem> {
    let path = Path::new(text);
    if path.components().any(|part| !matches!(part, Component::Normal(_) | Component::CurDir)) {
        return Err(outside());
    }
    if !is_project(path) {
        return Err(Problem::new(Code::NotAProjectFile, "only .aio files are allowed"));
    }
    Ok(path)
}

fn outside() -> Problem {
    Problem::new(Code::OutsideFolder, "this path is outside the allowed folder")
}
