use crate::{Choice, ComponentId, Label, Point, Rotation, TypeKey};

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
    /// Cor escolhida, para os tipos que têm cor. `None` é a cor padrão do tipo.
    pub color: Option<Choice>,
}
