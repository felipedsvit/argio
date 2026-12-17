//! Histórico de edições do projeto aberto.

use argio_domain::Change;
use std::collections::VecDeque;
use std::fmt;

/// Maior quantidade de edições que podem ser desfeitas.
pub(crate) const MAX_STEPS: usize = 200;

/// Identifica um estado do documento desde que o projeto foi aberto.
///
/// Desfazer e refazer voltam ao número do estado correspondente. Uma edição nova recebe um número
/// nunca usado. Há alterações pendentes quando a revisão atual difere da última gravada (ADR-008).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Revision(u64);

impl fmt::Display for Revision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Um passo possível: a mudança a aplicar e a revisão a que ela leva.
#[derive(Debug)]
struct Step {
    change: Change,
    to: Revision,
}

#[derive(Debug, Default)]
pub(crate) struct History {
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    current: Revision,
    last: Revision,
}

impl History {
    pub(crate) fn revision(&self) -> Revision {
        self.current
    }

    pub(crate) fn undo(&self) -> Option<&Change> {
        self.undo.back().map(|step| &step.change)
    }

    pub(crate) fn redo(&self) -> Option<&Change> {
        self.redo.last().map(|step| &step.change)
    }

    pub(crate) fn redo_revision(&self) -> Option<Revision> {
        self.redo.last().map(|step| step.to)
    }

    /// Registra uma edição já aplicada. O que havia para refazer deixa de existir.
    pub(crate) fn record(&mut self, change: Change) {
        self.redo.clear();
        if self.undo.len() == MAX_STEPS {
            self.undo.pop_front();
        }
        self.undo.push_back(Step { change: change.inverse(), to: self.current });
        self.last = Revision(self.last.0 + 1);
        self.current = self.last;
    }

    /// Registra que a mudança de [`undo`](Self::undo) foi aplicada.
    pub(crate) fn undone(&mut self) {
        if let Some(step) = self.undo.pop_back() {
            self.redo.push(Step { change: step.change.inverse(), to: self.current });
            self.current = step.to;
        }
    }

    /// Registra que a mudança de [`redo`](Self::redo) foi aplicada.
    pub(crate) fn redone(&mut self) {
        if let Some(step) = self.redo.pop() {
            self.undo.push_back(Step { change: step.change.inverse(), to: self.current });
            self.current = step.to;
        }
    }
}
