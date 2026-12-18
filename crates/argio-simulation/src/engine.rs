use crate::Halt;
use crate::compiler::{Circuit, Driver, Effect, Switch};
use crate::network::{Nets, edges_between};
use argio_catalog::ContactState;
use argio_domain::ComponentId;
use std::collections::BTreeSet;

/// Chaves fechadas, cargas ativas e o próximo estado das bobinas para uma configuração.
pub(crate) struct Evaluation {
    pub(crate) switches: Vec<bool>,
    pub(crate) loads: Vec<bool>,
    pub(crate) coils: Vec<bool>,
}

/// Avalia uma configuração (ADR-004, passo 3), sem alterar o estado anterior das bobinas. `timed`
/// é o estado de saída de cada contato temporizado.
pub(crate) fn evaluate(
    circuit: &Circuit,
    pressed: &BTreeSet<ComponentId>,
    tripped: &BTreeSet<ComponentId>,
    coils: &[bool],
    timed: &[bool],
) -> Result<Evaluation, Halt> {
    let is_closed = |switch: &Switch| {
        let acted = match switch.driver {
            Driver::Button => pressed.contains(&switch.id),
            Driver::Trip => tripped.contains(&switch.id),
            Driver::Coil(coil) => coils[coil],
            Driver::Timed(timer) => timed[timer],
        };
        match switch.rest {
            ContactState::Open => acted,
            ContactState::Closed => !acted,
        }
    };
    let switches: Vec<_> = circuit.switches.iter().map(is_closed).collect();
    let closed = || circuit.switches.iter().zip(&switches).filter(|(_, on)| **on).map(|(s, _)| s);
    let mut nets = Nets::new(circuit.nets);
    for switch in closed() {
        nets.union(switch.nets.0, switch.nets.1);
    }
    let (positive, negative) = (nets.find(circuit.poles.0), nets.find(circuit.poles.1));
    if positive == negative {
        return Err(Halt::Short(short_path(circuit, closed())));
    }
    let edges: Vec<_> =
        circuit.loads.iter().map(|l| (nets.find(l.nets.0), nets.find(l.nets.1))).collect();
    let loads: Vec<bool> = edges
        .iter()
        .map(|&edge| edge == (positive, negative) || edge == (negative, positive))
        .collect();
    let on_path = edges_between(circuit.nets, &edges, positive, negative);
    let series: Vec<_> = circuit
        .loads
        .iter()
        .zip(loads.iter().zip(on_path))
        .filter(|&(_, (&active, on_path))| on_path && !active)
        .map(|(load, _)| load.id.clone())
        .collect();
    if !series.is_empty() {
        return Err(Halt::Series(series));
    }
    // Uma bobina de relé segue a própria carga. Uma biestável só muda com as suas duas cargas:
    // ligar com o par de ligar, desligar com o de desligar, e desligar vence se os dois.
    let mut next = coils.to_vec();
    let (mut set, mut reset) = (vec![false; coils.len()], vec![false; coils.len()]);
    for (load, &active) in circuit.loads.iter().zip(&loads) {
        match load.effect {
            Effect::Relay(coil) => next[coil] = active,
            Effect::Set(coil) => set[coil] |= active,
            Effect::Reset(coil) => reset[coil] |= active,
            Effect::Lamp | Effect::Count(_) | Effect::Clear(_) => {}
        }
    }
    for ((state, set), reset) in next.iter_mut().zip(&set).zip(&reset) {
        if *reset {
            *state = false;
        } else if *set {
            *state = true;
        }
    }
    Ok(Evaluation { switches, loads, coils: next })
}

fn short_path<'a>(circuit: &Circuit, closed: impl Iterator<Item = &'a Switch>) -> Vec<ComponentId> {
    let (positive, negative) = circuit.poles;
    if positive == negative {
        return Vec::new();
    }
    let closed: Vec<_> = closed.collect();
    let edges: Vec<_> = closed.iter().map(|s| s.nets).collect();
    let on_path = edges_between(circuit.nets, &edges, positive, negative);
    let found: BTreeSet<_> =
        closed.iter().zip(on_path).filter(|(_, on)| *on).map(|(s, _)| s.id.clone()).collect();
    found.into_iter().collect()
}
