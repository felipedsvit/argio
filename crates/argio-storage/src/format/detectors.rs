//! Os detectores de três e quatro fios tiveram terminais mudados de lugar na versão 21. Num arquivo
//! anterior, cada fio ganha um vértice onde o terminal ficava. O traçado que a pessoa desenhou
//! continua o mesmo, e só o pedaço até o terminal novo é acrescentado.

use argio_domain::{
    Component, ComponentId, Endpoint, Junction, JunctionId, MAX_POINTS, MAX_POINTS_PER_WIRE, Point,
    Wire, WireId,
};
use std::collections::BTreeMap;

/// Distância do centro de um componente a partir da qual nenhum terminal dele fica na altura do
/// centro do outro. O maior deslocamento do catálogo é 3.
const BEYOND_TERMINALS: i32 = 4;

/// Onde o terminal ficava até a versão 20 e onde fica agora, sem rotação. `None` se não mudou.
fn moved(kind: &str, terminal: &str) -> Option<[(i32, i32); 2]> {
    let mut parts = kind.split('.');
    let (Some("detector"), Some(_), Some(output), Some(contact), None) =
        (parts.next(), parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    match (output, contact, terminal) {
        ("npn" | "pnp", _, "BN") => Some([(-1, -2), (0, -2)]),
        ("npn" | "pnp", _, "BU") => Some([(-1, 2), (0, 2)]),
        ("npn", "no" | "nc", "BK") => Some([(2, -1), (2, 0)]),
        ("pnp", "no" | "nc", "BK") => Some([(2, 1), (2, 0)]),
        _ => None,
    }
}

/// O lugar no desenho de um deslocamento do componente. `None` fora da área permitida.
fn place(component: &Component, offset: (i32, i32)) -> Option<Point> {
    let (x, y) = component.rotation.apply(offset);
    Point::new(component.at.x() + x, component.at.y() + y).ok()
}

/// Liga os fios de um arquivo anterior à versão 21 ao lugar novo dos terminais. As conexões são
/// pelo nome do terminal e não mudam. Perto do limite de vértices, o fio fica sem o vértice.
pub(super) fn reconnect(
    components: &[(ComponentId, Component)],
    junctions: &[(JunctionId, Junction)],
    wires: &mut [(WireId, Wire)],
) {
    let components: BTreeMap<_, _> = components.iter().map(|(id, part)| (id, part)).collect();
    let junctions: BTreeMap<_, _> = junctions.iter().map(|(id, at)| (id, at.at)).collect();
    let mut total: usize = wires.iter().map(|(_, wire)| wire.points.len()).sum();
    for (_, wire) in wires {
        for is_start in [true, false] {
            let (near, far) =
                if is_start { (&wire.from, &wire.to) } else { (&wire.to, &wire.from) };
            let Endpoint::Terminal(id, terminal) = near else { continue };
            let Some(component) = components.get(id) else { continue };
            let Some(offsets) = moved(component.kind.as_str(), terminal.as_str()) else { continue };
            let [Some(old), Some(new)] = offsets.map(|offset| place(component, offset)) else {
                continue;
            };
            let next = if is_start { wire.points.first() } else { wire.points.last() };
            let is_aligned = |at: Point| {
                if old.x() == new.x() { at.x() == new.x() } else { at.y() == new.y() }
            };
            let passes_by = match (next, far) {
                (Some(next), _) => is_aligned(*next),
                (None, Endpoint::Junction(id)) => {
                    junctions.get(id).is_some_and(|at| is_aligned(*at))
                }
                // Sem conhecer os terminais do outro tipo, basta saber que ele está longe na
                // direção do pedaço novo: o fio reto só pode seguir por ela.
                (None, Endpoint::Terminal(id, _)) => components.get(id).is_some_and(|other| {
                    let distance = if old.x() == new.x() {
                        (other.at.y() - old.y()).abs()
                    } else {
                        (other.at.x() - old.x()).abs()
                    };
                    distance >= BEYOND_TERMINALS
                }),
            };
            if passes_by {
                // O vértice que coincide com o terminal novo sobra.
                if next == Some(&new) {
                    wire.points.remove(if is_start { 0 } else { wire.points.len() - 1 });
                    total -= 1;
                }
            } else if wire.points.len() < MAX_POINTS_PER_WIRE && total < MAX_POINTS {
                wire.points.insert(if is_start { 0 } else { wire.points.len() }, old);
                total += 1;
            }
        }
    }
}
