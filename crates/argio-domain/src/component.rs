use crate::{
    Choice, ComponentId, Delays, Designation, Label, Point, Rotation, TerminalKey, TypeKey,
};
use std::collections::BTreeMap;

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
    /// Atrasos do relé, para os tipos que os aceitam. `None` equivale a zero nos dois.
    pub delays: Option<Delays>,
    /// Número de exibição de cada terminal que a pessoa renomeou. Sem entrada, o terminal mostra o
    /// nome do catálogo. O domínio não confere os nomes: o catálogo diz quais terminais existem.
    pub numbers: BTreeMap<TerminalKey, Designation>,
}
