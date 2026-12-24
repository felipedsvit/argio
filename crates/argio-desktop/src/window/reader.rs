//! O que a janela fala a um leitor de tela sem que a pessoa precise procurar (ADR-010).
//!
//! Um texto visível que aparece sozinho é falado por [`announce`]. O que não tem texto visível, ou
//! pode se repetir igual, vai para um nó próprio, trocado a cada aviso.

use super::Window;
use crate::canvas::reader::{list, spoken};
use crate::canvas::{Canvas, Running};
use crate::i18n::Texts;
use crate::symbol::State;
use argio_app::Version;
use argio_app::files::Disk;
use argio_app::model::{ComponentId, ElectricalRole, find};
use argio_app::workspace::ActiveProject;
use eframe::egui::accesskit::{Live, Role};
use eframe::egui::{Id, Response, Ui, UiKind, accesskit_root_id};
use std::collections::BTreeMap;

/// O que já foi falado.
#[derive(Default)]
pub(super) struct Voice {
    /// O estado de cada componente no quadro anterior, se havia uma simulação.
    heard: Option<BTreeMap<ComponentId, State>>,
    /// Avisos deste quadro.
    news: Vec<String>,
    /// Quantos avisos já houve.
    count: u64,
    /// O último, e a versão do projeto a que se refere.
    last: Option<(Version, String)>,
}

impl Voice {
    pub(super) fn say(&mut self, text: String) {
        self.news.push(text);
    }
}

impl<D: Disk + Send + Sync + 'static> Window<D> {
    /// Fala os avisos deste quadro. Sem um leitor de tela em uso, só os descarta.
    pub(super) fn speak_up(&mut self, ui: &Ui) {
        let mut news = std::mem::take(&mut self.voice.news);
        if !ui.ctx().has_accesskit_node(Canvas::id()) {
            self.voice = Voice::default();
            return;
        }
        // Em Linux, o leitor não recebe o título da janela de outra forma.
        ui.ctx().accesskit_node_builder(accesskit_root_id(), |node| node.set_label(self.title()));
        let heard = self.voice.heard.take();
        let now = states(self.workspace.project());
        news.extend(changes(self.workspace.project(), heard.as_ref(), now.as_ref(), self.texts));
        self.voice.heard = now;
        let version = self.project().version();
        if !news.is_empty() {
            self.voice.count += 1;
            self.voice.last = Some((version, news.join(". ")));
        }
        // Um aviso antigo não pode ser encontrado depois que o desenho mudou.
        self.voice.last.take_if(|(told, _)| *told != version);
        if let Some((_, text)) = &self.voice.last {
            // Um nó novo a cada aviso, para que um texto repetido seja falado de novo.
            let count = self.voice.count;
            ui.ctx().accesskit_node_builder(Id::unique("aviso").with(count), |node| {
                node.set_role(Role::Label);
                node.set_value(text.as_str());
                node.set_live(Live::Polite);
            });
        }
    }
}

/// Faz um texto visível ser falado quando aparece ou muda.
pub(super) fn announce(label: &Response) {
    label.ctx.accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
}

/// Dá um nome ao painel ou ao diálogo que contém a `Ui`. O `egui` só informa que ele existe.
pub(super) fn entitle(ui: &Ui, name: &str) {
    let mut holders = ui.stack().iter();
    // O dock da linha de comando é a única área solta que tem nome.
    let holder = holders.find(|found| {
        found.is_panel_ui() || matches!(found.kind(), Some(UiKind::Modal | UiKind::GenericArea))
    });
    if let Some(holder) = holder {
        let loose = holder.kind() == Some(UiKind::GenericArea);
        ui.ctx().accesskit_node_builder(holder.unique_id, |node| {
            node.set_label(name);
            // O `egui` não dá papel a uma área solta.
            if loose {
                node.set_role(Role::Pane);
            }
        });
    }
}

fn states(project: &ActiveProject) -> Option<BTreeMap<ComponentId, State>> {
    let simulation = project.simulation()?;
    let running = Running::new(Some(simulation));
    let components = project.editor().document().document().components().iter();
    Some(components.map(|(id, component)| (id.clone(), running.state(id, component))).collect())
}

/// O que a simulação mudou desde o quadro anterior: primeiro as cargas, que são o resultado.
fn changes(
    project: &ActiveProject,
    heard: Option<&BTreeMap<ComponentId, State>>,
    now: Option<&BTreeMap<ComponentId, State>>,
    texts: Texts,
) -> Vec<String> {
    let Some(now) = now else {
        return heard.map(|_| texts.simulation_stopped().to_owned()).into_iter().collect();
    };
    let running = Running::new(project.simulation());
    let components = project.editor().document().document().components();
    let mut changed: Vec<_> = components
        .iter()
        .filter_map(|(id, component)| {
            let state = *now.get(id)?;
            let before = match heard {
                Some(heard) => *heard.get(id)?,
                None => State::rest(component),
            };
            // Um contador só anuncia o valor, e uma biestável só a retenção: a bobina que liga e
            // desliga ou o botão que sobe e desce não são mudanças do que se ouve.
            let heard_part = |state: State| match find(&component.kind).map(|found| found.role) {
                Some(ElectricalRole::Counter { .. }) => {
                    State { count: state.count, ..State::rest(component) }
                }
                Some(ElectricalRole::Latch { .. } | ElectricalRole::Impulse { .. }) => {
                    State { latched: state.latched, ..State::rest(component) }
                }
                Some(ElectricalRole::Motor { .. }) => {
                    State { motion: state.motion, ..State::rest(component) }
                }
                _ => state,
            };
            let order = match find(&component.kind)?.role {
                ElectricalRole::Lamp { .. }
                | ElectricalRole::Sounder { .. }
                | ElectricalRole::Resistor { .. }
                | ElectricalRole::Emitter { .. } => 0,
                ElectricalRole::Coil { .. }
                | ElectricalRole::Latch { .. }
                | ElectricalRole::Impulse { .. }
                | ElectricalRole::Relay { .. } => 1,
                ElectricalRole::Counter { .. }
                | ElectricalRole::Motor { .. }
                | ElectricalRole::ResistorBank { .. } => 0,
                ElectricalRole::Transformer { .. }
                | ElectricalRole::Starter { .. }
                | ElectricalRole::Converter { .. } => 1,
                ElectricalRole::Brake { .. } | ElectricalRole::Solenoid { .. } => 0,
                ElectricalRole::Button { .. } => 2,
                ElectricalRole::Contact { .. } => 3,
                ElectricalRole::Source { .. }
                | ElectricalRole::Mains { .. }
                | ElectricalRole::Pole { .. }
                | ElectricalRole::Diode { .. }
                | ElectricalRole::Block { .. }
                | ElectricalRole::Through { .. } => 4,
            };
            let label = component.label.as_str();
            let text = || format!("{label} {}", spoken(component, state, &running, texts));
            (heard_part(state) != heard_part(before)).then(|| ((order, label, id), text()))
        })
        .collect();
    changed.sort();
    let mut news = vec![];
    if heard.is_none() {
        news.push(texts.simulation_started().to_owned());
    }
    if !changed.is_empty() {
        news.push(list(changed.iter().map(|(_, text)| text.as_str()), ". ", texts));
    }
    news
}
