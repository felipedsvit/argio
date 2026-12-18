use crate::actions::Origin;
use argio_domain::ComponentId;
use argio_simulation::{Circuit, Halt, Session, Warning};
use std::collections::BTreeSet;

/// O que mantém cada botão pressionado.
#[derive(Clone, Default)]
pub(crate) struct Held {
    origins: BTreeSet<(ComponentId, Origin)>,
    locked: BTreeSet<ComponentId>,
    /// Proteções disparadas, ainda não rearmadas.
    tripped: BTreeSet<ComponentId>,
}

impl Held {
    pub(crate) fn press(&mut self, id: &ComponentId, by: Origin) {
        self.locked.remove(id);
        self.origins.insert((id.clone(), by));
    }

    pub(crate) fn release(&mut self, id: &ComponentId, by: Origin) {
        self.origins.remove(&(id.clone(), by));
    }

    /// Um disparo pendente é desfeito primeiro: a proteção é rearmada e continua aberta.
    pub(crate) fn toggle_lock(&mut self, id: &ComponentId) {
        if !self.tripped.remove(id) && !self.locked.remove(id) {
            self.locked.insert(id.clone());
        }
    }

    pub(crate) fn trip(&mut self, id: &ComponentId) {
        self.locked.remove(id);
        self.origins.retain(|(held, _)| held != id);
        self.tripped.insert(id.clone());
    }

    pub(crate) fn reset_trip(&mut self, id: &ComponentId) {
        self.tripped.remove(id);
    }

    pub(crate) fn release_unlocked(&mut self) {
        self.origins.clear();
    }

    pub(crate) fn hold(
        &mut self,
        pressed: &BTreeSet<ComponentId>,
        tripped: &BTreeSet<ComponentId>,
    ) {
        self.origins.clear();
        self.locked = pressed.difference(tripped).cloned().collect();
        self.tripped.clone_from(tripped);
    }

    fn pressed(&self) -> BTreeSet<ComponentId> {
        self.origins.iter().map(|(id, _)| id).chain(&self.locked).cloned().collect()
    }
}

/// A simulação em execução, sempre em um estado estável. As listas saem em ordem de identificador.
pub struct Simulation {
    number: u64,
    session: Session,
    warnings: Vec<Warning>,
    held: Held,
    pressed: BTreeSet<ComponentId>,
}

impl Simulation {
    pub(crate) fn start(number: u64, circuit: Circuit) -> Result<Self, Halt> {
        let warnings = circuit.warnings().to_vec();
        let session = Session::start(circuit)?;
        Ok(Self { number, session, warnings, held: Held::default(), pressed: BTreeSet::new() })
    }

    /// Aplica as mudanças de botões e disparos em um único evento.
    pub(crate) fn update(mut self, change: impl FnOnce(&mut Held)) -> Result<Self, Halt> {
        let tripped = self.held.tripped.clone();
        change(&mut self.held);
        let pressed = self.held.pressed();
        if pressed != self.pressed || tripped != self.held.tripped {
            self.session = self.session.act(&pressed, &self.held.tripped)?;
            self.pressed = pressed;
        }
        Ok(self)
    }

    /// Deixa o tempo passar, como [`Session::wait`].
    pub(crate) fn wait(self, ms: u64) -> Result<Self, Halt> {
        Ok(Self { session: self.session.wait(ms)?, ..self })
    }

    /// Milissegundos desde o início desta simulação.
    pub fn elapsed_ms(&self) -> u64 {
        self.session.elapsed_ms()
    }

    /// Distingue esta simulação das anteriores do mesmo projeto.
    pub fn number(&self) -> u64 {
        self.number
    }

    /// Cargas alimentadas: bobinas, lâmpadas, avisos sonoros, resistores e emissores.
    pub fn active(&self) -> impl Iterator<Item = &ComponentId> {
        self.session.active()
    }

    /// Caminhos de contatos e botões fechados, com a posição do caminho no componente.
    pub fn closed(&self) -> impl Iterator<Item = (&ComponentId, usize)> {
        self.session.closed()
    }

    /// Bobinas biestáveis ligadas, como [`Session::latched`].
    pub fn latched(&self) -> impl Iterator<Item = &ComponentId> {
        self.session.latched()
    }

    /// Contadores e seus valores, como [`Session::counts`].
    pub fn counts(&self) -> impl Iterator<Item = (&ComponentId, u32)> {
        self.session.counts()
    }

    /// Cargas alimentadas, com a posição de cada uma, como [`Session::active_parts`].
    pub fn active_parts(&self) -> impl Iterator<Item = (&ComponentId, usize)> {
        self.session.active_parts()
    }

    /// Motores e como estão, como [`Session::motors`].
    pub fn motors(&self) -> impl Iterator<Item = (&ComponentId, argio_simulation::Motion)> {
        self.session.motors()
    }

    /// Botões pressionados, inclusive os travados.
    pub fn pressed(&self) -> &BTreeSet<ComponentId> {
        &self.pressed
    }

    /// Um botão que este dispositivo mantém pressionado, se houver.
    pub fn held_by(&self, origin: Origin) -> Option<&ComponentId> {
        self.held.origins.iter().find(|(_, by)| *by == origin).map(|(id, _)| id)
    }

    /// Botões travados.
    pub fn locked(&self) -> &BTreeSet<ComponentId> {
        &self.held.locked
    }

    /// Proteções disparadas, ainda não rearmadas.
    pub fn tripped(&self) -> &BTreeSet<ComponentId> {
        &self.held.tripped
    }

    /// Situações suspeitas do esquema, que não impedem a simulação.
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}
