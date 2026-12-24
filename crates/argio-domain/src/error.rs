use crate::{ComponentId, JunctionId, WireId};

/// Motivo pelo qual um valor ou uma mudança foi recusado pelo domínio.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DomainError {
    /// O identificador não segue `[A-Za-z0-9_-]{1,64}`.
    #[error("invalid identifier")]
    InvalidId,
    /// O nome de terminal não segue `[A-Za-z0-9+_.-]{1,16}`.
    #[error("invalid terminal name")]
    InvalidTerminal,
    /// A escolha não segue `[A-Za-z0-9_-]{1,32}`.
    #[error("invalid choice")]
    InvalidChoice,
    /// O atraso passa do máximo de uma hora, ou não é um número inteiro de milissegundos.
    #[error("invalid delay")]
    InvalidDelay,
    /// O rótulo está vazio, é longo demais, ou tem caracteres de controle ou espaços nas pontas.
    #[error("invalid label")]
    InvalidLabel,
    /// O número de exibição está vazio, tem mais de 8 caracteres, ou tem caracteres de controle ou
    /// espaços nas pontas.
    #[error("invalid designation")]
    InvalidDesignation,
    /// O valor de exibição não segue a sintaxe do campo.
    #[error("invalid display value")]
    InvalidDisplayValue,
    /// Um campo do carimbo é longo demais ou tem caracteres de controle.
    #[error("invalid title block field")]
    InvalidTitle,
    /// A rotação não é 0, 90, 180 ou 270 graus.
    #[error("invalid rotation: {0}")]
    InvalidRotation(u16),
    /// A coordenada excede os limites da área de desenho.
    #[error("coordinate out of range")]
    OutOfRange,
    /// Dois componentes têm o mesmo identificador.
    #[error("duplicate component {0}")]
    DuplicateComponent(ComponentId),
    /// Duas junções têm o mesmo identificador.
    #[error("duplicate junction {0}")]
    DuplicateJunction(JunctionId),
    /// Dois fios têm o mesmo identificador.
    #[error("duplicate wire {0}")]
    DuplicateWire(WireId),
    /// Uma referência aponta para um componente inexistente.
    #[error("component {0} does not exist")]
    UnknownComponent(ComponentId),
    /// Uma referência aponta para uma junção inexistente.
    #[error("junction {0} does not exist")]
    UnknownJunction(JunctionId),
    /// O documento excederia a quantidade máxima indicada.
    #[error("limit of {max} {what} exceeded")]
    LimitExceeded {
        /// Coleção que excedeu o limite.
        what: &'static str,
        /// Quantidade máxima permitida.
        max: usize,
    },
    /// O valor anterior registrado na mudança não é o do documento atual.
    #[error("change does not match the document")]
    StaleChange,
    /// A mudança cita a mesma entidade mais de uma vez e não poderia ser desfeita.
    #[error("change touches the same entity twice")]
    RepeatedEntity,
}
