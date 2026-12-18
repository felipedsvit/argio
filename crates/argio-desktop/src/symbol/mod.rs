//! Símbolos no padrão IEC 60617, desenhados na vertical e girados conforme o componente.
//!
//! Cada símbolo é uma função que recebe uma [`Pen`](pen::Pen). A caneta desenha na tela ou só mede,
//! e a área sensível de [`bounds`] vem dessa medida.

mod actuators;
mod bounds;
mod coils;
mod contacts;
mod detectors;
mod dimensions;
mod indicators;
mod loads;
mod metadata;
mod pen;
mod protection;
mod sources;
mod state;
#[cfg(test)]
mod tests;

pub use bounds::sensitive;
pub use metadata::{Standard, SymbolMetadata, ValidationStatus, metadata};
pub use state::{Ink, RenderMode, State};

use crate::view::{View, vec};
use actuators::{head, manual};
use argio_app::model::{Actuator, BATTERY, Component, Definition, ElectricalRole, SIREN, find};
use coils::coil;
use contacts::{contact, contact_tip, link_x};
use eframe::egui::{Color32, Painter};
use indicators::{buzzer, lamp, siren};
use loads::{emitter, resistor};
use pen::Pen;
use protection::{Mark, breaker, fuse, pole};
use sources::{battery, single_pole, source};

/// Desenha um componente.
pub fn draw(painter: &Painter, view: &View, component: &Component, mode: RenderMode, ink: Ink) {
    let Some(definition) = find(&component.kind) else { return };
    let at = vec((component.at.x(), component.at.y()));
    let pen = Pen::paint(painter, view, at, component.rotation, ink.line);
    shape(&pen, definition, mode.state(component), ink.active);
}

/// O desenho de um tipo, com a caneta dada.
fn shape(pen: &Pen<'_>, definition: &Definition, state: State, active: Color32) {
    match definition.role {
        ElectricalRole::Source { .. } if definition.key == BATTERY => battery(pen),
        ElectricalRole::Source { .. } => source(pen),
        ElectricalRole::Pole { polarity, .. } => single_pole(pen, polarity),
        ElectricalRole::Contact { rest, .. } => contact(pen, rest, state.closed),
        ElectricalRole::Button { rest, actuator, .. } => match actuator {
            Actuator::Push
            | Actuator::Rotary
            | Actuator::Mushroom
            | Actuator::Limit
            | Actuator::Detector(_) => {
                contact(pen, rest, state.closed);
                let link = link_x(contact_tip(rest, state.closed));
                head(pen, actuator, state.pressed || state.locked, link);
            }
            Actuator::Manual => manual(pen, state.closed),
            Actuator::Fuse => fuse(pen, state.closed),
            Actuator::Disconnector => pole(pen, Mark::Bar, state.closed),
            Actuator::FuseDisconnector => pole(pen, Mark::Body, state.closed),
            Actuator::Breaker => breaker(pen, state.closed),
        },
        ElectricalRole::Coil { .. } => coil(pen, state.active, active),
        ElectricalRole::Lamp { .. } => lamp(pen, state.active, active),
        ElectricalRole::Sounder { .. } if definition.key == SIREN => {
            siren(pen, state.active, active);
        }
        ElectricalRole::Sounder { .. } => buzzer(pen, state.active, active),
        ElectricalRole::Resistor { .. } => resistor(pen, state.active, active),
        ElectricalRole::Emitter { .. } => emitter(pen, state.active, active),
    }
}
