use crate::engine::evaluate;
use crate::{Circuit, Halt};
use argio_domain::ComponentId;
use std::collections::{BTreeSet, HashMap};

/// Simulação em execução, sempre em um estado estável.
///
/// Um evento que não estabiliza consome a sessão. Assim, um estado parcial nunca fica visível.
pub struct Session {
    circuit: Circuit,
    coils: Vec<bool>,
    loads: Vec<bool>,
    switches: Vec<bool>,
}

impl Session {
    /// Inicia com os botões soltos e as bobinas desenergizadas, e espera a estabilização.
    ///
    /// # Errors
    ///
    /// [`Halt`] se o repouso já tiver curto, cargas em série ou não estabilizar.
    pub fn start(circuit: Circuit) -> Result<Self, Halt> {
        let coils = vec![false; circuit.coils.len()];
        Self { circuit, coils, loads: vec![], switches: vec![] }.press(&BTreeSet::new())
    }

    /// Aplica em um único evento o conjunto completo de botões pressionados.
    ///
    /// Identificadores que não são de botões são ignorados.
    ///
    /// # Errors
    ///
    /// [`Halt`] se alguma configuração, inclusive intermediária, for inválida ou não estabilizar.
    pub fn press(self, pressed: &BTreeSet<ComponentId>) -> Result<Self, Halt> {
        self.act(pressed, &BTreeSet::new())
    }

    /// Aplica em um evento os conjuntos completos de botões acionados e proteções disparadas.
    /// O conjunto de disparos comanda os dispositivos cujos caminhos só mudam ao disparar.
    ///
    /// # Errors
    /// O mesmo que [`Self::press`].
    pub fn act(
        mut self,
        pressed: &BTreeSet<ComponentId>,
        tripped: &BTreeSet<ComponentId>,
    ) -> Result<Self, Halt> {
        let limit = (2 * self.coils.len()).max(64);
        let mut seen: HashMap<Vec<u64>, usize> = HashMap::new();
        for step in 0..limit {
            let next = evaluate(&self.circuit, pressed, tripped, &self.coils)?;
            if next.coils == self.coils {
                self.loads = next.loads;
                self.switches = next.switches;
                return Ok(self);
            }
            seen.insert(pack(&self.coils), step);
            self.coils = next.coils;
            let current = pack(&self.coils);
            if let Some(&first) = seen.get(&current) {
                return Err(Halt::Oscillation(self.unstable(&current, &seen, first)));
            }
        }
        Err(Halt::LimitReached(limit))
    }

    /// Bobinas energizadas, lâmpadas acesas e avisos sonoros tocando, em ordem de identificador.
    pub fn active(&self) -> impl Iterator<Item = &ComponentId> {
        self.circuit.loads.iter().zip(&self.loads).filter(|(_, on)| **on).map(|(load, _)| &load.id)
    }

    /// Caminhos de contatos e botões fechados, em ordem de identificador e de caminho. O número é
    /// a posição do caminho entre os do componente, que tem um só se não for multipolar.
    pub fn closed(&self) -> impl Iterator<Item = (&ComponentId, usize)> {
        let switches = self.circuit.switches.iter().zip(&self.switches);
        switches.filter(|(_, on)| **on).map(|(switch, _)| (&switch.id, switch.path))
    }

    /// Bobinas cujo estado varia dentro do ciclo iniciado no passo `first`.
    fn unstable(
        &self,
        current: &[u64],
        seen: &HashMap<Vec<u64>, usize>,
        first: usize,
    ) -> Vec<ComponentId> {
        let mut varies = vec![0u64; current.len()];
        for (state, _) in seen.iter().filter(|&(_, &step)| step >= first) {
            for (acc, (a, b)) in varies.iter_mut().zip(state.iter().zip(current)) {
                *acc |= a ^ b;
            }
        }
        let coils = self.circuit.coils.iter().enumerate();
        coils
            .filter(|(i, _)| varies[i / 64] >> (i % 64) & 1 == 1)
            .map(|(_, id)| id.clone())
            .collect()
    }
}

/// Um bit por bobina, para guardar a história de um evento sem ocupar um byte por estado.
fn pack(states: &[bool]) -> Vec<u64> {
    states
        .chunks(64)
        .map(|chunk| chunk.iter().enumerate().fold(0, |word, (i, &on)| word | u64::from(on) << i))
        .collect()
}
