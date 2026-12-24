use serde::{Serialize, Serializer};

/// Gera o `enum`, o texto de cada código e, para os testes, o que vai para `docs/CODIGOS.md`.
///
/// O comentário de cada variante é o significado publicado na tabela.
macro_rules! codes {
    ($(#[doc = $meaning:literal] $name:ident = $text:literal, $elements:literal;)+) => {
        /// Todos os códigos de um [`Problem`](crate::Problem).
        ///
        /// O texto é contrato público: automações o comparam. Um código publicado não muda de texto
        /// nem de significado, e um retirado não é usado de novo.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Code {
            $(#[doc = $meaning] $name,)+
        }

        impl Code {
            /// Todos, na ordem da tabela publicada.
            pub const ALL: &[Self] = &[$(Self::$name),+];

            /// O texto usado no JSON.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$name => $text,)+
                }
            }

            /// O que o código significa e quais elementos o acompanham.
            #[cfg(test)]
            const fn described(self) -> (&'static str, &'static str) {
                match self {
                    $(Self::$name => ($meaning, $elements),)+
                }
            }
        }
    };
}

codes! {
    // Circuito
    /// O esquema não tem fonte completa: faltam polos, ou condutores vivos de corrente alternada.
    MissingSource = "missing_source", "";
    /// O esquema tem mais de uma fonte de dois polos, ou mistura uma com polos avulsos.
    MultipleSources = "multiple_sources", "As fontes e os polos";
    /// O esquema mistura alimentação de corrente contínua e de corrente alternada.
    MixedSupplies = "mixed_supplies", "As fontes e os polos";
    /// Componentes diferentes têm o mesmo rótulo.
    DuplicateLabel = "duplicate_label", "Os componentes com o rótulo";
    /// Um terminal obrigatório não tem nenhum fio.
    LooseTerminal = "loose_terminal", "O componente, com o terminal";
    /// Um contato não está associado a uma bobina.
    UnlinkedContact = "unlinked_contact", "O contato";
    /// Uma junção une menos de dois fios. É um aviso e não impede a simulação.
    LooseJunction = "loose_junction", "A junção";
    /// Uma carga tem um terminal no condutor de proteção (PE) e nunca é alimentada. É um aviso.
    EarthLoad = "earth_load", "A carga";
    /// Um diodo está em um esquema sem corrente contínua e nunca conduz. É um aviso.
    DiodeWithoutDirect = "diode_without_direct", "O diodo";
    /// Um motor alimentado tem um defeito: falta ou repete fase, enrolamentos sem fechamento, ou PE sem ligação. É um aviso.
    MotorFault = "motor_fault", "O motor";
    /// Os polos da fonte, ou dois condutores vivos da alimentação, estão ligados. Encerra a simulação.
    ShortCircuit = "short_circuit", "Os contatos e botões do caminho, se houver";
    /// Um condutor da alimentação está ligado ao condutor de proteção (PE). Encerra a simulação.
    EarthShort = "earth_short", "Os contatos e botões do caminho, se houver";
    /// Há cargas em série, o que o modelo não representa. Encerra a simulação.
    LoadsInSeries = "loads_in_series", "As bobinas e lâmpadas em série";
    /// As bobinas não param de alternar, e não há estado estável. Encerra a simulação.
    Oscillation = "oscillation", "As bobinas que alternam";
    /// A estabilidade não foi confirmada no limite de passos. Encerra a simulação.
    LimitReached = "limit_reached", "";
    /// A simulação não começou porque o esquema tem impedimentos.
    NotReady = "not_ready", "";

    // Simulação
    /// O desenho não pode mudar durante a simulação.
    SimulationRunning = "simulation_running", "";
    /// O pedido exige uma simulação em andamento.
    SimulationNotRunning = "simulation_not_running", "";
    /// A simulação em andamento é da pessoa, e o assistente não pode mudá-la.
    SimulationInUse = "simulation_in_use", "";
    /// Só botões podem ser pressionados.
    NotAButton = "not_a_button", "O componente citado";
    /// Só disjuntores e fusíveis seccionáveis podem ser disparados.
    CannotTrip = "cannot_trip", "O componente citado";

    // Edição
    /// Outro componente já tem o rótulo.
    LabelInUse = "label_in_use", "O componente que tem o rótulo";
    /// O tipo pedido não é uma variação do componente, como o contato NF no lugar de um botão.
    NotAVariation = "not_a_variation", "";
    /// O rótulo está vazio, é longo demais ou tem caracteres não permitidos.
    InvalidLabel = "invalid_label", "";
    /// O destino já está aberto em outra aba.
    OpenInAnotherTab = "open_in_another_tab", "";
    /// O valor de exibição ou sua unidade é inválido.
    InvalidDisplayValue = "invalid_display_value", "";
    /// O tipo do componente não admite o campo de exibição.
    DisplayNotAccepted = "display_not_accepted", "O componente citado";
    /// O número de um terminal está vazio, passa de 8 caracteres ou tem caracteres não permitidos.
    InvalidDesignation = "invalid_designation", "";
    /// A rotação não é 0, 90, 180 nem 270 graus.
    InvalidRotation = "invalid_rotation", "";
    /// A posição passa dos limites do desenho.
    OutOfRange = "out_of_range", "";
    /// O projeto passaria do tamanho máximo. O detalhe traz a contagem e o limite.
    LimitExceeded = "limit_exceeded", "";
    /// As duas pontas do fio são a mesma.
    SameEnd = "same_end", "";
    /// Há um terminal no ponto escolhido para a junção.
    OnTerminal = "on_terminal", "O componente dono do terminal";
    /// Outro componente já ocupa o lugar.
    Occupied = "occupied", "O componente que ocupa o lugar";
    /// Não há caminho livre para um fio.
    NoRoute = "no_route", "Os componentes das pontas do fio";
    /// Nenhum fio passa pelo ponto escolhido para a junção.
    NothingToJoin = "nothing_to_join", "";
    /// O componente associado a uma bobina não é um contato auxiliar.
    NotAContact = "not_a_contact", "O componente citado";
    /// O contato foi associado a algo que não é uma bobina.
    NotACoil = "not_a_coil", "O contato e o componente citado";
    /// O tipo do componente não tem a cor pedida. O detalhe traz a cor.
    UnknownColor = "unknown_color", "O componente";
    /// O tipo de condutor pedido não existe. O detalhe traz o tipo.
    UnknownConductor = "unknown_conductor", "";
    /// O atraso passa do máximo de uma hora.
    InvalidDelay = "invalid_delay", "";
    /// O componente informa atrasos, mas o tipo não os aceita.
    DelayNotAccepted = "delay_not_accepted", "O componente citado";
    /// A mudança não é válida no desenho atual, por outro motivo.
    Refused = "refused", "";

    // Pedido
    /// Não há componente com o rótulo ou identificador citado.
    UnknownComponent = "unknown_component", "O identificador, se foi ele o citado";
    /// Mais de um componente corresponde ao rótulo citado.
    AmbiguousLabel = "ambiguous_label", "Os componentes que correspondem";
    /// Não existe o tipo de componente pedido.
    UnknownType = "unknown_type", "";
    /// O componente não tem o terminal citado.
    UnknownTerminal = "unknown_terminal", "O componente";
    /// O terminal não foi escrito como `rótulo.terminal`.
    InvalidTerminal = "invalid_terminal", "";
    /// O pedido tem operações demais.
    TooManyOperations = "too_many_operations", "";
    /// Os argumentos não seguem o esquema.
    InvalidArguments = "invalid_arguments", "";
    /// A ferramenta não existe ou não está disponível neste modo.
    UnknownTool = "unknown_tool", "";
    /// O desenho mudou depois da versão informada. O detalhe traz a versão atual.
    StaleVersion = "stale_version", "";
    /// A última alteração não foi feita pelo assistente, que não pode desfazê-la.
    NotYours = "not_yours", "";
    /// O assistente não desfez nenhuma alteração.
    NothingToRedo = "nothing_to_redo", "";

    // Arquivos
    /// O arquivo usa tipos, terminais ou vínculos inválidos.
    InvalidProject = "invalid_project", "";
    /// O arquivo é grande demais.
    TooLarge = "too_large", "";
    /// O arquivo não é um projeto do ArgIO.
    NotAProject = "not_a_project", "";
    /// O arquivo foi salvo por uma versão mais nova do ArgIO.
    NewerVersion = "newer_version", "";
    /// O arquivo está danificado.
    DamagedFile = "damaged_file", "";
    /// O arquivo ou a pasta não pôde ser lido. O detalhe traz a causa.
    UnreadableFile = "unreadable_file", "";
    /// O arquivo não pôde ser gravado e continua como estava. O detalhe traz a causa.
    UnwritableFile = "unwritable_file", "";
    /// Outro programa alterou o arquivo depois de ele ser aberto.
    ChangedOutside = "changed_outside", "";
    /// O arquivo não existe mais ou não está na pasta autorizada.
    FileMissing = "file_missing", "";
    /// Já existe um arquivo com o nome.
    FileExists = "file_exists", "";
    /// A gravação parou antes de terminar, e o projeto não foi salvo.
    SaveInterrupted = "save_interrupted", "";
    /// O projeto atual tem alterações não salvas, e o pedido as descartaria.
    UnsavedChanges = "unsaved_changes", "";
    /// O projeto nunca foi salvo, e falta o caminho.
    NoPath = "no_path", "";
    /// O projeto aberto na janela só pode ser salvo no próprio arquivo.
    PathNotAllowed = "path_not_allowed", "";
    /// O caminho sai da pasta autorizada.
    OutsideFolder = "outside_folder", "";
    /// Só arquivos `.aio` são permitidos.
    NotAProjectFile = "not_a_project_file", "";

    // Assistente na janela
    /// Nenhuma janela do ArgIO foi encontrada.
    WindowNotOpen = "window_not_open", "";
    /// A pessoa ainda não respondeu ao pedido de permissão.
    WaitingForPermission = "waiting_for_permission", "";
    /// A pessoa recusou ou desligou os assistentes, e só ela pode aceitá-los de novo.
    NotAccepting = "not_accepting", "";
    /// Já há outro assistente conectado à janela.
    AnotherAssistant = "another_assistant", "";
    /// A pessoa está no meio de algo na janela.
    UserBusy = "user_busy", "";
    /// A janela não respondeu a tempo, e nada foi feito.
    WindowNotResponding = "window_not_responding", "";
    /// A pessoa desconectou o assistente.
    Disconnected = "disconnected", "";
    /// A janela fechou antes de responder. O pedido pode ter sido executado.
    ConnectionLost = "connection_lost", "";
    /// A janela e o comando `argio` são de versões que não se entendem.
    IncompatibleWindow = "incompatible_window", "";

    // Programa
    /// O sistema não informou a pasta do usuário.
    NoUserFolder = "no_user_folder", "";
    /// A pasta autorizada não pôde ser aberta. O detalhe traz a causa.
    UnreadableFolder = "unreadable_folder", "";
    /// A lista de operações não pôde ser lida. O detalhe traz a causa.
    UnreadableOperations = "unreadable_operations", "";
    /// O resultado não pôde ser escrito na saída.
    OutputFailed = "output_failed", "";
    /// O servidor MCP não começou ou parou de forma inesperada.
    ServerFailed = "server_failed", "";
    /// Uma falha do próprio ArgIO ao montar o resultado.
    InternalError = "internal_error", "";
}

impl Serialize for Code {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::fs;

    const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/CODIGOS.md");

    fn table() -> String {
        let mut out = String::from(INTRODUCTION);
        for code in Code::ALL {
            let (meaning, elements) = code.described();
            let elements = if elements.is_empty() { "—" } else { elements };
            out.push_str(&format!("| `{}` | {} | {elements} |\n", code.as_str(), meaning.trim()));
        }
        out
    }

    const INTRODUCTION: &str = "\
# ArgIO — Códigos de problema

<!-- Gerado a partir de crates/argio-tools/src/code.rs. Não editar à mão. -->

A linha de comando e o servidor MCP identificam cada recusa ou problema do circuito por um código em `code`, que não muda com a versão nem com o idioma ([ADR-014](ADR.md#adr-014--linha-de-comando-e-servidor-mcp)). Os elementos envolvidos saem em `elements`, com tipo, identificador e rótulo. O texto de `message` pode mudar e não deve ser comparado.

Para atualizar esta tabela depois de mudar o código:

```sh
ARGIO_ATUALIZAR=1 cargo test --locked -p argio-tools --lib code
```

| Código | Significado | Elementos |
| --- | --- | --- |
";

    #[test]
    fn published_table_should_match_the_code() {
        if std::env::var_os("ARGIO_ATUALIZAR").is_some() {
            fs::write(PATH, table()).unwrap();
        }
        let published = fs::read_to_string(PATH).unwrap().replace("\r\n", "\n");
        assert!(published == table(), "docs/CODIGOS.md está desatualizado; veja como gerá-lo nele");
    }

    #[test]
    fn codes_should_be_unique_and_follow_one_style() {
        let unique: BTreeSet<_> = Code::ALL.iter().map(|code| code.as_str()).collect();
        assert_eq!(unique.len(), Code::ALL.len());
        for text in unique {
            assert!(text.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'), "{text}");
        }
        for code in Code::ALL {
            assert_eq!(serde_json::to_value(code).unwrap(), code.as_str());
        }
    }
}
