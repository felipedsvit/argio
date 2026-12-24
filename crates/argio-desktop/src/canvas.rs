//! Área de desenho: mostra o projeto e converte gestos e teclas em ações.

mod keys;
pub mod reader;
mod scenery;
mod sheet;

pub use sheet::UNIT;

use crate::i18n::Texts;
use crate::layers::Layers;
use crate::symbol::{self, Ink, RenderMode, State};
use crate::theme::skin;
use crate::tint;
use crate::view::{self, Hit, Spot, View, Xy, vec};
use argio_app::editor::{Anchor, Edit, Selection, suggest_label};
use argio_app::model::{
    Actuator, Change, Component, ComponentId, Document, ElectricalRole, Endpoint, Point, Rotation,
    TerminalKey, TypeKey, find, terminals,
};
use argio_app::workspace::ActiveProject;
use argio_app::{
    Action, ActionError, Connection, Fault, Motion, Origin, Simulation, Speed, Spin, Version,
};
use eframe::egui::{
    Align2, Color32, CursorIcon, Event, EventFilter, FontId, Id, Key, Modifiers, MouseWheelSource,
    Painter, PointerButton, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, Visuals,
    vec2,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// O que o próximo clique faz.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Tool {
    /// Seleciona e move.
    #[default]
    Select,
    /// Coloca um componente.
    Insert(TypeKey, Rotation),
    /// Traça um fio. O início ainda pode não ter sido escolhido.
    Wire(Option<Draft>),
    /// Une os fios que passam pelo ponto clicado.
    Join,
    /// Leva a seleção de um ponto de partida, que pode ainda não ter sido escolhido, a outro.
    Move(Option<Xy>),
    /// Amplia a área entre dois cantos.
    Zoom(Option<Vec2>),
    /// Arrasta a vista.
    Pan,
}

/// Fio em andamento.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    from: Anchor,
    start: Xy,
    bends: Vec<Xy>,
}

impl Draft {
    /// O fio terminado em `to`. Sem vértices escolhidos, o caminho é automático.
    fn connect(&self, to: Anchor, place: Xy) -> Edit {
        let mut points = self.bends.clone();
        if let Some(last) = points.last().copied() {
            points.extend(view::bends(last, place));
        }
        // O último vértice pode ser o próprio destino, no segundo clique.
        points.pop_if(|last| *last == place);
        let points = points.into_iter().map(view::point).collect();
        Edit::Connect { from: self.from.clone(), to, points }
    }
}

/// O caminho do fio novo até a ponta solta em `place`, com ela.
fn route_to(change: &Change, place: Xy) -> Option<Vec<Xy>> {
    let added = |at: Point| (at.x(), at.y()) == place;
    let mut ends = change.junctions.iter().filter(|end| end.after.is_some_and(|end| added(end.at)));
    let end = Endpoint::Junction(ends.next()?.id.clone());
    let mut wires = change.wires.iter().filter_map(|wire| wire.after.as_ref());
    let wire = wires.find(|wire| wire.ends().contains(&&end))?;
    let mut bends: Vec<_> = wire.points.iter().map(|at| (at.x(), at.y())).collect();
    if wire.from == end {
        bends.reverse();
    }
    bends.push(place);
    Some(bends)
}

/// Gesto em andamento com o botão principal.
#[derive(Clone, Debug, PartialEq)]
enum Gesture {
    Move {
        start: Vec2,
        delta: Xy,
    },
    Frame {
        start: Vec2,
    },
    /// Uma ferramenta de dois pontos, com o primeiro já escolhido.
    Tool {
        start: Pos2,
    },
    Pan,
}

/// Maior seleção cujos fios são retraçados durante o arraste. Acima disso, o cálculo não caberia em
/// um quadro, e só os contornos acompanham o ponteiro.
const LIVE: usize = 20;

/// Distância, em pontos de tela, a partir da qual um clique vira arraste.
const DRAG: f32 = 6.0;

/// Menor lado, em unidades de grade, da área que a ferramenta de ampliar aceita.
const SMALLEST_ZOOM: f32 = 0.5;

/// Estado da área de desenho. Não faz parte do projeto.
#[derive(Default)]
pub struct Canvas {
    pub selection: Selection,
    pub tool: Tool,
    /// Componentes destacados por um diagnóstico.
    pub marked: BTreeSet<ComponentId>,
    /// O que a pessoa escondeu: só some do desenho e do mouse, e o projeto não muda.
    pub layers: Layers,
    /// Se todo terminal mostra seu número. Um terminal renomeado mostra o número sempre.
    pub numbers: bool,
    pub show_values: bool,
    /// Esconde apenas as linhas da grade.
    pub hide_grid: bool,
    /// Só o desenho, para a folha impressa, sem as marcas que ajudam a editar.
    technical: bool,
    view: View,
    gesture: Option<Gesture>,
    fitted: bool,
    /// Ponto que deve ficar visível no próximo quadro, quando a área já for conhecida.
    reveal: Option<Xy>,
    preview: Option<Preview>,
    /// O cursor de grade, quando está ligado.
    cursor: Option<Xy>,
    /// O terminal em foco pelo teclado.
    terminal: Option<Endpoint>,
    /// Se a última ação veio do teclado. A prévia e as dicas seguem o dispositivo em uso.
    keyed: bool,
    /// As ligações do desenho, guardadas enquanto um leitor de tela está em uso.
    wired: Option<reader::Wired>,
    /// Por onde o cursor de grade passou, para o leitor de tela.
    trail: reader::Trail,
    /// Se o leitor de tela acionou um botão, que é solto no quadro seguinte.
    tapped: bool,
}

/// A simulação em andamento, pronta para dizer o estado de cada componente.
pub struct Running<'a> {
    simulation: Option<&'a Simulation>,
    active: BTreeSet<&'a ComponentId>,
    closed: BTreeSet<&'a ComponentId>,
    latched: BTreeSet<&'a ComponentId>,
    counts: BTreeMap<&'a ComponentId, u32>,
    motions: BTreeMap<&'a ComponentId, Motion>,
    parts: BTreeMap<&'a ComponentId, u8>,
}

impl<'a> Running<'a> {
    pub fn new(simulation: Option<&'a Simulation>) -> Self {
        let active = simulation.iter().flat_map(|found| found.active()).collect();
        // O símbolo mostra o primeiro caminho, e os outros mudam com ele.
        let closed = simulation.iter().flat_map(|found| found.closed());
        let closed = closed.filter(|(_, path)| *path == 0).map(|(id, _)| id).collect();
        let latched = simulation.iter().flat_map(|found| found.latched()).collect();
        let counts = simulation.iter().flat_map(|found| found.counts()).collect();
        let motions = simulation.iter().flat_map(|found| found.motors()).collect();
        let mut parts: BTreeMap<&ComponentId, u8> = BTreeMap::new();
        for (id, part) in simulation.iter().flat_map(|found| found.active_parts()) {
            *parts.entry(id).or_default() |= 1 << part.min(7);
        }
        Self { simulation, active, closed, latched, counts, motions, parts }
    }

    pub fn is_on(&self) -> bool {
        self.simulation.is_some()
    }

    /// Sem simulação, o estado de repouso.
    pub fn state(&self, id: &ComponentId, component: &Component) -> State {
        match self.simulation {
            None => State::rest(component),
            Some(found) => State {
                closed: self.closed.contains(id),
                active: self.active.contains(id),
                pressed: found.pressed().contains(id),
                locked: found.locked().contains(id),
                tripped: found.tripped().contains(id),
                latched: self.latched.contains(id),
                count: self.counts.get(id).copied().unwrap_or(0),
                motion: self.motions.get(id).copied().unwrap_or(Motion::STOPPED),
                turn: 0,
                parts: self.parts.get(id).copied().unwrap_or(0),
            },
        }
    }
}

/// O desenho como ficaria depois de uma edição.
struct Preview {
    version: Version,
    edit: Edit,
    /// `None` se a edição seria recusada.
    document: Option<Document>,
}

struct Palette {
    line: Color32,
    weak: Color32,
    grid: Color32,
    grid_major: Color32,
    accent: Color32,
    problem: Color32,
    active: Color32,
    dark: bool,
}

/// A cor do que está em foco ou selecionado.
pub fn accent(visuals: &Visuals) -> Color32 {
    visuals.hyperlink_color
}

impl Palette {
    fn new(visuals: &Visuals) -> Self {
        Self {
            line: visuals.strong_text_color(),
            weak: visuals.text_color(),
            grid: skin(visuals).grid_minor,
            grid_major: skin(visuals).grid_major,
            accent: accent(visuals),
            problem: visuals.error_fg_color,
            dark: visuals.dark_mode,
            active: if visuals.dark_mode {
                Color32::from_rgb(150, 95, 0)
            } else {
                Color32::from_rgb(255, 190, 40)
            },
        }
    }
}

impl Canvas {
    pub fn id() -> Id {
        Id::unique("area de desenho")
    }

    /// Esquece o que se refere ao projeto anterior.
    pub fn reset(&mut self) {
        *self = Self {
            view: self.view,
            layers: std::mem::take(&mut self.layers),
            hide_grid: self.hide_grid,
            numbers: self.numbers,
            show_values: self.show_values,
            ..Self::default()
        };
    }

    /// Coordenadas inteiras sob o ponteiro ou no cursor de teclado.
    pub fn coordinates(&self, ui: &Ui, document: &Document) -> Option<Xy> {
        if self.keyed {
            return self.place(document);
        }
        let pointer = ui.input(|input| input.pointer.latest_pos())?;
        if !self.view.free().contains(pointer) {
            return None;
        }
        let point = self.view.spot(pointer).snap();
        Some((point.x(), point.y()))
    }

    /// Cancela o gesto que não pode continuar depois de trocar de aba.
    pub fn leave_tab(&mut self) {
        self.gesture = None;
        self.preview = None;
        match self.tool {
            Tool::Wire(Some(_)) => self.tool = Tool::Wire(None),
            Tool::Move(Some(_)) => self.tool = Tool::Move(None),
            Tool::Zoom(Some(_)) => self.tool = Tool::Zoom(None),
            Tool::Select
            | Tool::Insert(..)
            | Tool::Wire(None)
            | Tool::Join
            | Tool::Move(None)
            | Tool::Zoom(None)
            | Tool::Pan => {}
        }
    }

    /// O pé do desenho coberto pelo dock da linha de comando.
    pub fn cover(&mut self, height: f32) {
        self.view.cover(height);
    }

    /// Se um ponto da tela está sobre o desenho.
    pub fn covers(&self, at: Pos2) -> bool {
        self.view.free().contains(at)
    }

    /// Solta no desenho o tipo que está na mão, vindo da biblioteca. Fora do desenho, larga-o.
    pub fn drop_at(&mut self, project: &mut ActiveProject, at: Pos2) -> Result<(), ActionError> {
        if self.covers(at) && matches!(self.tool, Tool::Insert(..)) {
            return self.act(project, self.view.spot(at), false);
        }
        self.tool = Tool::Select;
        Ok(())
    }

    /// Amplia ou reduz em torno do meio da área visível.
    pub fn zoom(&mut self, factor: f32) {
        self.view.zoom(self.view.area().center(), factor);
    }

    /// A ampliação em relação à inicial.
    pub fn magnification(&self) -> f32 {
        self.view.scale() / View::default().scale()
    }

    /// Mostra o desenho inteiro no próximo quadro.
    pub fn fit(&mut self) {
        self.fitted = false;
    }

    /// Mostra a seleção no maior tamanho que couber, com uma folga em volta.
    pub fn zoom_selection(&mut self, document: &Document) {
        let Selection { components, junctions, wires } = &self.selection;
        let bodies = components.iter().filter_map(|id| document.components().get(id));
        let joints = junctions.iter().filter_map(|id| document.junctions().get(id));
        let lines = wires.iter().filter_map(|id| document.wires().get(id));
        let spot = |at: Xy| Rect::from_min_max(vec(at).to_pos2(), vec(at).to_pos2());
        let areas = bodies
            .map(view::body)
            .chain(joints.map(|joint| spot((joint.at.x(), joint.at.y()))))
            .chain(lines.flat_map(|wire| view::line(document, wire)).map(spot));
        if let Some(area) = areas.reduce(Rect::union) {
            self.view.zoom_to(area.expand(2.0));
        }
    }

    /// Se o desenho inteiro está na área visível.
    pub fn shows_all(&self, document: &Document) -> bool {
        self.view.shows(document)
    }

    /// Se há um arraste ou um fio começado.
    pub fn is_busy(&self) -> bool {
        self.gesture.is_some()
            || matches!(self.tool, Tool::Wire(Some(_)) | Tool::Move(Some(_)) | Tool::Zoom(Some(_)))
    }

    /// Seleciona e destaca componentes, e traz o primeiro para a área visível.
    pub fn point_out(&mut self, document: &Document, components: BTreeSet<ComponentId>) {
        let first = components.iter().find_map(|id| document.components().get(id));
        self.reveal = first.map(|first| (first.at.x(), first.at.y()));
        self.marked.clone_from(&components);
        self.selection = Selection { components, ..Selection::default() };
    }

    /// Desenha e trata a entrada. Devolve a recusa, se uma ação não foi aceita.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        project: &mut ActiveProject,
        texts: Texts,
    ) -> Option<ActionError> {
        let area = ui.available_rect_before_wrap();
        let response = ui.interact(area, Self::id(), Sense::click_and_drag());
        ui.advance_cursor_after_rect(area);
        self.view.set_area(area);
        if !self.fitted && area.is_positive() {
            self.view.fit(project.editor().document().document());
            self.fitted = true;
        }
        if let Some(at) = self.reveal.take() {
            self.view.reveal(at);
        }
        self.forget_missing(project.editor().document().document());
        self.navigate(ui, &response);
        let asked = self.obey(ui, project);
        let result = if project.simulation().is_some() {
            (self.gesture, self.tool) = (None, Tool::Select);
            (self.cursor, self.terminal) = (None, None);
            self.look_around(ui, &response, project.editor().document().document(), false);
            operate(&self.view, &self.selection, ui, &response, project)
        } else {
            let keys = self.keys(ui, &response, project);
            keys.and(self.pointer(ui, &response, project))
        };
        self.paint(ui, &response, project, texts);
        self.describe(ui, &response, project, texts);
        asked.and(result).err()
    }

    /// Outra pessoa, ou desfazer, pode ter removido o que estava selecionado.
    fn forget_missing(&mut self, document: &Document) {
        let known = |id: &ComponentId| document.components().contains_key(id);
        self.selection.components.retain(known);
        self.marked.retain(known);
        self.selection.junctions.retain(|id| document.junctions().contains_key(id));
        self.selection.wires.retain(|id| document.wires().contains_key(id));
        // O terminal em foco é sempre do componente selecionado.
        self.terminal.take_if(|end| match end {
            Endpoint::Terminal(id, _) => !self.selection.components.contains(id),
            Endpoint::Junction(_) => true,
        });
        if let Tool::Wire(Some(Draft { from: Anchor::Existing(end), .. })) = &self.tool
            && view::position(document, end).is_none()
        {
            self.tool = Tool::Select;
        }
        if matches!(self.tool, Tool::Move(Some(_))) && self.selection == Selection::default() {
            self.tool = Tool::Move(None);
        }
    }

    /// Roda do mouse amplia. Botão do meio ou direito arrasta o desenho.
    fn navigate(&mut self, ui: &Ui, response: &Response) {
        let Some(at) = response.hover_pos() else { return };
        ui.input(|input| {
            let scroll = input.smooth_scroll_delta();
            let trackpad = matches!(
                input.scroll_source(),
                Some(MouseWheelSource::Trackpad | MouseWheelSource::Momentum)
            );
            if trackpad || input.modifiers.shift {
                self.view.pan(scroll);
            } else if scroll.y != 0.0 {
                self.view.zoom(at, (scroll.y / 250.0).exp());
            }
            self.view.zoom(at, input.zoom_delta());
            if input.pointer.middle_down() || input.pointer.secondary_down() {
                self.view.pan(input.pointer.delta());
            }
        });
    }

    /// Gira o componente que está sendo inserido ou a seleção.
    pub fn rotate(&mut self, project: &mut ActiveProject) -> Result<(), ActionError> {
        if let Tool::Insert(_, rotation) = &mut self.tool {
            *rotation = rotation.clockwise();
        } else if !self.selection.components.is_empty() {
            project.perform(&Action::Edit(Edit::Rotate(self.selection.components.clone())))?;
        }
        Ok(())
    }

    /// Remove a seleção.
    pub fn remove(&mut self, project: &mut ActiveProject) -> Result<(), ActionError> {
        if self.selection != Selection::default() {
            let selection = std::mem::take(&mut self.selection);
            project.perform(&Action::Edit(Edit::Remove(selection)))?;
        }
        Ok(())
    }

    fn pointer(
        &mut self,
        ui: &Ui,
        response: &Response,
        project: &mut ActiveProject,
    ) -> Result<(), ActionError> {
        let (pressed, released, at, lost, modifiers) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_released(),
                input.pointer.latest_pos(),
                left(&input.events),
                input.modifiers,
            )
        });
        if lost {
            self.gesture = None;
        }
        if ui.input(|input| input.pointer.delta() != Vec2::ZERO) {
            self.keyed = false;
        }
        let Some(at) = at else { return Ok(()) };
        // Na borda do dock, o `egui` entrega o clique também ao que está embaixo.
        if pressed && response.contains_pointer() && ui.ctx().layer_id_at(at) == Some(ui.layer_id())
        {
            response.request_focus();
            self.press(project, at, modifiers)?;
        }
        if let Some(Gesture::Move { start, delta }) = &mut self.gesture {
            let moved = self.view.to_drawing(at) - *start;
            *delta = (view::round(moved.x), view::round(moved.y));
        }
        if self.gesture == Some(Gesture::Pan) {
            self.view.pan(ui.input(|input| input.pointer.delta()));
        }
        if released && let Some(gesture) = self.gesture.take() {
            self.release(project, gesture, at)?;
        }
        Ok(())
    }

    fn press(
        &mut self,
        project: &mut ActiveProject,
        at: Pos2,
        modifiers: Modifiers,
    ) -> Result<(), ActionError> {
        self.marked.clear();
        (self.keyed, self.terminal) = (false, None);
        if self.tool == Tool::Select {
            self.select(project.editor().document().document(), at, modifiers);
            return Ok(());
        }
        if self.tool == Tool::Pan {
            self.gesture = Some(Gesture::Pan);
            return Ok(());
        }
        if matches!(self.tool, Tool::Wire(None) | Tool::Move(None) | Tool::Zoom(None)) {
            self.gesture = Some(Gesture::Tool { start: at });
        }
        self.act(project, self.view.spot(at), modifiers.shift)
    }

    /// Usa a ferramenta atual em um lugar. Com `again`, a de inserir continua na mão.
    fn act(
        &mut self,
        project: &mut ActiveProject,
        spot: Spot,
        again: bool,
    ) -> Result<(), ActionError> {
        let document = project.editor().document().document();
        match std::mem::take(&mut self.tool) {
            Tool::Insert(kind, rotation) => {
                let Some(label) = suggest_label(document, &kind) else { return Ok(()) };
                let insert = Edit::Insert { kind: kind.clone(), label, at: spot.snap(), rotation };
                let inserted = project.perform(&Action::Edit(insert));
                // Depois de uma recusa, dá para tentar em outro lugar.
                if again || inserted.is_err() {
                    self.tool = Tool::Insert(kind, rotation);
                }
                self.selection = inserted?;
            }
            Tool::Wire(None) => {
                let (from, start) = view::anchor(document, spot, &self.layers);
                self.tool = Tool::Wire(Some(Draft { from, start, bends: vec![] }));
            }
            Tool::Wire(Some(draft)) => self.extend_wire(project, draft, spot)?,
            Tool::Join => {
                let (_, (x, y)) = view::anchor(document, spot, &self.layers);
                self.selection = project.perform(&Action::Edit(Edit::Join(view::point((x, y)))))?;
            }
            Tool::Move(None) => {
                let base = spot.snap();
                self.tool = Tool::Move(None);
                if self.selection == Selection::default() {
                    // Sem seleção, move o que estiver no ponto de partida.
                    let hit = view::hit_with(document, spot, &self.layers);
                    self.selection = hit.map(chosen).unwrap_or_default();
                }
                if self.selection != Selection::default() {
                    self.tool = Tool::Move(Some((base.x(), base.y())));
                }
            }
            Tool::Move(Some(base)) => {
                if let Some(edit) = self.moved(base, spot) {
                    let moved = project.perform(&Action::Edit(edit));
                    // Depois de uma recusa, dá para tentar em outro lugar.
                    if moved.is_err() {
                        self.tool = Tool::Move(Some(base));
                    }
                    moved?;
                } else {
                    self.tool = Tool::Move(Some(base));
                }
            }
            Tool::Zoom(None) => self.tool = Tool::Zoom(Some(spot.exact_place())),
            Tool::Zoom(Some(corner)) => {
                let area = Rect::from_two_pos(corner.to_pos2(), spot.exact_place().to_pos2());
                if area.width() < SMALLEST_ZOOM || area.height() < SMALLEST_ZOOM {
                    self.tool = Tool::Zoom(Some(corner));
                } else {
                    self.view.zoom_to(area);
                }
            }
            Tool::Pan => self.tool = Tool::Pan,
            Tool::Select => {}
        }
        Ok(())
    }

    /// A seleção levada do ponto de partida até um lugar. `None` se ela ficaria onde está.
    fn moved(&self, base: Xy, spot: Spot) -> Option<Edit> {
        let to = spot.snap();
        let (dx, dy) = (to.x() - base.0, to.y() - base.1);
        let selection = self.selection.clone();
        ((dx, dy) != (0, 0)).then_some(Edit::Move { selection, dx, dy })
    }

    fn select(&mut self, document: &Document, at: Pos2, modifiers: Modifiers) {
        let start = self.view.to_drawing(at);
        let add = modifiers.shift || modifiers.command;
        let hit = view::hit_with(document, self.view.spot(at), &self.layers);
        let mut picked = Selection::default();
        match hit {
            Some(Hit::Terminal(end, place)) => {
                let draft = Draft { from: Anchor::Existing(end), start: place, bends: vec![] };
                self.tool = Tool::Wire(Some(draft));
                self.gesture = Some(Gesture::Tool { start: at });
                return;
            }
            Some(Hit::Component(id)) => picked.components.insert(id),
            Some(Hit::Junction(id, _)) => picked.junctions.insert(id),
            Some(Hit::Wire(id)) => picked.wires.insert(id),
            None => {
                if !add {
                    self.selection = picked;
                }
                self.gesture = Some(Gesture::Frame { start });
                return;
            }
        };
        if self.choose(picked, add) {
            self.gesture = Some(Gesture::Move { start, delta: (0, 0) });
        }
    }

    /// Muda a seleção. Devolve se o que foi escolhido ficou nela.
    fn choose(&mut self, picked: Selection, add: bool) -> bool {
        let Selection { components, junctions, wires } = &self.selection;
        let already = picked.components.is_subset(components)
            && picked.junctions.is_subset(junctions)
            && picked.wires.is_subset(wires);
        match (add, already) {
            (true, true) => {
                self.selection.components.retain(|id| !picked.components.contains(id));
                self.selection.junctions.retain(|id| !picked.junctions.contains(id));
                self.selection.wires.retain(|id| !picked.wires.contains(id));
                return false;
            }
            (true, false) => extend(&mut self.selection, picked),
            // Arrastar um elemento já selecionado leva a seleção inteira.
            (false, true) => {}
            (false, false) => self.selection = picked,
        }
        true
    }

    fn release(
        &mut self,
        project: &mut ActiveProject,
        gesture: Gesture,
        at: Pos2,
    ) -> Result<(), ActionError> {
        match gesture {
            Gesture::Move { delta: (0, 0), .. } => {}
            Gesture::Move { delta: (dx, dy), .. } => {
                let selection = self.selection.clone();
                project.perform(&Action::Edit(Edit::Move { selection, dx, dy }))?;
            }
            Gesture::Frame { start } => {
                let frame = Rect::from_two_pos(start.to_pos2(), self.view.to_drawing(at).to_pos2());
                let document = project.editor().document().document();
                extend(&mut self.selection, inside(document, frame, &self.layers));
            }
            Gesture::Tool { start } => {
                // Um clique simples deixa a ferramenta presa ao ponteiro, e o próximo continua.
                let begun = matches!(
                    self.tool,
                    Tool::Wire(Some(_)) | Tool::Move(Some(_)) | Tool::Zoom(Some(_))
                );
                if begun && start.distance(at) > DRAG {
                    self.act(project, self.view.spot(at), false)?;
                }
            }
            Gesture::Pan => {}
        }
        Ok(())
    }

    /// Termina o fio em um terminal, junção ou outro fio. Em um lugar vazio, acrescenta um vértice.
    /// Um segundo clique no mesmo lugar termina ali.
    fn extend_wire(
        &mut self,
        project: &mut ActiveProject,
        draft: Draft,
        spot: Spot,
    ) -> Result<(), ActionError> {
        let document = project.editor().document().document();
        let (to, place) = view::anchor(document, spot, &self.layers);
        let last = draft.bends.last().copied().unwrap_or(draft.start);
        let empty = matches!(to, Anchor::At(_))
            && !matches!(view::hit_with(document, spot, &self.layers), Some(Hit::Wire(_)));
        if place == draft.start && draft.bends.is_empty() {
            self.tool = Tool::Wire(Some(draft));
            return Ok(());
        }
        let connect = draft.connect(to, place);
        if empty && place != last {
            // O vértice fica com o caminho que a prévia mostrou.
            let change = project.preview(&connect);
            let bends = match &change {
                Ok(change) => route_to(change, place),
                Err(_) => None,
            };
            let kept = bends.map(|bends| Draft { bends, ..draft.clone() });
            self.tool = Tool::Wire(Some(kept.unwrap_or(draft)));
            return change.map(drop);
        }
        project.perform(&Action::Edit(connect)).map(drop)
    }

    /// O desenho depois da edição, ou `None` se ela seria recusada. O cálculo só se repete quando
    /// algo muda.
    fn preview(&mut self, project: &mut ActiveProject, edit: Edit) -> Option<&Document> {
        let version = project.version();
        let same = |old: &Preview| old.version == version && old.edit == edit;
        if !self.preview.as_ref().is_some_and(same) {
            let mut document = project.editor().document().document().clone();
            let change = project.preview(&edit).ok();
            let applied = change.and_then(|change| document.apply(&change).ok());
            self.preview = Some(Preview { version, edit, document: applied.map(|()| document) });
        }
        self.preview.as_ref()?.document.as_ref()
    }

    /// A edição que aconteceria se o botão fosse solto ou clicado agora, ou com `Enter`.
    fn planned(&self, document: &Document, spot: Spot) -> Option<Edit> {
        match (&self.gesture, &self.tool) {
            (Some(Gesture::Move { delta: (0, 0), .. }), _) => None,
            (Some(Gesture::Move { delta: (dx, dy), .. }), _) => {
                Some(Edit::Move { selection: self.selection.clone(), dx: *dx, dy: *dy })
            }
            (_, Tool::Wire(Some(draft))) => {
                let (to, place) = view::anchor(document, spot, &self.layers);
                (place != draft.start).then(|| draft.connect(to, place))
            }
            (_, Tool::Insert(kind, rotation)) => {
                let label = suggest_label(document, kind)?;
                let (kind, rotation) = (kind.clone(), *rotation);
                Some(Edit::Insert { kind, label, at: spot.snap(), rotation })
            }
            (_, Tool::Move(Some(base))) => self.moved(*base, spot),
            (
                _,
                Tool::Wire(None)
                | Tool::Join
                | Tool::Select
                | Tool::Move(None)
                | Tool::Zoom(_)
                | Tool::Pan,
            ) => None,
        }
    }

    fn paint(&mut self, ui: &Ui, response: &Response, project: &mut ActiveProject, texts: Texts) {
        let painter = ui.painter_at(self.view.area());
        let palette = Palette::new(ui.visuals());
        painter.rect_filled(self.view.area(), 0, skin(ui.visuals()).viewport);
        if !self.hide_grid {
            self.paint_grid(&painter, &palette);
        }
        self.scenery(ui, project.editor().document().document(), texts);
        if project.simulation().is_some() {
            let document = project.editor().document().document();
            self.paint_wires(&painter, &palette, document, texts);
            self.paint_components(&painter, &palette, document, project.simulation(), texts);
            let over = response.hover_pos().and_then(|at| button_at(document, &self.view, at));
            if over.is_some() {
                ui.set_cursor_icon(CursorIcon::PointingHand);
            }
        } else {
            let pointer = ui.input(|input| input.pointer.latest_pos());
            // Um gesto que sai da área continua valendo ao soltar, então a prévia também.
            let follows = |at: &Pos2| self.gesture.is_some() || self.view.area().contains(*at);
            let pointer = pointer.filter(|at| !self.keyed && follows(at));
            let base = Arc::clone(project.editor().document());
            let spot = if self.keyed {
                self.place(base.document()).map(Spot::exact)
            } else {
                pointer.map(|at| self.view.spot(at))
            };
            let planned = spot.and_then(|spot| self.planned(base.document(), spot));
            let live = self.selection.components.len() <= LIVE
                || !matches!(planned, Some(Edit::Move { .. }));
            let shown = match &planned {
                Some(edit) if live => self.preview(project, edit.clone()).cloned(),
                Some(_) | None => None,
            };
            let document = shown.as_ref().unwrap_or(base.document());
            self.paint_wires(&painter, &palette, document, texts);
            self.paint_components(&painter, &palette, document, None, texts);
            if let Some(edit) = planned.filter(|_| shown.is_none()) {
                let color = if live { palette.problem } else { palette.accent };
                self.paint_outline(&painter, color, base.document(), &edit);
            }
            if let Some(at) = pointer {
                self.paint_tool(ui, response, &painter, &palette, base.document(), at);
            }
            self.paint_focus(&painter, &palette, base.document());
        }
        if response.has_focus() {
            let stroke = Stroke::new(2.0, palette.accent);
            painter.rect_stroke(self.view.area(), 0, stroke, StrokeKind::Inside);
        }
    }

    /// Mostra onde ficaria o que não pode ser mostrado pronto.
    fn paint_outline(&self, painter: &Painter, color: Color32, document: &Document, edit: &Edit) {
        let stroke = Stroke::new(2.0, color);
        let ink = Ink { line: color, active: color, dark: false };
        if let Edit::Move { selection, dx, dy } = edit {
            for component in
                selection.components.iter().filter_map(|id| document.components().get(id))
            {
                let at = view::point((component.at.x() + dx, component.at.y() + dy));
                let moved = Component { at, ..component.clone() };
                symbol::draw(painter, &self.view, &moved, RenderMode::Editor, ink);
            }
        } else if let Edit::Insert { kind, label, at, rotation } = edit {
            let (kind, label) = (kind.clone(), label.clone());
            let (at, rotation) = (*at, *rotation);
            let ghost = Component {
                kind,
                label,
                at,
                rotation,
                coil: None,
                color: None,
                delays: None,
                display: Default::default(),
                numbers: BTreeMap::new(),
            };
            symbol::draw(painter, &self.view, &ghost, RenderMode::Editor, ink);
        } else if let (Edit::Connect { points, .. }, Tool::Wire(Some(draft))) = (edit, &self.tool) {
            let line = [draft.start].into_iter().chain(points.iter().map(|at| (at.x(), at.y())));
            let line = line.map(|at| self.view.to_screen(vec(at))).collect();
            painter.line(line, stroke);
        }
    }

    #[expect(clippy::cast_precision_loss, reason = "só as linhas visíveis são desenhadas")]
    fn paint_grid(&self, painter: &Painter, palette: &Palette) {
        let step = if self.view.scale() < 9.0 { 5 } else { 1 };
        let (from, to) = (
            self.view.to_drawing(self.view.area().min),
            self.view.to_drawing(self.view.area().max),
        );
        let stroke = |line: f32| {
            let major = line.rem_euclid(5.0) == 0.0;
            Stroke::new(1.0, if major { palette.grid_major } else { palette.grid })
        };
        let lines = |from: f32, to: f32| {
            (view::round(from).div_euclid(step)..=view::round(to).div_euclid(step))
                .map(move |line| (line * step) as f32)
        };
        for x in lines(from.x, to.x) {
            painter.vline(
                self.view.to_screen(vec2(x, 0.0)).x,
                self.view.area().y_range(),
                stroke(x),
            );
        }
        for y in lines(from.y, to.y) {
            painter.hline(
                self.view.area().x_range(),
                self.view.to_screen(vec2(0.0, y)).y,
                stroke(y),
            );
        }
    }

    /// A sigla do condutor, no meio do trecho mais longo do fio. A cor não basta para distingui-lo.
    fn paint_mark(&self, painter: &Painter, palette: &Palette, line: &[Xy], mark: &str) {
        let size = self.view.scale() * 0.7;
        let length = |pair: &&[Xy]| (pair[1].0 - pair[0].0).abs() + (pair[1].1 - pair[0].1).abs();
        let Some(longest) = line.windows(2).max_by_key(length) else { return };
        if size < 6.0 || length(&longest) < 2 {
            return;
        }
        let middle = (vec(longest[0]) + vec(longest[1])) / 2.0;
        let (horizontal, at) = (longest[0].1 == longest[1].1, self.view.to_screen(middle));
        let (align, shift) = if horizontal {
            (Align2::CENTER_BOTTOM, vec2(0.0, -2.0))
        } else {
            (Align2::LEFT_CENTER, vec2(4.0, 0.0))
        };
        let font = FontId::proportional(size.clamp(9.0, 18.0));
        painter.text(at + shift, align, mark, font, palette.weak);
    }

    fn paint_wires(&self, painter: &Painter, palette: &Palette, document: &Document, texts: Texts) {
        // Mesma espessura dos símbolos, para que o desenho tenha um só peso de linha.
        let width = symbol::line_px(self.view.scale());
        let mut degree: BTreeMap<&Endpoint, usize> = BTreeMap::new();
        for (id, wire) in document.wires() {
            if self.layers.hides_wire(wire) {
                continue;
            }
            for end in wire.ends() {
                *degree.entry(end).or_default() += 1;
            }
            let selected = self.selection.wires.contains(id);
            let kind = wire.conductor.as_ref().map(|conductor| conductor.as_str());
            let tint =
                kind.and_then(tint::conductor_index).and_then(|i| tint::conductor(i, palette.dark));
            let color = if selected { palette.accent } else { tint.unwrap_or(palette.line) };
            let stroke = Stroke::new(if selected { width * 2.0 } else { width }, color);
            let points = view::line(document, wire);
            let line = points.iter().map(|at| self.view.to_screen(vec(*at)));
            painter.line(line.collect(), stroke);
            if let Some(kind) = kind {
                self.paint_mark(painter, palette, &points, texts.conductor_mark(kind));
            }
        }
        let radius = (self.view.scale() * 0.22).clamp(2.0, 7.0);
        // Dois fios em um terminal estão ligados entre si, como em uma junção.
        for (end, _) in degree.iter().filter(|(_, wires)| **wires > 1) {
            if let (Endpoint::Terminal(..), Some(at)) = (end, view::position(document, end)) {
                painter.circle_filled(self.view.to_screen(vec(at)), radius, palette.line);
            }
        }
        for (id, junction) in document.junctions() {
            let end = Endpoint::Junction(id.clone());
            if self.layers.hides_junction(document, id) {
                continue;
            }
            let wires = degree.get(&end).copied().unwrap_or_default();
            let at = self.view.to_screen(vec((junction.at.x(), junction.at.y())));
            let selected = self.selection.junctions.contains(id);
            let color = if selected { palette.accent } else { palette.line };
            match wires {
                // Ponta solta, que a verificação informa como aviso.
                0 | 1 => painter.circle_stroke(at, radius, Stroke::new(width, palette.problem)),
                2 if !selected => painter.circle_filled(at, width, color),
                _ => painter.circle_filled(at, radius, color),
            };
        }
    }

    fn paint_components(
        &self,
        painter: &Painter,
        palette: &Palette,
        document: &Document,
        simulation: Option<&Simulation>,
        texts: Texts,
    ) {
        let running = Running::new(simulation);
        let visible = self.view.area().expand(self.view.scale() * 8.0);
        let wired: BTreeSet<_> = document.wires().values().flat_map(|wire| wire.ends()).collect();
        for (id, component) in document.components() {
            let center = self.view.to_screen(vec((component.at.x(), component.at.y())));
            if !visible.contains(center) || self.layers.hides_component(component) {
                continue;
            }
            let mut state = running.state(id, component);
            // Só um motor girando à vista pede outros quadros. O de passo para onde o pulso o
            // deixou.
            if state.motion.spin != Spin::Stopped && state.motion.steps.is_none() {
                state.turn = ring_turn(painter.ctx().input(|input| input.time));
                painter.ctx().request_repaint_after(FRAME);
            }
            let frame = |color, width| {
                let body = view::body(component);
                let [min, max] = [body.min, body.max].map(|at| self.view.to_screen(at.to_vec2()));
                let stroke = Stroke::new(width, color);
                painter.rect_stroke(Rect::from_min_max(min, max), 3, stroke, StrokeKind::Outside);
            };
            if self.marked.contains(id) {
                frame(palette.problem, 3.0);
            } else if self.selection.components.contains(id) {
                frame(palette.accent, 2.0);
            }
            let ink = Ink { line: palette.line, active: palette.active, dark: palette.dark };
            let mode = if running.is_on() {
                RenderMode::Simulation(state)
            } else if self.technical {
                RenderMode::Technical
            } else {
                RenderMode::Editor
            };
            symbol::draw(painter, &self.view, component, mode, ink);
            let mut note = note(document, component, state, running.is_on(), texts);
            if self.show_values {
                let values = component
                    .display
                    .iter()
                    .filter(|(field, _)| *field != argio_app::model::DisplayField::Note)
                    .map(|(_, value)| value);
                for value in values {
                    let (text, _) = note.get_or_insert_with(|| (String::new(), false));
                    if !text.is_empty() {
                        text.push_str(" · ");
                    }
                    text.push_str(value);
                }
            }
            self.paint_label(painter, palette, component, note);
            self.paint_numbers(painter, palette, component);
            if mode.marks_terminals() {
                for (name, at) in terminals(component) {
                    let end = name.try_into().map(|name| Endpoint::Terminal(id.clone(), name));
                    if end.is_ok_and(|end| !wired.contains(&end)) {
                        let radius = (self.view.scale() * 0.2).clamp(2.0, 6.0);
                        let stroke = Stroke::new(1.5, palette.accent);
                        painter.circle_stroke(self.view.to_screen(vec(at)), radius, stroke);
                    }
                }
            }
        }
    }

    /// O número de cada terminal, ao lado dele e para fora do corpo: o que a pessoa escolheu, ou o
    /// nome do catálogo. Sem a opção ligada, só aparecem os que ela renomeou.
    fn paint_numbers(&self, painter: &Painter, palette: &Palette, component: &Component) {
        let size = self.view.scale() * 0.55;
        if size < 7.0 {
            return;
        }
        let center = vec((component.at.x(), component.at.y()));
        for (name, at) in terminals(component) {
            let number =
                TerminalKey::try_from(name).ok().and_then(|key| component.numbers.get(&key));
            if !self.numbers && number.is_none() {
                continue;
            }
            let text = number.map_or(name, |number| number.as_str());
            let at = vec(at);
            let (dx, dy) = (at.x - center.x, at.y - center.y);
            // Para o lado em que o terminal está: de lado o texto fica ao lado, em cima ou embaixo
            // fica acima ou abaixo.
            let (offset, align) = if dx.abs() > dy.abs() {
                if dx > 0.0 {
                    (vec2(0.4, 0.0), Align2::LEFT_CENTER)
                } else {
                    (vec2(-0.4, 0.0), Align2::RIGHT_CENTER)
                }
            } else if dy > 0.0 {
                (vec2(0.0, 0.45), Align2::CENTER_TOP)
            } else {
                (vec2(0.0, -0.45), Align2::CENTER_BOTTOM)
            };
            let font = FontId::proportional(size.clamp(8.0, 14.0));
            let color = if number.is_some() { palette.line } else { palette.weak };
            painter.text(self.view.to_screen(at + offset), align, text, font, color);
        }
    }

    fn paint_label(
        &self,
        painter: &Painter,
        palette: &Palette,
        component: &Component,
        note: Option<(String, bool)>,
    ) {
        let size = self.view.scale() * 0.8;
        if size < 6.0 {
            return;
        }
        let center = vec((component.at.x(), component.at.y()));
        let vertical = component.rotation.degrees().is_multiple_of(180);
        // O rótulo fica ao lado do desenho, ou acima dele, e não sobre ele.
        let body = view::body(component);
        let (right, up, down) =
            (body.max.x - center.x, center.y - body.min.y, body.max.y - center.y);
        // Os fios de comando saem todos pela direita, então o texto vai para a esquerda.
        let commanded = find(&component.kind).is_some_and(|found| {
            let role = found.role;
            matches!(
                role,
                ElectricalRole::Starter { .. } | ElectricalRole::Converter { commanded: true, .. }
            )
        });
        let (label, below) = if vertical && commanded && component.rotation == Rotation::R0 {
            let x = body.min.x - center.x - 0.2;
            ((vec2(x, -0.1), Align2::RIGHT_BOTTOM), (vec2(x, 0.0), Align2::RIGHT_TOP))
        } else if vertical {
            // Um terminal ao lado, como a saída de um detector, também pede espaço.
            let side = terminals(component)
                .map(|(_, at)| i16::try_from(at.0 - component.at.x()).unwrap_or(0))
                .max()
                .map_or(0.0, |dx| f32::from(dx) + 0.5);
            let x = (right + 0.2).max(1.4).max(side);
            ((vec2(x, -0.1), Align2::LEFT_BOTTOM), (vec2(x, 0.0), Align2::LEFT_TOP))
        } else {
            let (above, under) = ((up + 0.2).max(1.5), (down + 0.2).max(1.4));
            ((vec2(0.0, -above), Align2::CENTER_BOTTOM), (vec2(0.0, under), Align2::CENTER_TOP))
        };
        let write = |(offset, align): (Vec2, Align2), text: &str, size: f32, color| {
            let font = FontId::proportional(size.clamp(9.0, 22.0));
            painter.text(self.view.to_screen(center + offset), align, text, font, color);
        };
        write(label, component.label.as_str(), size, palette.line);
        if let Some((note, problem)) = note {
            let color = if problem { palette.problem } else { palette.weak };
            write(below, &note, size * 0.8, color);
        }
    }

    /// O retângulo de uma seleção ou de uma ampliação, de um canto até um ponto da tela.
    fn paint_frame(&self, painter: &Painter, palette: &Palette, corner: Vec2, to: Pos2) {
        let frame = Rect::from_two_pos(self.view.to_screen(corner), to);
        painter.rect_filled(frame, 0, palette.accent.gamma_multiply(0.1));
        painter.rect_stroke(frame, 0, Stroke::new(1.0, palette.accent), StrokeKind::Inside);
    }

    fn paint_tool(
        &self,
        ui: &Ui,
        response: &Response,
        painter: &Painter,
        palette: &Palette,
        document: &Document,
        at: Pos2,
    ) {
        if let Some(Gesture::Frame { start }) = &self.gesture {
            self.paint_frame(painter, palette, *start, at);
        }
        if let Tool::Zoom(Some(corner)) = &self.tool {
            self.paint_frame(painter, palette, *corner, at);
        }
        let ring = |at: Xy| {
            let radius = (self.view.scale() * 0.4).clamp(5.0, 12.0);
            let stroke = Stroke::new(2.0, palette.accent);
            painter.circle_stroke(self.view.to_screen(vec(at)), radius, stroke);
        };
        if self.tool == Tool::Pan {
            if response.contains_pointer() {
                let held = self.gesture == Some(Gesture::Pan);
                ui.set_cursor_icon(if held { CursorIcon::Grabbing } else { CursorIcon::Grab });
            }
            return;
        }
        if response.contains_pointer() {
            scenery::crosshair(painter, at, palette.weak);
            ui.set_cursor_icon(CursorIcon::None);
        }
        match &self.tool {
            Tool::Move(Some(base)) => ring(*base),
            Tool::Insert(..) | Tool::Move(None) | Tool::Zoom(_) | Tool::Pan => {}
            Tool::Wire(_) | Tool::Join => {
                ring(view::anchor(document, self.view.spot(at), &self.layers).1);
            }
            Tool::Select => {
                if self.gesture.is_none()
                    && response.hovered()
                    && let Some(Hit::Terminal(_, place)) =
                        view::hit_with(document, self.view.spot(at), &self.layers)
                {
                    ring(place);
                }
            }
        }
    }

    #[cfg(test)]
    pub fn area(&self) -> Rect {
        self.view.area()
    }

    /// A parte do desenho que o dock não cobre.
    #[cfg(test)]
    pub fn visible(&self) -> Rect {
        self.view.free()
    }

    /// Posição na tela, para os testes.
    #[cfg(test)]
    pub fn screen(&self, at: Xy) -> Pos2 {
        self.view.to_screen(vec(at))
    }
}

/// Intervalo entre os quadros da animação de um motor.
const FRAME: std::time::Duration = std::time::Duration::from_millis(50);

/// Quanto o anel de um motor rodou no instante `time`, em segundos: meia volta por segundo. As duas
/// setas são iguais, então 180 graus fecham o ciclo.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "o resto da divisão fica entre 0 e 180"
)]
fn ring_turn(time: f64) -> u16 {
    (time * 180.0).rem_euclid(180.0) as u16
}

/// Texto abaixo do rótulo, e se ele aponta um problema.
/// O que se escreve sob o rótulo: a sigla da cor, se o componente tem uma, e o estado.
fn note(
    document: &Document,
    component: &Component,
    state: State,
    running: bool,
    texts: Texts,
) -> Option<(String, bool)> {
    let state = state_note(document, component, state, running, texts);
    let Some(color) = &component.color else { return state };
    let mark = texts.color_mark(color.as_str());
    match state {
        Some((text, problem)) => Some((format!("{mark} {text}"), problem)),
        None => Some((mark.to_owned(), false)),
    }
}

/// O que um motor faz, em palavras: o sentido, a ligação e o defeito, se houver.
pub(crate) fn motion_text(motion: Motion, texts: Texts) -> String {
    let spin = match motion.spin {
        Spin::Stopped => texts.stopped(),
        Spin::Right => texts.turning_right(),
        Spin::Left => texts.turning_left(),
        Spin::On => texts.turning(),
    };
    let connection = motion.connection.map(|found| match found {
        Connection::Star => texts.star(),
        Connection::Delta => texts.delta(),
    });
    let fault = motion.fault.map(|found| match found {
        Fault::MissingPhase => texts.fault_missing_phase(),
        Fault::RepeatedPhase => texts.fault_repeated_phase(),
        Fault::Winding => texts.fault_winding(),
        Fault::Unearthed => texts.fault_unearthed(),
        Fault::MissingField => texts.fault_missing_field(),
        Fault::BothWindings => texts.fault_both_windings(),
        Fault::RotorOpen => texts.fault_rotor_open(),
        Fault::MissingCapacitor => texts.fault_missing_capacitor(),
        Fault::WrongCurrent => texts.fault_wrong_current(),
    });
    let speed = motion.speed.map(|found| match found {
        Speed::Low => texts.speed_low(),
        Speed::High => texts.speed_high(),
    });
    let steps = motion.steps.map(|found| texts.steps_at(&found.to_string()));
    let words = [Some(spin), speed, connection, fault].into_iter().flatten().map(str::to_owned);
    words.chain(steps).collect::<Vec<_>>().join(", ")
}

fn state_note(
    document: &Document,
    component: &Component,
    state: State,
    running: bool,
    texts: Texts,
) -> Option<(String, bool)> {
    let role = find(&component.kind)?.role;
    match role {
        ElectricalRole::Contact { .. } => match &component.coil {
            None => Some((texts.unlinked().to_owned(), true)),
            Some(coil) => {
                let coil = document.components().get(coil)?.label.as_str();
                // `K1.1` já diz de quem é.
                let named = component.label.as_str().strip_prefix(coil);
                let clear = named.is_some_and(|rest| rest.starts_with('.'));
                (!clear).then(|| (coil.to_owned(), false))
            }
        },
        ElectricalRole::Coil { .. }
        | ElectricalRole::Relay { .. }
        | ElectricalRole::Solenoid { .. }
            if running && state.active =>
        {
            Some((texts.energized().to_owned(), false))
        }
        ElectricalRole::Latch { .. } | ElectricalRole::Impulse { .. }
            if running && state.latched =>
        {
            Some((texts.retained().to_owned(), false))
        }
        ElectricalRole::Counter { .. } if running => {
            Some((texts.counter_value(&state.count.to_string()), false))
        }
        ElectricalRole::Motor { .. } if running => Some((motion_text(state.motion, texts), false)),
        ElectricalRole::Lamp { .. } if running && state.active => {
            Some((texts.lit().to_owned(), false))
        }
        ElectricalRole::Sounder { .. } if running && state.active => {
            Some((texts.sounding().to_owned(), false))
        }
        ElectricalRole::Resistor { .. } if running && state.active => {
            Some((texts.conducting().to_owned(), false))
        }
        ElectricalRole::Transformer { .. } if running && state.active => {
            Some((texts.energized().to_owned(), false))
        }
        ElectricalRole::Starter { .. } | ElectricalRole::Converter { .. }
            if running && state.active =>
        {
            Some((texts.switched_on().to_owned(), false))
        }
        ElectricalRole::Brake { .. } if running && state.active => {
            Some((texts.brake_released().to_owned(), false))
        }
        ElectricalRole::ResistorBank { .. } if running && state.parts != 0 => {
            Some((texts.conducting().to_owned(), false))
        }
        ElectricalRole::Emitter { .. } if running && state.active => {
            Some((texts.emitting().to_owned(), false))
        }
        ElectricalRole::Button { actuator: Actuator::Selector, .. } if state.locked => {
            Some((texts.selector_first().to_owned(), false))
        }
        ElectricalRole::Button { actuator: Actuator::Selector, .. } if state.tripped => {
            Some((texts.selector_second().to_owned(), false))
        }
        ElectricalRole::Button {
            actuator: Actuator::Breaker | Actuator::Residual | Actuator::Overload,
            ..
        } if state.tripped => Some((texts.tripped().to_owned(), true)),
        ElectricalRole::Button { actuator: Actuator::FuseDisconnector, .. } if state.tripped => {
            Some((texts.blown().to_owned(), true))
        }
        ElectricalRole::Button { actuator: Actuator::Fuse, .. } if state.locked => {
            Some((texts.blown().to_owned(), false))
        }
        ElectricalRole::Button { actuator: Actuator::Breaker | Actuator::Residual, .. }
            if state.locked =>
        {
            Some((texts.switched_on().to_owned(), false))
        }
        ElectricalRole::Button {
            actuator: Actuator::Disconnector | Actuator::FuseDisconnector,
            ..
        } => None,
        ElectricalRole::Button {
            actuator: Actuator::Rotary | Actuator::Manual | Actuator::Limit,
            ..
        } if state.locked => Some((texts.actuated().to_owned(), false)),
        ElectricalRole::Button { actuator: Actuator::Detector(_), .. } if state.locked => {
            Some((texts.detected().to_owned(), false))
        }
        ElectricalRole::Button { .. } if state.locked => Some((texts.locked().to_owned(), false)),
        ElectricalRole::Button { .. }
        | ElectricalRole::Block { .. }
        | ElectricalRole::Through { .. }
        | ElectricalRole::Coil { .. }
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
        | ElectricalRole::Source { .. }
        | ElectricalRole::Mains { .. }
        | ElectricalRole::Pole { .. } => None,
    }
}

/// Só o elemento encontrado. Um terminal vale pelo componente dele.
fn chosen(hit: Hit) -> Selection {
    let mut picked = Selection::default();
    match hit {
        Hit::Terminal(Endpoint::Terminal(id, _), _) | Hit::Component(id) => {
            picked.components.insert(id);
        }
        Hit::Terminal(Endpoint::Junction(id), _) | Hit::Junction(id, _) => {
            picked.junctions.insert(id);
        }
        Hit::Wire(id) => {
            picked.wires.insert(id);
        }
    }
    picked
}

fn extend(selection: &mut Selection, more: Selection) {
    selection.components.extend(more.components);
    selection.junctions.extend(more.junctions);
    selection.wires.extend(more.wires);
}

/// Componentes, junções e fios inteiramente dentro do retângulo.
fn inside(document: &Document, frame: Rect, layers: &Layers) -> Selection {
    let within = |at: Xy| frame.contains(vec(at).to_pos2());
    let components = document.components().iter();
    let junctions = document.junctions().iter();
    let wires = document.wires().iter();
    Selection {
        components: components
            .filter(|(_, component)| {
                !layers.hides_component(component) && within((component.at.x(), component.at.y()))
            })
            .map(|(id, _)| id.clone())
            .collect(),
        junctions: junctions
            .filter(|(id, junction)| {
                !layers.hides_junction(document, id) && within((junction.at.x(), junction.at.y()))
            })
            .map(|(id, _)| id.clone())
            .collect(),
        wires: wires
            .filter(|(_, wire)| {
                !layers.hides_wire(wire) && view::line(document, wire).into_iter().all(within)
            })
            .map(|(id, _)| id.clone())
            .collect(),
    }
}

/// Se a janela perdeu o foco ou o ponteiro saiu dela.
fn left(events: &[Event]) -> bool {
    events.iter().any(|event| matches!(event, Event::WindowFocused(false) | Event::PointerGone))
}

/// `Tab`, setas e `Esc` agem no desenho, e não na troca de foco.
fn keep_keys(ui: &Ui, response: &Response) {
    let filter =
        EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true };
    ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, filter));
}

fn button_at(document: &Document, view: &View, at: Pos2) -> Option<ComponentId> {
    let at = view.to_drawing(at).to_pos2();
    let mut components = document.components().iter();
    let found = components.find(|(_, c)| is_button(c) && view::body(c).expand(0.4).contains(at));
    found.map(|(id, _)| id.clone())
}

fn is_button(component: &Component) -> bool {
    let role = find(&component.kind).map(|definition| definition.role);
    matches!(role, Some(ElectricalRole::Button { .. }))
}

/// O acionamento com Shift: dispara uma proteção que admite disparo, e trava os demais botões.
fn alternate(document: &Document, id: ComponentId) -> Action {
    let component = document.components().get(&id);
    let role = component.and_then(|component| find(&component.kind)).map(|found| found.role);
    if matches!(role, Some(ElectricalRole::Button { actuator, .. }) if actuator.trips()) {
        Action::Trip(id)
    } else {
        Action::ToggleLock(id)
    }
}

/// Solta o botão que o dispositivo mantém pressionado.
fn held(project: &ActiveProject, origin: Origin) -> Option<Action> {
    let id = project.simulation()?.held_by(origin)?;
    Some(Action::Release(id.clone(), origin))
}

/// Aciona os botões do circuito durante a simulação.
#[expect(clippy::wildcard_enum_match_arm, reason = "os outros eventos do egui não interessam")]
fn operate(
    view: &View,
    selection: &Selection,
    ui: &Ui,
    response: &Response,
    project: &mut ActiveProject,
) -> Result<(), ActionError> {
    if response.has_focus() {
        keep_keys(ui, response);
    }
    let focused = response.has_focus();
    let over = response.contains_pointer();
    let events = ui.input(|input| input.events.clone());
    // Cada evento é tratado na ordem em que ocorreu. Um quadro pode trazer vários.
    for event in events {
        let document = project.editor().document().document();
        let action = match event {
            Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers } => {
                if pressed && over {
                    response.request_focus();
                    button_at(document, view, pos).map(|id| {
                        if modifiers.shift {
                            alternate(document, id)
                        } else {
                            Action::Press(id, Origin::Pointer)
                        }
                    })
                } else {
                    held(project, Origin::Pointer)
                }
            }
            Event::Key { key: Key::Space, pressed: false, .. } => held(project, Origin::Keyboard),
            Event::Key { key: Key::Space, repeat: false, modifiers, .. } if focused => {
                let mut chosen = selection.components.iter();
                let chosen =
                    chosen.find(|id| document.components().get(*id).is_some_and(is_button));
                chosen.cloned().map(|id| {
                    if modifiers.shift {
                        alternate(document, id)
                    } else {
                        Action::Press(id, Origin::Keyboard)
                    }
                })
            }
            Event::WindowFocused(false) | Event::PointerGone => Some(Action::ReleaseUnlocked),
            _ => None,
        };
        if let Some(action) = action {
            project.perform(&action)?;
        }
        if project.simulation().is_none() {
            break;
        }
    }
    Ok(())
}
