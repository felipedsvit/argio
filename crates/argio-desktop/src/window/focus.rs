//! Para onde vão as teclas: `F6` entre painéis, diálogos e a marca do que está em foco (RF-09).

use super::Window;
use super::console::Dock;
use crate::canvas::{Canvas, accent};
use argio_app::files::Disk;
use eframe::egui::{
    Context, Id, Key, LayerId, Modifiers, Order, Popup, Rect, Response, Stroke, StrokeKind, Ui,
};

/// O que o `F6` percorre, na ordem em que aparece na tela.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Region {
    Title,
    Menus,
    Ribbon,
    Permission,
    Documents,
    Start,
    Canvas,
    Side,
    Command,
    Status,
}

/// Se a janela espera a resposta de um diálogo, e quem tinha o foco antes dele.
#[derive(Default)]
pub(super) enum Held {
    #[default]
    Free,
    Dialog(Option<Id>),
}

impl<D: Disk + Send + Sync + 'static> Window<D> {
    /// Registra onde um painel está neste quadro.
    pub(super) fn region(&mut self, region: Region, response: &Response) {
        self.regions.insert(region, response.rect);
    }

    /// Passa o foco ao próximo painel que tenha algo para usar.
    pub(super) fn switch_panels(&mut self, ui: &Ui) {
        // O atalho mais específico vem primeiro: `consume_key` aceita um `Shift` a mais.
        let pressed = |modifiers| ui.input_mut(|input| input.consume_key(modifiers, Key::F6));
        let back = pressed(Modifiers::SHIFT);
        if !back && !pressed(Modifiers::NONE) {
            return;
        }
        Popup::close_all(ui.ctx());
        let usable = widgets(ui.ctx());
        let focused = ui.memory(|memory| memory.focused());
        let place = usable.iter().find(|(id, _)| Some(*id) == focused).map(|(_, rect)| *rect);
        let regions: Vec<_> = self.regions.values().copied().collect();
        // Em uma janela muito baixa, um painel pode passar por baixo dos que vêm depois dele.
        let owner = |rect: &Rect| regions.iter().rposition(|region| region.contains(rect.center()));
        let current = place.and_then(|place| owner(&place)).unwrap_or_default();
        let count = regions.len();
        let next = (1..=count).find_map(|step| {
            let step = if back { count - step } else { step };
            let wanted = (current + step) % count;
            usable.iter().find(|(_, rect)| owner(rect) == Some(wanted))
        });
        let next = next.map_or_else(Canvas::id, |(id, _)| *id);
        if next == Canvas::id() {
            self.canvas.use_keys();
        }
        ui.memory_mut(|memory| memory.request_focus(next));
    }

    /// Um diálogo aberto fica com o foco, que volta ao lugar anterior quando ele fecha.
    pub(super) fn hold_focus(&mut self, ui: &Ui, open: bool) {
        match (&self.held, open) {
            // O `egui` tira o foco do que fica atrás de um diálogo.
            (Held::Free, true) => {
                self.held = Held::Dialog(ui.memory(|memory| memory.focused()));
            }
            (Held::Dialog(before), false) => {
                let before = before.unwrap_or_else(Canvas::id);
                ui.memory_mut(|memory| memory.request_focus(before));
                self.held = Held::Free;
            }
            (Held::Free, false) | (Held::Dialog(_), true) => {}
        }
    }

    /// O foco nunca some: sem outro dono, ele é do desenho. E sempre aparece.
    pub(super) fn show_focus(&self, ui: &Ui) {
        let focused = ui.memory(|memory| memory.focused());
        let Some(id) = focused else {
            if matches!(self.held, Held::Free) && !Popup::is_any_open(ui.ctx()) {
                let target = if self.tabs.home {
                    widgets(ui.ctx()).first().map(|(id, _)| *id)
                } else {
                    Some(Canvas::id())
                };
                if let Some(target) = target {
                    ui.memory_mut(|memory| memory.request_focus(target));
                }
            }
            return;
        };
        // O desenho marca o próprio foco.
        if id == Canvas::id() || !ui.input(|input| input.focused) {
            return;
        }
        if let Some(response) = ui.ctx().read_response(id) {
            let painter = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique("foco")));
            // O dock é claro também no tema escuro.
            let console = self.regions.get(&Region::Command);
            let color = if console.is_some_and(|area| area.contains(response.rect.center())) {
                crate::theme::CONSOLE_FOCUS
            } else {
                accent(ui.visuals())
            };
            let stroke = Stroke::new(2.0, color);
            painter.rect_stroke(response.interact_rect, 3, stroke, StrokeKind::Outside);
        }
    }
}

/// Se um item de menu ou de lista foi escolhido. O `egui` só os fecha com um clique, então quem
/// escolhe pelo teclado precisa disto.
pub(super) fn picked(item: &Response) -> bool {
    let picked = item.clicked();
    if picked {
        Popup::close_all(&item.ctx);
    }
    picked
}

/// O que pode receber o foco nos painéis, na ordem em que foi desenhado no quadro anterior.
fn widgets(context: &Context) -> Vec<(Id, Rect)> {
    context.viewport(|viewport| {
        let layers = viewport.prev_pass.widgets.layers();
        // O dock da linha de comando é um painel, mas flutua sobre o desenho.
        let dock = Id::unique(Dock);
        let panels =
            layers.filter(|(layer, _)| layer.order == Order::Background || layer.id == dock);
        let usable = panels.flat_map(|(_, widgets)| widgets);
        let usable = usable.filter(|widget| widget.enabled && widget.sense.is_focusable());
        // O que rolou para fora não conta: a posição dele pode cair sobre outro painel.
        let usable = usable.filter(|widget| widget.interact_rect.is_positive());
        usable.map(|widget| (widget.id, widget.interact_rect)).collect()
    })
}
