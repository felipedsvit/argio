//! O desenho pelo teclado: percorrer, escolher um lugar e usar as ferramentas nele (RF-09).
//!
//! Um lugar é o terminal em foco ou o cursor de grade. As ferramentas agem nele como agiriam sob o
//! ponteiro.

use super::{Canvas, Draft, Palette, Tool, chosen, keep_keys};
use crate::view::{self, Spot, Xy, vec};
use argio_app::editor::{Edit, Selection};
use argio_app::model::{ComponentId, Document, Endpoint};
use argio_app::workspace::ActiveProject;
use argio_app::{Action, ActionError};
use eframe::egui::{Key, Modifiers, Painter, Response, Stroke, Ui, vec2};

const ARROWS: [(Key, Xy); 4] = [
    (Key::ArrowLeft, (-1, 0)),
    (Key::ArrowRight, (1, 0)),
    (Key::ArrowUp, (0, -1)),
    (Key::ArrowDown, (0, 1)),
];

/// Quantas unidades de grade cada seta move a vista.
const PAN: f32 = 2.0;

/// Uma parada do `Tab`: um componente ou um terminal dele, e onde fica.
pub(super) type Stop = (ComponentId, Option<Endpoint>, Xy);

/// Cada componente, em ordem de rótulo, seguido dos terminais dele durante a edição.
pub(super) fn stops(document: &Document, editing: bool) -> Vec<Stop> {
    let mut components: Vec<_> = document.components().iter().collect();
    components.sort_by_key(|(id, component)| (component.label.as_str(), id.as_str()));
    let mut stops = vec![];
    for (id, component) in components {
        stops.push((id.clone(), None, (component.at.x(), component.at.y())));
        let ends = view::ends(id, component).filter(|_| editing);
        stops.extend(ends.map(|(end, at)| (id.clone(), Some(end), at)));
    }
    stops
}

impl Canvas {
    /// Se o desenho está sendo descrito para um leitor de tela.
    #[cfg(test)]
    pub fn is_described(&self) -> bool {
        self.wired.is_some()
    }

    #[cfg(test)]
    pub fn cursor(&self) -> Option<Xy> {
        self.cursor
    }

    #[cfg(test)]
    pub fn terminal(&self) -> Option<&Endpoint> {
        self.terminal.as_ref()
    }

    /// Se a última ação no desenho veio do teclado.
    pub fn is_keyed(&self) -> bool {
        self.keyed
    }

    pub fn use_keys(&mut self) {
        self.keyed = true;
    }

    /// Pega uma ferramenta. Pelo teclado, ela precisa do cursor para ter onde agir.
    pub fn take_up(&mut self, tool: Tool, keyed: bool) {
        self.tool = tool;
        self.keyed = keyed;
        // Mover a vista não precisa de um lugar.
        if keyed && self.tool != Tool::Pan && self.cursor.is_none() && self.terminal.is_none() {
            self.show_cursor();
        }
    }

    /// Onde uma ferramenta usada pelo teclado age.
    pub(super) fn place(&self, document: &Document) -> Option<Xy> {
        let terminal = || view::position(document, self.terminal.as_ref()?);
        self.cursor.or_else(terminal)
    }

    /// Liga o cursor no centro do que está visível.
    fn show_cursor(&mut self) {
        let center = self.view.spot(self.view.free().center()).snap();
        self.cursor = Some((center.x(), center.y()));
    }

    pub(super) fn keys(
        &mut self,
        ui: &Ui,
        response: &Response,
        project: &mut ActiveProject,
    ) -> Result<(), ActionError> {
        if !response.has_focus() {
            return Ok(());
        }
        self.look_around(ui, response, project.editor().document().document(), true);
        // O atalho mais específico vem primeiro: `consume_key` aceita um `Shift` a mais.
        let pressed = |modifiers, key| ui.input_mut(|input| input.consume_key(modifiers, key));
        if pressed(Modifiers::NONE, Key::Escape) {
            self.gesture = None;
            if self.tool == Tool::Select {
                (self.selection, self.terminal) = (Selection::default(), None);
            }
            self.tool = Tool::Select;
            self.marked.clear();
        }
        if pressed(Modifiers::NONE, Key::C) {
            self.keyed = true;
            match (self.cursor.take(), self.place(project.editor().document().document())) {
                (Some(_), _) => {}
                (None, Some(terminal)) => self.cursor = Some(terminal),
                (None, None) => self.show_cursor(),
            }
        }
        if pressed(Modifiers::NONE, Key::W) {
            self.tool = Tool::Wire(None);
            self.use_tool(project, false)?;
        }
        if pressed(Modifiers::NONE, Key::J) {
            self.tool = Tool::Join;
            if self.cursor.is_some() {
                self.use_tool(project, false)?;
            }
        }
        if pressed(Modifiers::NONE, Key::M) {
            self.gesture = None;
            self.take_up(Tool::Move(None), true);
        }
        let add = pressed(Modifiers::SHIFT, Key::Enter);
        if add || pressed(Modifiers::NONE, Key::Enter) {
            self.keyed = true;
            if self.tool == Tool::Select {
                self.pick(project.editor().document().document(), add);
            } else {
                self.use_tool(project, add)?;
            }
        }
        if pressed(Modifiers::NONE, Key::R) {
            self.rotate(project)?;
        }
        if pressed(Modifiers::NONE, Key::Delete) || pressed(Modifiers::NONE, Key::Backspace) {
            self.remove(project)?;
        }
        for (key, (dx, dy)) in ARROWS {
            if !pressed(Modifiers::NONE, key) {
                continue;
            }
            self.keyed = true;
            if self.tool == Tool::Pan {
                self.view.pan(-vec((dx, dy)) * self.view.scale() * PAN);
                continue;
            }
            // Com uma ferramenta na mão, as setas escolhem onde usá-la.
            if self.tool != Tool::Select && self.cursor.is_none() {
                self.cursor = self.place(project.editor().document().document());
                if self.cursor.is_none() {
                    self.show_cursor();
                }
            }
            if let Some((x, y)) = self.cursor {
                let at = view::point((x + dx, y + dy));
                (self.cursor, self.terminal) = (Some((at.x(), at.y())), None);
                self.view.reveal((at.x(), at.y()));
            } else if self.selection != Selection::default() {
                let selection = self.selection.clone();
                project.perform(&Action::Edit(Edit::Move { selection, dx, dy }))?;
            }
        }
        Ok(())
    }

    /// Age no lugar escolhido pelo teclado. Sem um lugar, a ferramenta espera.
    pub(super) fn use_tool(
        &mut self,
        project: &mut ActiveProject,
        again: bool,
    ) -> Result<(), ActionError> {
        let Some(place) = self.place(project.editor().document().document()) else {
            return Ok(());
        };
        self.keyed = true;
        self.marked.clear();
        self.act(project, Spot::exact(place), again)
    }

    /// Seleciona o que está sob o cursor.
    fn pick(&mut self, document: &Document, add: bool) {
        let Some(at) = self.cursor else { return };
        let picked = match view::hit(document, Spot::exact(at)) {
            Some(hit) => chosen(hit),
            None if add => return,
            None => Selection::default(),
        };
        self.selection =
            if add { std::mem::take(&mut self.selection) } else { Selection::default() };
        self.choose(picked, add);
    }

    /// O que não altera o projeto, e vale também na simulação: ampliar e percorrer.
    pub(super) fn look_around(
        &mut self,
        ui: &Ui,
        response: &Response,
        document: &Document,
        editing: bool,
    ) {
        if !response.has_focus() {
            return;
        }
        keep_keys(ui, response);
        let pressed = |modifiers, key| ui.input_mut(|input| input.consume_key(modifiers, key));
        for (key, factor) in [(Key::Plus, 1.25), (Key::Minus, 0.8)] {
            if pressed(Modifiers::NONE, key) {
                let chosen = || {
                    let first = self.selection.components.iter().next()?;
                    let at = document.components().get(first)?.at;
                    Some((at.x(), at.y()))
                };
                let at = self.place(document).or_else(chosen);
                let at = at.map(|at| self.view.to_screen(vec(at)));
                let at = at.filter(|at| self.view.area().contains(*at));
                self.view.zoom(at.unwrap_or(self.view.area().center()), factor);
            }
        }
        // O `Tab` que trouxe o foco até aqui não anda no desenho.
        if !response.gained_focus() {
            let back = pressed(Modifiers::SHIFT, Key::Tab);
            if back || pressed(Modifiers::NONE, Key::Tab) {
                self.walk(document, editing, back);
            }
        }
    }

    /// Passa por cada componente e, editando, pelos terminais dele. O cursor acompanha.
    fn walk(&mut self, document: &Document, editing: bool, back: bool) {
        let mut stops = stops(document, editing);
        let here = |(id, terminal, _): &Stop| {
            self.selection.components.contains(id) && *terminal == self.terminal
        };
        let last = stops.len().saturating_sub(1);
        let next = match (stops.iter().position(here), back) {
            (None, false) => 0,
            (None, true) => last,
            (Some(current), false) if current == last => 0,
            (Some(current), false) => current + 1,
            (Some(current), true) => current.checked_sub(1).unwrap_or(last),
        };
        if next < stops.len() {
            self.stop_at(stops.swap_remove(next));
        }
    }

    /// Põe o foco em um componente ou terminal. O cursor, se estiver ligado, acompanha.
    pub(super) fn stop_at(&mut self, (id, terminal, at): Stop) {
        self.selection = Selection { components: [id].into(), ..Selection::default() };
        self.marked.clear();
        self.terminal = terminal;
        self.cursor = self.cursor.map(|_| at);
        self.keyed = true;
        self.view.reveal(at);
    }

    /// O terminal em foco e o cursor, com formas diferentes.
    pub(super) fn paint_focus(&self, painter: &Painter, palette: &Palette, document: &Document) {
        let stroke = Stroke::new(2.5, palette.accent);
        let radius = (self.view.scale() * 0.45).clamp(6.0, 14.0);
        if let Some(at) = self.terminal.as_ref().and_then(|end| view::position(document, end)) {
            painter.circle_stroke(self.view.to_screen(vec(at)), radius, stroke);
        }
        if let Some(at) = self.cursor {
            let at = self.view.to_screen(vec(at));
            // Passa do corpo de um símbolo, para aparecer também sobre ele.
            let reach = (self.view.scale() * 1.7).max(radius + 8.0);
            for arm in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
                painter.line_segment([at + arm * 3.0, at + arm * reach], stroke);
            }
        }
        let begun = match &self.tool {
            Tool::Wire(Some(Draft { start, .. })) | Tool::Move(Some(start)) => Some(*start),
            Tool::Select
            | Tool::Insert(..)
            | Tool::Wire(None)
            | Tool::Join
            | Tool::Move(None)
            | Tool::Zoom(_)
            | Tool::Pan => None,
        };
        if let Some(start) = begun.filter(|_| self.keyed) {
            painter.circle_filled(self.view.to_screen(vec(start)), radius * 0.5, palette.accent);
        }
        if let (true, Tool::Zoom(Some(corner)), Some(at)) = (self.keyed, &self.tool, self.cursor) {
            self.paint_frame(painter, palette, *corner, self.view.to_screen(vec(at)));
        }
    }
}
