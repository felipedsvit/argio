use crate::Halt;
use crate::compiler::{Circuit, Driver};
use crate::network::{Nets, edges_between};
use argio_catalog::ContactState;
use argio_domain::ComponentId;
use std::collections::BTreeSet;

/// Cargas ativas e o próximo estado das bobinas para uma configuração de contatos.
pub(crate) struct Evaluation {
    pub(crate) loads: Vec<bool>,
    pub(crate) coils: Vec<bool>,
}

/// Avalia uma configuração (ADR-004, passo 3), sem alterar o estado anterior das bobinas.
pub(crate) fn evaluate(
    circuit: &Circuit,
    pressed: &BTreeSet<ComponentId>,
    coils: &[bool],
) -> Result<Evaluation, Halt> {
    let closed = || {
        circuit.switches.iter().filter(|s| {
            let acted = match s.driver {
                Driver::Button => pressed.contains(&s.id),
                Driver::Coil(coil) => coils[coil],
            };
            match s.rest {
                ContactState::Open => acted,
                ContactState::Closed => !acted,
            }
        })
    };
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
    let mut next = vec![false; circuit.coils.len()];
    for (load, &active) in circuit.loads.iter().zip(&loads) {
        if let Some(coil) = load.coil {
            next[coil] = active;
        }
    }
    Ok(Evaluation { loads, coils: next })
}

fn short_path<'a>(
    circuit: &Circuit,
    closed: impl Iterator<Item = &'a crate::compiler::Switch>,
) -> Vec<ComponentId> {
    let (positive, negative) = circuit.poles;
    if positive == negative {
        return Vec::new();
    }
    let closed: Vec<_> = closed.collect();
    let edges: Vec<_> = closed.iter().map(|s| s.nets).collect();
    let on_path = edges_between(circuit.nets, &edges, positive, negative);
    closed.iter().zip(on_path).filter(|(_, on)| *on).map(|(s, _)| s.id.clone()).collect()
}
