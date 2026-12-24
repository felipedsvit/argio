//! Enquadramento do desenho e o que está em cada lugar dele.

use crate::layers::Layers;
use crate::symbol;
use argio_app::editor::Anchor;
use argio_app::model::{
    Component, ComponentId, Document, Endpoint, JunctionId, MAX_COORDINATE, Point, Wire, WireId,
    terminals,
};
use eframe::egui::{Pos2, Rect, Vec2, vec2};

/// Posição em unidades de grade.
pub type Xy = (i32, i32);

/// Limites do zoom, em pontos por unidade de grade.
const SCALES: std::ops::RangeInclusive<f32> = 2.0..=60.0;

/// Parte visível do desenho.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Ponto do desenho no centro da área.
    center: Vec2,
    /// Pontos de tela por unidade de grade.
    scale: f32,
    /// Área na tela.
    area: Rect,
    /// Quanto do pé da área está coberto, e não serve para enquadrar nem para mostrar.
    covered: f32,
}

impl Default for View {
    fn default() -> Self {
        Self { center: vec2(12.0, 10.0), scale: 18.0, area: Rect::ZERO, covered: 0.0 }
    }
}

impl View {
    /// Muda a área sem tirar do lugar o que já está na tela, como ao abrir um painel.
    pub fn set_area(&mut self, area: Rect) {
        if self.area.is_positive() {
            self.center += (area.center() - self.area.center()) / self.scale;
        }
        self.area = area;
    }

    pub fn area(&self) -> Rect {
        self.area
    }

    pub fn cover(&mut self, height: f32) {
        self.covered = height;
    }

    /// A área que se vê.
    pub fn free(&self) -> Rect {
        let mut free = self.area;
        free.max.y = (free.max.y - self.covered).max(free.min.y);
        free
    }

    /// Põe um ponto do desenho no centro do que se vê.
    fn center_on(&mut self, at: Vec2) {
        self.center = at + (self.area.center() - self.free().center()) / self.scale;
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn to_screen(self, at: Vec2) -> Pos2 {
        self.area.center() + (at - self.center) * self.scale
    }

    pub fn to_drawing(self, at: Pos2) -> Vec2 {
        self.center + (at - self.area.center()) / self.scale
    }

    /// O lugar do desenho sob o ponteiro. Com pouco zoom, o alcance cresce no desenho para continuar
    /// fácil de acertar na tela.
    pub fn spot(self, at: Pos2) -> Spot {
        Spot { at: self.to_drawing(at), reach: (7.0 / self.scale).clamp(0.35, 1.2) }
    }

    pub fn pan(&mut self, delta: Vec2) {
        self.center -= delta / self.scale;
    }

    /// Amplia mantendo no lugar o que está sob o ponteiro.
    pub fn zoom(&mut self, at: Pos2, factor: f32) {
        let fixed = self.to_drawing(at);
        self.scale = (self.scale * factor).clamp(*SCALES.start(), *SCALES.end());
        self.center = fixed - (at - self.area.center()) / self.scale;
    }

    /// Mostra uma área do desenho no maior tamanho que couber, até `scale`.
    pub fn show_box(&mut self, bounds: Rect, scale: f32) {
        let free = self.free();
        let fits = (free.width() / bounds.width()).min(free.height() / bounds.height());
        self.scale = fits.min(scale);
        self.center_on(bounds.center().to_vec2());
    }

    /// Mostra uma área do desenho no maior tamanho que couber, dentro dos limites da ampliação.
    pub fn zoom_to(&mut self, bounds: Rect) {
        self.show_box(bounds, *SCALES.end());
        self.scale = self.scale.max(*SCALES.start());
    }

    /// Mostra o desenho inteiro.
    pub fn fit(&mut self, document: &Document) {
        let Some(bounds) = bounds(document) else {
            *self = Self { area: self.area, covered: self.covered, ..Self::default() };
            return;
        };
        // Dos lados também ficam os textos ao lado dos símbolos.
        let size = bounds.size() + vec2(12.0, 6.0);
        let free = self.free();
        let scale = (free.width() / size.x).min(free.height() / size.y);
        self.scale = scale.clamp(*SCALES.start(), 24.0);
        self.center_on(bounds.center().to_vec2());
    }

    /// Se o desenho inteiro, com os símbolos das pontas, está na área visível.
    pub fn shows(&self, document: &Document) -> bool {
        bounds(document).is_none_or(|bounds| {
            let bounds = bounds.expand(2.0);
            let corners = [bounds.min, bounds.max].map(|at| self.to_screen(at.to_vec2()));
            corners.iter().all(|at| self.free().contains(*at))
        })
    }

    /// Traz um ponto para o centro, se ele não estiver visível.
    pub fn reveal(&mut self, at: Xy) {
        let free = self.free();
        let margin = (self.scale * 3.0).min(free.size().min_elem() / 4.0);
        if !free.shrink(margin).contains(self.to_screen(vec(at))) {
            self.center_on(vec(at));
        }
    }
}

/// Onde uma ferramenta age no desenho, e a que distância ela alcança terminais, junções e fios.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    at: Vec2,
    reach: f32,
}

impl Spot {
    /// Um ponto da grade escolhido pelo teclado. Só alcança o que está exatamente nele.
    pub fn exact(at: Xy) -> Self {
        Self { at: vec(at), reach: 0.1 }
    }

    /// O ponto do desenho, sem encaixar na grade.
    pub fn exact_place(self) -> Vec2 {
        self.at
    }

    /// O ponto da grade mais próximo, dentro dos limites do formato.
    pub fn snap(self) -> Point {
        point((round(self.at.x), round(self.at.y)))
    }
}

/// Se há algo do desenho nesta área. Compara pontos, com folga para os símbolos e os textos deles.
pub fn touches(document: &Document, area: Rect) -> bool {
    let area = area.expand(3.0);
    points(document).any(|at| area.contains(at))
}

/// Os componentes, as junções e os vértices.
fn points(document: &Document) -> impl Iterator<Item = Pos2> {
    let components = document.components().values().map(|component| component.at);
    let junctions = document.junctions().values().map(|junction| junction.at);
    let bends = document.wires().values().flat_map(|wire| wire.points.iter().copied());
    components.chain(junctions).chain(bends).map(|at| vec((at.x(), at.y())).to_pos2())
}

pub fn bounds(document: &Document) -> Option<Rect> {
    let mut all = points(document);
    let first = all.next()?;
    Some(all.fold(Rect::from_min_max(first, first), |mut bounds, at| {
        bounds.extend_with(at);
        bounds
    }))
}

#[expect(clippy::cast_precision_loss, reason = "as coordenadas vão até 100.002")]
pub fn vec((x, y): Xy) -> Vec2 {
    vec2(x as f32, y as f32)
}

#[expect(clippy::cast_possible_truncation, reason = "a conversão satura, e `point` limita o valor")]
pub fn round(value: f32) -> i32 {
    value.round() as i32
}

/// Leva uma posição para dentro dos limites do formato.
pub fn point((x, y): Xy) -> Point {
    let limit = |value: i32| value.clamp(-MAX_COORDINATE, MAX_COORDINATE);
    Point::new(limit(x), limit(y)).unwrap_or_default()
}

/// Linha de um fio, com as extremidades.
pub fn line(document: &Document, wire: &Wire) -> Vec<Xy> {
    let bends = wire.points.iter().map(|point| (point.x(), point.y()));
    let (from, to) = (position(document, &wire.from), position(document, &wire.to));
    from.into_iter().chain(bends).chain(to).collect()
}

/// Onde fica um terminal ou uma junção.
pub fn position(document: &Document, end: &Endpoint) -> Option<Xy> {
    match end {
        Endpoint::Junction(id) => {
            document.junctions().get(id).map(|junction| (junction.at.x(), junction.at.y()))
        }
        Endpoint::Terminal(id, name) => {
            let mut found = terminals(document.components().get(id)?);
            found.find(|(terminal, _)| *terminal == name.as_str()).map(|(_, at)| at)
        }
    }
}

/// Onde ficam os terminais de um componente.
pub fn ends_of(component: &Component) -> impl Iterator<Item = (f32, f32)> {
    terminals(component).map(|(_, at)| (vec(at).x, vec(at).y))
}

/// Os terminais de um componente, com a posição de cada um.
pub fn ends(id: &ComponentId, component: &Component) -> impl Iterator<Item = (Endpoint, Xy)> {
    terminals(component)
        .filter_map(|(name, at)| Some((Endpoint::Terminal(id.clone(), name.try_into().ok()?), at)))
}

/// Área sensível de um símbolo, em unidades de grade. Cobre o desenho e o acionamento, medidos
/// pela caneta dos símbolos, e gira com o componente.
pub fn body(component: &Component) -> Rect {
    let area = symbol::sensitive(component).turned(component.rotation);
    let at = vec((component.at.x(), component.at.y()));
    let corner = |x, y| (at + vec2(x, y)).to_pos2();
    Rect::from_min_max(corner(area.min_x, area.min_y), corner(area.max_x, area.max_y))
}

/// O que está em um lugar do desenho.
#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Terminal(Endpoint, Xy),
    Junction(JunctionId, Xy),
    Component(ComponentId),
    Wire(WireId),
}

/// Procura o elemento mais próximo. Terminais e junções têm prioridade, por serem menores.
pub fn hit(document: &Document, spot: Spot) -> Option<Hit> {
    hit_with(document, spot, &Layers::default())
}

/// Como [`hit`], sem os fios e componentes que as camadas escondem.
pub fn hit_with(document: &Document, Spot { at, reach }: Spot, layers: &Layers) -> Option<Hit> {
    let distance = |to: Xy| (vec(to) - at).length();
    let shown = |component: &&Component| !layers.hides_component(component);
    let ends =
        document.components().iter().filter(|(_, c)| shown(c)).flat_map(|(id, component)| {
            terminals(component).filter_map(move |(name, place)| {
                let name = name.try_into().ok()?;
                Some((Hit::Terminal(Endpoint::Terminal(id.clone(), name), place), distance(place)))
            })
        });
    let joints = document.junctions().iter().filter(|(id, _)| !layers.hides_junction(document, id));
    let joints = joints.map(|(id, junction)| {
        let place = (junction.at.x(), junction.at.y());
        (Hit::Junction(id.clone(), place), distance(place))
    });
    let nearest = |hits: &mut dyn Iterator<Item = (Hit, f32)>| {
        let hits = hits.filter(|(_, distance)| *distance <= reach);
        hits.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(hit, _)| hit)
    };
    nearest(&mut ends.chain(joints))
        .or_else(|| {
            let mut components = document.components().iter().rev();
            let found = components
                .find(|(_, component)| shown(component) && body(component).contains(at.to_pos2()));
            found.map(|(id, _)| Hit::Component(id.clone()))
        })
        .or_else(|| {
            let wires = document.wires().iter().filter(|(_, wire)| !layers.hides_wire(wire));
            nearest(
                &mut wires.map(|(id, wire)| {
                    (Hit::Wire(id.clone()), nearest_on(&line(document, wire), at).1)
                }),
            )
        })
}

/// Onde um fio termina se for solto nesta posição, e o ponto correspondente.
pub fn anchor(document: &Document, spot: Spot, layers: &Layers) -> (Anchor, Xy) {
    let free = || {
        let at = spot.snap();
        (Anchor::At(at), (at.x(), at.y()))
    };
    match hit_with(document, spot, layers) {
        Some(Hit::Terminal(end, place)) => (Anchor::Existing(end), place),
        Some(Hit::Junction(id, place)) => (Anchor::Existing(Endpoint::Junction(id)), place),
        Some(Hit::Wire(id)) => {
            let Some(wire) = document.wires().get(&id) else { return free() };
            let line = line(document, wire);
            let place = nearest_on(&line, spot.at).0;
            let place = (round(place.x), round(place.y));
            if passes(&line, place) {
                return (Anchor::At(point(place)), place);
            }
            // Um trecho inclinado pode não passar pela grade. As pontas do fio são a mesma rede.
            let ends = wire.ends().into_iter();
            let ends = ends.filter_map(|end| Some((end.clone(), position(document, end)?)));
            let far = |to: Xy| (vec(to) - spot.at).length();
            let nearest = ends.min_by(|a, b| far(a.1).total_cmp(&far(b.1)));
            nearest.map_or_else(free, |(end, place)| (Anchor::Existing(end), place))
        }
        Some(Hit::Component(_)) | None => free(),
    }
}

/// O ponto da linha mais próximo, e a distância até ele.
fn nearest_on(line: &[Xy], at: Vec2) -> (Vec2, f32) {
    let onto = |a: Vec2, b: Vec2| {
        let along = b - a;
        let length = along.length_sq();
        let share = if length > 0.0 { ((at - a).dot(along) / length).clamp(0.0, 1.0) } else { 0.0 };
        a + along * share
    };
    let places = line.windows(2).map(|pair| onto(vec(pair[0]), vec(pair[1])));
    let measured = places.map(|place| (place, (place - at).length()));
    measured.min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((Vec2::ZERO, f32::INFINITY))
}

/// Se a linha passa exatamente pelo ponto.
fn passes(line: &[Xy], at: Xy) -> bool {
    line.windows(2).any(|pair| {
        let [a, b] = [pair[0], pair[1]].map(|(x, y)| (i64::from(x), i64::from(y)));
        let at = (i64::from(at.0), i64::from(at.1));
        let within = |a: i64, b: i64, at: i64| (a.min(b)..=a.max(b)).contains(&at);
        (b.0 - a.0) * (at.1 - a.1) == (b.1 - a.1) * (at.0 - a.0)
            && within(a.0, b.0, at.0)
            && within(a.1, b.1, at.1)
    })
}

/// Vértices de um fio novo: sai do símbolo na direção do terminal e só faz trechos retos.
pub fn bends(from: Xy, to: Xy) -> Vec<Xy> {
    if from.0 == to.0 || from.1 == to.1 {
        return vec![];
    }
    let middle = i32::midpoint(from.1, to.1);
    if middle == from.1 || middle == to.1 {
        return vec![(from.0, to.1)];
    }
    vec![(from.0, middle), (to.0, middle)]
}
