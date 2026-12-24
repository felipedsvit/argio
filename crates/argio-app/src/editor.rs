//! Edição do documento: cada operação é aplicada por inteiro e ocupa uma etapa do histórico.

mod arrange;
mod draft;
mod layout;
mod route;
mod router;
mod settle;

use crate::history::{History, Revision};
use argio_catalog::{CatalogError, ChangeError, CheckedDocument, find};
use argio_domain::{
    Change, Choice, Component, ComponentId, Delays, Designation, DisplayField, Document,
    DomainError, Endpoint, JunctionId, Label, Point, Replace, Rotation, TerminalKey, TitleBlock,
    TypeKey, WireId,
};
use draft::Draft;
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use uuid::Uuid;

/// Conjunto de entidades do desenho.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    /// Componentes.
    pub components: BTreeSet<ComponentId>,
    /// Junções.
    pub junctions: BTreeSet<JunctionId>,
    /// Fios.
    pub wires: BTreeSet<WireId>,
}

/// Onde um fio novo começa ou termina.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// Um terminal ou uma junção existente.
    Existing(Endpoint),
    /// Um ponto do desenho. Une-se à junção e aos fios que passam por ele, ou cria uma junção.
    At(Point),
}

/// Uma operação de edição.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Troca o carimbo da folha.
    TitleBlock(TitleBlock),
    /// Coloca um componente. [`suggest_label`] fornece um rótulo livre.
    Insert {
        /// Tipo do catálogo.
        kind: TypeKey,
        /// Rótulo, que não pode estar em uso.
        label: Label,
        /// Posição da origem.
        at: Point,
        /// Rotação inicial.
        rotation: Rotation,
    },
    /// Remove a seleção, os fios ligados a ela e as junções que ficarem sem fios. Contatos de uma
    /// bobina removida perdem o vínculo.
    Remove(Selection),
    /// Desloca componentes e junções. Os fios os acompanham. Fios selecionados são ignorados.
    Move {
        /// O que deslocar.
        selection: Selection,
        /// Deslocamento horizontal.
        dx: i32,
        /// Deslocamento vertical, positivo para baixo.
        dy: i32,
    },
    /// Gira cada componente 90 graus no sentido horário, em torno da própria origem.
    Rotate(BTreeSet<ComponentId>),
    /// Troca o rótulo de um componente. Os vínculos não mudam.
    Rename {
        /// Componente.
        id: ComponentId,
        /// Rótulo novo, que não pode estar em uso por outro componente.
        label: Label,
    },
    /// Associa um contato a uma bobina, ou desfaz a associação.
    Link {
        /// Contato.
        contact: ComponentId,
        /// Bobina que passa a comandá-lo.
        coil: Option<ComponentId>,
    },
    /// Troca a cor de um componente, ou a devolve à padrão do tipo com `None`.
    Color {
        /// Componente.
        id: ComponentId,
        /// Cor nova. O catálogo diz quais cada tipo admite.
        color: Option<Choice>,
    },
    /// Troca o tipo por uma variação dele, como o contato NA pelo NF, mantendo posição, rótulo,
    /// vínculo com a bobina e os fios dos terminais que existem nos dois tipos. O fio de um terminal
    /// que o tipo novo não tem é desligado, na mesma etapa.
    Retype {
        /// Componente.
        id: ComponentId,
        /// Tipo novo, que o catálogo oferece como variação do atual.
        kind: TypeKey,
    },
    /// Troca o número de exibição de um terminal, ou o devolve ao nome do catálogo com `None`.
    Number {
        /// Componente.
        id: ComponentId,
        /// Terminal, pelo nome do catálogo.
        terminal: TerminalKey,
        /// Número novo. Só muda o texto mostrado, nunca o que está ligado a quê.
        number: Option<Designation>,
    },
    /// Altera uma anotação do esquema ou a remove com `None`.
    DisplayValue {
        /// Componente anotado.
        id: ComponentId,
        /// Campo a editar.
        field: DisplayField,
        /// Valor e unidade digitados.
        value: Option<String>,
    },
    /// Troca os atrasos de uma bobina temporizadora, ou os remove com `None`.
    Delays {
        /// Bobina.
        id: ComponentId,
        /// Atrasos novos, em milissegundos.
        delays: Option<Delays>,
    },
    /// Troca o tipo de condutor de um fio, ou o torna um fio comum com `None`.
    Conduct {
        /// Fio.
        wire: WireId,
        /// Tipo novo, como fase ou neutro.
        conductor: Option<Choice>,
    },
    /// Traça um fio.
    Connect {
        /// Início.
        from: Anchor,
        /// Fim.
        to: Anchor,
        /// Vértices intermediários.
        points: Vec<Point>,
    },
    /// Troca o traçado de um fio. Passar sobre outro fio não os une.
    Reshape {
        /// Fio.
        wire: WireId,
        /// Vértices intermediários novos.
        points: Vec<Point>,
    },
    /// Une em uma junção todos os fios que passam por um ponto. Com um único fio, cria uma
    /// derivação.
    Join(Point),
    /// Solta um terminal. Os demais terminais da rede continuam ligados entre si.
    Disconnect(ComponentId, TerminalKey),
    /// Escolhe lugares livres para os componentes e refaz, com trechos retos, os fios deles e os
    /// fios selecionados. As ligações e o restante do desenho não mudam. Junções são ignoradas.
    Arrange(Selection),
}

/// Motivo pelo qual uma edição foi recusada. O documento e o histórico continuam como estavam.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum EditError {
    /// O resultado violaria uma regra do domínio ou do catálogo.
    #[error(transparent)]
    Refused(#[from] ChangeError),
    /// O tipo novo não é uma variação do atual.
    #[error("component {0} has no variation of that type")]
    NotAVariation(ComponentId),
    /// O fio não existe.
    #[error("wire {0} does not exist")]
    UnknownWire(WireId),
    /// O rótulo já é usado por outro componente.
    #[error("label is already used by component {0}")]
    LabelInUse(ComponentId),
    /// O fio começaria e terminaria no mesmo lugar.
    #[error("a wire needs two different ends")]
    SameEnd,
    /// Há um terminal no ponto. O fio deve ser ligado diretamente a ele.
    #[error("there is a terminal of component {0} at this point")]
    OnTerminal(ComponentId),
    /// O lugar já é ocupado por outro componente.
    #[error("component {0} already occupies this place")]
    Occupied(ComponentId),
    /// Não há caminho para um fio entre estas extremidades sem passar sobre um componente ou sobre
    /// outra ligação.
    #[error("there is no free path for a wire")]
    NoRoute(Endpoint, Endpoint),
    /// Nenhum fio passa pelo ponto.
    #[error("there is no wire to join at this point")]
    NothingToJoin,
}

impl From<DomainError> for EditError {
    fn from(error: DomainError) -> Self {
        Self::Refused(error.into())
    }
}

impl From<CatalogError> for EditError {
    fn from(error: CatalogError) -> Self {
        Self::Refused(error.into())
    }
}

/// O projeto aberto e o histórico de edições.
///
/// `F` gera os identificadores das entidades novas. O aplicativo usa [`Uuid::new_v4`], e os testes
/// usam uma sequência fixa.
#[derive(Debug)]
pub struct Editor<F> {
    document: Arc<CheckedDocument>,
    history: History,
    new_id: F,
}

impl<F: FnMut() -> Uuid> Editor<F> {
    /// Abre um documento, sem nada para desfazer.
    pub fn new(document: CheckedDocument, new_id: F) -> Self {
        Self { document: Arc::new(document), history: History::default(), new_id }
    }

    /// O documento atual. Clonar o `Arc` fornece uma cópia que edições seguintes não alteram.
    pub fn document(&self) -> &Arc<CheckedDocument> {
        &self.document
    }

    /// A revisão do documento atual.
    pub fn revision(&self) -> Revision {
        self.history.revision()
    }

    /// Calcula uma edição sem aplicá-la, para mostrar uma prévia durante um gesto.
    ///
    /// Limites de quantidade e vínculos só são verificados por [`edit`](Self::edit).
    ///
    /// # Errors
    ///
    /// [`EditError`] se a edição não puder ser planejada.
    pub fn preview(&mut self, edit: &Edit) -> Result<Change, EditError> {
        let mut draft = plan(&self.document, edit, &mut self.new_id)?;
        draft.settle()?;
        Ok(draft.finish())
    }

    /// Aplica uma edição e devolve as entidades que ela criou.
    ///
    /// Uma edição sem efeito não entra no histórico.
    ///
    /// # Errors
    ///
    /// Em qualquer [`EditError`], o documento e o histórico continuam como estavam.
    pub fn edit(&mut self, edit: &Edit) -> Result<Selection, EditError> {
        let change = self.preview(edit)?;
        if change.is_empty() {
            return Ok(Selection::default());
        }
        Arc::make_mut(&mut self.document).apply(&change)?;
        let created = created(&change);
        self.history.record(change);
        Ok(created)
    }

    /// Aplica várias edições em uma única etapa do histórico, ou nenhuma.
    ///
    /// # Errors
    ///
    /// O erro da função, ou um [`EditError`] se o resultado não puder ser desenhado. O documento
    /// volta a ser o de antes da chamada.
    pub fn batch<T, E: From<EditError>>(
        &mut self,
        edits: impl FnOnce(&mut Batch<'_, F>) -> Result<T, E>,
    ) -> Result<T, E> {
        self.batch_or(edits, E::from)
    }

    /// Como [`batch`](Self::batch), com a conversão do erro informada.
    pub(crate) fn batch_or<T, E>(
        &mut self,
        edits: impl FnOnce(&mut Batch<'_, F>) -> Result<T, E>,
        refused: impl FnOnce(EditError) -> E,
    ) -> Result<T, E> {
        let before = Arc::clone(&self.document);
        let mut batch = Batch {
            document: &mut self.document,
            new_id: &mut self.new_id,
            change: Change::default(),
        };
        let result = edits(&mut batch);
        let change = batch.change;
        self.document = before;
        let result = result?;
        self.settle(change).map_err(refused)?;
        Ok(result)
    }

    /// Acerta o desenho depois das edições, e aplica e registra tudo em uma etapa.
    fn settle(&mut self, change: Change) -> Result<(), EditError> {
        let mut draft = Draft::resume(self.document.document(), change, &mut self.new_id);
        draft.settle()?;
        let change = draft.finish();
        if !change.is_empty() {
            Arc::make_mut(&mut self.document).apply(&change)?;
            self.history.record(change);
        }
        Ok(())
    }

    /// Se há uma edição para desfazer.
    pub fn can_undo(&self) -> bool {
        self.history.undo().is_some()
    }

    /// Se há uma edição para refazer.
    pub fn can_redo(&self) -> bool {
        self.history.redo().is_some()
    }

    /// A revisão a que [`redo`](Self::redo) levaria.
    pub fn redo_revision(&self) -> Option<Revision> {
        self.history.redo_revision()
    }

    /// Desfaz a última edição. Devolve `false` se não houver nenhuma.
    ///
    /// # Errors
    ///
    /// [`ChangeError`] se o histórico não corresponder ao documento, o que indica um defeito.
    pub fn undo(&mut self) -> Result<bool, ChangeError> {
        let Some(change) = self.history.undo() else { return Ok(false) };
        Arc::make_mut(&mut self.document).apply(change)?;
        self.history.undone();
        Ok(true)
    }

    /// Refaz a última edição desfeita. Devolve `false` se não houver nenhuma.
    ///
    /// # Errors
    ///
    /// [`ChangeError`] se o histórico não corresponder ao documento, o que indica um defeito.
    pub fn redo(&mut self) -> Result<bool, ChangeError> {
        let Some(change) = self.history.redo() else { return Ok(false) };
        Arc::make_mut(&mut self.document).apply(change)?;
        self.history.redone();
        Ok(true)
    }
}

/// Edições em andamento de [`Editor::batch`].
pub struct Batch<'a, F> {
    document: &'a mut Arc<CheckedDocument>,
    new_id: &'a mut F,
    change: Change,
}

impl<F: FnMut() -> Uuid> Batch<'_, F> {
    /// O documento com as edições já aplicadas.
    pub fn document(&self) -> &CheckedDocument {
        self.document
    }

    /// Aplica uma edição e devolve as entidades que ela criou.
    ///
    /// O desenho só é acertado no fim do lote, então um estado intermediário pode ter componentes
    /// sobrepostos e fios inclinados.
    ///
    /// # Errors
    ///
    /// [`EditError`], como em [`Editor::edit`]. Esta edição não muda nada, e as anteriores valem.
    pub fn edit(&mut self, edit: &Edit) -> Result<Selection, EditError> {
        let change = plan(self.document, edit, self.new_id)?.finish();
        if change.is_empty() {
            return Ok(Selection::default());
        }
        Arc::make_mut(self.document).apply(&change)?;
        let created = created(&change);
        self.change = std::mem::take(&mut self.change).then(change);
        Ok(created)
    }
}

/// Primeiro rótulo livre para um tipo, como `K2`. `None` se o tipo não existir.
#[must_use]
pub fn suggest_label(document: &Document, kind: &TypeKey) -> Option<Label> {
    let prefix = find(kind)?.role.label_prefix();
    let used: HashSet<_> = document.components().values().map(|c| c.label.as_str()).collect();
    let free = (1..=used.len() + 1).map(|n| format!("{prefix}{n}"));
    free.into_iter().find(|label| !used.contains(label.as_str()))?.as_str().try_into().ok()
}

/// Grupos de terminais ligados entre si. Um terminal sem fios forma um grupo só dele.
#[must_use]
pub fn connections(document: &Document) -> Vec<Vec<(ComponentId, TerminalKey)>> {
    Draft::new(document, &mut Uuid::nil).connections()
}

fn plan<'a, F: FnMut() -> Uuid>(
    document: &'a CheckedDocument,
    edit: &Edit,
    new_id: &'a mut F,
) -> Result<Draft<'a, F>, EditError> {
    let mut draft = Draft::new(document.document(), new_id);
    match edit {
        Edit::TitleBlock(title) => {
            let current = document.document().title_block();
            draft.title = (current != title).then(|| (current.clone(), title.clone()));
        }
        Edit::Insert { kind, label, at, rotation } => {
            draft.require_free_label(label, None)?;
            let (kind, label) = (kind.clone(), label.clone());
            let new = Component {
                kind,
                label,
                at: *at,
                rotation: *rotation,
                coil: None,
                color: None,
                delays: None,
                display: Default::default(),
                numbers: std::collections::BTreeMap::new(),
            };
            draft.insert(new)?;
        }
        Edit::Remove(selection) => draft.remove(selection)?,
        Edit::Move { selection, dx, dy } => draft.translate(selection, *dx, *dy)?,
        Edit::Rotate(components) => draft.rotate(components)?,
        Edit::Rename { id, label } => {
            draft.require_free_label(label, Some(id))?;
            draft.update(id, |component| component.label = label.clone())?;
        }
        Edit::Color { id, color } => draft.paint(id, color.clone())?,
        Edit::Retype { id, kind } => draft.retype(id, kind)?,
        Edit::DisplayValue { id, field, value } => {
            let mut display = draft.component(id)?.display.clone();
            display.set(*field, value.as_deref())?;
            draft.update(id, |component| component.display = display)?;
        }
        Edit::Number { id, terminal, number } => draft.number(id, terminal, number.clone())?,
        Edit::Delays { id, delays } => draft.delay(id, *delays)?,
        Edit::Conduct { wire, conductor } => draft.conduct(wire, conductor.clone())?,
        Edit::Link { contact, coil } => {
            draft.update(contact, |component| component.coil.clone_from(coil))?;
        }
        Edit::Connect { from, to, points } => draft.connect(from, to, points)?,
        Edit::Reshape { wire, points } => draft.reshape(wire, points)?,
        Edit::Disconnect(id, terminal) => draft.disconnect(id, terminal)?,
        Edit::Arrange(selection) => draft.arrange(selection)?,
        Edit::Join(at) => {
            draft.junction_at(*at)?;
            if !draft.joins_wires() {
                return Err(EditError::NothingToJoin);
            }
        }
    }
    Ok(draft)
}

fn created(change: &Change) -> Selection {
    fn ids<K: Clone + Ord, V>(items: &[Replace<K, V>]) -> BTreeSet<K> {
        items.iter().filter(|item| item.before.is_none()).map(|item| item.id.clone()).collect()
    }
    Selection {
        components: ids(&change.components),
        junctions: ids(&change.junctions),
        wires: ids(&change.wires),
    }
}
