//! O que muda a aparência de um símbolo: o estado na simulação, o modo de desenho e as cores.

use argio_app::model::{Component, ContactState, find};
use argio_app::{Motion, Spin};
use eframe::egui::Color32;

/// Como um símbolo aparece durante a simulação. Cada estado muda a forma, além da cor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    /// Contato ou botão fechado.
    pub closed: bool,
    /// Bobina energizada ou lâmpada acesa.
    pub active: bool,
    /// Botão pressionado.
    pub pressed: bool,
    /// Botão que continua pressionado sozinho.
    pub locked: bool,
    /// Proteção disparada, ainda não rearmada. Não muda o desenho: o texto abaixo do rótulo diz.
    pub tripped: bool,
    /// Bobina biestável ligada, que segue ligada até o par de desligar ser energizado.
    pub latched: bool,
    /// Valor do contador de pulsos. Zero fora da simulação.
    pub count: u32,
    /// Como o motor está. Parado fora da simulação.
    pub motion: Motion,
    /// Quanto o anel de um motor girando já rodou, em graus, de 0 a 179. Só a tela o muda.
    pub turn: u16,
    /// Os elementos de um banco de resistores que conduzem, um bit por elemento.
    pub parts: u8,
}

impl State {
    /// O estado de repouso, mostrado durante a edição.
    pub fn rest(component: &Component) -> Self {
        let rest = find(&component.kind).and_then(|definition| definition.role.rest());
        let rest = rest.unwrap_or(ContactState::Open);
        let closed = rest == ContactState::Closed;
        Self {
            closed,
            active: false,
            pressed: false,
            locked: false,
            tripped: false,
            latched: false,
            count: 0,
            motion: Motion::STOPPED,
            turn: 0,
            parts: 0,
        }
    }

    /// Todas as combinações, para medir o espaço que um símbolo pode ocupar.
    pub(super) fn every() -> impl Iterator<Item = Self> {
        let turning = |spin| Motion { spin, ..Motion::STOPPED };
        let spins = [Spin::Stopped, Spin::Right, Spin::Left, Spin::On];
        (0..16u8).flat_map(move |bits| {
            spins.into_iter().flat_map(move |spin| {
                [0u16, 45, 90, 135].map(|turn| Self {
                    closed: bits & 1 != 0,
                    active: bits & 2 != 0,
                    pressed: bits & 4 != 0,
                    locked: bits & 8 != 0,
                    tripped: false,
                    latched: false,
                    count: 0,
                    motion: turning(spin),
                    turn,
                    parts: bits & 7,
                })
            })
        })
    }
}

/// Para que o símbolo é desenhado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderMode {
    /// Na edição: o repouso, com os terminais soltos marcados.
    Editor,
    /// Durante a simulação: contatos em movimento e cargas coloridas, sem marcar terminais.
    Simulation(State),
    /// Na lista de componentes e em documentos: só o repouso, sem cores de estado nem terminais.
    Technical,
}

impl RenderMode {
    /// O estado que o desenho mostra.
    pub fn state(self, component: &Component) -> State {
        match self {
            Self::Simulation(state) => state,
            Self::Editor | Self::Technical => State::rest(component),
        }
    }

    /// Se os terminais sem fio aparecem marcados.
    pub fn marks_terminals(self) -> bool {
        match self {
            Self::Editor => true,
            Self::Simulation(_) | Self::Technical => false,
        }
    }
}

/// Cores de um símbolo.
#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub line: Color32,
    /// Preenchimento de uma carga ligada.
    pub active: Color32,
    /// Se o tema é escuro, para escolher a cor de um componente colorido.
    pub dark: bool,
}
