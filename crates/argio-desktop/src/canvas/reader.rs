//! O desenho para leitores de tela (ADR-010). O `egui` só conhece a área inteira, então cada
//! componente e cada terminal ganha um nó próprio. O leitor age neles pelo caminho do teclado.

use super::keys::stops;
use super::{Canvas, Running, Tool, held, is_button, motion_text};
use crate::i18n::Texts;
use crate::layers::Layers;
use crate::symbol::State;
use crate::view::{self, Hit, Spot, Xy, vec};
use argio_app::editor::connections;
use argio_app::model::{
    Actuator, Component, ComponentId, ContactState, Document, ElectricalRole, Endpoint, find,
};
use argio_app::workspace::ActiveProject;
use argio_app::{Action, ActionError, Origin, Version};
use eframe::egui::accesskit::{self, Role};
use eframe::egui::{Event, Id, Rect, Response, Sense, Ui, UiBuilder, Vec2};
use std::collections::BTreeMap;

/// Quantos nomes uma lista falada traz antes de só contar o resto.
const SPOKEN: usize = 8;

/// As ligações de uma versão do desenho: as redes, com os nomes dos terminais, e a de cada um.
pub(super) struct Wired {
    version: Version,
    nets: Vec<Vec<String>>,
    net: BTreeMap<Endpoint, usize>,
}

impl Wired {
    fn new(version: Version, document: &Document) -> Self {
        let mut net = BTreeMap::new();
        let nets = connections(document).into_iter().enumerate().map(|(number, ends)| {
            let mut names: Vec<_> = ends
                .into_iter()
                .map(|(id, terminal)| {
                    let end = Endpoint::Terminal(id, terminal);
                    let name = terminal_name(document, &end);
                    net.insert(end, number);
                    name
                })
                .collect();
            names.sort_unstable();
            names
        });
        Self { version, nets: nets.collect(), net }
    }

    /// Os outros terminais da mesma rede.
    fn describe(&self, end: &Endpoint, name: &str, texts: Texts) -> String {
        let others = self.net.get(end).and_then(|net| self.nets.get(*net));
        let others = others.into_iter().flatten().map(String::as_str);
        let others = list(others.filter(|other| *other != name), ", ", texts);
        if others.is_empty() { texts.unconnected().to_owned() } else { texts.connected_to(&others) }
    }
}

/// Os dois últimos lugares do cursor de grade, em nós que se alternam.
///
/// O leitor só fala de novo se o foco for para outro nó. Se o anterior sumisse, ele repetiria o
/// nome da área de desenho a cada passo.
#[derive(Default)]
pub(super) struct Trail {
    odd: bool,
    here: Option<(Xy, String)>,
    left: Option<Xy>,
}

impl Trail {
    fn reach(&mut self, at: Xy, name: String) {
        if self.here.as_ref().is_none_or(|(_, spoken)| *spoken != name) {
            self.odd = !self.odd;
            self.left = self.here.replace((at, name)).map(|(left, _)| left);
        }
    }

    fn node(&self) -> Id {
        Id::unique("cursor").with(self.odd)
    }

    fn before(&self) -> Id {
        Id::unique("cursor").with(!self.odd)
    }
}

/// Junta os primeiros itens e conta os que sobram.
pub fn list<'a>(mut items: impl Iterator<Item = &'a str>, separator: &str, texts: Texts) -> String {
    let first: Vec<_> = items.by_ref().take(SPOKEN).collect();
    let first = first.join(separator);
    match items.count() {
        0 => first,
        rest => texts.and_more(&rest.to_string(), &first),
    }
}

fn terminal_name(document: &Document, end: &Endpoint) -> String {
    let Endpoint::Terminal(id, terminal) = end else { return String::new() };
    let component = document.components().get(id);
    let label = component.map_or("", |component| component.label.as_str());
    // O leitor diz o número que a pessoa vê ao lado do terminal.
    let shown = component.and_then(|component| component.numbers.get(terminal));
    format!("{label}.{}", shown.map_or(terminal.as_str(), |number| number.as_str()))
}

/// O estado de um componente, em palavras. Durante a edição, só o de repouso dos contatos.
pub fn spoken(component: &Component, state: State, running: &Running, texts: Texts) -> String {
    let role = find(&component.kind).map(|definition| definition.role);
    // Com mais de um caminho, "fechado" não diz qual: diz-se se está acionado.
    let first = role.and_then(|role| role.rest());
    let several = role.is_some_and(|role| role.paths().len() > 1);
    let closed = match (several, state.closed) {
        (true, closed) => {
            let operated = closed != (first == Some(ContactState::Closed));
            if operated { texts.actuated() } else { texts.at_rest() }
        }
        (false, true) => texts.closed(),
        (false, false) => texts.open_state(),
    };
    match role {
        Some(ElectricalRole::Contact { .. }) => closed.to_owned(),
        Some(ElectricalRole::Button { actuator: Actuator::Fuse, .. }) if running.is_on() => {
            if state.locked { texts.blown() } else { texts.intact() }.to_owned()
        }
        Some(ElectricalRole::Button { actuator: Actuator::Overload, .. }) if running.is_on() => {
            if state.tripped { texts.tripped() } else { texts.at_rest() }.to_owned()
        }
        Some(ElectricalRole::Button {
            actuator: Actuator::Breaker | Actuator::Residual, ..
        }) if running.is_on() => if state.tripped {
            texts.tripped()
        } else if state.locked {
            texts.switched_on()
        } else {
            texts.switched_off()
        }
        .to_owned(),
        Some(ElectricalRole::Button { actuator: Actuator::FuseDisconnector, .. })
            if state.tripped =>
        {
            format!("{}, {closed}", texts.blown())
        }
        Some(ElectricalRole::Button {
            actuator: Actuator::Disconnector | Actuator::FuseDisconnector,
            ..
        }) => closed.to_owned(),
        Some(ElectricalRole::Button { actuator: Actuator::Selector, .. }) if running.is_on() => {
            if state.locked {
                texts.selector_first()
            } else if state.tripped {
                texts.selector_second()
            } else {
                texts.at_rest()
            }
            .to_owned()
        }
        Some(ElectricalRole::Button {
            actuator: Actuator::Rotary | Actuator::Manual | Actuator::Limit,
            ..
        }) if running.is_on() => {
            let held = if state.locked { texts.actuated() } else { texts.at_rest() };
            format!("{held}, {closed}")
        }
        Some(ElectricalRole::Button { actuator: Actuator::Detector(_), .. }) if running.is_on() => {
            let held = if state.locked { texts.detected() } else { texts.undetected() };
            format!("{held}, {closed}")
        }
        Some(ElectricalRole::Button { .. }) if running.is_on() => {
            let held = if state.locked {
                texts.locked()
            } else if state.pressed {
                texts.pressed()
            } else {
                texts.released()
            };
            format!("{held}, {closed}")
        }
        Some(ElectricalRole::Button { .. }) => closed.to_owned(),
        Some(
            ElectricalRole::Coil { .. }
            | ElectricalRole::Relay { .. }
            | ElectricalRole::Solenoid { .. },
        ) if running.is_on() => {
            if state.active { texts.energized() } else { texts.not_energized() }.to_owned()
        }
        Some(ElectricalRole::Latch { .. } | ElectricalRole::Impulse { .. }) if running.is_on() => {
            if state.latched { texts.retained() } else { texts.not_retained() }.to_owned()
        }
        Some(ElectricalRole::Counter { .. }) if running.is_on() => {
            texts.counter_value(&state.count.to_string())
        }
        Some(ElectricalRole::Motor { .. }) if running.is_on() => motion_text(state.motion, texts),
        Some(ElectricalRole::Transformer { .. }) if running.is_on() => {
            if state.active { texts.energized() } else { texts.not_energized() }.to_owned()
        }
        Some(ElectricalRole::Starter { .. } | ElectricalRole::Converter { .. })
            if running.is_on() =>
        {
            if state.active { texts.switched_on() } else { texts.switched_off() }.to_owned()
        }
        Some(ElectricalRole::Brake { .. }) if running.is_on() => {
            if state.active { texts.brake_released() } else { texts.brake_applied() }.to_owned()
        }
        Some(ElectricalRole::ResistorBank { .. }) if running.is_on() => {
            if state.parts != 0 { texts.conducting() } else { texts.not_conducting() }.to_owned()
        }
        Some(ElectricalRole::Lamp { .. }) if running.is_on() => {
            if state.active { texts.lit() } else { texts.unlit() }.to_owned()
        }
        Some(ElectricalRole::Sounder { .. }) if running.is_on() => {
            if state.active { texts.sounding() } else { texts.silent() }.to_owned()
        }
        Some(ElectricalRole::Resistor { .. }) if running.is_on() => {
            if state.active { texts.conducting() } else { texts.not_conducting() }.to_owned()
        }
        Some(ElectricalRole::Emitter { .. }) if running.is_on() => {
            if state.active { texts.emitting() } else { texts.not_emitting() }.to_owned()
        }
        Some(
            ElectricalRole::Coil { .. }
            | ElectricalRole::Latch { .. }
            | ElectricalRole::Impulse { .. }
            | ElectricalRole::Relay { .. }
            | ElectricalRole::Counter { .. }
            | ElectricalRole::Motor { .. }
            | ElectricalRole::Transformer { .. }
            | ElectricalRole::ResistorBank { .. }
            | ElectricalRole::Brake { .. }
            | ElectricalRole::Lamp { .. }
            | ElectricalRole::Sounder { .. }
            | ElectricalRole::Resistor { .. }
            | ElectricalRole::Solenoid { .. }
            | ElectricalRole::Diode { .. }
            | ElectricalRole::Starter { .. }
            | ElectricalRole::Converter { .. }
            | ElectricalRole::Emitter { .. }
            | ElectricalRole::Block { .. }
            | ElectricalRole::Through { .. }
            | ElectricalRole::Source { .. }
            | ElectricalRole::Mains { .. }
            | ElectricalRole::Pole { .. },
        )
        | None => String::new(),
    }
}

/// O nó de um componente ou de um terminal dele.
fn node(id: &ComponentId, end: Option<&Endpoint>) -> Id {
    let component = Canvas::id().with(id.as_str());
    match end {
        Some(Endpoint::Terminal(_, name)) => component.with(name.as_str()),
        Some(Endpoint::Junction(_)) | None => component,
    }
}

impl Canvas {
    /// Faz o que o leitor de tela pediu: focar um componente ou terminal, ou acioná-lo. Acionar é
    /// como `Enter` com uma ferramenta na mão e como `Espaço` em um botão da simulação.
    pub(super) fn obey(&mut self, ui: &Ui, project: &mut ActiveProject) -> Result<(), ActionError> {
        // Um toque dura um quadro, para que o circuito passe pelos dois eventos à vista da pessoa. O
        // `egui` sempre desenha outro quadro depois de um evento.
        if std::mem::take(&mut self.tapped)
            && let Some(release) = held(project, Origin::Keyboard)
        {
            project.perform(&release)?;
        }
        let asked: Vec<_> = ui.input(|input| input.events.iter().filter_map(asked).collect());
        if asked.is_empty() || !ui.memory(|memory| memory.is_above_modal_layer(ui.layer_id())) {
            return Ok(());
        }
        let running = project.simulation().is_some();
        for (target, act) in asked {
            let document = project.editor().document().document();
            let mut stops = stops(document, !running).into_iter();
            let stop = stops.find(|(id, end, _)| node(id, end.as_ref()).accesskit_id() == target);
            let pressable = |id: &ComponentId| document.components().get(id).is_some_and(is_button);
            let button = stop.as_ref().map(|stop| stop.0.clone()).filter(pressable);
            if let Some(stop) = stop {
                self.stop_at(stop);
            } else if self.cursor.is_none() || self.trail.node().accesskit_id() != target {
                continue;
            }
            ui.memory_mut(|memory| memory.request_focus(Self::id()));
            if let Some(button) = button.filter(|_| act && running) {
                self.tapped = true;
                project.perform(&Action::Press(button, Origin::Keyboard))?;
            } else if act && !running && self.tool != Tool::Select {
                self.use_tool(project, false)?;
            }
        }
        Ok(())
    }

    /// Descreve o desenho. Sem um leitor de tela em uso, não faz nada.
    pub(super) fn describe(
        &mut self,
        ui: &mut Ui,
        response: &Response,
        project: &ActiveProject,
        texts: Texts,
    ) {
        if !ui.ctx().has_accesskit_node(response.id) {
            self.wired = None;
            return;
        }
        let document = project.editor().document().document();
        let version = project.version();
        let wired = match self.wired.take() {
            Some(wired) if wired.version == version => wired,
            Some(_) | None => Wired::new(version, document),
        };
        let running = Running::new(project.simulation());
        // Os nós ficam em uma `Ui` própria, que é a única forma de torná-los filhos do desenho.
        let nodes = UiBuilder::new().accessibility_parent(response.id);
        let nodes = ui.new_child(nodes);
        let add = |id: Id, role: Role, (name, description): (String, String), area: Rect| {
            nodes.interact(Rect::NOTHING, id, Sense::hover());
            nodes.ctx().accesskit_node_builder(id, |node| {
                node.set_role(role);
                node.set_label(name);
                if !description.is_empty() {
                    node.set_description(description);
                }
                node.set_bounds(accesskit::Rect {
                    x0: area.min.x.into(),
                    y0: area.min.y.into(),
                    x1: area.max.x.into(),
                    y1: area.max.y.into(),
                });
                node.add_action(accesskit::Action::Focus);
                node.add_action(accesskit::Action::Click);
            });
        };
        let spoken =
            Spoken { document, wired: &wired, running: &running, layers: &self.layers, texts };
        let around = |at| {
            Rect::from_center_size(self.view.to_screen(vec(at)), Vec2::splat(self.view.scale()))
        };
        for (id, end, at) in stops(document, !running.is_on()) {
            let Some(component) = document.components().get(&id) else { continue };
            let button = end.is_none() && running.is_on() && is_button(component);
            let role = if button { Role::Button } else { Role::GraphicsSymbol };
            let body = view::body(component);
            let [min, max] = [body.min, body.max].map(|at| self.view.to_screen(at.to_vec2()));
            let area = if end.is_some() { around(at) } else { Rect::from_min_max(min, max) };
            add(node(&id, end.as_ref()), role, spoken.stop(&id, end.as_ref()), area);
        }
        let place = |at: Xy| {
            let (under, about) = spoken.under(at);
            (texts.cursor_at(&under, &at.0.to_string(), &at.1.to_string()), about)
        };
        match self.cursor {
            Some(at) => self.trail.reach(at, place(at).0),
            None => self.trail = Trail::default(),
        }
        let trail = &self.trail;
        for (spot, at) in [(trail.before(), trail.left), (trail.node(), self.cursor)] {
            if let Some(at) = at {
                add(spot, Role::GraphicsSymbol, place(at), around(at));
            }
        }
        let stop = match (&self.terminal, self.selection.components.first()) {
            (Some(end @ Endpoint::Terminal(id, _)), _) => Some(node(id, Some(end))),
            (Some(Endpoint::Junction(_)) | None, first) => first.map(|id| node(id, None)),
        };
        let current = self.cursor.map(|_| self.trail.node()).or(stop);
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_role(Role::Canvas);
            node.set_label(texts.drawing());
            if let Some(current) = current {
                node.set_active_descendant(current.accesskit_id());
            }
        });
        self.wired = Some(wired);
    }
}

/// O nó e se o pedido é para acioná-lo, e não só focá-lo.
#[expect(clippy::wildcard_enum_match_arm, reason = "os outros eventos do egui não interessam")]
fn asked(event: &Event) -> Option<(accesskit::NodeId, bool)> {
    let Event::AccessKitActionRequest(request) = event else { return None };
    match request.action {
        accesskit::Action::Focus => Some((request.target_node, false)),
        accesskit::Action::Click => Some((request.target_node, true)),
        _ => None,
    }
}

/// O que dizer de cada parte do desenho: um nome e uma descrição.
struct Spoken<'a> {
    document: &'a Document,
    wired: &'a Wired,
    running: &'a Running<'a>,
    layers: &'a Layers,
    texts: Texts,
}

impl Spoken<'_> {
    fn stop(&self, id: &ComponentId, end: Option<&Endpoint>) -> (String, String) {
        let Some(end) = end else { return self.component(id) };
        let name = terminal_name(self.document, end);
        let about = self.wired.describe(end, &name, self.texts);
        (name, about)
    }

    /// O estado, a bobina de um contato e as ligações de cada terminal.
    fn component(&self, id: &ComponentId) -> (String, String) {
        let components = self.document.components();
        let Some(component) = components.get(id) else { return Default::default() };
        let texts = self.texts;
        let state = self.running.state(id, component);
        let mut parts = vec![spoken(component, state, self.running, texts)];
        let role = find(&component.kind).map(|definition| definition.role);
        if matches!(role, Some(ElectricalRole::Contact { .. })) {
            let coil = component.coil.as_ref().and_then(|coil| components.get(coil));
            parts.push(coil.map_or_else(
                || texts.unlinked().to_owned(),
                |coil| format!("{}: {}", texts.coil(), coil.label.as_str()),
            ));
        }
        for (end, _) in view::ends(id, component) {
            let Endpoint::Terminal(_, terminal) = &end else { continue };
            parts.push(format!("{}: {}", terminal.as_str(), self.stop(id, Some(&end)).1));
        }
        parts.extend(
            component
                .display
                .iter()
                .map(|(field, value)| format!("{}: {value}", texts.display_field(field))),
        );
        parts.retain(|part| !part.is_empty());
        let mut name =
            format!("{}, {}", component.label.as_str(), texts.kind(component.kind.as_str()));
        if let Some(color) = &component.color {
            name = format!("{name}, {}", texts.color_name(color.as_str()));
        }
        // O teclado alcança o que está escondido, e o leitor diz que não está na tela.
        if self.layers.hides_component(component) {
            name = format!("{name}, {}", texts.layer_hidden());
        }
        (name, parts.join(". "))
    }

    /// O que está sob o cursor de grade.
    fn under(&self, at: Xy) -> (String, String) {
        let plain = |text: &str| (text.to_owned(), String::new());
        match view::hit(self.document, Spot::exact(at)) {
            Some(Hit::Terminal(Endpoint::Terminal(id, name), _)) => {
                self.stop(&id, Some(&Endpoint::Terminal(id.clone(), name)))
            }
            Some(Hit::Terminal(Endpoint::Junction(_), _) | Hit::Junction(..)) => {
                plain(self.texts.a_junction())
            }
            Some(Hit::Component(id)) => self.component(&id),
            Some(Hit::Wire(id)) => {
                let conductor = self.document.wires().get(&id).and_then(|w| w.conductor.as_ref());
                match conductor {
                    Some(kind) => {
                        let name = self.texts.conductor_name(kind.as_str());
                        plain(&format!("{}, {name}", self.texts.a_wire()))
                    }
                    None => plain(self.texts.a_wire()),
                }
            }
            None => plain(self.texts.nothing_here()),
        }
    }
}
