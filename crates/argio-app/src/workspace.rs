//! O projeto ativo de uma janela, com leitura, gravação e cópias de recuperação em outra thread.

use crate::files::{self, Disk, OpenError, Preferences, ProjectFile, RealDisk, SaveError, Saved};
use crate::project::{self, Project, Version};
use crate::worker::{Lost, Notify, Worker};
use argio_catalog::{CatalogError, CheckedDocument, check};
pub use argio_storage::{Abandoned, RecoveryError};
use argio_storage::{Origin, RecoverySession, SessionId, abandoned};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use uuid::Uuid;

/// O projeto de uma janela, com identificadores novos ao acaso.
pub type ActiveProject = Project<fn() -> Uuid>;

/// Intervalo entre as cópias de recuperação.
pub const COPY_INTERVAL: Duration = Duration::from_secs(60);

/// O que aconteceu desde a última consulta.
#[derive(Debug)]
pub enum Event {
    /// O projeto pedido é agora o projeto ativo.
    Opened,
    /// O projeto pedido não pôde ser aberto. O atual continua ativo.
    OpenFailed(PathBuf, OpenError),
    /// O projeto atual mudou enquanto o outro era lido, e por isso não foi substituído.
    OpenCancelled,
    /// O arquivo foi gravado. `false` se o sistema não confirmou que chegou ao dispositivo.
    Saved(bool),
    /// O arquivo continua como estava, e o projeto, pendente. `false` se ele já não é o projeto
    /// ativo, e repetir gravaria outro no lugar.
    SaveFailed(PathBuf, SaveError, bool),
    /// O PDF foi gravado. `false` se o sistema não confirmou que chegou ao dispositivo.
    Exported(PathBuf, bool),
    /// O PDF não foi gravado, e o que houver no destino continua como estava.
    ExportFailed(PathBuf, SaveError),
    /// A thread de entrada e saída parou. O que estava em andamento precisa ser pedido de novo.
    Interrupted,
    /// Há trabalho de sessões que terminaram sem salvar, em [`Workspace::recoverable`].
    Recoverable,
    /// As cópias de recuperação não estão funcionando.
    RecoveryFailed(RecoveryError),
    /// As preferências não foram gravadas e só valem nesta sessão.
    PreferencesFailed(io::Error),
}

/// Motivo pelo qual uma cópia não pôde ser recuperada. Ela continua disponível.
#[derive(Debug, thiserror::Error)]
pub enum RecoverError {
    /// A cópia está danificada.
    #[error("the recovery copy cannot be used")]
    Damaged,
    /// O projeto da cópia foi recusado pelo catálogo.
    #[error(transparent)]
    Catalog(#[from] CatalogError),
}

enum Done {
    SessionStarted(Result<Arc<RecoverySession>, RecoveryError>),
    Opened(u64, PathBuf, Result<(CheckedDocument, ProjectFile), OpenError>),
    Saved(PathBuf, Version, Result<Saved, SaveError>),
    Exported(PathBuf, Result<Option<io::Error>, SaveError>),
    Copied(Version, Result<(), RecoveryError>),
    Cleared(io::Result<()>),
    Found(io::Result<Vec<Abandoned>>),
    Preferred(io::Result<()>),
}

/// O projeto ativo e o andamento dos pedidos ao disco (ADR-008).
///
/// Nenhuma função espera o disco. Os resultados chegam por [`poll`](Self::poll).
pub struct Workspace<D = RealDisk> {
    project: ActiveProject,
    owner: Uuid,
    claims: Arc<Mutex<BTreeMap<PathBuf, Uuid>>>,
    recovery_folder: Option<PathBuf>,
    worker: Worker<D, Done>,
    recovery: Option<Arc<RecoverySession>>,
    recoverable: Vec<Abandoned>,
    /// Cópia recuperada, apagada quando o conteúdo dela estiver na cópia desta sessão ou no arquivo.
    adopted: Option<Abandoned>,
    /// A versão que está na cópia de recuperação.
    copied: Option<Version>,
    copying: bool,
    next_copy: Instant,
    /// O número da última abertura pedida e a versão ativa naquele momento. O resultado de um pedido
    /// anterior é ignorado.
    opening: Option<(u64, Version)>,
    openings: u64,
    saving: bool,
    /// Salvamento pedido durante outro. Espera porque depende do resultado dele.
    next_save: Option<(PathBuf, bool)>,
}

impl<D: Disk + Send + Sync + 'static> Workspace<D> {
    /// Começa com um projeto vazio e procura cópias de sessões interrompidas.
    ///
    /// Sem `folder`, ou se a pasta não puder ser usada, não há cópias de recuperação. O motivo é
    /// devolvido, e o aplicativo continua funcionando.
    pub fn new(
        disk: D,
        folder: Option<&Path>,
        now: Instant,
        notify: Notify,
    ) -> (Self, Option<io::Error>) {
        let mut worker = Worker::new(disk, notify);
        let recovery = folder.ok_or_else(|| io::ErrorKind::NotFound.into()).and_then(|folder| {
            let id = SessionId::try_from(Uuid::new_v4().to_string().as_str())
                .map_err(io::Error::other)?;
            let session = RecoverySession::start(folder, id)?;
            let folder = folder.to_owned();
            worker.send("find_copies", move |disk| Done::Found(abandoned(disk, &folder)));
            Ok(Arc::new(session))
        });
        let (recovery, error) = match recovery {
            Ok(session) => (Some(session), None),
            Err(error) => (None, Some(error)),
        };
        let workspace = Self {
            project: Project::new(CheckedDocument::default(), Uuid::new_v4),
            recovery_folder: folder.map(Path::to_owned),
            owner: Uuid::new_v4(),
            claims: Arc::default(),
            worker,
            recovery,
            recoverable: Vec::new(),
            adopted: None,
            copied: None,
            copying: false,
            next_copy: now + COPY_INTERVAL,
            opening: None,
            openings: 0,
            saving: false,
            next_save: None,
        };
        (workspace, error)
    }

    /// Abre outra sessão com fila e cópia independentes. A busca de cópias fica na sessão original.
    pub fn sibling(&self, now: Instant) -> (Self, Option<io::Error>) {
        let mut worker = self.worker.sibling();
        if let Some(folder) = self.recovery_folder.clone() {
            worker.send("start_recovery", move |_| {
                let started = SessionId::try_from(Uuid::new_v4().to_string().as_str())
                    .map_err(io::Error::other)
                    .map_err(RecoveryError::from)
                    .and_then(|id| {
                        RecoverySession::start(&folder, id)
                            .map(Arc::new)
                            .map_err(RecoveryError::from)
                    });
                Done::SessionStarted(started)
            });
        }
        (
            Self {
                project: Project::new(CheckedDocument::default(), Uuid::new_v4),
                recovery_folder: self.recovery_folder.clone(),
                owner: Uuid::new_v4(),
                claims: Arc::clone(&self.claims),
                worker,
                recovery: None,
                recoverable: Vec::new(),
                adopted: None,
                copied: None,
                copying: false,
                next_copy: now + COPY_INTERVAL,
                opening: None,
                openings: 0,
                saving: false,
                next_save: None,
            },
            None,
        )
    }

    /// Reúne as cópias descobertas na sessão que apresenta o diálogo de recuperação.
    pub fn take_recoverable_from(&mut self, other: &mut Self) {
        self.recoverable.append(&mut other.recoverable);
    }

    /// O projeto ativo.
    pub fn project(&self) -> &ActiveProject {
        &self.project
    }

    /// O projeto ativo, para alterá-lo.
    pub fn project_mut(&mut self) -> &mut ActiveProject {
        &mut self.project
    }

    /// Se há uma abertura em andamento. Uma mudança no projeto atual a cancela.
    pub fn is_opening(&self) -> bool {
        self.opening.is_some()
    }

    /// Se há um salvamento em andamento.
    pub fn is_saving(&self) -> bool {
        self.saving
    }

    /// Se todos os pedidos já foram atendidos.
    pub fn is_idle(&self) -> bool {
        self.worker.is_idle()
    }

    /// Troca o projeto ativo por um vazio. As alterações não salvas são descartadas.
    pub fn new_project(&mut self) {
        self.replace(Project::new(CheckedDocument::default(), Uuid::new_v4));
    }

    /// Pede a abertura de um arquivo. Ao terminar, ele substitui o projeto ativo, e as alterações
    /// não salvas são descartadas. Se outra abertura estiver em andamento, vale só esta.
    pub fn open(&mut self, path: PathBuf) {
        self.openings += 1;
        let number = self.openings;
        self.opening = Some((number, self.project.version()));
        self.worker.send("open", move |disk| {
            let result = files::open_on(disk, &path).map(|(document, mut file)| {
                file.path = files::file_identity(&path);
                (document, file)
            });
            Done::Opened(number, path, result)
        });
    }

    /// Pede o salvamento. `replace` confirma a substituição de um arquivo que já existe ou que
    /// outro programa alterou.
    pub fn save(&mut self, path: PathBuf, replace: bool) {
        if self.saving {
            self.next_save = Some((path, replace));
            return;
        }
        self.saving = true;
        let recorded = self.project.file().cloned();
        let document = Arc::clone(self.project.editor().document());
        let version = self.project.version();
        let claims = Arc::clone(&self.claims);
        let owner = self.owner;
        self.worker.send("save", move |disk| {
            // A identidade é conferida na fila de E/S: resolver links bloqueia.
            let identity = files::file_identity(&path);
            // Os dois lados viram identidade, para que outro jeito de escrever o mesmo caminho não
            // pareça um arquivo novo.
            let recorded = recorded.map(|file| ProjectFile {
                path: files::file_identity(&file.path),
                fingerprint: file.fingerprint,
            });
            let expected = project::expectation(recorded.as_ref(), &identity, replace);
            let accepted = {
                let mut claims = claims.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                *claims.entry(identity.clone()).or_insert(owner) == owner
            };
            let result = if accepted {
                files::save_on(disk, &path, &document, expected)
            } else {
                Err(SaveError::OpenInAnotherTab)
            };
            Done::Saved(identity, version, result)
        });
    }

    /// Grava um arquivo feito a partir do projeto, como o PDF. O projeto não fica salvo por isso.
    /// `replace` confirma a substituição do que houver no destino.
    pub fn export(&mut self, path: PathBuf, bytes: Vec<u8>, replace: bool) {
        self.worker.send("export", move |disk| {
            let result = argio_storage::export(disk, &path, &bytes, replace);
            Done::Exported(path, result)
        });
    }

    /// Grava as preferências da pessoa. Não tem relação com o projeto nem com o histórico dele.
    pub fn save_preferences(&mut self, path: PathBuf, preferences: Preferences) {
        self.worker
            .send("save_preferences", move |disk| Done::Preferred(preferences.write(disk, &path)));
    }

    /// Cópias de sessões que terminaram sem salvar, à espera de uma decisão. Enquanto estão aqui,
    /// nenhuma outra janela as oferece.
    pub fn recoverable(&self) -> &[Abandoned] {
        &self.recoverable
    }

    /// Troca o projeto ativo pelo da cópia na posição informada, que fica pendente até ser salvo.
    /// Uma posição inexistente não tem efeito.
    ///
    /// # Errors
    ///
    /// [`RecoverError`] se a cópia não puder ser usada. Ela continua na lista.
    pub fn recover(&mut self, index: usize) -> Result<(), RecoverError> {
        let Some(copy) = self.recoverable.get(index) else { return Ok(()) };
        let content = copy.content().map_err(|_| RecoverError::Damaged)?;
        let document = check(content.document.clone())?;
        let file = content.origin.as_ref().map(|origin| ProjectFile {
            path: origin.path.clone(),
            fingerprint: origin.fingerprint,
        });
        self.replace(Project::recovered(document, file, Uuid::new_v4));
        self.adopted = Some(self.recoverable.remove(index));
        Ok(())
    }

    /// Apaga a cópia na posição informada, que o usuário não quer.
    pub fn discard(&mut self, index: usize) {
        if index < self.recoverable.len() {
            let copy = self.recoverable.remove(index);
            self.worker.send("discard_copy", move |_| Done::Cleared(copy.discard()));
        }
    }

    /// Deixa as cópias restantes para a próxima vez que o aplicativo abrir.
    pub fn postpone(&mut self) {
        self.recoverable.clear();
    }

    /// Apaga a cópia desta sessão. Chamar ao fechar, depois de salvar ou de o usuário descartar as
    /// alterações, e então esperar [`is_idle`](Self::is_idle).
    pub fn close(&mut self) {
        self.discard_adopted();
        let claims = Arc::clone(&self.claims);
        let owner = self.owner;
        self.worker.send("release_file", move |_| {
            claims
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .retain(|_, id| *id != owner);
            Done::Cleared(Ok(()))
        });
        if let Some(session) = self.recovery.take() {
            self.worker.send("finish", move |_| {
                // Os pedidos anteriores já terminaram, e esta é a última referência.
                Done::Cleared(Arc::into_inner(session).map_or(Ok(()), RecoverySession::finish))
            });
        }
    }

    /// Recebe os resultados e, se for a hora, pede a cópia de recuperação.
    pub fn poll(&mut self, now: Instant) -> Vec<Event> {
        let mut events = Vec::new();
        while let Some(answer) = self.worker.receive() {
            let event = match answer {
                Ok(done) => self.receive(done),
                Err(Lost) => {
                    (self.saving, self.copying, self.opening) = (false, false, None);
                    self.next_save = None;
                    Some(Event::Interrupted)
                }
            };
            events.extend(event);
        }
        self.update_copy(now);
        events
    }

    /// Quanto falta para [`poll`](Self::poll) ter uma cópia a fazer, se houver algo para copiar.
    pub fn next_copy_in(&self, now: Instant) -> Option<Duration> {
        let waiting = self.recovery.is_some() && self.wanted_copy() != self.copied;
        waiting.then(|| self.next_copy.saturating_duration_since(now))
    }

    fn receive(&mut self, done: Done) -> Option<Event> {
        match done {
            Done::SessionStarted(Ok(session)) => {
                self.recovery = Some(session);
                None
            }
            Done::SessionStarted(Err(error)) => Some(Event::RecoveryFailed(error)),
            Done::Opened(number, path, result) => {
                if number != self.openings {
                    return None;
                }
                let expected = self.opening.take().map(|(_, version)| version);
                match result {
                    Err(error) => Some(Event::OpenFailed(path, error)),
                    Ok(_) if expected != Some(self.project.version()) => Some(Event::OpenCancelled),
                    Ok((document, file)) => {
                        self.replace(Project::from_file(document, file, Uuid::new_v4));
                        Some(Event::Opened)
                    }
                }
            }
            Done::Saved(path, version, result) => {
                self.saving = false;
                let event = match result {
                    Ok(saved) => {
                        self.project.record_save(version, path, &saved);
                        if saved.unconfirmed.is_none() && !self.project.has_unsaved_changes() {
                            self.discard_adopted();
                        }
                        Event::Saved(saved.unconfirmed.is_none())
                    }
                    Err(error) => {
                        // Um pedido de gravação feito durante esta falha é descartado sem evento
                        // próprio: `SaveFailed` avisa a interface, que decide de novo.
                        self.next_save = None;
                        Event::SaveFailed(path, error, self.project.owns(version))
                    }
                };
                self.sync_claim();
                if let Some((path, replace)) = self.next_save.take() {
                    self.save(path, replace);
                }
                Some(event)
            }
            Done::Exported(path, result) => Some(match result {
                Ok(unconfirmed) => Event::Exported(path, unconfirmed.is_none()),
                Err(error) => Event::ExportFailed(path, error),
            }),
            Done::Copied(version, result) => {
                self.copying = false;
                match result {
                    Ok(()) => {
                        self.copied = Some(version);
                        if version == self.project.version() {
                            self.discard_adopted();
                        }
                        None
                    }
                    Err(error) => Some(Event::RecoveryFailed(error)),
                }
            }
            Done::Cleared(result) => result.err().map(|error| Event::RecoveryFailed(error.into())),
            Done::Found(Ok(copies)) => {
                self.recoverable = copies;
                (!self.recoverable.is_empty()).then_some(Event::Recoverable)
            }
            Done::Found(Err(error)) => Some(Event::RecoveryFailed(error.into())),
            Done::Preferred(result) => result.err().map(Event::PreferencesFailed),
        }
    }

    fn replace(&mut self, project: ActiveProject) {
        self.discard_adopted();
        self.project = project;
        self.sync_claim();
        (self.opening, self.next_save) = (None, None);
    }

    fn sync_claim(&self) {
        let path = self.project.file().map(|file| &file.path);
        let mut claims = self.claims.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        claims.retain(|file, owner| *owner != self.owner || path == Some(file));
        if let Some(file) = path {
            claims.entry(file.clone()).or_insert(self.owner);
        }
    }

    /// Recupera como cópia sem nome quando outra aba já abriu o original.
    pub fn detach_file(&mut self) {
        self.project.detach_file();
        self.sync_claim();
    }

    fn discard_adopted(&mut self) {
        if let Some(copy) = self.adopted.take() {
            self.worker.send("discard_copy", move |_| Done::Cleared(copy.discard()));
        }
    }

    /// A versão que a cópia de recuperação deveria ter. Sem alterações pendentes, não há cópia.
    fn wanted_copy(&self) -> Option<Version> {
        self.project.has_unsaved_changes().then(|| self.project.version())
    }

    fn update_copy(&mut self, now: Instant) {
        let wanted = self.wanted_copy();
        let Some(session) = &self.recovery else { return };
        if self.copying || self.saving || wanted == self.copied {
            return;
        }
        let session = Arc::clone(session);
        let Some(version) = wanted else {
            self.copied = None;
            self.worker.send("clear_copy", move |_| Done::Cleared(session.clear()));
            return;
        };
        if now < self.next_copy {
            return;
        }
        (self.copying, self.next_copy) = (true, now + COPY_INTERVAL);
        let document = Arc::clone(self.project.editor().document());
        let origin = self.project.file().cloned();
        self.worker.send("save_copy", move |disk| {
            let origin =
                origin.map(|ProjectFile { path, fingerprint }| Origin { path, fingerprint });
            let document = document.document();
            let result = session.save(disk, document, origin.as_ref(), SystemTime::now());
            Done::Copied(version, result)
        });
    }
}
