//! O que muda a aparência de um símbolo: o estado na simulação, o modo de desenho e as cores.

use argio_app::model::{Component, ContactState, ElectricalRole, find};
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
}

impl State {
    /// O estado de repouso, mostrado durante a edição.
    pub fn rest(component: &Component) -> Self {
        let rest = match find(&component.kind).map(|definition| definition.role) {
            Some(ElectricalRole::Contact { rest, .. } | ElectricalRole::Button { rest, .. }) => {
                rest
            }
            Some(
                ElectricalRole::Source { .. }
                | ElectricalRole::Pole { .. }
                | ElectricalRole::Coil { .. }
                | ElectricalRole::Lamp { .. }
                | ElectricalRole::Sounder { .. }
                | ElectricalRole::Resistor { .. }
                | ElectricalRole::Emitter { .. },
            )
            | None => ContactState::Open,
        };
        let closed = rest == ContactState::Closed;
        Self { closed, active: false, pressed: false, locked: false, tripped: false }
    }

    /// Todas as combinações, para medir o espaço que um símbolo pode ocupar.
    pub(super) fn every() -> impl Iterator<Item = Self> {
        (0..16u8).map(|bits| Self {
            closed: bits & 1 != 0,
            active: bits & 2 != 0,
            pressed: bits & 4 != 0,
            locked: bits & 8 != 0,
            tripped: false,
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
}
