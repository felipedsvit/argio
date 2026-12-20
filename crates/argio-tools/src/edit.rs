use crate::query::check;
use crate::reference::{component, terminal};
use crate::{Code, Element, Problem};
use argio_app::editor::{Anchor, Batch, Edit, EditError, Selection, suggest_label};
use argio_app::model::{
    Choice, ComponentId, Delays, Designation, Document, Endpoint, Label, Point, Rotation, TypeKey,
    terminals,
};
use argio_app::{ActionError, Project};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Maior quantidade de operações em um pedido.
pub const MAX_OPERATIONS: usize = 1_000;

/// Uma operação do lote. Componentes são citados pelo rótulo, inclusive os inseridos antes no
/// mesmo lote.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    /// Insert a component. Without a position, it goes to a free place next to what it is
    /// connected to, so connect it in the same request.
    Insert {
        /// Type from the catalog, such as `coil.relay`.
        #[serde(rename = "type")]
        kind: String,
        /// Unique label, such as `K1`. Without it, the first free label is used.
        label: Option<String>,
        /// Label of the coil that operates this contact.
        coil: Option<String>,
        /// Color of the component, if its type has colors: see `colors` in the catalog.
        color: Option<String>,
        /// Position in grid units, as `[x, y]`, with y growing downwards.
        at: Option<[i32; 2]>,
        /// Clockwise rotation: 0, 90, 180 or 270. Only used with a position.
        rotation: Option<u16>,
    },
    /// Connect two terminals, such as `K1.A1` and `S1.2`. The wire is routed automatically.
    Connect {
        /// First terminal.
        from: String,
        /// Second terminal.
        to: String,
        /// Type of conductor, such as `phase`: see `conductors` in the catalog. Without it, the
        /// wire is a plain one.
        conductor: Option<String>,
    },
    /// Change the type of conductor of every wire that leaves a terminal.
    Conductor {
        /// Terminal, such as `K1.A1`.
        terminal: String,
        /// Type of conductor, or null for a plain wire.
        conductor: Option<String>,
    },
    /// Change the color of a component, or null to go back to the default one.
    Color {
        /// Label.
        component: String,
        /// Color, as listed by the catalog for its type.
        color: Option<String>,
    },
    /// Swap a component for a variation of its type, such as a normally open contact for a normally
    /// closed one, or a PNP sensor for an NPN one. Position, label, coil link, color and the wires
    /// of the terminals that exist in both types are kept. The wires of a terminal the new type does
    /// not have are removed, and the rest of their net stays connected. One undo restores all.
    Retype {
        /// Label of the component.
        component: String,
        /// Catalog type to use, such as `contact.aux.nc`.
        to: String,
    },
    /// Set display metadata, such as a motor's voltage, or clear a field with null.
    DisplayValue {
        /// Component label.
        component: String,
        /// Field key, as listed by catalog.
        field: String,
        /// Value and unit, such as "220 V", or null to clear.
        value: Option<String>,
    },
    /// Change the number shown beside a terminal, such as `13` or `A1`, or null to show the
    /// catalog name again. The terminal keeps its catalog name everywhere else: wires, tools and
    /// the simulation do not change.
    Number {
        /// Terminal, by its catalog name, such as `K1.A1`.
        terminal: String,
        /// Number shown, 1 to 8 characters, or null.
        number: Option<String>,
    },
    /// Change the delays of a relay coil, in milliseconds, up to one hour each. The contacts that
    /// a coil times follow these delays: `timed_on` contacts take `on_ms`, `timed_off` take
    /// `off_ms`, and `timed_on_off` take both.
    Delay {
        /// Label of the coil.
        component: String,
        /// Delay after the coil is energized.
        on_ms: u32,
        /// Delay after the coil is de-energized.
        off_ms: u32,
    },
    /// Disconnect a terminal. The other terminals of its net stay connected.
    Disconnect {
        /// Terminal, such as `K1.A1`.
        terminal: String,
    },
    /// Remove a component. What was connected through its terminals stays connected.
    Remove {
        /// Label.
        component: String,
    },
    /// Change a label. Links between contacts and coils are kept.
    Rename {
        /// Current label.
        component: String,
        /// New label.
        label: String,
    },
    /// Choose the coil that operates a contact.
    Link {
        /// Label of the contact.
        contact: String,
        /// Label of the coil, or null to remove the link.
        coil: Option<String>,
    },
    /// Move a component and redraw its wires.
    Move {
        /// Label.
        component: String,
        /// New position, as `[x, y]`.
        at: [i32; 2],
    },
    /// Rotate a component 90 degrees clockwise and redraw its wires.
    Rotate {
        /// Label.
        component: String,
    },
    /// Place components again and redraw their wires. Without a list, arranges the whole drawing,
    /// which moves what the person has placed: do that only if asked.
    Arrange {
        /// Labels.
        components: Option<Vec<String>>,
    },
}

/// Onde e como um componente é inserido.
#[derive(Clone, Copy)]
struct Place<'a> {
    label: Option<&'a str>,
    coil: Option<&'a str>,
    at: Option<[i32; 2]>,
}

/// Resultado de uma edição.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Changed {
    /// Versão do desenho depois da mudança.
    pub version: String,
    /// Componentes criados.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub created: Vec<Element>,
    /// Se o esquema já pode ser simulado.
    pub ready: bool,
    /// Quantos impedimentos restam. A verificação mostra quais.
    pub remaining_problems: usize,
}

impl Changed {
    pub(crate) fn of<F: FnMut() -> Uuid>(project: &Project<F>, created: Vec<Element>) -> Self {
        let report = check(project.editor().document());
        Self {
            version: project.version().to_string(),
            created,
            ready: report.ready,
            remaining_problems: report.problems.len(),
        }
    }
}

/// Aplica todas as operações em uma única etapa do histórico, ou nenhuma.
///
/// # Errors
///
/// O [`Problem`] da primeira operação recusada, com a posição dela no lote.
pub fn edit<F: FnMut() -> Uuid>(
    project: &mut Project<F>,
    operations: &[Operation],
) -> Result<Changed, Problem> {
    if operations.len() > MAX_OPERATIONS {
        return Err(Problem::new(Code::TooManyOperations, "send fewer operations per request"));
    }
    let created = project.batch(|batch| -> Result<_, Refused> {
        let mut work = Work { batch, redraw: Selection::default(), created: vec![] };
        for (position, operation) in operations.iter().enumerate() {
            work.apply(operation)
                .map_err(|problem| Problem { operation: Some(position), ..problem })?;
        }
        Ok(work.finish()?)
    });
    match created {
        Ok(created) => {
            let document = project.editor().document().document();
            let created = created.iter().map(|id| Element::component(document, id)).collect();
            Ok(Changed::of(project, created))
        }
        Err(Refused::Problem(problem)) => Err(problem),
        Err(Refused::Action(error)) => {
            Err(Problem::action(project.editor().document().document(), &error))
        }
    }
}

enum Refused {
    Problem(Problem),
    Action(ActionError),
}

impl From<Problem> for Refused {
    fn from(problem: Problem) -> Self {
        Self::Problem(problem)
    }
}

impl From<ActionError> for Refused {
    fn from(error: ActionError) -> Self {
        Self::Action(error)
    }
}

/// Um lote em andamento. O traçado fica para o fim, quando todas as ligações são conhecidas.
struct Work<'a, 'b, F> {
    batch: &'a mut Batch<'b, F>,
    redraw: Selection,
    created: Vec<ComponentId>,
}

impl<F: FnMut() -> Uuid> Work<'_, '_, F> {
    fn document(&self) -> &Document {
        self.batch.document().document()
    }

    fn component(&self, text: &str) -> Result<ComponentId, Problem> {
        component(self.document(), text)
    }

    fn edit(&mut self, edit: &Edit) -> Result<Selection, Problem> {
        let result = self.batch.edit(edit);
        result
            .inspect(|created| self.redraw.wires.extend(created.wires.iter().cloned()))
            .map_err(|error: EditError| Problem::edit(self.document(), &error))
    }

    fn apply(&mut self, operation: &Operation) -> Result<(), Problem> {
        match operation {
            Operation::Insert { kind, label, coil, color, at, rotation } => {
                let place = Place { label: label.as_deref(), coil: coil.as_deref(), at: *at };
                self.insert(kind, &place, color.as_deref(), *rotation)?;
            }
            Operation::Connect { from, to, conductor } => {
                let [from, to] = [from, to].map(|text| terminal(self.document(), text));
                let (from, to) = (Anchor::Existing(from?), Anchor::Existing(to?));
                let conductor = self.conductor(conductor.as_deref())?;
                let made = self.edit(&Edit::Connect { from, to, points: vec![] })?;
                if conductor.is_some() {
                    for wire in made.wires {
                        self.edit(&Edit::Conduct { wire, conductor: conductor.clone() })?;
                    }
                }
            }
            Operation::Conductor { terminal: text, conductor } => {
                let end = terminal(self.document(), text)?;
                let conductor = self.conductor(conductor.as_deref())?;
                let wires = self.document().wires().iter();
                let wires: Vec<_> = wires.filter(|(_, w)| w.ends().contains(&&end)).collect();
                if wires.is_empty() {
                    return Err(Problem::new(Code::Refused, "there is no wire at this terminal"));
                }
                let wires: Vec<_> = wires.into_iter().map(|(id, _)| id.clone()).collect();
                for wire in wires {
                    self.edit(&Edit::Conduct { wire, conductor: conductor.clone() })?;
                }
            }
            Operation::Color { component, color } => {
                let id = self.component(component)?;
                let color = self.color(&id, color.as_deref())?;
                self.edit(&Edit::Color { id, color })?;
            }
            Operation::Retype { component, to } => {
                let id = self.component(component)?;
                self.edit(&Edit::Retype { id, kind: TypeKey::from(to.as_str()) })?;
            }
            Operation::DisplayValue { component, field, value } => {
                let id = self.component(component)?;
                let field = argio_app::model::DisplayField::from_key(field).ok_or_else(|| {
                    Problem::new(Code::InvalidDisplayValue, "unknown display field")
                })?;
                self.edit(&Edit::DisplayValue { id, field, value: value.clone() })?;
            }
            Operation::Number { terminal: text, number } => {
                let Endpoint::Terminal(id, terminal) = terminal(self.document(), text)? else {
                    return Ok(());
                };
                let number = number
                    .as_deref()
                    .map(|number| {
                        Designation::try_from(number)
                            .map_err(|error| Problem::domain(self.document(), &error))
                    })
                    .transpose()?;
                self.edit(&Edit::Number { id, terminal, number })?;
            }
            Operation::Delay { component, on_ms, off_ms } => {
                let id = self.component(component)?;
                let delays = Delays::new(*on_ms, *off_ms).map_err(|_| {
                    Problem::new(Code::InvalidDelay, "each delay goes up to 3600000 milliseconds")
                })?;
                self.edit(&Edit::Delays { id, delays: Some(delays) })?;
            }
            Operation::Disconnect { terminal: text } => {
                if let Endpoint::Terminal(id, name) = terminal(self.document(), text)? {
                    self.edit(&Edit::Disconnect(id, name))?;
                }
            }
            Operation::Remove { component } => {
                let id = self.component(component)?;
                let names = terminals(&self.document().components()[&id]).map(|(name, _)| name);
                for name in names.filter_map(|name| name.try_into().ok()).collect::<Vec<_>>() {
                    self.edit(&Edit::Disconnect(id.clone(), name))?;
                }
                let components = [id].into();
                self.edit(&Edit::Remove(Selection { components, ..Selection::default() }))?;
            }
            Operation::Rename { component, label } => {
                let id = self.component(component)?;
                let label = self.label(label)?;
                self.edit(&Edit::Rename { id, label })?;
            }
            Operation::Link { contact, coil } => {
                let contact = self.component(contact)?;
                let coil = coil.as_ref().map(|coil| self.component(coil)).transpose()?;
                self.edit(&Edit::Link { contact, coil })?;
            }
            Operation::Move { component, at } => {
                let id = self.component(component)?;
                let to = self.point(*at)?;
                let from = self.document().components()[&id].at;
                self.redraw_around(&id);
                let (dx, dy) = (to.x() - from.x(), to.y() - from.y());
                // O lugar pedido vale mais que o automático, que só é escolhido no fim.
                self.redraw.components.remove(&id);
                let selection = Selection { components: [id].into(), ..Selection::default() };
                self.edit(&Edit::Move { selection, dx, dy })?;
            }
            Operation::Rotate { component } => {
                let id = self.component(component)?;
                self.redraw_around(&id);
                self.edit(&Edit::Rotate([id].into()))?;
            }
            Operation::Arrange { components: Some(labels) } => {
                for label in labels {
                    let id = self.component(label)?;
                    self.redraw.components.insert(id);
                }
            }
            Operation::Arrange { components: None } => {
                let all: Vec<_> = self.document().components().keys().cloned().collect();
                self.redraw.components.extend(all);
            }
        }
        Ok(())
    }

    fn conductor(&self, text: Option<&str>) -> Result<Option<Choice>, Problem> {
        let unknown = || Problem::new(Code::UnknownConductor, "there is no such conductor type");
        let text = text.map(|text| Choice::try_from(text).map_err(|_| unknown().detail(text)));
        text.transpose()
    }

    /// A cor é conferida pelo catálogo ao aplicar a edição. Aqui só o formato.
    fn color(&self, id: &ComponentId, text: Option<&str>) -> Result<Option<Choice>, Problem> {
        let unknown = || {
            Problem::new(Code::UnknownColor, "this component type has no such color")
                .about(self.document(), [id])
        };
        text.map(|text| Choice::try_from(text).map_err(|_| unknown().detail(text))).transpose()
    }

    fn insert(
        &mut self,
        kind: &str,
        place: &Place<'_>,
        color: Option<&str>,
        rotation: Option<u16>,
    ) -> Result<(), Problem> {
        let Place { label, coil, at } = *place;
        let kind = TypeKey::from(kind);
        let label = match label {
            Some(label) => self.label(label)?,
            None => suggest_label(self.document(), &kind).ok_or_else(|| {
                Problem::new(Code::UnknownType, "there is no such component type; see the catalog")
                    .detail(kind.as_str())
            })?,
        };
        let coil = coil.map(|coil| self.component(coil)).transpose()?;
        let place = self.point(at.unwrap_or_default())?;
        let rotation = Rotation::try_from(rotation.unwrap_or_default())
            .map_err(|error| Problem::domain(self.document(), &error))?;
        let insert = Edit::Insert { kind, label, at: place, rotation };
        for id in self.edit(&insert)?.components {
            if at.is_none() {
                self.redraw.components.insert(id.clone());
            }
            self.created.push(id.clone());
            if coil.is_some() {
                self.edit(&Edit::Link { contact: id.clone(), coil: coil.clone() })?;
            }
            if color.is_some() {
                let color = self.color(&id, color)?;
                self.edit(&Edit::Color { id, color })?;
            }
        }
        Ok(())
    }

    /// Marca os fios de um componente para serem retraçados no fim.
    fn redraw_around(&mut self, id: &ComponentId) {
        let touches = |end: &&Endpoint| matches!(end, Endpoint::Terminal(owner, _) if owner == id);
        let wires = self.document().wires().iter();
        let around = wires.filter(|(_, wire)| wire.ends().iter().any(touches));
        let around: Vec<_> = around.map(|(id, _)| id.clone()).collect();
        self.redraw.wires.extend(around);
    }

    fn label(&self, text: &str) -> Result<Label, Problem> {
        Label::try_from(text).map_err(|error| Problem::domain(self.document(), &error).detail(text))
    }

    fn point(&self, [x, y]: [i32; 2]) -> Result<Point, Problem> {
        Point::new(x, y).map_err(|error| Problem::domain(self.document(), &error))
    }

    /// Posiciona o que não tem lugar e traça os fios novos. Devolve os componentes criados que
    /// ainda existem.
    fn finish(mut self) -> Result<Vec<ComponentId>, Problem> {
        let mut redraw = std::mem::take(&mut self.redraw);
        let mut created = std::mem::take(&mut self.created);
        let document = self.document();
        redraw.components.retain(|id| document.components().contains_key(id));
        redraw.wires.retain(|id| document.wires().contains_key(id));
        created.retain(|id| document.components().contains_key(id));
        if redraw != Selection::default() {
            self.edit(&Edit::Arrange(redraw))?;
        }
        Ok(created)
    }
}
