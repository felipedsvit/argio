//! Faixa visual das ferramentas elétricas mais usadas.

use super::{ADVANCE, FamilyGroup, Next, SECOND, Window};
use crate::canvas::Tool;
use argio_app::Action;
use argio_app::editor::{Edit, Selection};
use argio_app::files::Disk;
use argio_app::model::{Rotation, TypeKey};
use eframe::egui::{
    Button, Frame, Rect, Response, RichText, Role, Sense, Stroke, Ui, WidgetInfo, vec2,
};

mod glyph;

use glyph::Glyph;

impl<D: Disk + Send + Sync + 'static> Window<D> {
    pub(super) fn quick_access(&mut self, ui: &mut Ui) {
        let texts = self.texts;
        ui.horizontal(|ui| {
            ui.strong("ArgIO");
            ui.separator();
            let edit = !self.tabs.home && self.project().simulation().is_none();
            for (glyph, name, enabled) in [
                ("+", texts.new_project(), true),
                ("/", texts.open(), true),
                ("#", texts.save(), !self.tabs.home),
                ("<", texts.undo(), edit && self.project().editor().can_undo()),
                (">", texts.redo(), edit && self.project().editor().can_redo()),
            ] {
                let button = ui
                    .add_enabled(enabled, Button::new("").min_size(vec2(24.0, 20.0)))
                    .on_hover_text(name);
                icon(ui, &button, glyph, enabled);
                button.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
                if button.clicked() {
                    match glyph {
                        "+" => self.request(Next::New),
                        "/" => self.request(Next::Open),
                        "#" => self.save(),
                        "<" => self.perform(&Action::Undo),
                        ">" => self.perform(&Action::Redo),
                        _ => {}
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
            deck(ui, texts.group_modify(), 111.0, false, |ui| {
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
            deck(ui, texts.group_connections(), 108.0, false, |ui| {
                let wiring = matches!(self.canvas.tool, Tool::Wire(_));
                let joining = self.canvas.tool == Tool::Join;
                for (glyph, title, tool, chosen) in [
                    (Glyph::Wire, texts.wire(), Tool::Wire(None), wiring),
                    (Glyph::Junction, texts.junction(), Tool::Join, joining),
                ] {
                    let response = command(ui, glyph, title, edit, chosen);
                    self.take_up(ui, &response, chosen, tool);
                }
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
            deck(ui, texts.menu_layers(), 96.0, false, |ui| {
                self.layers_menu(ui);
                if command(
                    ui,
                    Glyph::ShowAll,
                    texts.layers_show_all(),
                    self.canvas.layers.count() > 0,
                    false,
                )
                .clicked()
                {
                    self.canvas.layers.show_all();
                }
            });
            deck(ui, texts.group_simulation(), 119.0, false, |ui| {
                let title = if running { texts.stop() } else { texts.simulate() };
                let response = ui
                    .horizontal(|ui| {
                        let (area, _) = ui.allocate_exact_size(vec2(19.0, 20.0), Sense::hover());
                        let at = area.center();
                        let color = ui.visuals().selection.stroke.color;
                        if running {
                            ui.painter().rect_filled(
                                Rect::from_center_size(at, vec2(8.0, 8.0)),
                                1,
                                color,
                            );
                        } else {
                            ui.painter().add(eframe::egui::Shape::convex_polygon(
                                vec![
                                    at + vec2(-4.0, -6.0),
                                    at + vec2(5.0, 0.0),
                                    at + vec2(-4.0, 6.0),
                                ],
                                color,
                                Stroke::NONE,
                            ));
                        }
                        ui.add_enabled(!self.tabs.home, Button::new(title))
                    })
                    .inner;
                if response.clicked() {
                    if running {
                        self.perform(&Action::Stop);
                    } else {
                        self.start();
                    }
                }
                let advance = command(ui, Glyph::Advance, texts.advance_time(), running, false);
                if advance.on_hover_text(super::keys(ui, ADVANCE)).clicked() {
                    self.perform(&Action::Wait(SECOND));
                }
                if command(ui, Glyph::Properties, texts.properties(), true, self.properties_open)
                    .clicked()
                {
                    self.properties_open = !self.properties_open;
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

/// Comando da faixa: ícone à esquerda e o nome do comando. O nome é o que o leitor de tela anuncia,
/// e o ícone não tem texto próprio.
fn command(ui: &mut Ui, glyph: Glyph, text: &str, enabled: bool, selected: bool) -> Response {
    ui.horizontal(|ui| {
        let (area, _) = ui.allocate_exact_size(vec2(18.0, 17.0), Sense::hover());
        let color = if !enabled {
            ui.visuals().weak_text_color()
        } else if selected {
            ui.visuals().selection.stroke.color
        } else {
            ui.visuals().text_color()
        };
        glyph::paint(ui.painter(), glyph, area, color);
        ui.add_enabled(enabled, Button::new(text).frame(false).selected(selected))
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

fn icon(ui: &Ui, response: &eframe::egui::Response, glyph: &str, enabled: bool) {
    let center = response.rect.center();
    let color = if enabled { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    let pen = Stroke::new(1.2, color);
    let path = |points: &[(f32, f32)]| {
        ui.painter().add(eframe::egui::Shape::line(
            points.iter().map(|&(x, y)| center + vec2(x, y)).collect(),
            pen,
        ));
    };
    match glyph {
        "+" => {
            path(&[(-5.0, 0.0), (5.0, 0.0)]);
            path(&[(0.0, -5.0), (0.0, 5.0)]);
        }
        "/" => path(&[
            (-6.0, 4.0),
            (-6.0, -4.0),
            (-2.0, -4.0),
            (0.0, -2.0),
            (6.0, -2.0),
            (4.0, 4.0),
            (-6.0, 4.0),
        ]),
        "#" => {
            path(&[(-5.0, 5.0), (-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)]);
            path(&[(-3.0, -5.0), (-3.0, -1.0), (2.0, -1.0), (2.0, -5.0)]);
        }
        direction => {
            let sign = if direction == "<" { 1.0 } else { -1.0 };
            path(&[(-5.0 * sign, -2.0), (1.0 * sign, -2.0), (5.0 * sign, 0.0), (5.0 * sign, 4.0)]);
            path(&[(-2.0 * sign, -5.0), (-5.0 * sign, -2.0), (-2.0 * sign, 1.0)]);
        }
    }
}
