use crate::actions::{Action, ActionError};
use crate::editor::{Batch, Edit, EditError, Editor, Selection};
use crate::simulation::{Held, Simulation};
use argio_catalog::{CheckedDocument, ElectricalRole, find};
use argio_domain::{Change, ComponentId};
use argio_simulation::{Halt, compile};
use uuid::Uuid;

/// O projeto aberto: documento, histórico e simulação.
///
/// `F` gera os identificadores das entidades novas, como em [`Editor`].
pub struct Project<F> {
    editor: Editor<F>,
    simulation: Option<Simulation>,
}

impl<F: FnMut() -> Uuid> Project<F> {
    /// Abre um documento, sem histórico e sem simulação.
    pub fn new(document: CheckedDocument, new_id: F) -> Self {
        Self { editor: Editor::new(document, new_id), simulation: None }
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
        self.editor.batch(edits)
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
                self.simulation = Some(Simulation::start(circuit)?);
            }
            Action::Stop => self.simulation = None,
            Action::Press(id, by) => {
                self.require_buttons([id])?;
                self.act(|held| held.press(id, *by))?;
            }
            Action::Release(id, by) => self.act(|held| held.release(id, *by))?,
            Action::ToggleLock(id) => {
                self.require_buttons([id])?;
                self.act(|held| held.toggle_lock(id))?;
            }
            Action::ReleaseUnlocked => self.act(Held::release_unlocked)?,
            Action::Hold(buttons) => {
                self.require_buttons(buttons)?;
                self.act(|held| held.hold(buttons))?;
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
