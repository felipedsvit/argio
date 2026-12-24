use crate::Code;
use argio_app::editor::EditError;
use argio_app::files::{OpenError, ReadError, SaveError};
use argio_app::model::{
    CatalogError, ChangeError, ComponentId, Document, DomainError, Endpoint, JunctionId,
};
use argio_app::{ActionError, Blocker, Fault, Halt, Warning};
use serde::Serialize;

/// Um elemento do desenho citado em um problema.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Element {
    /// `component` ou `junction`.
    pub kind: &'static str,
    /// Identificador.
    pub id: String,
    /// Rótulo, se for um componente.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Terminal, se o problema for em um deles.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal: Option<String>,
}

impl Element {
    pub(crate) fn component(document: &Document, id: &ComponentId) -> Self {
        let label = document.components().get(id).map(|c| c.label.as_str().to_owned());
        Self { kind: "component", id: id.as_str().to_owned(), label, terminal: None }
    }

    fn junction(id: &JunctionId) -> Self {
        Self { kind: "junction", id: id.as_str().to_owned(), label: None, terminal: None }
    }
}

/// Um problema do circuito ou um pedido recusado.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// Código estável. Não muda com a versão nem com o idioma.
    pub code: Code,
    /// Explicação e, quando possível, como corrigir.
    pub message: &'static str,
    /// O que está envolvido.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub elements: Vec<Element>,
    /// Trecho do pedido que causou a recusa.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Posição da operação recusada no lote, a partir de zero.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operation: Option<usize>,
}

impl Problem {
    /// Problema sem elementos nem detalhe.
    #[must_use]
    pub fn new(code: Code, message: &'static str) -> Self {
        Self { code, message, elements: vec![], detail: None, operation: None }
    }

    /// Acrescenta o trecho do pedido ou a causa.
    #[must_use]
    pub fn detail(self, detail: impl Into<String>) -> Self {
        Self { detail: Some(detail.into()), ..self }
    }

    pub(crate) fn about<'a>(
        self,
        document: &Document,
        ids: impl IntoIterator<Item = &'a ComponentId>,
    ) -> Self {
        let elements = ids.into_iter().map(|id| Element::component(document, id)).collect();
        Self { elements, ..self }
    }

    pub(crate) fn blocker(document: &Document, blocker: &Blocker) -> Self {
        match blocker {
            Blocker::MissingSource => Self::new(
                Code::MissingSource,
                "the schematic has no complete source; insert a source.dc2 or source.battery, \
                 or a source.dc.plus and a source.dc.minus, or an alternating-current source \
                 with at least two live conductors, such as source.ac.ln",
            ),
            Blocker::MixedSupplies(ids) => Self::new(
                Code::MixedSupplies,
                "direct-current and alternating-current sources cannot be in the same schematic; \
                 keep one kind",
            )
            .about(document, ids),
            Blocker::MultipleSources(ids) => Self::new(
                Code::MultipleSources,
                "the schematic must have exactly one source: a two-pole one, or single poles",
            )
            .about(document, ids),
            Blocker::DuplicateLabel(_, ids) => {
                Self::new(Code::DuplicateLabel, "these components have the same label; rename them")
                    .about(document, ids)
            }
            Blocker::LooseTerminal(id, terminal) => {
                let mut problem = Self::new(Code::LooseTerminal, "this terminal must be connected")
                    .about(document, [id]);
                let terminal = Some((*terminal).to_owned());
                problem
                    .elements
                    .iter_mut()
                    .for_each(|element| element.terminal.clone_from(&terminal));
                problem
            }
            Blocker::UnlinkedContact(id) => {
                Self::new(Code::UnlinkedContact, "this contact has no coil; link it to one")
                    .about(document, [id])
            }
        }
    }

    pub(crate) fn warning(document: &Document, warning: &Warning) -> Self {
        match warning {
            Warning::LooseJunction(id) => Self {
                elements: vec![Element::junction(id)],
                ..Self::new(Code::LooseJunction, "this junction joins fewer than two wires")
            },
            Warning::EarthLoad(id) => Self::new(
                Code::EarthLoad,
                "this load has a terminal on the protective earth (PE) and is never powered; \
                 connect it between two live conductors",
            )
            .about(document, [id]),
            Warning::DiodeWithoutDirect(id) => Self::new(
                Code::DiodeWithoutDirect,
                "this diode never conducts: the schematic has no direct current, and half-wave \
                 rectification is not simulated; use supply.rectifier to get direct current",
            )
            .about(document, [id]),
        }
    }

    /// Aviso de um motor alimentado que não gira como devia.
    pub(crate) fn motor(document: &Document, id: &ComponentId, fault: Fault) -> Self {
        let message = match fault {
            Fault::MissingPhase => {
                "this motor is powered but a phase terminal has no live phase, so it does not turn"
            }
            Fault::RepeatedPhase => {
                "this motor is powered but two phase terminals carry the same conductor, so it does not turn"
            }
            Fault::Winding => {
                "this motor is powered but neither the star nor the delta closes its windings, so it does not turn"
            }
            Fault::BothWindings => {
                "this motor is powered in both windings of its two speeds, so it does not turn"
            }
            Fault::RotorOpen => {
                "this motor rotor is open: its terminals must be joined, directly or by resistors, so it does not turn"
            }
            Fault::MissingCapacitor => {
                "this motor capacitor terminal W1 must reach one of the two supply conductors of U1 and V1, so it does not turn"
            }
            Fault::WrongCurrent => {
                "this motor is powered with the wrong kind of current, direct instead of alternating or the opposite, so it does not turn"
            }
            Fault::MissingField => {
                "this motor armature is powered but its field is not, so it does not turn"
            }
            Fault::Unearthed => {
                "this motor turns but its PE terminal is not connected to the supply earth"
            }
        };
        Self::new(Code::MotorFault, message).about(document, [id])
    }

    pub(crate) fn halt(document: &Document, halt: &Halt) -> Self {
        match halt {
            Halt::Short(ids) => Self::new(
                Code::ShortCircuit,
                "the poles of the source, or two live conductors, are connected through these closed \
                 contacts and buttons, or only by wires if none is listed",
            )
            .about(document, ids),
            Halt::EarthShort(ids) => Self::new(
                Code::EarthShort,
                "a supply conductor is connected to the protective earth (PE) through these closed \
                 contacts and buttons, or only by wires if none is listed",
            )
            .about(document, ids),
            Halt::Series(ids) => Self::new(
                Code::LoadsInSeries,
                "these loads are in series, which the model does not support; each coil, lamp or sounder \
                 must be connected to both poles on its own",
            )
            .about(document, ids),
            Halt::Oscillation(ids) => Self::new(
                Code::Oscillation,
                "no stable state: these coils keep switching; a real circuit could settle by a \
                 race between relays",
            )
            .about(document, ids),
            Halt::LimitReached(_) => {
                Self::new(Code::LimitReached, "stability was not confirmed within the step limit")
            }
        }
    }

    pub(crate) fn action(document: &Document, error: &ActionError) -> Self {
        match error {
            ActionError::Edit(error) => Self::edit(document, error),
            ActionError::Running => Self::new(
                Code::SimulationRunning,
                "the drawing cannot change while the simulation is running",
            ),
            ActionError::NotRunning => {
                Self::new(Code::SimulationNotRunning, "the simulation is not running")
            }
            ActionError::NotAButton(id) => {
                Self::new(Code::NotAButton, "only buttons can be pressed").about(document, [id])
            }
            ActionError::CannotTrip(id) => {
                Self::new(Code::CannotTrip, "this component does not accept a manual trip")
                    .about(document, [id])
            }
            ActionError::Blocked(_) => Self::new(
                Code::NotReady,
                "the schematic is not ready to be simulated; use check to see why",
            ),
            ActionError::Halted(halt) => Self::halt(document, halt),
            _ => Self::refused(),
        }
    }

    pub(crate) fn edit(document: &Document, error: &EditError) -> Self {
        match error {
            EditError::Refused(ChangeError::Domain(error)) => Self::domain(document, error),
            EditError::Refused(ChangeError::Catalog(error)) => Self::catalog(document, error),
            EditError::LabelInUse(id) => {
                Self::new(Code::LabelInUse, "another component already has this label")
                    .about(document, [id])
            }
            EditError::NotAVariation(id) => Self::new(
                Code::NotAVariation,
                "this type is not a variation of the component; see the catalog",
            )
            .about(document, [id]),
            EditError::SameEnd => Self::new(Code::SameEnd, "a wire needs two different ends"),
            EditError::OnTerminal(id) => {
                Self::new(Code::OnTerminal, "there is a terminal at this point")
                    .about(document, [id])
            }
            EditError::Occupied(id) => Self::new(
                Code::Occupied,
                "another component already occupies this place; choose a free position, or leave \
                 the position out to have one chosen",
            )
            .about(document, document.components().contains_key(id).then_some(id)),
            EditError::NoRoute(from, to) => {
                let ends = [from, to].into_iter().filter_map(|end| match end {
                    Endpoint::Terminal(id, _) => Some(id),
                    Endpoint::Junction(_) => None,
                });
                Self::new(
                    Code::NoRoute,
                    "there is no free path for a wire here; wires only run horizontally and \
                     vertically and never over components, so move the components apart or arrange \
                     them",
                )
                .about(document, ends.filter(|id| document.components().contains_key(*id)))
            }
            EditError::NothingToJoin => {
                Self::new(Code::NothingToJoin, "there is no wire at this point")
            }
            EditError::UnknownWire(_) | _ => Self::refused(),
        }
    }

    pub(crate) fn domain(document: &Document, error: &DomainError) -> Self {
        match error {
            DomainError::InvalidLabel => Self::new(
                Code::InvalidLabel,
                "a label has 1 to 64 characters, with no control characters and no spaces at the \
                 ends",
            ),
            DomainError::InvalidDisplayValue => Self::new(
                Code::InvalidDisplayValue,
                "the display value or unit is invalid for this field",
            ),
            DomainError::InvalidDesignation => Self::new(
                Code::InvalidDesignation,
                "a terminal number has 1 to 8 characters, with no control characters and no spaces \
                 at the ends",
            ),
            DomainError::InvalidRotation(_) => {
                Self::new(Code::InvalidRotation, "the rotation must be 0, 90, 180 or 270")
            }
            DomainError::OutOfRange => {
                Self::new(Code::OutOfRange, "the position is outside the drawing area")
            }
            DomainError::LimitExceeded { what, max } => {
                Self::new(Code::LimitExceeded, "the project would exceed its maximum size")
                    .detail(format!("{what}: {max}"))
            }
            DomainError::UnknownComponent(id) => {
                Self::new(Code::UnknownComponent, "there is no such component")
                    .about(document, [id])
            }
            DomainError::InvalidId
            | DomainError::InvalidChoice
            | DomainError::InvalidTerminal
            | DomainError::InvalidTitle
            | DomainError::DuplicateComponent(_)
            | DomainError::DuplicateJunction(_)
            | DomainError::DuplicateWire(_)
            | DomainError::UnknownJunction(_)
            | DomainError::StaleChange
            | DomainError::RepeatedEntity
            | _ => Self::refused(),
        }
    }

    pub(crate) fn catalog(document: &Document, error: &CatalogError) -> Self {
        match error {
            CatalogError::UnknownType { .. } => Self::new(
                Code::UnknownType,
                "there is no such component type; use catalog to see them",
            ),
            CatalogError::UnknownTerminal { id, terminal } => {
                Self::new(Code::UnknownTerminal, "this component has no such terminal")
                    .about(document, [id])
                    .detail(terminal.as_str())
            }
            CatalogError::NotAContact(id) => {
                Self::new(Code::NotAContact, "only auxiliary contacts can be linked to a coil")
                    .about(document, [id])
            }
            CatalogError::NotACoil { contact, target } => {
                Self::new(Code::NotACoil, "the contact must be linked to a coil")
                    .about(document, [contact, target])
            }
            CatalogError::UnknownColor { id, color } => {
                Self::new(Code::UnknownColor, "this component type has no such color")
                    .about(document, [id])
                    .detail(color.as_str())
            }
            CatalogError::DisplayNotAccepted(id) => Self::new(
                Code::DisplayNotAccepted,
                "this component type does not accept this display field",
            )
            .about(document, [id]),
            CatalogError::DelayNotAccepted(id) => {
                Self::new(Code::DelayNotAccepted, "this component type does not accept delays")
                    .about(document, [id])
            }
            CatalogError::UnknownConductor { conductor, .. } => {
                Self::new(Code::UnknownConductor, "there is no such conductor type")
                    .detail(conductor.as_str())
            }
            _ => Self::refused(),
        }
    }

    /// Falha ao abrir um arquivo.
    #[must_use]
    pub fn open(error: &OpenError) -> Self {
        const UNREADABLE: &str = "the file could not be read";
        match error {
            OpenError::Catalog(_) => Self::new(
                Code::InvalidProject,
                "the file uses component types, terminals or links that are not valid",
            ),
            OpenError::File(argio_app::files::FileError::Content(error)) => match error {
                ReadError::TooLarge(_) => Self::new(Code::TooLarge, "the file is too large"),
                ReadError::NotAProject => Self::new(Code::NotAProject, "not an ArgIO project"),
                ReadError::FutureVersion(_) => {
                    Self::new(Code::NewerVersion, "the file was saved by a newer version of ArgIO")
                }
                ReadError::Malformed(_) | ReadError::Domain(_) | _ => {
                    Self::new(Code::DamagedFile, "the file is damaged or is not an ArgIO project")
                }
            },
            OpenError::File(argio_app::files::FileError::Io(error)) => {
                Self::new(Code::UnreadableFile, UNREADABLE).detail(error.kind().to_string())
            }
            OpenError::File(_) | _ => Self::new(Code::UnreadableFile, UNREADABLE),
        }
    }

    /// Falha ao salvar um arquivo. O conteúdo dele continua como estava.
    #[must_use]
    pub fn save(error: &SaveError) -> Self {
        const UNWRITABLE: &str = "the file could not be written and was not changed";
        match error {
            SaveError::OpenInAnotherTab => {
                Self::new(Code::OpenInAnotherTab, "the file is open in another tab")
            }
            SaveError::Changed => Self::new(
                Code::ChangedOutside,
                "another program changed the file since it was opened; open it again or confirm \
                 the replacement",
            ),
            SaveError::Missing => Self::new(
                Code::FileMissing,
                "the file no longer exists; confirm the replacement to create it again",
            ),
            SaveError::Exists => Self::new(
                Code::FileExists,
                "there is already a file with this name; confirm the replacement",
            ),
            SaveError::Backup(error) | SaveError::Io(error) => {
                Self::new(Code::UnwritableFile, UNWRITABLE).detail(error.kind().to_string())
            }
            SaveError::Encode(_) | _ => Self::new(Code::UnwritableFile, UNWRITABLE),
        }
    }

    /// Como [`save`](Self::save), para o projeto aberto na janela. Nela, só a pessoa confirma uma
    /// substituição.
    #[must_use]
    pub fn save_in_window(error: &SaveError) -> Self {
        let problem = Self::save(error);
        if matches!(error, SaveError::Changed | SaveError::Missing | SaveError::Exists) {
            let message = "the file is not the one that the window opened or saved last; only the \
                           person can decide to replace it, in the ArgIO window";
            return Self { message, ..problem };
        }
        problem
    }

    fn refused() -> Self {
        Self::new(Code::Refused, "the change is not valid for the current drawing")
    }
}
