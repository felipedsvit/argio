use crate::{ComponentId, Label, Point, Rotation, TypeKey};

/// Um componente colocado no esquema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Component {
    /// Tipo definido pelo catálogo.
    pub kind: TypeKey,
    /// Texto visível, editável pelo usuário.
    pub label: Label,
    /// Posição da origem.
    pub at: Point,
    /// Rotação em torno da origem.
    pub rotation: Rotation,
    /// Bobina que comanda este contato. `None` é uma associação pendente.
    pub coil: Option<ComponentId>,
}
