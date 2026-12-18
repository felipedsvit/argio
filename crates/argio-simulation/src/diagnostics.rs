use argio_domain::{ComponentId, JunctionId, Label};

/// Impedimento encontrado antes de iniciar a simulação.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blocker {
    /// O esquema não tem fonte, ou tem polos avulsos de um só sinal.
    MissingSource,
    /// O esquema tem mais de uma fonte de dois polos, ou mistura uma com polos avulsos.
    MultipleSources(Vec<ComponentId>),
    /// Componentes diferentes têm o mesmo rótulo.
    DuplicateLabel(Label, Vec<ComponentId>),
    /// Um terminal obrigatório não tem fio.
    LooseTerminal(ComponentId, &'static str),
    /// Um contato ainda não tem bobina associada.
    UnlinkedContact(ComponentId),
    /// O esquema mistura alimentação de corrente contínua e de corrente alternada.
    MixedSupplies(Vec<ComponentId>),
}

/// Situação suspeita que não impede a simulação.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Warning {
    /// Uma junção tem no máximo um fio.
    LooseJunction(JunctionId),
    /// Uma carga tem um terminal ligado ao condutor de proteção (PE), e por isso nunca é
    /// alimentada.
    EarthLoad(ComponentId),
}

/// Motivo pelo qual a simulação foi encerrada. As listas saem em ordem de identificador.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Halt {
    /// Dois condutores vivos da alimentação (os polos de uma fonte de corrente contínua, ou fases
    /// e neutro de corrente alternada) ficaram na mesma rede, por meio dos contatos e botões
    /// fechados listados.
    ///
    /// A lista fica vazia quando a ligação é feita apenas por fios.
    #[error("the source poles are connected")]
    Short(Vec<ComponentId>),
    /// Um condutor da alimentação ficou na mesma rede do condutor de proteção (PE), por meio dos
    /// contatos e botões fechados listados.
    #[error("a supply conductor is connected to earth")]
    EarthShort(Vec<ComponentId>),
    /// Há cargas em série entre os polos, uma configuração fora do modelo.
    #[error("loads are connected in series")]
    Series(Vec<ComponentId>),
    /// As bobinas listadas alternam sem estabilizar.
    ///
    /// Um circuito real pode se resolver por corrida entre relés, que o modelo não representa.
    #[error("no stable state: the relays oscillate")]
    Oscillation(Vec<ComponentId>),
    /// O limite de passos foi atingido sem confirmar a estabilização.
    #[error("stability not confirmed after {0} steps")]
    LimitReached(usize),
}
