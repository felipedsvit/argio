use crate::editor::{Edit, EditError};
use argio_domain::ComponentId;
use argio_simulation::{Blocker, Halt};
use std::collections::BTreeSet;

/// Dispositivo que mantém um botão pressionado.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// Mouse, toque ou caneta.
    Pointer,
    /// Teclado.
    Keyboard,
}

/// Tudo o que uma interface pode pedir ao projeto aberto.
///
/// Cada acionamento é um evento do motor. Se não mudar o conjunto de botões pressionados, não tem
/// efeito.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Aplica uma edição. Recusada durante a simulação.
    Edit(Edit),
    /// Desfaz a última edição, se houver. Recusada durante a simulação.
    Undo,
    /// Refaz a última edição desfeita, se houver. Recusada durante a simulação.
    Redo,
    /// Inicia a simulação com todos os botões soltos.
    Start,
    /// Encerra a simulação e descarta os estados. Sem simulação, não tem efeito.
    Stop,
    /// Pressiona um botão. Se estiver travado, a trava é desfeita e só as origens o mantêm.
    Press(ComponentId, Origin),
    /// Solta um botão. Ele continua pressionado se outra origem ou a trava o mantiver.
    ///
    /// Sem simulação, não tem efeito: ela pode ter terminado com o botão ainda pressionado.
    Release(ComponentId, Origin),
    /// Trava um botão pressionado, ou desfaz a trava.
    ToggleLock(ComponentId),
    /// Dispara uma proteção que admite disparo ([`Actuator::trips`]): ela abre e fica disparada
    /// até ser acionada de novo, o que a rearma ainda aberta. Em outro botão, não tem efeito.
    ///
    /// [`Actuator::trips`]: crate::model::Actuator::trips
    Trip(ComponentId),
    /// Solta, em um único evento, todos os botões não travados. Usada quando a janela perde o foco.
    ReleaseUnlocked,
    /// Deixa o tempo passar, em milissegundos, com os mesmos botões e disparos. Os contatos
    /// temporizados mudam no instante em que atuam. Sem simulação, não tem efeito.
    Wait(u64),
    /// Deixa acionados exatamente estes botões e disparadas exatamente estas proteções, em um
    /// único evento.
    ///
    /// Destina-se a quem não tem ponteiro nem teclado, como a linha de comando. Os botões ficam
    /// travados. Uma proteção disparada fica aberta e não conta como acionada: se também estiver
    /// em `pressed`, vale o disparo. Só admite disparo quem tem [`Actuator::trips`].
    ///
    /// [`Actuator::trips`]: crate::model::Actuator::trips
    Hold {
        /// Botões acionados.
        pressed: BTreeSet<ComponentId>,
        /// Proteções disparadas.
        tripped: BTreeSet<ComponentId>,
    },
}

/// Motivo pelo qual uma ação não foi concluída.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ActionError {
    /// A edição foi recusada.
    #[error(transparent)]
    Edit(#[from] EditError),
    /// A ação exige parar a simulação.
    #[error("not available while the simulation is running")]
    Running,
    /// A ação exige uma simulação em execução.
    #[error("the simulation is not running")]
    NotRunning,
    /// O componente não existe ou não é um botão.
    #[error("component {0} is not a button")]
    NotAButton(ComponentId),
    /// O componente é um botão, mas não admite disparo.
    #[error("component {0} cannot be tripped")]
    CannotTrip(ComponentId),
    /// O esquema tem impedimentos e a simulação não começou.
    #[error("the schematic is not ready to be simulated")]
    Blocked(Vec<Blocker>),
    /// A simulação foi encerrada, ao iniciar ou por este acionamento. A edição está liberada.
    #[error(transparent)]
    Halted(#[from] Halt),
}
