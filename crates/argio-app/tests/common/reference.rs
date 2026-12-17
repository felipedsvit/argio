//! O projeto de referência das medidas de desempenho (PRD, CA-13).
//!
//! São 500 componentes e 1.000 fios. Uma fonte alimenta cinco fileiras de ramos, cada um com botão,
//! contato e carga. Um contato só depende de bobinas de ramos anteriores, então o circuito sempre
//! estabiliza, e um acionamento pode se propagar por vários relés.

use serde_json::{Value, json};

/// Botão que liga o primeiro relé, de que os outros ramos dependem.
pub const START: &str = "S2";

const ROWS: i32 = 5;
const COLUMNS: i32 = 33;
const PITCH: i32 = 10;
/// Distância entre as linhas de alimentação de uma fileira, e de uma fileira à seguinte.
const HEIGHT: i32 = 26;
const ROW: i32 = 34;

/// Sorteio com semente fixa: o projeto é sempre o mesmo.
struct Draw(u64);

impl Draw {
    /// Um número menor que `limit` (xorshift64).
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 33).unwrap() % limit
    }
}

#[derive(Default)]
struct Drawing {
    components: Vec<Value>,
    junctions: Vec<Value>,
    wires: Vec<Value>,
    /// Quantos botões, bobinas e lâmpadas já há.
    labels: [usize; 3],
    /// Cada bobina, com a quantidade de contatos dela.
    coils: Vec<(String, usize)>,
}

impl Drawing {
    fn component(&mut self, id: &str, kind: &str, label: &str, (x, y): (i32, i32)) {
        self.components.push(json!({
            "id": id, "type": kind, "label": label, "x": x, "y": y, "rotation": 0, "params": {},
        }));
    }

    fn label(&mut self, letter: char) -> String {
        let place = "SKH".find(letter).unwrap();
        self.labels[place] += 1;
        format!("{letter}{}", self.labels[place])
    }

    fn button(&mut self, id: &str, kind: &str, at: (i32, i32)) {
        let label = self.label('S');
        self.component(id, kind, &label, at);
    }

    fn contact(&mut self, id: &str, kind: &str, coil: usize, at: (i32, i32)) {
        let (owner, count) = &mut self.coils[coil];
        *count += 1;
        let (owner, label) = (owner.clone(), format!("K{}.{count}", coil + 1));
        self.component(id, kind, &label, at);
        self.components.last_mut().unwrap()["coil"] = json!(owner);
    }

    fn junction(&mut self, id: &str, (x, y): (i32, i32)) -> Value {
        self.junctions.push(json!({ "id": id, "x": x, "y": y }));
        json!({ "junction": id })
    }

    fn wire(&mut self, from: &Value, to: &Value, points: &[(i32, i32)]) {
        let points: Vec<_> = points.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect();
        let id = format!("w{:04}", self.wires.len());
        self.wires.push(json!({ "id": id, "from": from, "to": to, "points": points }));
    }
}

fn terminal(id: &str, name: &str) -> Value {
    json!({ "component": id, "terminal": name })
}

/// O conteúdo do arquivo `.aio`.
pub fn reference() -> Vec<u8> {
    let mut draw = Draw(0x00A5_2026_1217);
    let mut drawing = Drawing::default();
    drawing.component("g", "source.dc2", "G1", (-10, HEIGHT / 2));
    let mut rails = [terminal("g", "+"), terminal("g", "-")];
    for branch in 0..ROWS * COLUMNS {
        let (row, step) = (branch / COLUMNS, branch % COLUMNS);
        // As fileiras vão e voltam, para que a ligação entre elas fique sempre em uma ponta.
        let (column, side) = if row % 2 == 0 { (step, -1) } else { (COLUMNS - 1 - step, 1) };
        let (x, top) = ((column + 1) * PITCH, row * ROW);
        let name = |part: &str| format!("r{branch:03}{part}");

        for (pole, rail) in rails.iter_mut().enumerate() {
            let y = top + if pole == 0 { 0 } else { HEIGHT };
            let here = drawing.junction(&name(["p", "n"][pole]), (x, y));
            let away = x + side * if pole == 0 { 4 } else { 8 };
            let corners = match (branch, step) {
                (0, _) => vec![(-10, y)],
                (_, 0) => vec![(away, y - ROW), (away, y)],
                _ => vec![],
            };
            drawing.wire(rail, &here, &corners);
            *rail = here;
        }

        // Dois ramos têm um selo, e outros dois, um contato a mais em série. Assim os totais fecham.
        let sealed = branch == 0 || branch == 100;
        let coil = sealed || draw.below(5) < 2;
        let mut parts = vec![name("a"), name("b")];
        let kind = |choice: usize, kinds: [&'static str; 2]| kinds[choice];
        let contacts = ["contact.aux.no", "contact.aux.nc"];
        let buttons = ["button.momentary.no", "button.momentary.nc"];
        let first = if sealed { 1 } else { draw.below(2) };
        drawing.button(&parts[0], kind(first, buttons), (x, top + 4));
        if sealed {
            drawing.button(&parts[1], buttons[0], (x, top + 10));
        } else {
            let of = draw.below(drawing.coils.len());
            drawing.contact(&parts[1], kind(draw.below(2), contacts), of, (x, top + 10));
        }
        let mut y = top + 16;
        if branch == 60 || branch == 120 {
            let of = draw.below(drawing.coils.len());
            parts.push(name("c"));
            drawing.contact(&name("c"), contacts[0], of, (x, y));
            y += 6;
        }
        let load = name("z");
        let label = drawing.label(if coil { 'K' } else { 'H' });
        drawing.component(&load, if coil { "coil.relay" } else { "lamp.pilot" }, &label, (x, y));
        if coil {
            drawing.coils.push((load.clone(), 0));
        }

        let mut last = rails[0].clone();
        for part in &parts {
            let mut to = terminal(part, "1");
            if sealed && *part == name("b") {
                let [above, below] = [top + 7, top + 13].map(|y| (x, y));
                let [above, below] = [("j", above), ("k", below)]
                    .map(|(part, at)| drawing.junction(&name(part), at));
                drawing.wire(&last, &above, &[]);
                drawing.wire(&terminal(part, "2"), &below, &[]);
                let seal = name("s");
                drawing.contact(&seal, contacts[0], drawing.coils.len() - 1, (x + 5, top + 10));
                drawing.wire(&above, &terminal(&seal, "1"), &[(x + 5, top + 7)]);
                drawing.wire(&terminal(&seal, "2"), &below, &[(x + 5, top + 13)]);
                drawing.wire(&above, &to, &[]);
                last = below;
                continue;
            }
            drawing.wire(&last, &to, &[]);
            to = terminal(part, "2");
            last = to;
        }
        let [enter, leave] = if coil { ["A1", "A2"] } else { ["X1", "X2"] };
        drawing.wire(&last, &terminal(&load, enter), &[]);
        drawing.wire(&terminal(&load, leave), &rails[1], &[]);
    }
    let Drawing { components, junctions, wires, .. } = drawing;
    let file = json!({
        "format": "aio", "version": 1,
        "components": components, "junctions": junctions, "wires": wires,
    });
    serde_json::to_vec_pretty(&file).unwrap()
}
