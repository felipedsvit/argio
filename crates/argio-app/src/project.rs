use crate::actions::{Action, ActionError};
use crate::editor::{Batch, Edit, EditError, Editor, Selection};
use crate::files::{Expected, ProjectFile, Saved};
use crate::history::Revision;
use crate::simulation::{Held, Simulation};
use argio_catalog::{Actuator, CheckedDocument, ElectricalRole, find};
use argio_domain::{Change, ComponentId};
use argio_simulation::{Halt, compile};
use std::fmt;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Identifica um estado de um projeto, inclusive entre projetos abertos um após o outro.
///
/// Quem guarda uma versão e depois pede uma mudança consegue saber se o desenho ainda é o mesmo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Version {
    project: u32,
    revision: Revision,
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:08x}-{}", self.project, self.revision)
    }
}

/// [`Project::expected`] para um arquivo tirado do projeto, para ser usado fora dele.
pub(crate) fn expectation(file: Option<&ProjectFile>, path: &Path, replace: bool) -> Expected {
    match file {
        _ if replace => Expected::Anything,
        Some(file) if file.path == path => Expected::Content(file.fingerprint),
        Some(_) | None => Expected::Absent,
    }
}

/// O projeto aberto: documento, histórico, simulação e arquivo.
///
/// `F` gera os identificadores das entidades novas, como em [`Editor`].
pub struct Project<F> {
    id: u32,
    editor: Editor<F>,
    simulation: Option<Simulation>,
    simulations: u64,
    file: Option<ProjectFile>,
    saved: Option<Revision>,
}

impl<F: FnMut() -> Uuid> Project<F> {
    /// Projeto novo, sem arquivo e sem alterações pendentes.
    pub fn new(document: CheckedDocument, mut new_id: F) -> Self {
        let id = new_id().as_fields().0;
        let editor = Editor::new(document, new_id);
        let saved = Some(editor.revision());
        Self { id, editor, simulation: None, simulations: 0, file: None, saved }
    }

    /// Projeto lido de um arquivo.
    pub fn from_file(document: CheckedDocument, file: ProjectFile, new_id: F) -> Self {
        Self { file: Some(file), ..Self::new(document, new_id) }
    }

    /// Projeto de uma cópia de recuperação. Fica pendente até ser salvo.
    pub fn recovered(document: CheckedDocument, file: Option<ProjectFile>, new_id: F) -> Self {
        Self { file, saved: None, ..Self::new(document, new_id) }
    }

    /// Identifica o estado atual.
    pub fn version(&self) -> Version {
        Version { project: self.id, revision: self.editor.revision() }
    }

    /// Se a versão é de algum estado deste projeto.
    pub fn owns(&self, version: Version) -> bool {
        version.project == self.id
    }

    /// O estado a que [`Action::Redo`] levaria.
    pub fn redo_version(&self) -> Option<Version> {
        Some(Version { project: self.id, revision: self.editor.redo_revision()? })
    }

    /// O arquivo do projeto, se já foi aberto de um ou salvo.
    pub fn file(&self) -> Option<&ProjectFile> {
        self.file.as_ref()
    }

    /// Desvincula o caminho de uma cópia recuperada para exigir Salvar como.
    pub fn detach_file(&mut self) {
        self.file = None;
        self.saved = None;
    }

    /// Se o estado atual ainda não está no arquivo.
    pub fn has_unsaved_changes(&self) -> bool {
        self.saved != Some(self.editor.revision())
    }

    /// O que o destino deve conter para ser substituído. `replace` é a confirmação do usuário.
    /// `path` deve ser a identidade do caminho (`files::file_identity`).
    pub fn expected(&self, path: &Path, replace: bool) -> Expected {
        expectation(self.file.as_ref(), path, replace)
    }

    /// Registra que um estado foi gravado em um arquivo, mesmo que já não seja o atual.
    ///
    /// Não tem efeito se a versão for de outro projeto. Uma gravação que o sistema não confirmou
    /// atualiza o arquivo, mas mantém o projeto pendente. Nem o estado gravado antes serve mais: o
    /// arquivo já não o contém.
    pub fn record_save(&mut self, version: Version, path: PathBuf, result: &Saved) {
        if self.owns(version) {
            self.file = Some(ProjectFile { path, fingerprint: result.fingerprint });
            self.saved = result.unconfirmed.is_none().then_some(version.revision);
        }
    }

    /// O documento e o histórico, para consulta.
    pub fn editor(&self) -> &Editor<F> {
        &self.editor
    }

    /// A simulação, se estiver em execução.
    pub fn simulation(&self) -> Option<&Simulation> {
        self.simulation.as_ref()
    }

    /// Calcula uma edição sem aplicá-la, como [`Editor::preview`].
    ///
    /// # Errors
    ///
    /// [`ActionError`] se a edição não puder ser planejada ou se houver uma simulação.
    pub fn preview(&mut self, edit: &Edit) -> Result<Change, ActionError> {
        self.require_stopped()?;
        Ok(self.editor.preview(edit)?)
    }

    /// Aplica várias edições em uma única etapa do histórico, ou nenhuma, como [`Editor::batch`].
    ///
    /// # Errors
    ///
    /// O erro da função, ou [`ActionError::Running`] durante a simulação.
    pub fn batch<T, E: From<ActionError>>(
        &mut self,
        edits: impl FnOnce(&mut Batch<'_, F>) -> Result<T, E>,
    ) -> Result<T, E> {
        self.require_stopped()?;
        self.editor.batch_or(edits, |error| E::from(error.into()))
    }

    /// Executa uma ação e devolve as entidades que ela criou. Só uma edição cria entidades.
    ///
    /// # Errors
    ///
    /// [`ActionError::Halted`] encerra a simulação. Os demais erros não mudam nada.
    pub fn perform(&mut self, action: &Action) -> Result<Selection, ActionError> {
        match action {
            Action::Edit(edit) => {
                self.require_stopped()?;
                return Ok(self.editor.edit(edit)?);
            }
            Action::Undo => {
                self.require_stopped()?;
                self.editor.undo().map_err(EditError::from)?;
            }
            Action::Redo => {
                self.require_stopped()?;
                self.editor.redo().map_err(EditError::from)?;
            }
            Action::Start => {
                self.require_stopped()?;
                let circuit = compile(self.editor.document()).map_err(ActionError::Blocked)?;
                self.simulations += 1;
                self.simulation = Some(Simulation::start(self.simulations, circuit)?);
            }
            Action::Stop => self.simulation = None,
            Action::Wait(ms) => {
                if self.simulation.is_none() {
                    return Err(ActionError::NotRunning);
                }
                if let Some(simulation) = self.simulation.take() {
                    self.simulation = Some(simulation.wait(*ms)?);
                }
            }
            Action::Press(id, by) => {
                self.require_buttons([id])?;
                // Soltar não desfaz a posição de um comando com retenção; acionar de novo, sim.
                if self.trips_only(id) {
                    self.act(|held| held.reset_trip(id))?;
                } else if self.retains(id) {
                    self.act(|held| held.toggle_lock(id))?;
                } else {
                    self.act(|held| held.press(id, *by))?;
                }
            }
            Action::Release(id, by) => self.act(|held| held.release(id, *by))?,
            Action::ToggleLock(id) => {
                self.require_buttons([id])?;
                if self.trips_only(id) {
                    self.act(|held| held.reset_trip(id))?;
                } else {
                    self.act(|held| held.toggle_lock(id))?;
                }
            }
            Action::Trip(id) => {
                self.require_buttons([id])?;
                // Em um seletor o disparo é a posição `II`, e repetir o gesto volta a `0`.
                if self.actuator(id) == Some(Actuator::Selector)
                    && self.simulation.as_ref().is_some_and(|run| run.tripped().contains(id))
                {
                    self.act(|held| held.reset_trip(id))?;
                } else if self.trips(id) {
                    self.act(|held| held.trip(id))?;
                }
            }
            Action::ReleaseUnlocked => self.act(Held::release_unlocked)?,
            Action::Hold { pressed, tripped } => {
                self.require_buttons(pressed.iter().chain(tripped))?;
                if let Some(id) = tripped.iter().find(|id| !self.trips(id)) {
                    return Err(ActionError::CannotTrip(id.clone()));
                }
                let pressed = pressed.iter().filter(|id| !self.trips_only(id)).cloned().collect();
                self.act(|held| held.hold(&pressed, tripped))?;
            }
        }
        Ok(Selection::default())
    }

    /// Aciona os botões. Um [`Halt`] deixa o projeto sem simulação.
    fn act(&mut self, change: impl FnOnce(&mut Held)) -> Result<(), Halt> {
        if let Some(simulation) = self.simulation.take() {
            self.simulation = Some(simulation.update(change)?);
        }
        Ok(())
    }

    fn retains(&self, id: &ComponentId) -> bool {
        matches!(self.actuator(id), Some(actuator) if actuator.retains())
    }

    fn trips(&self, id: &ComponentId) -> bool {
        matches!(self.actuator(id), Some(actuator) if actuator.trips())
    }

    fn trips_only(&self, id: &ComponentId) -> bool {
        self.actuator(id).is_some_and(Actuator::trips_only)
    }

    fn actuator(&self, id: &ComponentId) -> Option<Actuator> {
        let component = self.editor.document().document().components().get(id);
        match component.and_then(|component| find(&component.kind))?.role {
            ElectricalRole::Button { actuator, .. } => Some(actuator),
            ElectricalRole::Source { .. }
            | ElectricalRole::Mains { .. }
            | ElectricalRole::Motor { .. }
            | ElectricalRole::Transformer { .. }
            | ElectricalRole::ResistorBank { .. }
            | ElectricalRole::Pole { .. }
            | ElectricalRole::Contact { .. }
            | ElectricalRole::Block { .. }
            | ElectricalRole::Through { .. }
            | ElectricalRole::Coil { .. }
            | ElectricalRole::Latch { .. }
            | ElectricalRole::Impulse { .. }
            | ElectricalRole::Relay { .. }
            | ElectricalRole::Counter { .. }
            | ElectricalRole::Lamp { .. }
            | ElectricalRole::Sounder { .. }
            | ElectricalRole::Resistor { .. }
            | ElectricalRole::Brake { .. }
            | ElectricalRole::Solenoid { .. }
            | ElectricalRole::Diode { .. }
            | ElectricalRole::Starter { .. }
            | ElectricalRole::Converter { .. }
            | ElectricalRole::Emitter { .. } => None,
        }
    }

    fn require_stopped(&self) -> Result<(), ActionError> {
        if self.simulation.is_some() { Err(ActionError::Running) } else { Ok(()) }
    }

    fn require_buttons<'a>(
        &self,
        ids: impl IntoIterator<Item = &'a ComponentId>,
    ) -> Result<(), ActionError> {
        if self.simulation.is_none() {
            return Err(ActionError::NotRunning);
        }
        let components = self.editor.document().document().components();
        let is_button = |id: &ComponentId| {
            let definition = components.get(id).and_then(|component| find(&component.kind));
            definition.is_some_and(|found| matches!(found.role, ElectricalRole::Button { .. }))
        };
        match ids.into_iter().find(|id| !is_button(id)) {
            Some(id) => Err(ActionError::NotAButton(id.clone())),
            None => Ok(()),
        }
    }
}
