use argio_domain::{Component, DisplayField, TypeKey};

/// Posição de um contato sem acionamento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactState {
    /// Normalmente aberto (NA).
    Open,
    /// Normalmente fechado (NF).
    Closed,
}

/// Como a pessoa aciona ou atua um dispositivo. Muda o símbolo, e se ele fica na posição ao ser
/// solto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actuator {
    /// Botão momentâneo, que volta ao repouso quando solto.
    Push,
    /// Interruptor, que fica na posição até ser acionado de novo.
    Rotary,
    /// Botão cogumelo com retenção, que fica acionado até ser destravado.
    Mushroom,
    /// Fusível: íntegro em repouso, e queimado depois de atuar.
    Fuse,
    /// Seccionadora: aberta em repouso, fechada depois de acionada.
    Disconnector,
    /// Fusível seccionável. Só a manobra é simulada, e não a atuação do fusível.
    FuseDisconnector,
    /// Disjuntor: desligado em repouso, ligado depois de acionado. O disparo não é simulado.
    Breaker,
    /// Dispositivo diferencial residual: como o disjuntor, desligado em repouso, e o disparo é
    /// indicado pela pessoa.
    Residual,
    /// Relé térmico que muda de posição ao disparar e volta no rearme manual.
    Overload,
    /// Limitador de sobretensão: não conduz em condição normal e leva os condutores ao PE
    /// enquanto a pessoa indica a sobretensão. O acionamento normal desfaz a indicação.
    Surge,
    /// Interruptor manual de um polo: aberto em repouso, e fica na posição escolhida.
    Manual,
    /// Chave fim de curso: muda de posição quando o movimento a alcança, indicado pela pessoa.
    Limit,
    /// Seletor de três posições, `I`, `0` e `II`: o primeiro caminho fecha em `I`, e o segundo em
    /// `II`. O acionamento normal leva a `I`, e o de disparo, a `II`.
    Selector,
    /// Detector de dois fios, ou de grandeza com ajuste: muda quando detecta, indicado pela pessoa.
    Detector(Detects),
}

/// Sinal de um polo avulso de alimentação.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Polarity {
    /// Polo positivo.
    Positive,
    /// Polo negativo, de retorno.
    Negative,
}

/// O que um detector percebe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detects {
    /// Temperatura, do termostato.
    Temperature,
    /// Vácuo, do vacuostato.
    Vacuum,
    /// Pressão, do pressostato.
    Pressure,
    /// Ímã.
    Magnet,
    /// Material, pelo efeito capacitivo.
    Material,
    /// Metal, pelo efeito indutivo.
    Metal,
    /// Interrupção do feixe de luz.
    Beam,
    /// Volta do próprio feixe, refletido: emissor e receptor no mesmo corpo.
    Reflex,
    /// Aproximação, sem dizer o princípio.
    Proximity,
}

impl Actuator {
    /// Se cada acionamento alterna a posição.
    #[must_use]
    pub fn retains(self) -> bool {
        match self {
            Self::Push | Self::Overload | Self::Surge => false,
            Self::Rotary
            | Self::Mushroom
            | Self::Fuse
            | Self::Disconnector
            | Self::FuseDisconnector
            | Self::Breaker
            | Self::Residual
            | Self::Manual
            | Self::Limit
            | Self::Selector
            | Self::Detector(_) => true,
        }
    }

    /// Se a pessoa pode indicar o disparo da proteção, que abre o circuito até o rearme.
    #[must_use]
    pub fn trips(self) -> bool {
        match self {
            Self::Breaker
            | Self::Residual
            | Self::FuseDisconnector
            | Self::Overload
            | Self::Surge
            | Self::Selector => true,
            Self::Push
            | Self::Rotary
            | Self::Mushroom
            | Self::Fuse
            | Self::Disconnector
            | Self::Manual
            | Self::Limit
            | Self::Detector(_) => false,
        }
    }

    /// Se só o disparo muda os contatos e o acionamento normal serve para rearmar.
    #[must_use]
    pub fn trips_only(self) -> bool {
        matches!(self, Self::Overload | Self::Surge)
    }
}

/// Um terminal: o nome e a posição em relação à origem, em unidades de grade (ADR-002).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pin {
    /// Nome gravado nos fios.
    pub name: &'static str,
    /// Posição em relação à origem, sem rotação.
    pub at: (i32, i32),
}

impl Pin {
    const fn new(name: &'static str, x: i32, y: i32) -> Self {
        Self { name, at: (x, y) }
    }
}

/// Um caminho entre dois terminais, que abre ou fecha com o acionamento. Os caminhos de um mesmo
/// componente são acionados juntos, como os polos de um contator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Path {
    /// Os dois terminais.
    pub ends: [&'static str; 2],
    /// Posição sem acionamento.
    pub rest: ContactState,
}

/// A representação gráfica de um componente com vias independentes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThroughSymbol {
    /// Cabo multipolar.
    Cable,
    /// Entrada de cabo multipolar.
    CableEntry,
    /// Base de conector.
    ConnectorIn,
    /// Pino de conector.
    ConnectorOut,
    /// Tomada: só repassa os condutores, sem ligar um terminal a outro.
    Socket,
    /// Autotransformador: cada entrada segue para a saída de mesmo número, e o ponto zero é
    /// opcional.
    Autotransformer,
    /// Controlador de corrente alternada: só o bloco, sem terminais nem comportamento.
    ControllerAc,
    /// Controlador de corrente contínua: só o bloco, sem terminais nem comportamento.
    ControllerDc,
}

/// Como um motor de corrente alternada é ligado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotorKind {
    /// Monofásico: o par `U1`-`U2` alimenta o motor, como uma carga.
    Single,
    /// Trifásico: as fases em `U1`, `V1` e `W1`.
    Three,
    /// Trifásico com seis terminais: as fases em `U1`, `V1` e `W1`, e os outros três ligados em
    /// estrela ou em triângulo.
    StarDelta,
    /// De corrente contínua e ímã permanente: a armadura `A1`-`A2` é uma carga, e o sentido vem
    /// da polaridade.
    DirectPermanent,
    /// De corrente contínua e excitação independente: a armadura `A1`-`A2` e o campo `F1`-`F2` são
    /// duas cargas, e o motor só gira com as duas alimentadas.
    DirectSeparate,
    /// Trifásico de duas velocidades, com dois enrolamentos separados: `1U`, `1V`, `1W` para a
    /// baixa e `2U`, `2V`, `2W` para a alta.
    TwoSpeed,
    /// Trifásico Dahlander: baixa velocidade pelos terminais `1`, com os `2` livres, e alta pelos
    /// `2`, com os `1` ligados entre si.
    Dahlander,
    /// Trifásico de rotor bobinado: o estator em `U1`, `V1`, `W1`, e o rotor em `K`, `L`, `M`, que
    /// precisa estar fechado, direto ou por resistores.
    WoundRotor,
    /// Trifásico ligado como monofásico, com capacitor interno: `U1` e `V1` na alimentação, e `W1`
    /// em um dos dois, que escolhe o sentido.
    ThreeAsSingle,
    /// De passo bipolar: duas bobinas, `A+`, `A-` e `B+`, `B-`. A polaridade em cada uma dá o
    /// sentido do campo.
    StepperBipolar,
    /// De passo unipolar: duas bobinas com derivação central, `A1`, `A2` e `AC`, `B1`, `B2` e
    /// `BC`. Cada metade energizada dá um sentido ao campo.
    StepperUnipolar,
}

impl MotorKind {
    /// Se o motor se move por passos, em vez de girar.
    #[must_use]
    pub fn steps(self) -> bool {
        matches!(self, Self::StepperBipolar | Self::StepperUnipolar)
    }

    /// Se o motor é de corrente alternada. Os de corrente contínua não se misturam com ela.
    #[must_use]
    pub fn alternating(self) -> bool {
        match self {
            Self::Single
            | Self::Three
            | Self::StarDelta
            | Self::TwoSpeed
            | Self::Dahlander
            | Self::WoundRotor
            | Self::ThreeAsSingle => true,
            Self::DirectPermanent
            | Self::DirectSeparate
            | Self::StepperBipolar
            | Self::StepperUnipolar => false,
        }
    }
}

/// Quando um contato atua depois de a bobina mudar. Os atrasos são os da bobina (`coil.relay`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timing {
    /// Atua na hora, como um contato auxiliar.
    Instant,
    /// Atrasa ao energizar a bobina.
    OnEnergize,
    /// Atrasa ao desenergizar a bobina.
    OnDeenergize,
    /// Atrasa nos dois sentidos.
    OnBoth,
}

impl Timing {
    /// Se o atraso de energização vale para este contato.
    #[must_use]
    pub fn on_energize(self) -> bool {
        matches!(self, Self::OnEnergize | Self::OnBoth)
    }

    /// Se o atraso de desenergização vale para este contato.
    #[must_use]
    pub fn on_deenergize(self) -> bool {
        matches!(self, Self::OnDeenergize | Self::OnBoth)
    }
}

/// O que um componente faz no circuito.
///
/// O motor decide por este papel e nunca compara chaves de tipo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElectricalRole {
    /// Fonte ideal de dois polos.
    Source {
        /// Terminal positivo.
        positive: &'static str,
        /// Terminal negativo.
        negative: &'static str,
        /// Se os dois terminais ficam lado a lado embaixo, e não um em cima e outro embaixo. É só
        /// onde os fios chegam.
        row: bool,
    },
    /// Alimentação de corrente alternada, simbólica e sem forma de onda. Cada terminal é um
    /// condutor com o próprio nome (`L`, `N`, `PE`, `L1`, `L2`, `L3`), e os terminais de mesmo
    /// nome, de qualquer fonte, são o mesmo ponto.
    Mains {
        /// Os terminais, que são os condutores, com a posição de cada um.
        pins: &'static [Pin],
    },
    /// Polo avulso de uma fonte ideal. Todos os polos de mesmo sinal são o mesmo ponto da fonte.
    Pole {
        /// O único terminal.
        terminal: &'static str,
        /// Sinal do polo.
        polarity: Polarity,
    },
    /// Contatos comandados por uma bobina, que mudam todos juntos.
    Contact {
        /// Os terminais, com a posição de cada um.
        pins: &'static [Pin],
        /// Os caminhos, na ordem em que o motor os avalia.
        paths: &'static [Path],
        /// Se atuam logo ou depois de um atraso definido na bobina.
        timing: Timing,
    },
    /// Comando acionado pela pessoa, com um ou mais caminhos acionados juntos.
    Button {
        /// Os terminais, com a posição de cada um.
        pins: &'static [Pin],
        /// Os caminhos. Um terminal que não está em nenhum, como a alimentação de um detector,
        /// não liga a nada.
        paths: &'static [Path],
        /// Como é acionado.
        actuator: Actuator,
    },
    /// Borne: todos os terminais são o mesmo ponto.
    Block {
        /// Os terminais, com a posição de cada um.
        pins: &'static [Pin],
        /// Se o desenho é redondo, e não quadrado.
        round: bool,
        /// Raio ou meio lado do desenho, em décimos de unidade de grade. É só desenho.
        size: u8,
    },
    /// Vias independentes, cada uma com uma ligação permanente entre dois terminais.
    Through {
        /// Os terminais, com a posição de cada um.
        pins: &'static [Pin],
        /// Pares de terminais ligados dentro do componente.
        pairs: &'static [[&'static str; 2]],
        /// Como a ligação é desenhada.
        symbol: ThroughSymbol,
    },
    /// Bobina de relé.
    Coil {
        /// Os dois terminais.
        poles: [&'static str; 2],
    },
    /// Bobina biestável: o par `set` liga e o par `reset` desliga, e o estado fica guardado entre
    /// os eventos. Se os dois pares forem energizados juntos, vence o desligamento.
    Latch {
        /// Os terminais, com a posição de cada um.
        pins: &'static [Pin],
        /// O par que liga.
        set: [&'static str; 2],
        /// O par que desliga.
        reset: [&'static str; 2],
    },
    /// Contador de pulsos: soma um a cada energização do par `count` e zera enquanto o par `clear`
    /// estiver energizado, o que vence a contagem.
    Counter {
        /// Os terminais, com a posição de cada um.
        pins: &'static [Pin],
        /// O par que conta.
        count: [&'static str; 2],
        /// O par que zera.
        clear: [&'static str; 2],
    },
    /// Relé de impulsos: cada energização da bobina troca a posição dos contatos ligados a ele, que
    /// fica guardada quando a bobina desliga.
    Impulse {
        /// Os dois terminais.
        poles: [&'static str; 2],
    },
    /// Relé com o próprio contato no mesmo componente: os caminhos fecham enquanto a bobina estiver
    /// energizada, em corrente contínua ou alternada.
    Relay {
        /// Os terminais, com a posição de cada um.
        pins: &'static [Pin],
        /// Os caminhos do contato.
        paths: &'static [Path],
        /// O par da bobina.
        coil: [&'static str; 2],
    },
    /// Transformador isolado. Com dois enrolamentos, o primário (`A1`, `A2`) é uma carga, e o
    /// secundário (`B1`, `B2`) é uma fonte nova e isolada, alimentada enquanto o primário estiver.
    /// Com seis terminais é trifásico: `1`, `2` e `3` recebem as três fases, e `4`, `5` e `6` as
    /// entregam na mesma sequência.
    Transformer {
        /// Os terminais, com a posição de cada um.
        pins: &'static [Pin],
    },
    /// Vários resistores em um componente, cada um uma carga entre os dois terminais do elemento.
    ResistorBank {
        /// Os terminais, com a posição de cada um.
        pins: &'static [Pin],
        /// O par de terminais de cada elemento.
        elements: &'static [[&'static str; 2]],
    },
    /// Motor de corrente alternada, uma carga que gira. O sentido vem da ordem dos condutores nos
    /// terminais de fase, e o último terminal é o `PE`.
    Motor {
        /// Os terminais, com a posição de cada um.
        pins: &'static [Pin],
        /// Como é ligado.
        kind: MotorKind,
    },
    /// Freio de motor: uma carga que, alimentada, libera o eixo.
    Brake {
        /// Os dois terminais.
        poles: [&'static str; 2],
    },
    /// Aviso sonoro, como sirene ou cigarra.
    Sounder {
        /// Os dois terminais.
        poles: [&'static str; 2],
    },
    /// Lâmpada piloto.
    Lamp {
        /// Os dois terminais.
        poles: [&'static str; 2],
    },
    /// Resistor, uma carga sem outro estado além da corrente.
    Resistor {
        /// Os dois terminais.
        poles: [&'static str; 2],
    },
    /// Emissor de barreira fotoelétrica, que emite enquanto alimentado. O feixe não comanda o
    /// receptor: a pessoa indica a detecção nele.
    Emitter {
        /// Os dois terminais.
        poles: [&'static str; 2],
    },
    /// Bobina de eletroválvula, uma carga. A válvula que ela comanda não faz parte do esquema.
    Solenoid {
        /// Os dois terminais.
        poles: [&'static str; 2],
    },
    /// Diodo: em corrente contínua, conduz só do anodo para o catodo.
    Diode {
        /// O anodo, por onde a corrente entra.
        anode: &'static str,
        /// O catodo, por onde ela sai.
        cathode: &'static str,
    },
    /// Partida eletrônica: três caminhos que fecham enquanto o comando estiver energizado, como os
    /// polos de um contator com a própria bobina. A rampa não é simulada.
    Starter {
        /// Os terminais, com a posição de cada um.
        pins: &'static [Pin],
        /// Os caminhos da entrada para a saída.
        paths: &'static [Path],
        /// O par que comanda a partida.
        run: [&'static str; 2],
    },
    /// Conversor: retificador, fonte de alimentação ou variador de velocidade. A saída é uma
    /// alimentação nova e isolada, que existe enquanto a entrada, de corrente alternada, estiver
    /// alimentada.
    Converter {
        /// Os terminais, com a posição de cada um.
        pins: &'static [Pin],
        /// A entrada: dois terminais, entre dois condutores vivos quaisquer, ou três, nas três
        /// fases.
        input: &'static [&'static str],
        /// O que sai.
        output: Output,
        /// Se a saída só existe com um comando de marcha: `FWD` com `COM` para a frente, e `REV`
        /// com `COM` no sentido contrário. Com os dois, não há saída.
        commanded: bool,
    },
}

/// A saída de um conversor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    /// Corrente contínua: o positivo e o negativo.
    Direct([&'static str; 2]),
    /// Três fases, na ordem que gira à direita.
    Three([&'static str; 3]),
}

/// Os terminais de comando de um variador: para a frente, no sentido contrário e o comum.
pub const DRIVE_COMMANDS: [&str; 3] = ["FWD", "REV", "COM"];

impl ElectricalRole {
    /// Os terminais, com a posição de cada um sem rotação, na ordem da definição. Todos são
    /// obrigatórios para simular.
    pub fn pins(&self) -> impl Iterator<Item = Pin> + Clone + use<> {
        let pair = |[top, bottom]: [&'static str; 2]| {
            [Some(Pin::new(top, 0, -2)), Some(Pin::new(bottom, 0, 2))]
        };
        let (listed, ends): (&'static [Pin], _) = match *self {
            Self::Contact { pins, .. }
            | Self::Button { pins, .. }
            | Self::Block { pins, .. }
            | Self::Through { pins, .. }
            | Self::Latch { pins, .. }
            | Self::Counter { pins, .. }
            | Self::Motor { pins, .. }
            | Self::Transformer { pins }
            | Self::ResistorBank { pins, .. }
            | Self::Starter { pins, .. }
            | Self::Relay { pins, .. }
            | Self::Converter { pins, .. }
            | Self::Mains { pins } => (pins, [None, None]),
            Self::Source { positive, negative, row: false } => (&[], pair([positive, negative])),
            Self::Source { positive, negative, row: true } => {
                (&[], [Some(Pin::new(positive, -1, 2)), Some(Pin::new(negative, 1, 2))])
            }
            Self::Pole { terminal, .. } => (&[], [Some(Pin::new(terminal, 0, 2)), None]),
            Self::Coil { poles }
            | Self::Lamp { poles }
            | Self::Sounder { poles }
            | Self::Impulse { poles }
            | Self::Resistor { poles }
            | Self::Brake { poles }
            | Self::Solenoid { poles }
            | Self::Emitter { poles } => (&[], pair(poles)),
            Self::Diode { anode, cathode } => (&[], pair([anode, cathode])),
        };
        listed.iter().copied().chain(ends.into_iter().flatten())
    }

    /// Os nomes dos terminais, na ordem de [`Self::pins`].
    pub fn terminals(&self) -> impl Iterator<Item = &'static str> + Clone + use<> {
        self.pins().map(|pin| pin.name)
    }

    /// Os caminhos que o acionamento abre ou fecha. Vazio nos demais papéis.
    #[must_use]
    pub fn paths(&self) -> &'static [Path] {
        match *self {
            Self::Contact { paths, .. }
            | Self::Button { paths, .. }
            | Self::Starter { paths, .. }
            | Self::Relay { paths, .. } => paths,
            Self::Source { .. }
            | Self::Mains { .. }
            | Self::Pole { .. }
            | Self::Block { .. }
            | Self::Through { .. }
            | Self::Coil { .. }
            | Self::Latch { .. }
            | Self::Counter { .. }
            | Self::Motor { .. }
            | Self::Transformer { .. }
            | Self::ResistorBank { .. }
            | Self::Sounder { .. }
            | Self::Lamp { .. }
            | Self::Resistor { .. }
            | Self::Brake { .. }
            | Self::Solenoid { .. }
            | Self::Diode { .. }
            | Self::Converter { .. }
            | Self::Impulse { .. }
            | Self::Emitter { .. } => &[],
        }
    }

    /// Pares de terminais ligados permanentemente, em vias independentes.
    #[must_use]
    pub fn internal_connections(&self) -> &'static [[&'static str; 2]] {
        match *self {
            Self::Through { pairs, .. } => pairs,
            Self::Source { .. }
            | Self::Mains { .. }
            | Self::Pole { .. }
            | Self::Contact { .. }
            | Self::Button { .. }
            | Self::Block { .. }
            | Self::Coil { .. }
            | Self::Latch { .. }
            | Self::Counter { .. }
            | Self::Motor { .. }
            | Self::Transformer { .. }
            | Self::ResistorBank { .. }
            | Self::Sounder { .. }
            | Self::Lamp { .. }
            | Self::Resistor { .. }
            | Self::Brake { .. }
            | Self::Solenoid { .. }
            | Self::Diode { .. }
            | Self::Starter { .. }
            | Self::Converter { .. }
            | Self::Impulse { .. }
            | Self::Relay { .. }
            | Self::Emitter { .. } => &[],
        }
    }

    /// Se o terminal pode ficar sem fio e mesmo assim simular: o condutor de uma alimentação, que
    /// ninguém precisa usar, o ponto zero de um autotransformador e o comando de inversão de um
    /// variador.
    #[must_use]
    pub fn is_optional(&self, terminal: &str) -> bool {
        match self {
            Self::Mains { .. } => true,
            Self::Through { symbol: ThroughSymbol::Autotransformer, .. } => terminal == "0",
            // Um variador que só gira para um lado não usa o outro comando.
            Self::Converter { .. } => terminal == DRIVE_COMMANDS[1],
            Self::Source { .. }
            | Self::Pole { .. }
            | Self::Contact { .. }
            | Self::Button { .. }
            | Self::Block { .. }
            | Self::Through { .. }
            | Self::Coil { .. }
            | Self::Latch { .. }
            | Self::Counter { .. }
            | Self::Motor { .. }
            | Self::Transformer { .. }
            | Self::ResistorBank { .. }
            | Self::Sounder { .. }
            | Self::Lamp { .. }
            | Self::Resistor { .. }
            | Self::Brake { .. }
            | Self::Solenoid { .. }
            | Self::Diode { .. }
            | Self::Starter { .. }
            | Self::Impulse { .. }
            | Self::Relay { .. }
            | Self::Emitter { .. } => false,
        }
    }

    /// Se o tipo aceita atrasos de tempo. Só a bobina de relé os tem.
    #[must_use]
    pub fn accepts_delays(&self) -> bool {
        matches!(self, Self::Coil { .. })
    }

    /// As cores que o tipo admite, além da padrão. Vazio se o tipo não tem cor.
    #[must_use]
    pub fn colors(&self) -> &'static [&'static str] {
        match self {
            Self::Lamp { .. } => LAMP_COLORS,
            Self::Source { .. }
            | Self::Mains { .. }
            | Self::Pole { .. }
            | Self::Contact { .. }
            | Self::Button { .. }
            | Self::Block { .. }
            | Self::Through { .. }
            | Self::Coil { .. }
            | Self::Latch { .. }
            | Self::Counter { .. }
            | Self::Motor { .. }
            | Self::Transformer { .. }
            | Self::ResistorBank { .. }
            | Self::Sounder { .. }
            | Self::Resistor { .. }
            | Self::Brake { .. }
            | Self::Solenoid { .. }
            | Self::Diode { .. }
            | Self::Starter { .. }
            | Self::Converter { .. }
            | Self::Impulse { .. }
            | Self::Relay { .. }
            | Self::Emitter { .. } => &[],
        }
    }

    /// Posição do primeiro caminho sem acionamento, se houver caminhos.
    #[must_use]
    pub fn rest(&self) -> Option<ContactState> {
        self.paths().first().map(|path| path.rest)
    }

    /// Letra usada nos rótulos sugeridos, como o `K` de `K1`.
    #[must_use]
    pub fn label_prefix(&self) -> &'static str {
        match self {
            Self::Source { .. } | Self::Mains { .. } | Self::Pole { .. } => "G",
            Self::Contact { .. } => "C",
            Self::Button { actuator: Actuator::Fuse | Actuator::Surge, .. } => "F",
            Self::Button {
                actuator:
                    Actuator::Disconnector
                    | Actuator::FuseDisconnector
                    | Actuator::Breaker
                    | Actuator::Residual
                    | Actuator::Overload,
                ..
            } => "Q",
            Self::Button { actuator: Actuator::Detector(_), .. } | Self::Emitter { .. } => "B",
            Self::Button { .. } => "S",
            Self::Block { .. } => "X",
            Self::Through { symbol: ThroughSymbol::Cable | ThroughSymbol::CableEntry, .. } => "W",
            Self::Through {
                symbol:
                    ThroughSymbol::ConnectorIn | ThroughSymbol::ConnectorOut | ThroughSymbol::Socket,
                ..
            } => "X",
            Self::Coil { .. } | Self::Latch { .. } | Self::Impulse { .. } | Self::Relay { .. } => {
                "K"
            }
            Self::Through {
                symbol: ThroughSymbol::ControllerAc | ThroughSymbol::ControllerDc,
                ..
            } => "A",
            Self::Counter { .. } => "P",
            Self::Motor { .. } => "M",
            Self::Transformer { .. }
            | Self::Through { symbol: ThroughSymbol::Autotransformer, .. } => "T",
            Self::ResistorBank { .. } => "R",
            Self::Lamp { .. } | Self::Sounder { .. } => "H",
            Self::Resistor { .. } => "R",
            Self::Brake { .. } | Self::Solenoid { .. } => "Y",
            Self::Diode { .. } => "V",
            Self::Starter { .. } => "Q",
            Self::Converter { .. } => "T",
        }
    }
}

/// Definição de um tipo de componente.
#[derive(Debug)]
pub struct Definition {
    /// Chave gravada no arquivo, como `coil.relay`.
    pub key: &'static str,
    /// Papel elétrico.
    pub role: ElectricalRole,
}

impl Definition {
    /// Diz se o tipo aceita um campo de exibição. O valor não participa da simulação.
    #[must_use]
    pub fn accepts_display(&self, field: DisplayField) -> bool {
        use DisplayField as Field;
        let motor = matches!(self.role, ElectricalRole::Motor { .. });
        let ac = matches!(self.role, ElectricalRole::Mains { .. })
            && !matches!(self.key, "source.ac.n" | "source.ac.pe");
        let protection = matches!(
            self.role,
            ElectricalRole::Button {
                actuator: Actuator::Breaker
                    | Actuator::Fuse
                    | Actuator::FuseDisconnector
                    | Actuator::Overload
                    | Actuator::Residual,
                ..
            }
        );
        match field {
            Field::Note => true,
            Field::Voltage => {
                ac || motor
                    || matches!(
                        self.role,
                        ElectricalRole::Source { .. } | ElectricalRole::Converter { .. }
                    )
            }
            Field::Frequency => ac,
            Field::Power | Field::Poles => motor,
            Field::Current => {
                motor
                    || protection
                    || matches!(
                        self.role,
                        ElectricalRole::Starter { .. } | ElectricalRole::Converter { .. }
                    )
            }
            Field::Curve => protection,
            Field::Adjustment => {
                self.key.starts_with("protection.motor_breaker.")
                    || matches!(
                        self.role,
                        ElectricalRole::Button { actuator: Actuator::Overload, .. }
                    )
            }
            Field::Distance => matches!(
                self.role,
                ElectricalRole::Button {
                    actuator: Actuator::Detector(
                        Detects::Magnet
                            | Detects::Material
                            | Detects::Metal
                            | Detects::Beam
                            | Detects::Reflex
                            | Detects::Proximity
                    ),
                    ..
                }
            ),
        }
    }
}

use Actuator::{
    Breaker, Detector, Disconnector, FuseDisconnector, Limit, Manual, Mushroom, Push, Residual,
    Rotary, Selector,
};
use ContactState::{Closed, Open};

/// Um terminal. Os polos de um dispositivo multipolar ficam lado a lado, a 2 unidades de grade um
/// do outro, e os terminais são numerados em sequência: 1 e 2 no primeiro, 3 e 4 no segundo.
macro_rules! column {
    ($name:literal, $x:expr, $y:expr) => {
        Pin::new($name, $x, $y)
    };
}

const P1: &[Pin] = &[column!("1", 0, -2), column!("2", 0, 2)];
const P2: &[Pin] =
    &[column!("1", -1, -2), column!("2", -1, 2), column!("3", 1, -2), column!("4", 1, 2)];
const P3: &[Pin] = &[
    column!("1", -2, -2),
    column!("2", -2, 2),
    column!("3", 0, -2),
    column!("4", 0, 2),
    column!("5", 2, -2),
    column!("6", 2, 2),
];
const OVERLOAD_PINS: &[Pin] = &[
    column!("1", -3, -2),
    column!("2", -3, 2),
    column!("3", -2, -2),
    column!("4", -2, 2),
    column!("5", -1, -2),
    column!("6", -1, 2),
    column!("95", 1, -2),
    column!("96", 1, 2),
    column!("97", 3, -2),
    column!("98", 3, 2),
];
const OVERLOAD_PATHS: &[Path] = &[
    Path { ends: ["1", "2"], rest: Closed },
    Path { ends: ["3", "4"], rest: Closed },
    Path { ends: ["5", "6"], rest: Closed },
    Path { ends: ["95", "96"], rest: Closed },
    Path { ends: ["97", "98"], rest: Open },
];

macro_rules! through {
    ($key:literal, $symbol:ident, $(($a:literal, $b:literal, $x:expr)),+ $(,)?) => {
        Definition {
            key: $key,
            role: ElectricalRole::Through {
                pins: &[$(column!($a, $x, -2), column!($b, $x, 2)),+],
                pairs: &[$([$a, $b]),+],
                symbol: ThroughSymbol::$symbol,
            },
        }
    };
}

/// Todos os tamanhos usam os mesmos pares de nomes e a mesma geometria por tamanho.
macro_rules! through_size {
    ($key:literal, $symbol:ident, 2) => {
        through!($key, $symbol, ("A1", "B1", -1), ("A2", "B2", 1))
    };
    ($key:literal, $symbol:ident, 3) => {
        through!($key, $symbol, ("A1", "B1", -2), ("A2", "B2", 0), ("A3", "B3", 2))
    };
    ($key:literal, $symbol:ident, 4) => {
        through!(
            $key,
            $symbol,
            ("A1", "B1", -3),
            ("A2", "B2", -1),
            ("A3", "B3", 1),
            ("A4", "B4", 3)
        )
    };
    ($key:literal, $symbol:ident, 5) => {
        through!(
            $key,
            $symbol,
            ("A1", "B1", -2),
            ("A2", "B2", -1),
            ("A3", "B3", 0),
            ("A4", "B4", 1),
            ("A5", "B5", 2)
        )
    };
}
const P4: &[Pin] = &[
    column!("1", -3, -2),
    column!("2", -3, 2),
    column!("3", -1, -2),
    column!("4", -1, 2),
    column!("5", 1, -2),
    column!("6", 1, 2),
    column!("7", 3, -2),
    column!("8", 3, 2),
];
/// Fase e neutro. O neutro é `N1` e `N2`, porque o apóstrofo de `N'` não passa bem pela linha de
/// comando.
const PN: &[Pin] =
    &[column!("1", -1, -2), column!("2", -1, 2), column!("N1", 1, -2), column!("N2", 1, 2)];
const P3N: &[Pin] = &[
    column!("1", -3, -2),
    column!("2", -3, 2),
    column!("3", -1, -2),
    column!("4", -1, 2),
    column!("5", 1, -2),
    column!("6", 1, 2),
    column!("N1", 3, -2),
    column!("N2", 3, 2),
];
const PAIR_NO_NC: &[Pin] =
    &[column!("13", -1, -2), column!("14", -1, 2), column!("21", 1, -2), column!("22", 1, 2)];
const PAIR_CO: &[Pin] = &[column!("11", 0, 2), column!("12", -1, -2), column!("14", 1, -2)];
/// Detector de três fios: o positivo em cima, o negativo embaixo e a saída à direita, no eixo do
/// componente, seja qual for o polo que ela comuta.
const SENSOR_3W: &[Pin] = &[column!("BN", 0, -2), column!("BK", 2, 0), column!("BU", 0, 2)];
/// As duas saídas são independentes e ficam à direita da alimentação.
const SENSOR_DUAL: &[Pin] =
    &[column!("BN", 0, -2), column!("BK", 2, -1), column!("WH", 2, 1), column!("BU", 0, 2)];
const ROUND_2: &[Pin] = P1;
const ROUND_3: &[Pin] = &[column!("1", 0, -2), column!("2", 0, 2), column!("3", 2, 0)];
const ROUND_4: &[Pin] =
    &[column!("1", 0, -2), column!("2", 0, 2), column!("3", -2, 0), column!("4", 2, 0)];

/// Os caminhos de cada polo, todos com a mesma posição em repouso.
macro_rules! paths {
    ($rest:expr; $(($a:literal, $b:literal)),+) => {
        &[$(Path { ends: [$a, $b], rest: $rest }),+]
    };
}

const NO1: &[Path] = paths!(Open; ("1", "2"));
const NC1: &[Path] = paths!(Closed; ("1", "2"));
const NO2: &[Path] = paths!(Open; ("1", "2"), ("3", "4"));
const NC2: &[Path] = paths!(Closed; ("1", "2"), ("3", "4"));
const NO3: &[Path] = paths!(Open; ("1", "2"), ("3", "4"), ("5", "6"));
const NC3: &[Path] = paths!(Closed; ("1", "2"), ("3", "4"), ("5", "6"));
const NO4: &[Path] = paths!(Open; ("1", "2"), ("3", "4"), ("5", "6"), ("7", "8"));
const NON: &[Path] = paths!(Open; ("1", "2"), ("N1", "N2"));
const NCN: &[Path] = paths!(Closed; ("1", "2"), ("N1", "N2"));
const NO3N: &[Path] = paths!(Open; ("1", "2"), ("3", "4"), ("5", "6"), ("N1", "N2"));
const NC3N: &[Path] = paths!(Closed; ("1", "2"), ("3", "4"), ("5", "6"), ("N1", "N2"));
/// Um par que abre quando o outro fecha.
const NO_NC: &[Path] =
    &[Path { ends: ["13", "14"], rest: Open }, Path { ends: ["21", "22"], rest: Closed }];
/// Um comum que passa de um terminal para o outro.
const CO: &[Path] =
    &[Path { ends: ["11", "12"], rest: Closed }, Path { ends: ["11", "14"], rest: Open }];
const SENSOR_NPN_NO: &[Path] = paths!(Open; ("BK", "BU"));
const SENSOR_NPN_NC: &[Path] = paths!(Closed; ("BK", "BU"));
const SENSOR_PNP_NO: &[Path] = paths!(Open; ("BN", "BK"));
const SENSOR_PNP_NC: &[Path] = paths!(Closed; ("BN", "BK"));

const SENSOR_NPN_DUAL: &[Path] =
    &[Path { ends: ["BK", "BU"], rest: Open }, Path { ends: ["WH", "BU"], rest: Closed }];
const SENSOR_PNP_DUAL: &[Path] =
    &[Path { ends: ["BN", "BK"], rest: Open }, Path { ends: ["BN", "WH"], rest: Closed }];

/// O condutor de proteção. Não alimenta carga e não pode tocar outro condutor.
pub const EARTH: &str = "PE";

/// O condutor neutro.
pub const NEUTRAL: &str = "N";

/// Alimentações de corrente alternada: os terminais são os condutores, em fileira embaixo.
macro_rules! mains {
    ($key:literal, $(($name:literal, $x:expr)),+ $(,)?) => {
        Definition {
            key: $key,
            role: ElectricalRole::Mains { pins: &[$(column!($name, $x, 2)),+] },
        }
    };
}

/// Limitador de sobretensão: os condutores em cima e o PE embaixo.
const SPD_IN: &[Pin] = &[column!("1", -1, -2), column!("N", 1, -2), column!("PE", 0, 2)];
const SPD_IIIN: &[Pin] = &[
    column!("1", -3, -2),
    column!("3", -1, -2),
    column!("5", 1, -2),
    column!("N", 3, -2),
    column!("PE", 0, 2),
];
/// Na sobretensão cada condutor descarrega no PE.
const SPD_IN_PATHS: &[Path] = paths!(Open; ("1", "PE"), ("N", "PE"));
const SPD_IIIN_PATHS: &[Path] = paths!(Open; ("1", "PE"), ("3", "PE"), ("5", "PE"), ("N", "PE"));

/// Motores: as fases em cima, o segundo grupo de enrolamentos embaixo e o PE.
const MOTOR_1PH: &[Pin] = &[column!("U1", -1, -2), column!("U2", 1, -2), column!("PE", 0, 2)];
const MOTOR_3PH: &[Pin] =
    &[column!("U1", -2, -2), column!("V1", 0, -2), column!("W1", 2, -2), column!("PE", 0, 2)];
const MOTOR_STAR_DELTA: &[Pin] = &[
    column!("U1", -2, -2),
    column!("V1", 0, -2),
    column!("W1", 2, -2),
    column!("U2", -2, 2),
    column!("V2", 0, 2),
    column!("W2", 2, 2),
    column!("PE", 3, 0),
];

/// Transformador: o primário em cima, o secundário embaixo.
const TRANSFORMER: &[Pin] =
    &[column!("A1", -1, -2), column!("A2", 1, -2), column!("B1", -1, 2), column!("B2", 1, 2)];
const AUTOTRANSFORMER: &[Pin] = &[
    column!("L1", -2, -2),
    column!("L2", 0, -2),
    column!("L3", 2, -2),
    column!("T1", -2, 2),
    column!("T2", 0, 2),
    column!("T3", 2, 2),
    column!("0", 3, 0),
];
const RESISTORS_III: &[Pin] = &[
    column!("U1", -2, -2),
    column!("V1", 0, -2),
    column!("W1", 2, -2),
    column!("U2", -2, 2),
    column!("V2", 0, 2),
    column!("W2", 2, 2),
];

/// Conversores: a entrada em cima, a saída embaixo e o comando à direita.
const RECTIFIER_II: &[Pin] =
    &[column!("L", -1, -2), column!("N", 1, -2), column!("+", -1, 2), column!("-", 1, 2)];
const RECTIFIER_III: &[Pin] = &[
    column!("L1", -2, -2),
    column!("L2", 0, -2),
    column!("L3", 2, -2),
    column!("+", -1, 2),
    column!("-", 1, 2),
];
const STARTER: &[Pin] = &[
    column!("L1", -2, -2),
    column!("L2", 0, -2),
    column!("L3", 2, -2),
    column!("T1", -2, 2),
    column!("T2", 0, 2),
    column!("T3", 2, 2),
    column!("A1", 3, -1),
    column!("A2", 3, 1),
];
const STARTER_PATHS: &[Path] = paths!(Open; ("L1", "T1"), ("L2", "T2"), ("L3", "T3"));
const DRIVE_AC_II: &[Pin] = &[
    column!("L", -1, -2),
    column!("N", 1, -2),
    column!("U", -2, 2),
    column!("V", 0, 2),
    column!("W", 2, 2),
    column!("FWD", 3, -1),
    column!("REV", 3, 0),
    column!("COM", 3, 1),
];
const DRIVE_AC_III: &[Pin] = &[
    column!("L1", -2, -2),
    column!("L2", 0, -2),
    column!("L3", 2, -2),
    column!("U", -2, 2),
    column!("V", 0, 2),
    column!("W", 2, 2),
    column!("FWD", 3, -1),
    column!("REV", 3, 0),
    column!("COM", 3, 1),
];
const DRIVE_DC_II: &[Pin] = &[
    column!("L", -1, -2),
    column!("N", 1, -2),
    column!("A1", -1, 2),
    column!("A2", 1, 2),
    column!("FWD", 2, -1),
    column!("REV", 2, 0),
    column!("COM", 2, 1),
];
const DRIVE_DC_III: &[Pin] = &[
    column!("L1", -2, -2),
    column!("L2", 0, -2),
    column!("L3", 2, -2),
    column!("A1", -1, 2),
    column!("A2", 1, 2),
    column!("FWD", 3, -1),
    column!("REV", 3, 0),
    column!("COM", 3, 1),
];
const TWO_LINES: &[&str] = &["L", "N"];
const THREE_LINES: &[&str] = &["L1", "L2", "L3"];

/// Um conversor, pelos terminais, a entrada, a saída e se precisa de comando.
macro_rules! converter {
    ($key:expr, $pins:ident, $input:ident, $output:expr, $commanded:literal) => {
        Definition {
            key: $key,
            role: ElectricalRole::Converter {
                pins: $pins,
                input: $input,
                output: $output,
                commanded: $commanded,
            },
        }
    };
}

/// Dois enrolamentos, o de baixa velocidade em cima e o de alta embaixo.
const MOTOR_TWO_WINDINGS: &[Pin] = &[
    column!("1U", -2, -2),
    column!("1V", 0, -2),
    column!("1W", 2, -2),
    column!("2U", -2, 2),
    column!("2V", 0, 2),
    column!("2W", 2, 2),
    column!("PE", 3, 0),
];
/// Estator em cima e rotor embaixo.
const MOTOR_WOUND_ROTOR: &[Pin] = &[
    column!("U1", -2, -2),
    column!("V1", 0, -2),
    column!("W1", 2, -2),
    column!("K", -2, 2),
    column!("L", 0, 2),
    column!("M", 2, 2),
    column!("PE", 3, 0),
];
/// Passo bipolar: a bobina `A` na esquerda e a `B` na direita, com o positivo em cima.
const STEPPER_BIPOLAR: &[Pin] =
    &[column!("A+", -1, -2), column!("A-", -1, 2), column!("B+", 1, -2), column!("B-", 1, 2)];
/// Passo unipolar: as extremidades em cima e embaixo, e a derivação central de cada bobina fora.
const STEPPER_UNIPOLAR: &[Pin] = &[
    column!("A1", -1, -2),
    column!("A2", -1, 2),
    column!("AC", -3, 0),
    column!("B1", 1, -2),
    column!("B2", 1, 2),
    column!("BC", 3, 0),
];
const MOTOR_DC_PM: &[Pin] = &[column!("A1", -1, -2), column!("A2", 1, -2)];
const MOTOR_DC_SEPARATE: &[Pin] =
    &[column!("A1", -1, -2), column!("A2", 1, -2), column!("F1", -1, 2), column!("F2", 1, 2)];

/// Transformador trifásico: a entrada em cima e a saída embaixo.
const TRANSFORMER_III: &[Pin] = P3_PHASES;
const P3_PHASES: &[Pin] = &[
    column!("1", -2, -2),
    column!("2", 0, -2),
    column!("3", 2, -2),
    column!("4", -2, 2),
    column!("5", 0, 2),
    column!("6", 2, 2),
];
/// Alimentação de proteção vista de cima: o fio chega de cima.
const EARTH_PIN: &[Pin] = &[column!("PE", 0, -2)];
/// Seletor de três posições: o contato `I` à esquerda e o `II` à direita.
const SELECTOR_3: &[Pin] =
    &[column!("13", -1, -2), column!("14", -1, 2), column!("23", 1, -2), column!("24", 1, 2)];
const SELECTOR_3_PATHS: &[Path] = paths!(Open; ("13", "14"), ("23", "24"));
/// Relé com contato: a bobina à esquerda e o contato à direita.
const RELAY_PINS: &[Pin] =
    &[column!("A1", -2, -2), column!("A2", -2, 2), column!("13", 2, -2), column!("14", 2, 2)];
const RELAY_PATHS: &[Path] = paths!(Open; ("13", "14"));
const RELAY_BARRIER: &[Path] = paths!(Open; ("1", "2"));
/// Barreira em um componente: o emissor à esquerda e o contato do receptor à direita.
const BARRIER_PINS: &[Pin] =
    &[column!("BN", -2, -2), column!("BU", -2, 2), column!("1", 2, -2), column!("2", 2, 2)];
/// Blocos retificadores que entregam três fases.
const RECTIFIER_II_III: &[Pin] = &[
    column!("L", -1, -2),
    column!("N", 1, -2),
    column!("U", -2, 2),
    column!("V", 0, 2),
    column!("W", 2, 2),
];
const RECTIFIER_III_III: &[Pin] = &[
    column!("L1", -2, -2),
    column!("L2", 0, -2),
    column!("L3", 2, -2),
    column!("U", -2, 2),
    column!("V", 0, 2),
    column!("W", 2, 2),
];

/// Cores do sinalizador, além da padrão.
const LAMP_COLORS: &[&str] = &["red", "green", "amber"];

/// Biestável: o par de ligar à esquerda e o de desligar à direita, cada um com seus dois terminais.
const LATCH_PINS: &[Pin] =
    &[column!("A1", -1, -2), column!("A2", -1, 2), column!("B1", 1, -2), column!("B2", 1, 2)];

/// Contador: o par de contar à esquerda e o de zerar à direita.
const COUNTER_PINS: &[Pin] =
    &[column!("A1", -1, -2), column!("A2", -1, 2), column!("R1", 1, -2), column!("R2", 1, 2)];

/// Tipos de condutor de um fio, além do comum: fase, neutro, terra de proteção, positivo e
/// negativo.
pub const CONDUCTORS: [&str; 5] = ["phase", "neutral", "earth", "plus", "minus"];

/// Chave da bateria: uma fonte como a `source.dc2`, com outro símbolo.
pub const BATTERY: &str = "source.battery";
/// Chave do retificador, que tem símbolo diferente do das fontes de alimentação.
pub const RECTIFIER: &str = "supply.rectifier";
/// Chave da sirene, que tem símbolo diferente do da cigarra.
pub const SIREN: &str = "signal.siren";
/// Chave da campainha, que tem símbolo diferente do da cigarra.
pub const BELL: &str = "signal.bell";
/// Chave da buzina, que tem símbolo diferente do da cigarra.
pub const HORN: &str = "signal.horn";
/// Chave da lâmpada intermitente, que tem o sinal de pulsos. O piscar não é simulado.
pub const FLASHING: &str = "lamp.flashing";
/// Chave da parada de emergência: um cogumelo, com outro símbolo.
pub const EMERGENCY: &str = "button.emergency.nc";
/// Chave do fim de curso de alavanca.
pub const LEVER: &str = "switch.limit.lever.no";
/// Chave do seletor de duas posições: um interruptor, com as marcas `0` e `I`.
pub const SELECTOR_TWO: &str = "switch.selector.2";
/// Chave da barreira fotoelétrica em um componente.
pub const BARRIER: &str = "detector.photo.barrier.no";
/// Começo das chaves dos blocos retificadores.
pub const RECTIFIER_BLOCK: &str = "power.rectifier.";

static DEFINITIONS: [Definition; 209] = [
    Definition {
        key: "source.dc2",
        role: ElectricalRole::Source { positive: "+", negative: "-", row: false },
    },
    Definition {
        key: "contact.aux.no",
        role: ElectricalRole::Contact { pins: P1, paths: NO1, timing: Timing::Instant },
    },
    Definition {
        key: "contact.aux.nc",
        role: ElectricalRole::Contact { pins: P1, paths: NC1, timing: Timing::Instant },
    },
    Definition {
        key: "button.momentary.no",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Push },
    },
    Definition {
        key: "button.momentary.nc",
        role: ElectricalRole::Button { pins: P1, paths: NC1, actuator: Push },
    },
    Definition { key: "coil.relay", role: ElectricalRole::Coil { poles: ["A1", "A2"] } },
    Definition {
        key: "coil.latching",
        role: ElectricalRole::Latch { pins: LATCH_PINS, set: ["A1", "A2"], reset: ["B1", "B2"] },
    },
    Definition {
        key: "signal.pulse_counter",
        role: ElectricalRole::Counter {
            pins: COUNTER_PINS,
            count: ["A1", "A2"],
            clear: ["R1", "R2"],
        },
    },
    Definition { key: "lamp.pilot", role: ElectricalRole::Lamp { poles: ["X1", "X2"] } },
    Definition { key: "power.resistor.i", role: ElectricalRole::Resistor { poles: ["1", "2"] } },
    Definition {
        key: BATTERY,
        role: ElectricalRole::Source { positive: "+", negative: "-", row: false },
    },
    Definition {
        key: "source.dc.plus",
        role: ElectricalRole::Pole { terminal: "+", polarity: Polarity::Positive },
    },
    Definition {
        key: "source.dc.minus",
        role: ElectricalRole::Pole { terminal: "-", polarity: Polarity::Negative },
    },
    Definition {
        key: "switch.maintained.no",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Rotary },
    },
    Definition {
        key: "switch.maintained.nc",
        role: ElectricalRole::Button { pins: P1, paths: NC1, actuator: Rotary },
    },
    Definition {
        key: "button.mushroom.no",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Mushroom },
    },
    Definition {
        key: "button.mushroom.nc",
        role: ElectricalRole::Button { pins: P1, paths: NC1, actuator: Mushroom },
    },
    Definition {
        key: "protection.fuse.i",
        role: ElectricalRole::Button { pins: P1, paths: NC1, actuator: Actuator::Fuse },
    },
    Definition {
        key: "switch.disconnector.i",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Disconnector },
    },
    Definition {
        key: "protection.fuse_disconnector.i",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: FuseDisconnector },
    },
    Definition {
        key: "protection.mcb.i",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Breaker },
    },
    Definition {
        key: "protection.motor_breaker.i",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Breaker },
    },
    Definition {
        key: "switch.manual.i",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Manual },
    },
    Definition {
        key: "switch.limit.no",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Limit },
    },
    Definition {
        key: "switch.limit.nc",
        role: ElectricalRole::Button { pins: P1, paths: NC1, actuator: Limit },
    },
    Definition {
        key: "detector.thermostat.no",
        role: ElectricalRole::Button {
            pins: P1,
            paths: NO1,
            actuator: Detector(Detects::Temperature),
        },
    },
    Definition {
        key: "detector.thermostat.nc",
        role: ElectricalRole::Button {
            pins: P1,
            paths: NC1,
            actuator: Detector(Detects::Temperature),
        },
    },
    Definition {
        key: "detector.vacuum.no",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Detector(Detects::Vacuum) },
    },
    Definition {
        key: "detector.vacuum.nc",
        role: ElectricalRole::Button { pins: P1, paths: NC1, actuator: Detector(Detects::Vacuum) },
    },
    Definition {
        key: "detector.pressure.no",
        role: ElectricalRole::Button {
            pins: P1,
            paths: NO1,
            actuator: Detector(Detects::Pressure),
        },
    },
    Definition {
        key: "detector.pressure.nc",
        role: ElectricalRole::Button {
            pins: P1,
            paths: NC1,
            actuator: Detector(Detects::Pressure),
        },
    },
    Definition {
        key: "detector.magnetic.2w.no",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Detector(Detects::Magnet) },
    },
    Definition {
        key: "detector.magnetic.2w.nc",
        role: ElectricalRole::Button { pins: P1, paths: NC1, actuator: Detector(Detects::Magnet) },
    },
    Definition {
        key: "detector.capacitive.2w.no",
        role: ElectricalRole::Button {
            pins: P1,
            paths: NO1,
            actuator: Detector(Detects::Material),
        },
    },
    Definition {
        key: "detector.capacitive.2w.nc",
        role: ElectricalRole::Button {
            pins: P1,
            paths: NC1,
            actuator: Detector(Detects::Material),
        },
    },
    Definition {
        key: "detector.inductive.2w.no",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Detector(Detects::Metal) },
    },
    Definition {
        key: "detector.inductive.2w.nc",
        role: ElectricalRole::Button { pins: P1, paths: NC1, actuator: Detector(Detects::Metal) },
    },
    Definition {
        key: "detector.photo.2w.no",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Detector(Detects::Beam) },
    },
    Definition {
        key: "detector.photo.2w.nc",
        role: ElectricalRole::Button { pins: P1, paths: NC1, actuator: Detector(Detects::Beam) },
    },
    Definition {
        key: "detector.photo.emitter",
        role: ElectricalRole::Emitter { poles: ["BN", "BU"] },
    },
    Definition { key: SIREN, role: ElectricalRole::Sounder { poles: ["X1", "X2"] } },
    Definition { key: "signal.buzzer", role: ElectricalRole::Sounder { poles: ["X1", "X2"] } },
    Definition {
        key: "protection.fuse.ii",
        role: ElectricalRole::Button { pins: P2, paths: NC2, actuator: Actuator::Fuse },
    },
    Definition {
        key: "protection.fuse.iii",
        role: ElectricalRole::Button { pins: P3, paths: NC3, actuator: Actuator::Fuse },
    },
    Definition {
        key: "protection.fuse.in",
        role: ElectricalRole::Button { pins: PN, paths: NCN, actuator: Actuator::Fuse },
    },
    Definition {
        key: "protection.fuse.iiin",
        role: ElectricalRole::Button { pins: P3N, paths: NC3N, actuator: Actuator::Fuse },
    },
    Definition {
        key: "switch.disconnector.ii",
        role: ElectricalRole::Button { pins: P2, paths: NO2, actuator: Disconnector },
    },
    Definition {
        key: "switch.disconnector.iii",
        role: ElectricalRole::Button { pins: P3, paths: NO3, actuator: Disconnector },
    },
    Definition {
        key: "switch.disconnector.in",
        role: ElectricalRole::Button { pins: PN, paths: NON, actuator: Disconnector },
    },
    Definition {
        key: "switch.disconnector.iiin",
        role: ElectricalRole::Button { pins: P3N, paths: NO3N, actuator: Disconnector },
    },
    Definition {
        key: "protection.fuse_disconnector.ii",
        role: ElectricalRole::Button { pins: P2, paths: NO2, actuator: FuseDisconnector },
    },
    Definition {
        key: "protection.fuse_disconnector.iii",
        role: ElectricalRole::Button { pins: P3, paths: NO3, actuator: FuseDisconnector },
    },
    Definition {
        key: "protection.fuse_disconnector.in",
        role: ElectricalRole::Button { pins: PN, paths: NON, actuator: FuseDisconnector },
    },
    Definition {
        key: "protection.fuse_disconnector.iiin",
        role: ElectricalRole::Button { pins: P3N, paths: NO3N, actuator: FuseDisconnector },
    },
    Definition {
        key: "protection.mcb.ii",
        role: ElectricalRole::Button { pins: P2, paths: NO2, actuator: Breaker },
    },
    Definition {
        key: "protection.mcb.iii",
        role: ElectricalRole::Button { pins: P3, paths: NO3, actuator: Breaker },
    },
    Definition {
        key: "protection.mcb.in",
        role: ElectricalRole::Button { pins: PN, paths: NON, actuator: Breaker },
    },
    Definition {
        key: "protection.mcb.iiin",
        role: ElectricalRole::Button { pins: P3N, paths: NO3N, actuator: Breaker },
    },
    Definition {
        key: "protection.motor_breaker.ii",
        role: ElectricalRole::Button { pins: P2, paths: NO2, actuator: Breaker },
    },
    Definition {
        key: "protection.motor_breaker.iii",
        role: ElectricalRole::Button { pins: P3, paths: NO3, actuator: Breaker },
    },
    Definition {
        key: "protection.motor_breaker.in",
        role: ElectricalRole::Button { pins: PN, paths: NON, actuator: Breaker },
    },
    Definition {
        key: "protection.motor_breaker.iiin",
        role: ElectricalRole::Button { pins: P3N, paths: NO3N, actuator: Breaker },
    },
    Definition {
        key: "protection.rcd.in",
        role: ElectricalRole::Button { pins: PN, paths: NON, actuator: Residual },
    },
    Definition {
        key: "protection.rcd.iiin",
        role: ElectricalRole::Button { pins: P3N, paths: NO3N, actuator: Residual },
    },
    Definition {
        key: "switch.manual.ii",
        role: ElectricalRole::Button { pins: P2, paths: NO2, actuator: Manual },
    },
    Definition {
        key: "switch.manual.iii",
        role: ElectricalRole::Button { pins: P3, paths: NO3, actuator: Manual },
    },
    Definition {
        key: "switch.manual.iiii",
        role: ElectricalRole::Button { pins: P4, paths: NO4, actuator: Manual },
    },
    Definition {
        key: "contactor.i",
        role: ElectricalRole::Contact { pins: P1, paths: NO1, timing: Timing::Instant },
    },
    Definition {
        key: "contactor.ii",
        role: ElectricalRole::Contact { pins: P2, paths: NO2, timing: Timing::Instant },
    },
    Definition {
        key: "contactor.iii",
        role: ElectricalRole::Contact { pins: P3, paths: NO3, timing: Timing::Instant },
    },
    Definition {
        key: "contactor.iiii",
        role: ElectricalRole::Contact { pins: P4, paths: NO4, timing: Timing::Instant },
    },
    Definition {
        key: "contact.aux.no_nc",
        role: ElectricalRole::Contact { pins: PAIR_NO_NC, paths: NO_NC, timing: Timing::Instant },
    },
    Definition {
        key: "contact.aux.co",
        role: ElectricalRole::Contact { pins: PAIR_CO, paths: CO, timing: Timing::Instant },
    },
    Definition {
        key: "contact.timed_on.no",
        role: ElectricalRole::Contact { pins: P1, paths: NO1, timing: Timing::OnEnergize },
    },
    Definition {
        key: "contact.timed_on.nc",
        role: ElectricalRole::Contact { pins: P1, paths: NC1, timing: Timing::OnEnergize },
    },
    Definition {
        key: "contact.timed_on.no_nc",
        role: ElectricalRole::Contact {
            pins: PAIR_NO_NC,
            paths: NO_NC,
            timing: Timing::OnEnergize,
        },
    },
    Definition {
        key: "contact.timed_on.co",
        role: ElectricalRole::Contact { pins: PAIR_CO, paths: CO, timing: Timing::OnEnergize },
    },
    Definition {
        key: "contact.timed_off.no",
        role: ElectricalRole::Contact { pins: P1, paths: NO1, timing: Timing::OnDeenergize },
    },
    Definition {
        key: "contact.timed_off.nc",
        role: ElectricalRole::Contact { pins: P1, paths: NC1, timing: Timing::OnDeenergize },
    },
    Definition {
        key: "contact.timed_off.no_nc",
        role: ElectricalRole::Contact {
            pins: PAIR_NO_NC,
            paths: NO_NC,
            timing: Timing::OnDeenergize,
        },
    },
    Definition {
        key: "contact.timed_off.co",
        role: ElectricalRole::Contact { pins: PAIR_CO, paths: CO, timing: Timing::OnDeenergize },
    },
    Definition {
        key: "contact.timed_on_off.no",
        role: ElectricalRole::Contact { pins: P1, paths: NO1, timing: Timing::OnBoth },
    },
    Definition {
        key: "contact.timed_on_off.nc",
        role: ElectricalRole::Contact { pins: P1, paths: NC1, timing: Timing::OnBoth },
    },
    Definition {
        key: "contact.timed_on_off.no_nc",
        role: ElectricalRole::Contact { pins: PAIR_NO_NC, paths: NO_NC, timing: Timing::OnBoth },
    },
    Definition {
        key: "contact.timed_on_off.co",
        role: ElectricalRole::Contact { pins: PAIR_CO, paths: CO, timing: Timing::OnBoth },
    },
    Definition {
        key: "button.momentary.no_nc",
        role: ElectricalRole::Button { pins: PAIR_NO_NC, paths: NO_NC, actuator: Push },
    },
    Definition {
        key: "button.momentary.co",
        role: ElectricalRole::Button { pins: PAIR_CO, paths: CO, actuator: Push },
    },
    Definition {
        key: "button.mushroom.no_nc",
        role: ElectricalRole::Button { pins: PAIR_NO_NC, paths: NO_NC, actuator: Mushroom },
    },
    Definition {
        key: "button.mushroom.co",
        role: ElectricalRole::Button { pins: PAIR_CO, paths: CO, actuator: Mushroom },
    },
    Definition {
        key: "switch.maintained.no_nc",
        role: ElectricalRole::Button { pins: PAIR_NO_NC, paths: NO_NC, actuator: Rotary },
    },
    Definition {
        key: "switch.maintained.co",
        role: ElectricalRole::Button { pins: PAIR_CO, paths: CO, actuator: Rotary },
    },
    Definition {
        key: "switch.limit.no_nc",
        role: ElectricalRole::Button { pins: PAIR_NO_NC, paths: NO_NC, actuator: Limit },
    },
    Definition {
        key: "switch.limit.co",
        role: ElectricalRole::Button { pins: PAIR_CO, paths: CO, actuator: Limit },
    },
    Definition {
        key: "detector.magnetic.npn.no",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_NPN_NO,
            actuator: Detector(Detects::Magnet),
        },
    },
    Definition {
        key: "detector.magnetic.npn.nc",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_NPN_NC,
            actuator: Detector(Detects::Magnet),
        },
    },
    Definition {
        key: "detector.magnetic.npn.no_nc",
        role: ElectricalRole::Button {
            pins: SENSOR_DUAL,
            paths: SENSOR_NPN_DUAL,
            actuator: Detector(Detects::Magnet),
        },
    },
    Definition {
        key: "detector.magnetic.pnp.no",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_PNP_NO,
            actuator: Detector(Detects::Magnet),
        },
    },
    Definition {
        key: "detector.magnetic.pnp.nc",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_PNP_NC,
            actuator: Detector(Detects::Magnet),
        },
    },
    Definition {
        key: "detector.magnetic.pnp.no_nc",
        role: ElectricalRole::Button {
            pins: SENSOR_DUAL,
            paths: SENSOR_PNP_DUAL,
            actuator: Detector(Detects::Magnet),
        },
    },
    Definition {
        key: "detector.capacitive.npn.no",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_NPN_NO,
            actuator: Detector(Detects::Material),
        },
    },
    Definition {
        key: "detector.capacitive.npn.nc",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_NPN_NC,
            actuator: Detector(Detects::Material),
        },
    },
    Definition {
        key: "detector.capacitive.npn.no_nc",
        role: ElectricalRole::Button {
            pins: SENSOR_DUAL,
            paths: SENSOR_NPN_DUAL,
            actuator: Detector(Detects::Material),
        },
    },
    Definition {
        key: "detector.capacitive.pnp.no",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_PNP_NO,
            actuator: Detector(Detects::Material),
        },
    },
    Definition {
        key: "detector.capacitive.pnp.nc",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_PNP_NC,
            actuator: Detector(Detects::Material),
        },
    },
    Definition {
        key: "detector.capacitive.pnp.no_nc",
        role: ElectricalRole::Button {
            pins: SENSOR_DUAL,
            paths: SENSOR_PNP_DUAL,
            actuator: Detector(Detects::Material),
        },
    },
    Definition {
        key: "detector.inductive.npn.no",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_NPN_NO,
            actuator: Detector(Detects::Metal),
        },
    },
    Definition {
        key: "detector.inductive.npn.nc",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_NPN_NC,
            actuator: Detector(Detects::Metal),
        },
    },
    Definition {
        key: "detector.inductive.npn.no_nc",
        role: ElectricalRole::Button {
            pins: SENSOR_DUAL,
            paths: SENSOR_NPN_DUAL,
            actuator: Detector(Detects::Metal),
        },
    },
    Definition {
        key: "detector.inductive.pnp.no",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_PNP_NO,
            actuator: Detector(Detects::Metal),
        },
    },
    Definition {
        key: "detector.inductive.pnp.nc",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_PNP_NC,
            actuator: Detector(Detects::Metal),
        },
    },
    Definition {
        key: "detector.inductive.pnp.no_nc",
        role: ElectricalRole::Button {
            pins: SENSOR_DUAL,
            paths: SENSOR_PNP_DUAL,
            actuator: Detector(Detects::Metal),
        },
    },
    Definition {
        key: "detector.photo.npn.no",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_NPN_NO,
            actuator: Detector(Detects::Beam),
        },
    },
    Definition {
        key: "detector.photo.npn.nc",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_NPN_NC,
            actuator: Detector(Detects::Beam),
        },
    },
    Definition {
        key: "detector.photo.npn.no_nc",
        role: ElectricalRole::Button {
            pins: SENSOR_DUAL,
            paths: SENSOR_NPN_DUAL,
            actuator: Detector(Detects::Beam),
        },
    },
    Definition {
        key: "detector.photo.pnp.no",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_PNP_NO,
            actuator: Detector(Detects::Beam),
        },
    },
    Definition {
        key: "detector.photo.pnp.nc",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_PNP_NC,
            actuator: Detector(Detects::Beam),
        },
    },
    Definition {
        key: "detector.photo.pnp.no_nc",
        role: ElectricalRole::Button {
            pins: SENSOR_DUAL,
            paths: SENSOR_PNP_DUAL,
            actuator: Detector(Detects::Beam),
        },
    },
    Definition {
        key: "terminal_block.round.2",
        role: ElectricalRole::Block { pins: ROUND_2, round: true, size: 5 },
    },
    Definition {
        key: "terminal_block.round.3",
        role: ElectricalRole::Block { pins: ROUND_3, round: true, size: 5 },
    },
    Definition {
        key: "terminal_block.round.4",
        role: ElectricalRole::Block { pins: ROUND_4, round: true, size: 5 },
    },
    Definition {
        key: "terminal_block.square.small",
        role: ElectricalRole::Block { pins: P1, round: false, size: 4 },
    },
    Definition {
        key: "terminal_block.square.medium",
        role: ElectricalRole::Block { pins: P1, round: false, size: 6 },
    },
    Definition {
        key: "terminal_block.square.large",
        role: ElectricalRole::Block { pins: P1, round: false, size: 8 },
    },
    Definition {
        key: "protection.overload",
        role: ElectricalRole::Button {
            pins: OVERLOAD_PINS,
            paths: OVERLOAD_PATHS,
            actuator: Actuator::Overload,
        },
    },
    mains!("source.ac.l", ("L", 0)),
    mains!("source.ac.n", ("N", 0)),
    mains!("source.ac.pe", ("PE", 0)),
    mains!("source.ac.ln", ("L", -1), ("N", 1)),
    mains!("source.ac.lnpe", ("L", -2), ("N", 0), ("PE", 2)),
    mains!("source.ac.3l", ("L1", -2), ("L2", 0), ("L3", 2)),
    mains!("source.ac.3lpe", ("L1", -3), ("L2", -1), ("L3", 1), ("PE", 3)),
    mains!("source.ac.3ln", ("L1", -3), ("L2", -1), ("L3", 1), ("N", 3)),
    mains!("source.ac.3lnpe", ("L1", -2), ("L2", -1), ("L3", 0), ("N", 1), ("PE", 2)),
    Definition {
        key: "supply.socket",
        role: ElectricalRole::Through {
            pins: &[column!("L", -2, 2), column!("N", 0, 2), column!("PE", 2, 2)],
            pairs: &[],
            symbol: ThroughSymbol::Socket,
        },
    },
    Definition {
        key: "protection.spd.in",
        role: ElectricalRole::Button {
            pins: SPD_IN,
            paths: SPD_IN_PATHS,
            actuator: Actuator::Surge,
        },
    },
    Definition {
        key: "protection.spd.iiin",
        role: ElectricalRole::Button {
            pins: SPD_IIIN,
            paths: SPD_IIIN_PATHS,
            actuator: Actuator::Surge,
        },
    },
    Definition {
        key: "motor.ac.1ph",
        role: ElectricalRole::Motor { pins: MOTOR_1PH, kind: MotorKind::Single },
    },
    Definition {
        key: "motor.ac.3ph",
        role: ElectricalRole::Motor { pins: MOTOR_3PH, kind: MotorKind::Three },
    },
    Definition {
        key: "motor.ac.3ph.star_delta",
        role: ElectricalRole::Motor { pins: MOTOR_STAR_DELTA, kind: MotorKind::StarDelta },
    },
    Definition {
        key: "motor.ac.3ph.as_1ph",
        role: ElectricalRole::Motor { pins: MOTOR_3PH, kind: MotorKind::ThreeAsSingle },
    },
    Definition {
        key: "motor.ac.dahlander",
        role: ElectricalRole::Motor { pins: MOTOR_TWO_WINDINGS, kind: MotorKind::Dahlander },
    },
    Definition {
        key: "motor.ac.two_speed",
        role: ElectricalRole::Motor { pins: MOTOR_TWO_WINDINGS, kind: MotorKind::TwoSpeed },
    },
    Definition {
        key: "motor.ac.wound_rotor",
        role: ElectricalRole::Motor { pins: MOTOR_WOUND_ROTOR, kind: MotorKind::WoundRotor },
    },
    Definition {
        key: "motor.stepper.bipolar",
        role: ElectricalRole::Motor { pins: STEPPER_BIPOLAR, kind: MotorKind::StepperBipolar },
    },
    Definition {
        key: "motor.stepper.unipolar",
        role: ElectricalRole::Motor { pins: STEPPER_UNIPOLAR, kind: MotorKind::StepperUnipolar },
    },
    Definition {
        key: "motor.dc.pm",
        role: ElectricalRole::Motor { pins: MOTOR_DC_PM, kind: MotorKind::DirectPermanent },
    },
    Definition {
        key: "motor.dc.separate",
        role: ElectricalRole::Motor { pins: MOTOR_DC_SEPARATE, kind: MotorKind::DirectSeparate },
    },
    Definition { key: "motor.brake", role: ElectricalRole::Brake { poles: ["B1", "B2"] } },
    Definition {
        key: "supply.transformer",
        role: ElectricalRole::Transformer { pins: TRANSFORMER },
    },
    Definition {
        key: "power.autotransformer.iii",
        role: ElectricalRole::Through {
            pins: AUTOTRANSFORMER,
            pairs: &[["L1", "T1"], ["L2", "T2"], ["L3", "T3"]],
            symbol: ThroughSymbol::Autotransformer,
        },
    },
    Definition {
        key: "power.resistor.iii",
        role: ElectricalRole::ResistorBank {
            pins: RESISTORS_III,
            elements: &[["U1", "U2"], ["V1", "V2"], ["W1", "W2"]],
        },
    },
    Definition { key: "power.diode", role: ElectricalRole::Diode { anode: "A", cathode: "K" } },
    converter!(RECTIFIER, RECTIFIER_II, TWO_LINES, Output::Direct(["+", "-"]), false),
    converter!("supply.psu.1ph", RECTIFIER_II, TWO_LINES, Output::Direct(["+", "-"]), false),
    converter!("supply.psu.3ph", RECTIFIER_III, THREE_LINES, Output::Direct(["+", "-"]), false),
    Definition { key: "coil.solenoid", role: ElectricalRole::Solenoid { poles: ["A1", "A2"] } },
    Definition {
        key: "power.soft_starter",
        role: ElectricalRole::Starter { pins: STARTER, paths: STARTER_PATHS, run: ["A1", "A2"] },
    },
    converter!("power.drive.ac.ii", DRIVE_AC_II, TWO_LINES, Output::Three(["U", "V", "W"]), true),
    converter!(
        "power.drive.ac.iii",
        DRIVE_AC_III,
        THREE_LINES,
        Output::Three(["U", "V", "W"]),
        true
    ),
    converter!("power.drive.dc.ii", DRIVE_DC_II, TWO_LINES, Output::Direct(["A1", "A2"]), true),
    converter!("power.drive.dc.iii", DRIVE_DC_III, THREE_LINES, Output::Direct(["A1", "A2"]), true),
    through_size!("cable.multicore.2", Cable, 2),
    through_size!("cable.multicore.3", Cable, 3),
    through_size!("cable.multicore.4", Cable, 4),
    through_size!("cable.multicore.5", Cable, 5),
    through_size!("cable.multicore.entry.2", CableEntry, 2),
    through_size!("cable.multicore.entry.3", CableEntry, 3),
    through_size!("cable.multicore.entry.4", CableEntry, 4),
    through_size!("cable.multicore.entry.5", CableEntry, 5),
    through_size!("connector.in.2", ConnectorIn, 2),
    through_size!("connector.in.3", ConnectorIn, 3),
    through_size!("connector.in.4", ConnectorIn, 4),
    through_size!("connector.in.5", ConnectorIn, 5),
    through_size!("connector.out.2", ConnectorOut, 2),
    through_size!("connector.out.3", ConnectorOut, 3),
    through_size!("connector.out.4", ConnectorOut, 4),
    through_size!("connector.out.5", ConnectorOut, 5),
    Definition {
        key: "source.dc.pair",
        role: ElectricalRole::Source { positive: "+", negative: "-", row: true },
    },
    Definition { key: "source.ac.earth", role: ElectricalRole::Mains { pins: EARTH_PIN } },
    Definition {
        key: "supply.transformer.iii",
        role: ElectricalRole::Transformer { pins: TRANSFORMER_III },
    },
    Definition {
        key: EMERGENCY,
        role: ElectricalRole::Button { pins: P1, paths: NC1, actuator: Mushroom },
    },
    Definition {
        key: SELECTOR_TWO,
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Rotary },
    },
    Definition {
        key: "switch.selector.3",
        role: ElectricalRole::Button {
            pins: SELECTOR_3,
            paths: SELECTOR_3_PATHS,
            actuator: Selector,
        },
    },
    Definition {
        key: LEVER,
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Limit },
    },
    Definition { key: "coil.impulse", role: ElectricalRole::Impulse { poles: ["A1", "A2"] } },
    Definition {
        key: "relay.complete",
        role: ElectricalRole::Relay { pins: RELAY_PINS, paths: RELAY_PATHS, coil: ["A1", "A2"] },
    },
    Definition { key: "lamp.indicator", role: ElectricalRole::Lamp { poles: ["X1", "X2"] } },
    Definition { key: FLASHING, role: ElectricalRole::Lamp { poles: ["X1", "X2"] } },
    Definition { key: BELL, role: ElectricalRole::Sounder { poles: ["X1", "X2"] } },
    Definition { key: HORN, role: ElectricalRole::Sounder { poles: ["X1", "X2"] } },
    converter!("power.rectifier.2x2", RECTIFIER_II, TWO_LINES, Output::Direct(["+", "-"]), false),
    converter!(
        "power.rectifier.2x3",
        RECTIFIER_II_III,
        TWO_LINES,
        Output::Three(["U", "V", "W"]),
        false
    ),
    converter!(
        "power.rectifier.3x2",
        RECTIFIER_III,
        THREE_LINES,
        Output::Direct(["+", "-"]),
        false
    ),
    converter!(
        "power.rectifier.3x3",
        RECTIFIER_III_III,
        THREE_LINES,
        Output::Three(["U", "V", "W"]),
        false
    ),
    Definition {
        key: "power.controller.ac",
        role: ElectricalRole::Through {
            pins: &[],
            pairs: &[],
            symbol: ThroughSymbol::ControllerAc,
        },
    },
    Definition {
        key: "power.controller.dc",
        role: ElectricalRole::Through {
            pins: &[],
            pairs: &[],
            symbol: ThroughSymbol::ControllerDc,
        },
    },
    Definition {
        key: "detector.reflex.2w.no",
        role: ElectricalRole::Button { pins: P1, paths: NO1, actuator: Detector(Detects::Reflex) },
    },
    Definition {
        key: "detector.reflex.2w.nc",
        role: ElectricalRole::Button { pins: P1, paths: NC1, actuator: Detector(Detects::Reflex) },
    },
    Definition {
        key: "detector.reflex.npn.no",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_NPN_NO,
            actuator: Detector(Detects::Reflex),
        },
    },
    Definition {
        key: "detector.reflex.npn.nc",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_NPN_NC,
            actuator: Detector(Detects::Reflex),
        },
    },
    Definition {
        key: "detector.reflex.pnp.no",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_PNP_NO,
            actuator: Detector(Detects::Reflex),
        },
    },
    Definition {
        key: "detector.reflex.pnp.nc",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_PNP_NC,
            actuator: Detector(Detects::Reflex),
        },
    },
    Definition {
        key: "detector.proximity.2w.no",
        role: ElectricalRole::Button {
            pins: P1,
            paths: NO1,
            actuator: Detector(Detects::Proximity),
        },
    },
    Definition {
        key: "detector.proximity.2w.nc",
        role: ElectricalRole::Button {
            pins: P1,
            paths: NC1,
            actuator: Detector(Detects::Proximity),
        },
    },
    Definition {
        key: "detector.proximity.npn.no",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_NPN_NO,
            actuator: Detector(Detects::Proximity),
        },
    },
    Definition {
        key: "detector.proximity.npn.nc",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_NPN_NC,
            actuator: Detector(Detects::Proximity),
        },
    },
    Definition {
        key: "detector.proximity.pnp.no",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_PNP_NO,
            actuator: Detector(Detects::Proximity),
        },
    },
    Definition {
        key: "detector.proximity.pnp.nc",
        role: ElectricalRole::Button {
            pins: SENSOR_3W,
            paths: SENSOR_PNP_NC,
            actuator: Detector(Detects::Proximity),
        },
    },
    Definition {
        key: BARRIER,
        role: ElectricalRole::Button {
            pins: BARRIER_PINS,
            paths: RELAY_BARRIER,
            actuator: Detector(Detects::Beam),
        },
    },
];

/// Nome e posição no desenho de cada terminal, em unidades de grade. Vazio se o tipo não existir.
///
/// A posição pode passar um pouco dos limites de [`argio_domain::Point`] se o componente estiver na
/// borda.
pub fn terminals(component: &Component) -> impl Iterator<Item = (&'static str, (i32, i32))> {
    let role = find(&component.kind).map(|definition| definition.role);
    role.into_iter().flat_map(|role| role.pins()).map(|pin| {
        let (x, y) = component.rotation.apply(pin.at);
        (pin.name, (component.at.x() + x, component.at.y() + y))
    })
}

/// Meia largura do corpo: a dos terminais de cima e de baixo. Um terminal ao lado fica fora do
/// corpo, para que o fio chegue a ele.
fn half_width(role: ElectricalRole) -> i32 {
    role.pins().filter(|pin| pin.at.1.abs() >= 2).map(|pin| pin.at.0.abs()).fold(1, i32::max)
}

/// Metade da largura e da altura do retângulo que o símbolo ocupa, com o componente girado. O
/// retângulo tem 3 de altura e é tão largo quanto o desenho precisa.
#[must_use]
pub fn reach(component: &Component) -> (i32, i32) {
    let half = find(&component.kind).map_or(1, |definition| half_width(definition.role));
    let (x, y) = component.rotation.apply((half, 1));
    (x.abs(), y.abs())
}

/// Os pontos da grade que o símbolo ocupa, sem os terminais.
pub fn body(component: &Component) -> impl Iterator<Item = (i32, i32)> + use<> {
    let half = find(&component.kind).map_or(1, |definition| half_width(definition.role));
    let (rotation, at) = (component.rotation, (component.at.x(), component.at.y()));
    (-1..=1).flat_map(move |dy| {
        (-half..=half).map(move |dx| {
            let (x, y) = rotation.apply((dx, dy));
            (at.0 + x, at.1 + y)
        })
    })
}

/// Todos os tipos, na ordem de apresentação.
#[must_use]
pub fn definitions() -> &'static [Definition] {
    &DEFINITIONS
}

/// Procura um tipo pela chave.
#[must_use]
pub fn find(key: &TypeKey) -> Option<&'static Definition> {
    DEFINITIONS.iter().find(|d| d.key == key.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_type_should_have_distinct_keys_terminals_and_places() {
        let mut keys = BTreeSet::new();
        for definition in definitions() {
            assert!(keys.insert(definition.key), "{}: chave repetida", definition.key);
            let pins: Vec<_> = definition.role.pins().collect();
            let names: BTreeSet<_> = pins.iter().map(|pin| pin.name).collect();
            let places: BTreeSet<_> = pins.iter().map(|pin| pin.at).collect();
            assert_eq!(names.len(), pins.len(), "{}: terminal repetido", definition.key);
            assert_eq!(places.len(), pins.len(), "{}: terminais no mesmo lugar", definition.key);
            let on_grid = pins.iter().all(|pin| pin.at.0.abs() <= 3 && pin.at.1.abs() <= 2);
            assert!(on_grid, "{}: terminal fora da área esperada", definition.key);
        }
    }

    #[test]
    fn paths_should_join_terminals_of_the_same_type() {
        for definition in definitions() {
            let names: BTreeSet<_> = definition.role.terminals().collect();
            let paths = definition.role.paths();
            for path in paths {
                for end in path.ends {
                    assert!(names.contains(end), "{}: {end} não existe", definition.key);
                }
                assert_ne!(path.ends[0], path.ends[1], "{}", definition.key);
            }
            let switching = matches!(
                definition.role,
                ElectricalRole::Contact { .. }
                    | ElectricalRole::Button { .. }
                    | ElectricalRole::Starter { .. }
                    | ElectricalRole::Relay { .. }
            );
            assert_eq!(!paths.is_empty(), switching, "{}", definition.key);
        }
    }

    #[test]
    fn permanent_connections_should_use_each_terminal_once() {
        for definition in definitions() {
            let pairs = definition.role.internal_connections();
            if matches!(
                definition.role,
                ElectricalRole::Through { symbol: ThroughSymbol::Socket, .. }
            ) {
                // A tomada só repassa cada condutor: nenhum terminal liga a outro.
                assert!(pairs.is_empty(), "{}", definition.key);
            } else if matches!(definition.role, ElectricalRole::Through { .. }) {
                let names: BTreeSet<_> = definition
                    .role
                    .terminals()
                    .filter(|name| !definition.role.is_optional(name))
                    .collect();
                let connected: BTreeSet<_> = pairs.iter().flatten().copied().collect();
                assert_eq!(names, connected, "{}", definition.key);
                assert_eq!(connected.len(), 2 * pairs.len(), "{}", definition.key);
            } else {
                assert!(pairs.is_empty(), "{}", definition.key);
            }
        }
    }

    /// O corpo não cobre nenhum terminal, para que o fio chegue a todos.
    #[test]
    fn body_should_leave_every_terminal_free() {
        for definition in definitions() {
            let component = Component {
                kind: definition.key.into(),
                label: "X".try_into().unwrap(),
                at: argio_domain::Point::default(),
                rotation: argio_domain::Rotation::R0,
                coil: None,
                color: None,
                delays: None,
                display: Default::default(),
                numbers: std::collections::BTreeMap::new(),
            };
            let body: BTreeSet<_> = body(&component).collect();
            for (name, at) in terminals(&component) {
                assert!(!body.contains(&at), "{}.{name} dentro do corpo", definition.key);
            }
        }
    }
}
