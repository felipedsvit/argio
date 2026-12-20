//! Saída em texto, para ler no terminal. Quem automatiza usa o JSON.

use argio_tools::{Changed, Description, Kind, Problem, Report, Simulated};

/// Resultado que pode ser mostrado no terminal.
pub trait Text {
    /// Linhas completas, com quebra no fim.
    fn text(&self) -> String;
}

impl Text for Vec<Kind> {
    fn text(&self) -> String {
        let mut out = String::new();
        for Kind { key, role, terminals, rest, colors, internal_connections, variations, .. } in
            self
        {
            let rest = rest.map(|rest| format!("  {rest} at rest")).unwrap_or_default();
            let colors = if colors.is_empty() {
                String::new()
            } else {
                format!("  colors {}", colors.join(", "))
            };
            let terminals = terminals.join(", ");
            let internal = connections(internal_connections);
            let swaps = if variations.is_empty() {
                String::new()
            } else {
                let axes: Vec<_> = variations.keys().copied().collect();
                format!("  swaps {}", axes.join(", "))
            };
            line(
                &mut out,
                format_args!("{key:<22} {role:<8} {terminals}{rest}{colors}{swaps}{internal}"),
            );
        }
        out
    }
}

impl Text for Description {
    fn text(&self) -> String {
        let mut out = String::new();
        title(&mut out, "Components", self.components.len());
        for component in &self.components {
            let coil = component.coil.as_ref().map(|coil| format!("  coil {coil}"));
            let color = component.color.as_ref().map(|color| format!("  color {color}"));
            let at = component.at.map(|[x, y]| format!("  at {x},{y}"));
            let rotation = component.rotation.map(|degrees| format!("  rotated {degrees}"));
            let numbers = (!component.numbers.is_empty()).then(|| {
                let pairs = component
                    .numbers
                    .iter()
                    .map(|(terminal, number)| format!("{terminal}={number}"));
                format!("  numbers {}", pairs.collect::<Vec<_>>().join(" "))
            });
            let display = (!component.display.is_empty()).then(|| {
                let pairs =
                    component.display.iter().map(|(field, value)| format!("{field}={value:?}"));
                format!("  values {}", pairs.collect::<Vec<_>>().join(" "))
            });
            let extra = [coil, color, numbers, display, at, rotation]
                .map(Option::unwrap_or_default)
                .concat();
            let internal = connections(component.internal_connections);
            line(
                &mut out,
                format_args!("  {:<8} {}{extra}{internal}", component.label, component.kind),
            );
        }
        title(&mut out, "Connections", self.nets.len());
        for net in &self.nets {
            line(&mut out, format_args!("  {}", net.join(" - ")));
        }
        if !self.unconnected.is_empty() {
            title(&mut out, "Unconnected", self.unconnected.len());
            line(&mut out, format_args!("  {}", self.unconnected.join(", ")));
        }
        if !self.conductors.is_empty() {
            title(&mut out, "Conductors", self.conductors.len());
            for found in &self.conductors {
                line(
                    &mut out,
                    format_args!("  {:<8} {}", found.conductor, found.terminals.join(", ")),
                );
            }
        }
        out
    }
}

fn connections(pairs: &[[&str; 2]]) -> String {
    if pairs.is_empty() {
        return String::new();
    }
    let pairs = pairs.iter().map(|[a, b]| format!("{a}-{b}")).collect::<Vec<_>>().join(", ");
    format!("  internal {pairs}")
}

impl Text for Report {
    fn text(&self) -> String {
        let mut out = String::new();
        line(&mut out, format_args!("{}", if self.ready { "Ready" } else { "Not ready" }));
        problems(&mut out, "error", &self.problems);
        problems(&mut out, "warning", &self.warnings);
        out
    }
}

impl Text for Simulated {
    fn text(&self) -> String {
        let mut out = String::new();
        for (step, state) in self.states.iter().enumerate() {
            let pressed = match (step, state.pressed.is_empty()) {
                (0, _) => "rest".to_owned(),
                (_, true) => "no button".to_owned(),
                (_, false) => state.pressed.join(", "),
            };
            line(&mut out, format_args!("{step}: {pressed}"));
            for (name, list) in [
                ("energized", &state.energized),
                ("lit", &state.lit),
                ("sounding", &state.sounding),
                ("closed", &state.closed),
            ] {
                let list = if list.is_empty() { "-".to_owned() } else { list.join(", ") };
                line(&mut out, format_args!("   {name:<10} {list}"));
            }
            // Só aparecem quando há o que mostrar, como no JSON.
            for (name, list) in [
                ("conducting", &state.conducting),
                ("emitting", &state.emitting),
                ("tripped", &state.tripped),
                ("latched", &state.latched),
            ] {
                if !list.is_empty() {
                    line(&mut out, format_args!("   {name:<10} {}", list.join(", ")));
                }
            }
            for (label, running) in &state.running {
                let connection = [running.speed, running.connection]
                    .into_iter()
                    .flatten()
                    .map(|found| format!(", {found}"))
                    .collect::<String>();
                let turning = running.turning;
                line(&mut out, format_args!("   {:<10} {label} {turning}{connection}", "running"));
            }
            for (label, fault) in &state.faults {
                line(&mut out, format_args!("   {:<10} {label} {fault}", "faults"));
            }
            for (label, count) in &state.counts {
                line(&mut out, format_args!("   {:<10} {label} = {count}", "counts"));
            }
            for (label, position) in &state.positions {
                line(&mut out, format_args!("   {:<10} {label} = {position}", "positions"));
            }
        }
        problems(&mut out, "error", &self.problems);
        problems(&mut out, "warning", &self.warnings);
        out
    }
}

impl Text for Changed {
    fn text(&self) -> String {
        let mut out = String::new();
        let created: Vec<_> =
            self.created.iter().filter_map(|element| element.label.as_deref()).collect();
        if !created.is_empty() {
            line(&mut out, format_args!("Created: {}", created.join(", ")));
        }
        match self.remaining_problems {
            0 => line(&mut out, format_args!("Saved. Ready to simulate")),
            count => line(&mut out, format_args!("Saved. Problems left: {count}")),
        }
        out
    }
}

/// Um problema em uma linha: código, explicação e onde.
pub fn problem(problem: &Problem) -> String {
    let mut out = format!("{}: {}", problem.code.as_str(), problem.message);
    if let Some(operation) = problem.operation {
        out.push_str(&format!(" [operation {operation}]"));
    }
    if let Some(detail) = &problem.detail {
        // O detalhe repete texto do pedido, que pode conter sequências de controle do terminal.
        out.push_str(&format!(" [{}]", detail.escape_debug()));
    }
    let elements: Vec<_> = problem
        .elements
        .iter()
        .map(|element| {
            let name = element.label.as_deref().unwrap_or(&element.id);
            match &element.terminal {
                Some(terminal) => format!("{name}.{terminal}"),
                None => name.to_owned(),
            }
        })
        .collect();
    if !elements.is_empty() {
        out.push_str(&format!(" [{}]", elements.join(", ")));
    }
    out
}

fn problems(out: &mut String, kind: &str, problems: &[Problem]) {
    for found in problems {
        line(out, format_args!("{kind} {}", problem(found)));
    }
}

fn title(out: &mut String, name: &str, count: usize) {
    line(out, format_args!("{name} ({count})"));
}

fn line(out: &mut String, text: std::fmt::Arguments<'_>) {
    out.push_str(&text.to_string());
    out.push('\n');
}
