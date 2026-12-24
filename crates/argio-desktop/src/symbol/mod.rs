//! Símbolos no padrão IEC 60617, desenhados na vertical e girados conforme o componente.
//!
//! Cada símbolo é uma função que recebe uma [`Pen`](pen::Pen). A caneta desenha na tela ou só mede,
//! e a área sensível de [`bounds`] vem dessa medida.

mod actuators;
mod blocks;
mod bounds;
mod coils;
mod contacts;
mod converters;
mod detectors;
mod dimensions;
mod indicators;
mod loads;
mod metadata;
mod motors;
mod pen;
mod protection;
mod sensors;
mod sources;
mod state;
#[cfg(test)]
mod tests;
mod transformers;

pub use bounds::sensitive;
pub use metadata::{Standard, SymbolMetadata, ValidationStatus, metadata};
pub use state::{Ink, RenderMode, State};

use crate::view::{View, vec};
use actuators::{head, manual};
use argio_app::model::{
    Actuator, BATTERY, Component, ContactState, Definition, ElectricalRole, RECTIFIER, SIREN,
    ThroughSymbol, find,
};
use blocks::{block, socket, through};
use coils::{coil, counter, latch};
use contacts::{common, contactor_mark, contacts};
use converters::{Face, converter, diode, solenoid};
use eframe::egui::{Color32, Painter};
use indicators::{buzzer, lamp, siren};
use loads::{brake, emitter, resistor};
use motors::motor;
use pen::Pen;
use protection::{Column, Mark, fuse, motor_breaker, overload, poles, residual, surge};
use sensors::{dual_sensor, is_boxed, sensor, two_wire};
use sources::{battery, mains, single_pole, source};
use transformers::{autotransformer, resistors, transformer};

/// Começo da chave dos polos de contator, que levam a marca da função no contato fixo.
const CONTACTOR: &str = "contactor.";

/// Começo da chave dos disjuntores-motores, que mostram os dois disparadores.
const MOTOR_BREAKER: &str = "protection.motor_breaker.";

/// O terminal de cima do polo de neutro.
const NEUTRAL_POLE: &str = "N1";

/// Desenha um componente.
pub fn draw(painter: &Painter, view: &View, component: &Component, mode: RenderMode, ink: Ink) {
    let Some(definition) = find(&component.kind) else { return };
    let at = vec((component.at.x(), component.at.y()));
    let pen = Pen::paint(painter, view, at, component.rotation, ink.line);
    let active = tinted(definition, component, ink);
    shape(&pen, definition, mode.state(component), active);
    if let Some(delays) = component.delays {
        coils::delays(&pen, delays.on_ms() > 0, delays.off_ms() > 0);
    }
}

/// O preenchimento de uma carga ligada: o do componente, se ele tem cor, ou o padrão.
fn tinted(definition: &Definition, component: &Component, ink: Ink) -> Color32 {
    let colors = definition.role.colors();
    let chosen = component.color.as_ref();
    let index = chosen.and_then(|color| colors.iter().position(|known| *known == color.as_str()));
    index.and_then(|index| crate::tint::lamp(index, ink.dark)).unwrap_or(ink.active)
}

/// O desenho de um tipo, com a caneta dada.
fn shape(pen: &Pen<'_>, definition: &Definition, state: State, active: Color32) {
    match definition.role {
        ElectricalRole::Source { .. } if definition.key == BATTERY => battery(pen),
        ElectricalRole::Source { .. } => source(pen),
        ElectricalRole::Pole { polarity, .. } => single_pole(pen, polarity),
        ElectricalRole::Contact { timing, .. } if is_common(definition.role) => {
            let to_first = columns(definition.role, state).first().is_some_and(|c| c.closed);
            let link = common(pen, to_first);
            contacts::delay(pen, timing, 0.0, link);
        }
        ElectricalRole::Contact { timing, .. } => {
            let columns = columns(definition.role, state);
            contacts(pen, &columns);
            if definition.key.starts_with(CONTACTOR) {
                contactor_mark(pen, &columns);
            }
            if let Some(first) = columns.first() {
                contacts::delay(pen, timing, first.x, first.crossing());
            }
        }
        ElectricalRole::Button { actuator, .. } => button(pen, definition, actuator, state),
        ElectricalRole::Block { pins, round, size } => {
            block(pen, pins, round, f32::from(size) / 10.0);
        }
        ElectricalRole::Through { pins, symbol: ThroughSymbol::Socket, .. } => socket(pen, pins),
        ElectricalRole::Through { symbol: ThroughSymbol::Autotransformer, .. } => {
            autotransformer(pen, state.active, active);
        }
        ElectricalRole::Through { pins, symbol, .. } => through(pen, pins, symbol),
        ElectricalRole::Transformer { .. } => transformer(pen, state.active, active),
        ElectricalRole::ResistorBank { .. } => resistors(pen, state.parts, active),
        ElectricalRole::Mains { pins } => mains(pen, pins),
        ElectricalRole::Motor { pins, kind } => motor(pen, pins, kind, state.motion, active),
        ElectricalRole::Coil { .. } => coil(pen, state.active, active),
        ElectricalRole::Latch { .. } => latch(pen, state.latched, active),
        ElectricalRole::Counter { .. } => counter(pen, state.active, active),
        ElectricalRole::Lamp { .. } => lamp(pen, state.active, active),
        ElectricalRole::Sounder { .. } if definition.key == SIREN => {
            siren(pen, state.active, active);
        }
        ElectricalRole::Sounder { .. } => buzzer(pen, state.active, active),
        ElectricalRole::Resistor { .. } => resistor(pen, state.active, active),
        ElectricalRole::Brake { .. } => brake(pen, state.active, active),
        ElectricalRole::Emitter { .. } => emitter(pen, state.active, active),
        ElectricalRole::Solenoid { .. } => solenoid(pen, state.active, active),
        ElectricalRole::Diode { .. } => diode(pen),
        ElectricalRole::Starter { pins, .. } => {
            converter(pen, pins, None, Face::Starter, (state.active, active));
        }
        ElectricalRole::Converter { pins, output, commanded, .. } => {
            let face = match (commanded, definition.key) {
                (true, _) => Face::Drive,
                (false, RECTIFIER) => Face::Rectifier,
                (false, _) => Face::Supply,
            };
            converter(pen, pins, Some(output), face, (state.active, active));
        }
    }
}

/// Os polos de um componente com caminhos acionados juntos. O acionamento é o que o primeiro
/// caminho mostra, e cada um dos outros muda com ele.
fn columns(role: ElectricalRole, state: State) -> Vec<Column> {
    let paths = role.paths();
    let operated =
        paths.first().is_some_and(|first| state.closed != (first.rest == ContactState::Closed));
    let pins: Vec<_> = role.pins().collect();
    paths
        .iter()
        .map(|path| {
            let at = pins.iter().find(|pin| pin.name == path.ends[0]).map_or(0, |pin| pin.at.0);
            let x = f32::from(i16::try_from(at).unwrap_or(0));
            Column {
                x,
                rest: path.rest,
                closed: (path.rest == ContactState::Closed) != operated,
                neutral: path.ends[0] == NEUTRAL_POLE,
            }
        })
        .collect()
}

/// Se o contato é comutado: dois caminhos que partem do mesmo terminal.
fn is_common(role: ElectricalRole) -> bool {
    matches!(role.paths(), [one, other] if one.ends[0] == other.ends[0])
}

fn button(pen: &Pen<'_>, definition: &Definition, actuator: Actuator, state: State) {
    let role = definition.role;
    let columns = columns(role, state);
    let head_at = |link: f32| {
        let first = columns.first().map_or(0.0, |column| column.x);
        head(&pen.shifted(first), actuator, state.pressed || state.locked, link - first);
    };
    match actuator {
        Actuator::Detector(detects)
            if let [open, closed] = &columns[..]
                && role.pins().any(|pin| pin.name == "WH") =>
        {
            let negative = role.paths()[0].ends.contains(&"BU");
            dual_sensor(pen, detects, negative, [open.closed, closed.closed]);
        }
        Actuator::Detector(detects) if role.pins().count() == 3 => {
            let negative = role.paths().iter().any(|path| path.ends.contains(&"BU"));
            let first = columns.first();
            let (rest, closed) = first.map_or((ContactState::Open, false), |c| (c.rest, c.closed));
            sensor(pen, detects, negative, (rest, closed));
        }
        Actuator::Detector(detects) if is_boxed(detects) => {
            let first = columns.first();
            let (rest, closed) = first.map_or((ContactState::Open, false), |c| (c.rest, c.closed));
            two_wire(pen, detects, rest, closed);
        }
        Actuator::Push
        | Actuator::Rotary
        | Actuator::Mushroom
        | Actuator::Limit
        | Actuator::Detector(_) => {
            if is_common(role) {
                head_at(common(pen, columns.first().is_some_and(|column| column.closed)));
            } else {
                contacts(pen, &columns);
                head_at(columns.last().map_or(0.0, |column| column.crossing()));
            }
        }
        Actuator::Manual => manual(pen, &columns),
        Actuator::Fuse => {
            for column in &columns {
                fuse(&pen.shifted(column.x), column.closed);
            }
        }
        Actuator::Disconnector => poles(pen, &columns, Mark::Bar),
        Actuator::FuseDisconnector => poles(pen, &columns, Mark::Body),
        Actuator::Breaker if definition.key.starts_with(MOTOR_BREAKER) => {
            motor_breaker(pen, &columns);
        }
        Actuator::Breaker => poles(pen, &columns, Mark::Cross),
        Actuator::Residual => residual(pen, &columns),
        Actuator::Overload => overload(pen, &columns),
        Actuator::Surge => surge(pen, &columns),
    }
}
