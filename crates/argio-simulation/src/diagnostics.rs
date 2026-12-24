use argio_domain::{ComponentId, JunctionId, Label};

/// Como um motor está girando. O sentido é o da ordem das fases em `U1`, `V1` e `W1`: uma ordem
/// e suas rotações cíclicas giram à direita, e a ordem trocada gira à esquerda.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spin {
    /// Parado, ou sem poder girar. Veja [`Fault`].
    Stopped,
    /// Gira à direita.
    Right,
    /// Gira à esquerda.
    Left,
    /// Gira, em um motor monofásico, que não tem sentido a calcular.
    On,
}

/// A velocidade de um motor que tem mais de uma.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    /// Baixa: o enrolamento de baixa velocidade, ou o rotor fechado por resistores.
    Low,
    /// Alta: o enrolamento de alta velocidade, ou o rotor em curto.
    High,
}

/// Como os enrolamentos de um motor de seis terminais estão ligados.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    /// `U2`, `V2` e `W2` ligados entre si.
    Star,
    /// `U1` com `W2`, `V1` com `U2` e `W1` com `V2`.
    Delta,
}

/// Defeito de um motor alimentado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Falta uma fase em `U1`, `V1` ou `W1`, ou o terminal está no neutro ou no PE. Não gira.
    MissingPhase,
    /// Duas das fases são o mesmo condutor. Não gira.
    RepeatedPhase,
    /// Alimentado, mas nem a estrela nem o triângulo fecham os enrolamentos. Não gira.
    Winding,
    /// A alimentação tem PE e o terminal `PE` do motor não está ligado a ele. Gira, mas avisa.
    Unearthed,
    /// A armadura de um motor de excitação independente está alimentada e o campo não. Não gira.
    MissingField,
    /// Os dois enrolamentos de um motor de duas velocidades estão alimentados. Não gira.
    BothWindings,
    /// O rotor de um motor de rotor bobinado está aberto. Não gira.
    RotorOpen,
    /// O terminal que faz o papel do capacitor não chega a um dos dois condutores do motor.
    MissingCapacitor,
    /// A alimentação não é do tipo do motor: contínua em um motor de corrente alternada, ou o
    /// contrário. Não gira.
    WrongCurrent,
}

/// O estado de um motor em um estado estável.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motion {
    /// Se gira, e para onde.
    pub spin: Spin,
    /// A ligação dos enrolamentos, em um motor de seis terminais que gira.
    pub connection: Option<Connection>,
    /// A velocidade, em um motor que tem mais de uma.
    pub speed: Option<Speed>,
    /// A posição de um motor de passo, em meios-passos a partir da partida: positiva no sentido de
    /// `Spin::Right`. Um motor de passo gira só no estado em que deu um passo, e a posição fica.
    pub steps: Option<i32>,
    /// O defeito, se houver.
    pub fault: Option<Fault>,
}

impl Motion {
    /// Parado, sem ligação nem defeito.
    pub const STOPPED: Self =
        Self { spin: Spin::Stopped, connection: None, speed: None, steps: None, fault: None };
}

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
    /// Um diodo em um esquema sem corrente contínua, onde ele nunca conduz: a meia onda não é
    /// simulada.
    DiodeWithoutDirect(ComponentId),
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
