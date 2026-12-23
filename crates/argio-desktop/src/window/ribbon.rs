//! Faixa visual das ferramentas elétricas mais usadas.

use super::{ADVANCE, FamilyGroup, Next, SECOND, Window};
use crate::canvas::Tool;
use argio_app::Action;
use argio_app::editor::{Edit, Selection};
use argio_app::files::Disk;
use argio_app::model::{Rotation, TypeKey};
use eframe::egui::{
    Button, CornerRadius, FontId, Frame, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind,
    Ui, WidgetInfo, pos2, vec2,
};

mod glyph;

use glyph::Glyph;

/// Lado do ícone de um comando, em pontos.
const ICON: f32 = 16.0;

/// Largura e altura de um botão grande: ícone acima, nome embaixo.
const LARGE: f32 = 76.0;
const LARGE_HEIGHT: f32 = 62.0;
/// Lado do ícone de um botão grande.
const ICON_LARGE: f32 = 28.0;

/// Ação de um botão da barra rápida.
#[derive(Clone, Copy)]
enum Quick {
    New,
    Open,
    Save,
    Undo,
    Redo,
}

impl<D: Disk + Send + Sync + 'static> Window<D> {
    pub(super) fn quick_access(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        ui.horizontal(|ui| {
            ui.strong("ArgIO");
            ui.separator();
            let edit = !self.tabs.home && self.project().simulation().is_none();
            for (action, glyph, name, enabled) in [
                (Quick::New, Glyph::New, texts.new_project(), true),
                (Quick::Open, Glyph::Open, texts.open(), true),
                (Quick::Save, Glyph::Save, texts.save(), !self.tabs.home),
                (
                    Quick::Undo,
                    Glyph::Undo,
                    texts.undo(),
                    edit && self.project().editor().can_undo(),
                ),
                (
                    Quick::Redo,
                    Glyph::Redo,
                    texts.redo(),
                    edit && self.project().editor().can_redo(),
                ),
            ] {
                let button = ui
                    .add_enabled(
                        enabled,
                        Button::new("")
                            .min_size(vec2(30.0, 26.0))
                            .corner_radius(crate::theme::RADIUS),
                    )
                    .on_hover_text(name);
                let color = if enabled {
                    ui.visuals().text_color()
                } else {
                    ui.visuals().weak_text_color()
                };
                let area = Rect::from_center_size(button.rect.center(), vec2(ICON, ICON));
                glyph::paint(ui, glyph, area, color);
                button.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
                if button.clicked() {
                    match action {
                        Quick::New => self.request(Next::New),
                        Quick::Open => self.request(Next::Open),
                        Quick::Save => self.save(),
                        Quick::Undo => self.perform(&Action::Undo),
                        Quick::Redo => self.perform(&Action::Redo),
                    }
                }
            }
        });
    }

    pub(super) fn electrical_ribbon(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        let running = self.project().simulation().is_some();
        let edit = !running && !self.tabs.home;
        ui.horizontal_top(|ui| {
            deck(ui, texts.group_modify(), 124.0, false, |ui| {
                let selected = edit && self.canvas.selection != Selection::default();
                if command(ui, Glyph::Rotate, texts.rotate(), selected, false).clicked() {
                    let result = self.canvas.rotate(self.workspace.project_mut());
                    self.after(result);
                }
                if command(ui, Glyph::Remove, texts.remove(), selected, false).clicked() {
                    let result = self.canvas.remove(self.workspace.project_mut());
                    self.after(result);
                }
                if command(ui, Glyph::Reroute, texts.reroute(), edit, false).clicked() {
                    let wires = self.document().wires().keys().cloned().collect();
                    self.perform(&Action::Edit(Edit::Arrange(Selection {
                        wires,
                        ..Selection::default()
                    })));
                }
                if command(ui, Glyph::Arrange, texts.arrange_all(), edit, false).clicked() {
                    self.arrange();
                }
            });
            deck(ui, texts.group_connections(), 168.0, false, |ui| {
                let wiring = matches!(self.canvas.tool, Tool::Wire(_));
                let joining = self.canvas.tool == Tool::Join;
                ui.horizontal(|ui| {
                    for (glyph, title, tool, chosen) in [
                        (Glyph::Wire, texts.wire(), Tool::Wire(None), wiring),
                        (Glyph::Junction, texts.junction(), Tool::Join, joining),
                    ] {
                        let response = large(ui, glyph, title, edit, chosen);
                        self.take_up(ui, &response, chosen, tool);
                    }
                });
                if command(ui, Glyph::Catalog, texts.palette_toggle(), edit, false).clicked() {
                    self.show_catalog(None);
                }
            });
            for (group, width, keys) in [
                (
                    FamilyGroup::Supply,
                    154.0,
                    &["source.dc2", "source.dc.plus", "source.dc.minus", "source.battery"][..],
                ),
                (
                    FamilyGroup::Controls,
                    155.0,
                    &["contact.aux.no", "button.momentary.no", "switch.maintained.no"][..],
                ),
                (
                    FamilyGroup::Loads,
                    203.0,
                    &["coil.relay", "coil.latching", "lamp.pilot", "signal.pulse_counter"][..],
                ),
            ] {
                let open = deck(ui, group.title(texts), width, edit, |ui| {
                    for &key in keys {
                        self.ribbon_part(ui, key, edit);
                    }
                });
                if open {
                    self.show_catalog(Some(group));
                }
            }
            deck(ui, texts.menu_layers(), 92.0, false, |ui| {
                self.layers_menu(ui);
                ui.horizontal(|ui| {
                    let enabled = self.canvas.layers.count() > 0;
                    if large(ui, Glyph::ShowAll, texts.layers_show_all(), enabled, false).clicked()
                    {
                        self.canvas.layers.show_all();
                    }
                });
            });
            deck(ui, texts.group_simulation(), 160.0, false, |ui| {
                let title = if running { texts.stop() } else { texts.simulate() };
                let glyph = if running { Glyph::Stop } else { Glyph::Play };
                ui.horizontal(|ui| {
                    let response = large(ui, glyph, title, !self.tabs.home, false);
                    if response.clicked() {
                        if running {
                            self.perform(&Action::Stop);
                        } else {
                            self.start();
                        }
                    }
                    let properties = self.properties_open;
                    if large(ui, Glyph::Properties, texts.properties(), true, properties).clicked()
                    {
                        self.properties_open = !self.properties_open;
                    }
                });
                let advance = command(ui, Glyph::Advance, texts.advance_time(), running, false);
                if advance.on_hover_text(super::keys(ui, ADVANCE)).clicked() {
                    self.perform(&Action::Wait(SECOND));
                }
            });
        });
    }

    fn ribbon_part(&mut self, ui: &mut Ui, key: &str, enabled: bool) {
        let kind = TypeKey::from(key);
        let selected = matches!(&self.canvas.tool, Tool::Insert(current, _) if current == &kind);
        let result = ui.horizontal(|ui| {
            let (icon, _) = ui.allocate_exact_size(vec2(19.0, 17.0), Sense::hover());
            Self::palette_icon(ui, key, Rect::from_center_size(icon.center(), vec2(20.0, 18.0)));
            ui.add_enabled(
                enabled,
                Button::new(self.texts.kind(key)).frame(false).selected(selected),
            )
        });
        self.take_up(ui, &result.inner, selected, Tool::Insert(kind, Rotation::R0));
    }
}

/// Botão grande da faixa, com o ícone acima e o nome embaixo, como na referência. O nome é o que o
/// leitor de tela anuncia, e o ícone não tem texto próprio.
fn large(ui: &mut Ui, glyph: Glyph, text: &str, enabled: bool, selected: bool) -> Response {
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, response) = ui.allocate_exact_size(vec2(LARGE, LARGE_HEIGHT), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
        let visuals = ui.style().interact_selectable(&response, selected);
        let radius = CornerRadius::same(crate::theme::RADIUS);
        let accent = ui.visuals().selection.stroke.color;
        let color = if !enabled {
            ui.visuals().weak_text_color()
        } else if selected {
            accent
        } else {
            ui.visuals().text_color()
        };
        let painter = ui.painter();
        if selected || response.hovered() {
            painter.rect_filled(rect, radius, visuals.weak_bg_fill);
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(1.0),
                radius,
                Stroke::new(1.5, accent),
                StrokeKind::Outside,
            );
        }
        let icon = Rect::from_center_size(
            pos2(rect.center().x, rect.top() + 4.0 + ICON_LARGE / 2.0),
            vec2(ICON_LARGE, ICON_LARGE),
        );
        glyph::paint(ui, glyph, icon, color);
        let label = painter.layout(text.to_owned(), FontId::proportional(12.0), color, LARGE - 2.0);
        let at = pos2(rect.center().x - label.size().x / 2.0, rect.top() + 36.0);
        painter.galley(at, label, color);
        response
    })
    .inner
}

/// Comando da faixa: ícone à esquerda e o nome do comando. O nome é o que o leitor de tela anuncia,
/// e o ícone não tem texto próprio.
fn command(ui: &mut Ui, glyph: Glyph, text: &str, enabled: bool, selected: bool) -> Response {
    ui.horizontal(|ui| {
        let (area, _) = ui.allocate_exact_size(vec2(ICON, 17.0), Sense::hover());
        let color = if !enabled {
            ui.visuals().weak_text_color()
        } else if selected {
            ui.visuals().selection.stroke.color
        } else {
            ui.visuals().text_color()
        };
        let icon = Rect::from_center_size(area.center(), vec2(ICON, ICON));
        glyph::paint(ui, glyph, icon, color);
        ui.add_enabled(
            enabled,
            Button::new(text)
                .frame(false)
                .selected(selected)
                .corner_radius(crate::theme::RADIUS)
                .wrap(),
        )
    })
    .inner
}

fn deck(
    ui: &mut Ui,
    title: &str,
    width: f32,
    opens_catalog: bool,
    content: impl FnOnce(&mut Ui),
) -> bool {
    let fill = ui.visuals().faint_bg_color;
    let border = ui.visuals().window_stroke.color;
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(crate::theme::RADIUS)
        .inner_margin(4)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.vertical(|ui| {
                    ui.set_min_height(79.0);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.spacing_mut().interact_size.y = 18.0;
                    content(ui);
                });
                ui.separator();
                ui.vertical_centered(|ui| {
                    let text = RichText::new(title).small();
                    if opens_catalog {
                        ui.add(Button::new(text).frame(false)).clicked()
                    } else {
                        ui.label(text);
                        false
                    }
                })
                .inner
            })
            .inner
        })
        .inner
}
