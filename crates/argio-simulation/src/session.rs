use crate::compiler::{Circuit, Effect};
use crate::engine::evaluate;
use crate::{Halt, Motion, Spin};
use argio_domain::ComponentId;
use std::collections::{BTreeSet, HashMap};

/// Maior número de mudanças temporizadas em uma única espera. Um temporizador que oscila para
/// sempre com atrasos pequenos encerra aqui, em vez de demorar sem fim.
const MAX_CHANGES: usize = 10_000;

/// Estado de um contato temporizado: a última entrada vista, quando ela mudou e a saída.
#[derive(Clone, Copy)]
struct Timed {
    input: bool,
    since: u64,
    output: bool,
}

/// Simulação em execução, sempre em um estado estável.
///
/// Um evento que não estabiliza consome a sessão. Assim, um estado parcial nunca fica visível. O
/// tempo só avança por [`Session::wait`], e nunca sozinho: o chamador decide quanto.
pub struct Session {
    circuit: Circuit,
    coils: Vec<bool>,
    /// Se a bobina de cada relé de impulsos estava energizada na última avaliação.
    pulsing: Vec<bool>,
    timed: Vec<Timed>,
    loads: Vec<bool>,
    /// O estado de cada motor, em [`Circuit::motors`].
    motors: Vec<Motion>,
    switches: Vec<bool>,
    /// Se a saída de cada conversor existe, em [`Circuit::converters`].
    outputs: Vec<bool>,
    pressed: BTreeSet<ComponentId>,
    tripped: BTreeSet<ComponentId>,
    clock: u64,
    /// Valor de cada contador, em [`Circuit::counters`].
    counts: Vec<u32>,
    /// Se a entrada de contagem de cada contador estava energizada no último estado estável.
    counting: Vec<bool>,
    /// A direção do rotor de cada motor de passo, em oitavos de volta, em [`Circuit::motors`].
    /// Sem bobina energizada, o rotor fica onde está, e a direção guardada continua valendo.
    fields: Vec<Option<u8>>,
    /// A posição de cada motor de passo, em meios-passos, em [`Circuit::motors`].
    steps: Vec<i32>,
}

impl Session {
    /// Inicia com os botões soltos, as bobinas desenergizadas e o relógio em zero, e espera a
    /// estabilização.
    ///
    /// # Errors
    ///
    /// [`Halt`] se o repouso já tiver curto, cargas em série ou não estabilizar.
    pub fn start(circuit: Circuit) -> Result<Self, Halt> {
        let coils = vec![false; circuit.coils.len()];
        let pulsing = coils.clone();
        let timed = vec![Timed { input: false, since: 0, output: false }; circuit.timers.len()];
        let counts = vec![0; circuit.counters.len()];
        let counting = vec![false; circuit.counters.len()];
        let (fields, steps) = (vec![None; circuit.motors.len()], vec![0; circuit.motors.len()]);
        let session = Self {
            circuit,
            coils,
            pulsing,
            timed,
            loads: vec![],
            motors: vec![],
            switches: vec![],
            outputs: vec![],
            pressed: BTreeSet::new(),
            tripped: BTreeSet::new(),
            clock: 0,
            counts,
            counting,
            fields,
            steps,
        };
        session.settle()
    }

    /// Aplica em um único evento o conjunto completo de botões pressionados.
    ///
    /// Identificadores que não são de botões são ignorados.
    ///
    /// Não há disparos neste evento: as proteções disparadas antes voltam ao estado de repouso,
    /// como em [`Self::act`] com um conjunto vazio. Quem acompanha disparos deve usar `act`.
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
        self.pressed.clone_from(pressed);
        self.tripped.clone_from(tripped);
        self.settle()
    }

    /// Deixa o tempo passar por `ms` milissegundos, com os mesmos botões e disparos, e aplica cada
    /// contato temporizado no instante em que ele atua.
    ///
    /// # Errors
    ///
    /// [`Halt`] se alguma mudança não estabilizar, ou se houver mais de 10 000 mudanças temporizadas.
    pub fn wait(mut self, ms: u64) -> Result<Self, Halt> {
        let target = self.clock.saturating_add(ms);
        let mut changes = 0;
        while let Some(at) = self.next_change().filter(|&at| at <= target) {
            changes += 1;
            if changes > MAX_CHANGES {
                return Err(Halt::LimitReached(MAX_CHANGES));
            }
            self.clock = self.clock.max(at);
            self = self.settle()?;
        }
        self.clock = target;
        Ok(self)
    }

    /// Milissegundos desde o início da simulação.
    #[must_use]
    pub fn elapsed_ms(&self) -> u64 {
        self.clock
    }

    /// Cargas alimentadas, como bobinas, lâmpadas e avisos sonoros, e conversores com saída, em
    /// ordem de identificador. Um componente com mais de uma entrada aparece uma vez.
    pub fn active(&self) -> impl Iterator<Item = &ComponentId> {
        let on: BTreeSet<_> = self.active_parts().map(|(id, _)| id).collect();
        on.into_iter()
    }

    /// Cargas alimentadas, com a posição de cada uma entre as do componente: o elemento de um
    /// banco de resistores, ou zero nas cargas únicas. Em ordem de identificador e posição. O
    /// motor monofásico, que gira, não aparece aqui.
    pub fn active_parts(&self) -> impl Iterator<Item = (&ComponentId, usize)> {
        let on: BTreeSet<_> = self
            .circuit
            .loads
            .iter()
            .zip(&self.loads)
            .filter(|(load, on)| {
                let hidden =
                    matches!(load.effect, Effect::Spin | Effect::Input | Effect::Command(_));
                **on && !hidden
            })
            .map(|(load, _)| (&load.id, load.part))
            .chain(self.converting().map(|id| (id, 0)))
            .collect();
        on.into_iter()
    }

    /// Os conversores com saída.
    fn converting(&self) -> impl Iterator<Item = &ComponentId> {
        let converters = self.circuit.converters.iter().zip(&self.outputs);
        converters.filter(|(_, on)| **on).map(|(converter, _)| &converter.id)
    }

    /// Os motores e como estão, em ordem de identificador: parados, girando para um lado ou para o
    /// outro, ou com defeito. Um motor monofásico não aparece em [`Self::active`].
    pub fn motors(&self) -> impl Iterator<Item = (&ComponentId, Motion)> {
        let motors = self.circuit.motors.iter().zip(&self.motors).zip(&self.steps);
        motors.map(|((motor, &motion), &steps)| {
            let steps = motor.kind.steps().then_some(steps);
            (&motor.id, Motion { steps, ..motion })
        })
    }

    /// Bobinas biestáveis ligadas, em ordem de identificador. Ficam ligadas até o par de desligar
    /// ser energizado.
    pub fn latched(&self) -> impl Iterator<Item = &ComponentId> {
        let coils = self.circuit.coils.iter().zip(self.circuit.latching.iter().zip(&self.coils));
        coils.filter(|(_, (latching, on))| **latching && **on).map(|(id, _)| id)
    }

    /// Contadores e seus valores, em ordem de identificador. O valor satura em `u32::MAX`.
    pub fn counts(&self) -> impl Iterator<Item = (&ComponentId, u32)> {
        self.circuit.counters.iter().zip(&self.counts).map(|(id, &count)| (id, count))
    }

    /// Caminhos de contatos e botões fechados, em ordem de identificador e de caminho. O número é
    /// a posição do caminho entre os do componente, que tem um só se não for multipolar.
    pub fn closed(&self) -> impl Iterator<Item = (&ComponentId, usize)> {
        let switches = self.circuit.switches.iter().zip(&self.switches);
        switches.filter(|(_, on)| **on).map(|(switch, _)| (&switch.id, switch.path))
    }

    /// Repete a avaliação até nada mudar, com o relógio atual.
    fn settle(mut self) -> Result<Self, Halt> {
        let limit = (2 * (self.coils.len() + self.timed.len())).max(64);
        let mut seen: HashMap<Vec<u64>, usize> = HashMap::new();
        for step in 0..limit {
            let outputs: Vec<bool> = self.timed.iter().map(|t| t.output).collect();
            let next =
                evaluate(&self.circuit, &self.pressed, &self.tripped, &self.coils, &outputs)?;
            let before = pack(&self.state());
            let coils = self.toggled(next.coils, &next.pulses);
            if coils != self.coils {
                self.coils = coils;
                self.observe();
            } else if !self.flip_due() {
                self.loads = next.loads;
                self.motors = next.motors;
                self.switches = next.switches;
                self.outputs = next.outputs;
                self.count();
                self.step(&next.fields);
                return Ok(self);
            }
            seen.insert(before, step);
            let current = pack(&self.state());
            if let Some(&first) = seen.get(&current) {
                return Err(Halt::Oscillation(self.unstable(&current, &seen, first)));
            }
        }
        Err(Halt::LimitReached(limit))
    }

    /// Troca o estado de cada relé de impulsos cuja bobina passou de desenergizada a energizada.
    fn toggled(&mut self, mut coils: Vec<bool>, pulses: &[bool]) -> Vec<bool> {
        for ((state, was), &now) in coils.iter_mut().zip(&mut self.pulsing).zip(pulses) {
            *state ^= now && !*was;
            *was = now;
        }
        coils
    }

    /// Soma uma energização a cada contador cuja entrada de contagem passou de desenergizada a
    /// energizada desde o último estado estável, e zera os que recebem o comando de zerar. Zerar
    /// vence a contagem.
    fn count(&mut self) {
        let mut counting = vec![false; self.counts.len()];
        let mut clearing = vec![false; self.counts.len()];
        for (load, &on) in self.circuit.loads.iter().zip(&self.loads) {
            match load.effect {
                Effect::Count(counter) => counting[counter] |= on,
                Effect::Clear(counter) => clearing[counter] |= on,
                Effect::Lamp
                | Effect::Spin
                | Effect::Bank
                | Effect::Input
                | Effect::Command(_)
                | Effect::Relay(_)
                | Effect::Set(_)
                | Effect::Reset(_)
                | Effect::Toggle(_) => {}
            }
        }
        let inputs =
            self.counts.iter_mut().zip(&mut self.counting).zip(counting.iter().zip(clearing));
        for ((count, was_counting), (&on, clear)) in inputs {
            if clear {
                *count = 0;
            } else if on && !*was_counting {
                *count = count.saturating_add(1);
            }
            *was_counting = on;
        }
    }

    /// Move cada motor de passo para onde o campo passou a apontar, pelo caminho mais curto: de um
    /// a três oitavos de volta, para os dois lados. Um campo que gira meia volta de uma vez não
    /// diz para que lado, e o rotor fica. O sentido do último passo vira o giro do motor, até o
    /// próximo estado estável.
    fn step(&mut self, fields: &[Option<u8>]) {
        for (index, &now) in fields.iter().enumerate() {
            let (Some(now), Some(before)) = (now, self.fields[index]) else {
                self.fields[index] = now.or(self.fields[index]);
                continue;
            };
            let turn = (now + 8 - before) % 8;
            let moved = match turn {
                far @ 1..=3 => i32::from(far),
                near @ 5..=7 => i32::from(near) - 8,
                _ => 0,
            };
            self.steps[index] += moved;
            // O rotor acompanha o campo, menos quando ele inverte de uma vez.
            if turn != 4 {
                self.fields[index] = Some(now);
            }
            self.motors[index].spin = match moved {
                1.. => Spin::Right,
                0 => Spin::Stopped,
                ..=-1 => Spin::Left,
            };
        }
    }

    /// Registra quando cada entrada de contato temporizado mudou, a partir do relógio atual.
    fn observe(&mut self) {
        for (timer, timed) in self.circuit.timers.iter().zip(&mut self.timed) {
            let input = self.coils[timer.coil];
            if input != timed.input {
                *timed = Timed { input, since: self.clock, output: timed.output };
            }
        }
    }

    /// Atrasos já vencidos viram saída. Devolve se alguma mudou.
    fn flip_due(&mut self) -> bool {
        let clock = self.clock;
        let mut flipped = false;
        for (index, timed) in self.timed.iter_mut().enumerate() {
            let delay = if timed.input {
                self.circuit.timers[index].on
            } else {
                self.circuit.timers[index].off
            };
            if timed.input != timed.output && clock >= timed.since.saturating_add(delay) {
                timed.output = timed.input;
                flipped = true;
            }
        }
        flipped
    }

    /// O instante do próximo atraso que vence, se houver.
    fn next_change(&self) -> Option<u64> {
        self.timed
            .iter()
            .enumerate()
            .filter(|(_, timed)| timed.input != timed.output)
            .map(|(index, timed)| {
                let delay = if timed.input {
                    self.circuit.timers[index].on
                } else {
                    self.circuit.timers[index].off
                };
                timed.since.saturating_add(delay)
            })
            .min()
    }

    /// A configuração que a repetição compara: bobinas, saídas e quais atrasos já venceram. Sem
    /// os atrasos vencidos, duas passagens pelo mesmo estado em instantes diferentes pareceriam
    /// um ciclo.
    fn state(&self) -> Vec<bool> {
        let clock = self.clock;
        let coils = self.coils.iter().copied();
        let outputs = self.timed.iter().map(|t| t.output);
        let due = self.timed.iter().enumerate().map(|(index, t)| {
            let timer = &self.circuit.timers[index];
            let delay = if t.input { timer.on } else { timer.off };
            t.input != t.output && clock >= t.since.saturating_add(delay)
        });
        coils.chain(outputs).chain(due).chain(self.pulsing.iter().copied()).collect()
    }

    /// Bobinas e comandos cujo estado varia dentro do ciclo iniciado no passo `first`.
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
        // Um variador tem dois comandos e aparece uma vez.
        let found: BTreeSet<_> = coils
            .filter(|(i, _)| varies[i / 64] >> (i % 64) & 1 == 1)
            .map(|(_, id)| id.clone())
            .collect();
        found.into_iter().collect()
    }
}

/// Um bit por estado, para guardar a história de um evento sem ocupar um byte por estado.
fn pack(states: &[bool]) -> Vec<u64> {
    states
        .chunks(64)
        .map(|chunk| chunk.iter().enumerate().fold(0, |word, (i, &on)| word | u64::from(on) << i))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use argio_catalog::check;
    use argio_domain::{Component, Document, Endpoint, Point, Rotation, Wire};

    fn id(text: &str) -> ComponentId {
        text.try_into().unwrap()
    }

    /// Fonte, botão e contador, com a entrada de contagem no botão e o zerar no negativo.
    fn counter() -> Circuit {
        let part = |label: &str, kind: &str| {
            let component = Component {
                kind: kind.into(),
                label: label.try_into().unwrap(),
                at: Point::new(0, 0).unwrap(),
                rotation: Rotation::R0,
                coil: None,
                color: None,
                delays: None,
                display: Default::default(),
                numbers: std::collections::BTreeMap::new(),
            };
            (id(label), component)
        };
        let components = [
            part("v", "source.dc2"),
            part("s1", "button.momentary.no"),
            part("p1", "signal.pulse_counter"),
        ];
        let end = |text: &str| {
            let (component, terminal) = text.split_once('.').unwrap();
            Endpoint::Terminal(id(component), terminal.try_into().unwrap())
        };
        let lines = [
            ("v.+", "s1.1"),
            ("s1.2", "p1.A1"),
            ("p1.A2", "v.-"),
            ("p1.R1", "v.-"),
            ("p1.R2", "v.-"),
        ];
        let wires = lines.into_iter().enumerate().map(|(index, (from, to))| {
            let wire = Wire { from: end(from), to: end(to), points: vec![], conductor: None };
            (format!("w{index}").as_str().try_into().unwrap(), wire)
        });
        let document = Document::new(components, [], wires).unwrap();
        crate::compiler::compile(&check(document).unwrap()).unwrap()
    }

    #[test]
    fn counter_should_stop_at_the_largest_count_instead_of_wrapping() {
        let mut session = Session::start(counter()).unwrap();
        session.counts[0] = u32::MAX;
        let session = session.press(&BTreeSet::from([id("s1")])).unwrap();
        assert_eq!(session.counts().next().map(|(_, count)| count), Some(u32::MAX));
    }
}
