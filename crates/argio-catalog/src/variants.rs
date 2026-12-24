//! Variações de um componente: tipos da mesma família que diferem em um só aspecto, como o contato
//! `NA` e o `NF`, a saída `NPN` e a `PNP` de um sensor, ou o número de polos de um disjuntor.
//!
//! A família e a variação saem da chave do tipo, e só vale o que existe no catálogo. Cada troca tem
//! uma correspondência de terminais, para que os fios do componente sigam para o tipo novo.

use crate::definitions::find;
use argio_domain::TypeKey;
use std::collections::BTreeSet;

/// Em que aspecto dois tipos de uma família diferem.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Axis {
    /// O arranjo dos contatos: normalmente aberto, fechado, os dois ou comutado.
    Contact,
    /// A saída de um sensor: dois fios, `NPN` ou `PNP`.
    Output,
    /// Os polos de um dispositivo multipolar, com ou sem neutro.
    Poles,
}

/// Uma opção de um [`Axis`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    /// O nome da opção, como `nc`, `pnp` ou `iii`.
    pub option: &'static str,
    /// O tipo do catálogo que tem a opção.
    pub kind: &'static str,
}

/// O que se pode trocar em um tipo, em um [`Axis`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variation {
    /// O aspecto.
    pub axis: Axis,
    /// A opção que o tipo tem.
    pub current: &'static str,
    /// Todas as opções que existem no catálogo, inclusive a atual, na ordem usual.
    pub options: Vec<Choice>,
}

const CONTACTS: [&str; 4] = ["no", "nc", "no_nc", "co"];
const OUTPUTS: [&str; 3] = ["2w", "npn", "pnp"];
const POLES: [&str; 6] = ["i", "ii", "iii", "iiii", "in", "iiin"];

impl Axis {
    /// O nome do aspecto, estável: `contact`, `output` ou `poles`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Contact => "contact",
            Self::Output => "output",
            Self::Poles => "poles",
        }
    }

    /// Todos os aspectos.
    pub const ALL: [Self; 3] = [Self::Contact, Self::Output, Self::Poles];

    /// Os nomes das opções que o aspecto pode ter, na ordem usual.
    #[must_use]
    pub const fn options(self) -> &'static [&'static str] {
        match self {
            Self::Contact => &CONTACTS,
            Self::Output => &OUTPUTS,
            Self::Poles => &POLES,
        }
    }

    /// A posição, na chave dividida em segmentos, em que o aspecto aparece.
    fn segment(self, parts: &[&str]) -> Option<usize> {
        let last = parts.len().checked_sub(1)?;
        let at = match self {
            Self::Contact | Self::Poles => last,
            // `detector.<família>.<saída>.<contato>`
            Self::Output if parts.first() == Some(&"detector") && parts.len() == 4 => 2,
            Self::Output => return None,
        };
        parts.get(at).filter(|part| self.options().contains(part)).map(|_| at)
    }
}

/// O que um tipo pode trocar. Vazio se o tipo não tem variações.
#[must_use]
pub fn variations(kind: &TypeKey) -> Vec<Variation> {
    let Some(own) = find(kind) else { return Vec::new() };
    let parts: Vec<&str> = own.key.split('.').collect();
    let mut found = Vec::new();
    for axis in Axis::ALL {
        let Some(at) = axis.segment(&parts) else { continue };
        let options: Vec<Choice> = axis
            .options()
            .iter()
            .filter_map(|&option| {
                let mut other = parts.clone();
                other[at] = option;
                let key = other.join(".");
                let definition = crate::definitions::definitions().iter().find(|d| d.key == key)?;
                // Só o mesmo tipo de peça: um contato continua contato, e um botão continua botão.
                let same =
                    std::mem::discriminant(&definition.role) == std::mem::discriminant(&own.role);
                same.then_some(Choice { option, kind: definition.key })
            })
            .collect();
        let Some(current) = options.iter().find(|choice| choice.kind == own.key) else { continue };
        if options.len() > 1 {
            found.push(Variation { axis, current: current.option, options });
        }
    }
    found
}

/// Primeiro tipo de cada família de variações, na ordem do catálogo.
///
/// Tipos sem variações também aparecem. A família inclui trocas em mais de um aspecto.
#[must_use]
pub fn palette_types() -> Vec<&'static str> {
    let mut visited = BTreeSet::new();
    let mut result = Vec::new();
    for definition in crate::definitions::definitions() {
        if visited.contains(definition.key) {
            continue;
        }
        result.push(definition.key);
        let mut pending = vec![definition.key];
        while let Some(key) = pending.pop() {
            if !visited.insert(key) {
                continue;
            }
            for variation in variations(&TypeKey::from(key)) {
                pending.extend(variation.options.into_iter().map(|choice| choice.kind));
            }
        }
    }
    result
}

/// Para onde vai cada terminal de `from` quando o componente passa a ser `to`. `None` se `to` não
/// é uma variação de `from`. Terminal que não aparece não tem correspondente, e seus fios são
/// desligados.
#[must_use]
pub fn correspondence(from: &TypeKey, to: &TypeKey) -> Option<Vec<(&'static str, &'static str)>> {
    let (source, target) = (find(from)?, find(to)?);
    let variation = variations(from)
        .into_iter()
        .find(|variation| variation.options.iter().any(|choice| choice.kind == target.key))?;
    if source.key == target.key {
        return None;
    }
    let (old, new) =
        (variation.current, variation.options.iter().find(|c| c.kind == target.key)?.option);
    let names = |role: &crate::ElectricalRole| role.terminals().collect::<Vec<_>>();
    let (before, after) = (names(&source.role), names(&target.role));
    let shared =
        || before.iter().filter(|name| after.contains(name)).map(|&name| (name, name)).collect();
    let pairs: Vec<(&'static str, &'static str)> = match variation.axis {
        // Mesmos terminais, como um sensor aberto e um fechado: cada um segue o seu.
        Axis::Contact if before == after => shared(),
        Axis::Contact if before.contains(&"WH") || after.contains(&"WH") => {
            let single_output = |contact| if contact == "nc" { "WH" } else { "BK" };
            let output = if before.contains(&"WH") {
                (single_output(new), "BK")
            } else {
                ("BK", single_output(old))
            };
            vec![("BN", "BN"), ("BU", "BU"), output]
        }
        Axis::Contact => contacts(old, new),
        Axis::Output if before == after => shared(),
        Axis::Output => outputs(old, new),
        Axis::Poles => shared(),
    };
    // O catálogo é a fonte da verdade: um terminal que um dos tipos não tem não corresponde a nada.
    Some(
        pairs
            .into_iter()
            .filter(|(old, new)| before.contains(old) && after.contains(new))
            .collect(),
    )
}

/// Um par de terminais que abre e fecha junto, e se é o que conduz em repouso.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Open,
    Closed,
}

fn contact_pairs(option: &str) -> &'static [(Side, &'static str, &'static str)] {
    match option {
        "no" => &[(Side::Open, "1", "2")],
        "nc" => &[(Side::Closed, "1", "2")],
        "no_nc" => &[(Side::Open, "13", "14"), (Side::Closed, "21", "22")],
        // Comutado: `11` é o comum, `14` o aberto e `12` o fechado.
        "co" => &[(Side::Open, "11", "14"), (Side::Closed, "11", "12")],
        _ => &[],
    }
}

/// Os pares do mesmo tipo vão um para o outro, e o que sobra vai na ordem. Um terminal só recebe
/// um fio: o comum de um comutado fica com o primeiro par.
fn contacts(old: &str, new: &str) -> Vec<(&'static str, &'static str)> {
    let (from, to) = (contact_pairs(old), contact_pairs(new));
    let mut matched: Vec<(usize, usize)> = Vec::new();
    for (i, (side, ..)) in from.iter().enumerate() {
        let free = to
            .iter()
            .enumerate()
            .find(|(j, other)| other.0 == *side && !matched.iter().any(|(_, used)| used == j));
        if let Some((j, _)) = free {
            matched.push((i, j));
        }
    }
    for i in 0..from.len() {
        if matched.iter().any(|(done, _)| *done == i) {
            continue;
        }
        let free = (0..to.len()).find(|j| !matched.iter().any(|(_, used)| used == j));
        if let Some(j) = free {
            matched.push((i, j));
        }
    }
    let (mut sources, mut targets) = (BTreeSet::new(), BTreeSet::new());
    let mut pairs = Vec::new();
    matched.sort_unstable();
    for (i, j) in matched {
        let ((_, a, b), (_, c, d)) = (from[i], to[j]);
        for (source, target) in [(a, c), (b, d)] {
            if !sources.contains(source) && !targets.contains(target) {
                sources.insert(source);
                targets.insert(target);
                pairs.push((source, target));
            }
        }
    }
    pairs
}

/// Um sensor de dois fios fica em série com a carga: o `1` recebe a alimentação (`BN`) e o `2`
/// leva à carga (`BK`). O terminal `BU` só existe nos de três fios.
fn outputs(old: &str, new: &str) -> Vec<(&'static str, &'static str)> {
    match (old, new) {
        ("2w", _) => vec![("1", "BN"), ("2", "BK")],
        (_, "2w") => vec![("BN", "1"), ("BK", "2")],
        _ => vec![("BN", "BN"), ("BK", "BK"), ("BU", "BU")],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definitions::definitions;
    use std::collections::BTreeSet;

    fn kind(text: &str) -> TypeKey {
        TypeKey::from(text)
    }

    fn choices(text: &str, axis: Axis) -> Vec<&'static str> {
        let found = variations(&kind(text));
        let found = found.iter().find(|variation| variation.axis == axis);
        found
            .map(|variation| variation.options.iter().map(|c| c.option).collect())
            .unwrap_or_default()
    }

    #[test]
    fn families_should_offer_the_variations_the_catalog_has() {
        assert_eq!(choices("contact.aux.no", Axis::Contact), ["no", "nc", "no_nc", "co"]);
        assert_eq!(choices("detector.thermostat.no", Axis::Contact), ["no", "nc"]);
        assert_eq!(choices("detector.inductive.pnp.nc", Axis::Output), ["2w", "npn", "pnp"]);
        assert_eq!(choices("detector.inductive.pnp.nc", Axis::Contact), ["no", "nc", "no_nc"]);
        assert_eq!(choices("protection.mcb.iii", Axis::Poles), ["i", "ii", "iii", "in", "iiin"]);
        assert_eq!(choices("switch.manual.ii", Axis::Poles), ["i", "ii", "iii", "iiii"]);
        // Sem variação: a bobina, a lâmpada e o emissor da barreira.
        for alone in ["coil.relay", "detector.photo.emitter", "source.dc2"] {
            assert!(variations(&kind(alone)).is_empty(), "{alone}");
        }
    }

    #[test]
    fn palette_should_have_one_reachable_default_per_family() {
        let palette = palette_types();
        assert!(palette.contains(&"detector.inductive.2w.no"));
        assert!(!palette.contains(&"detector.inductive.pnp.nc"));
        assert!(palette.contains(&"coil.relay"));
        let defaults: BTreeSet<_> = palette.iter().copied().collect();
        let mut reached = BTreeSet::new();
        for &default in &palette {
            let mut pending = vec![default];
            while let Some(key) = pending.pop() {
                if !reached.insert(key) {
                    continue;
                }
                assert!(key == default || !defaults.contains(key), "{key}");
                for variation in variations(&kind(key)) {
                    pending.extend(variation.options.into_iter().map(|choice| choice.kind));
                }
            }
        }
        assert_eq!(reached.len(), definitions().len());
    }

    #[test]
    fn every_offered_swap_should_have_a_valid_one_to_one_correspondence() {
        let mut swaps = 0;
        for definition in definitions() {
            let from = kind(definition.key);
            let before: BTreeSet<_> = definition.role.terminals().collect();
            for variation in variations(&from) {
                // A opção atual está na lista, e é a única sem troca.
                assert_eq!(
                    variation.options.iter().filter(|choice| choice.kind == definition.key).count(),
                    1,
                    "{}",
                    definition.key
                );
                for choice in variation.options.iter().filter(|c| c.kind != definition.key) {
                    swaps += 1;
                    let to = kind(choice.kind);
                    let pairs = correspondence(&from, &to)
                        .unwrap_or_else(|| unreachable!("{} -> {}", definition.key, choice.kind));
                    let after: BTreeSet<_> =
                        crate::find(&to).map(|d| d.role.terminals().collect()).unwrap_or_default();
                    let (olds, news): (BTreeSet<_>, BTreeSet<_>) = pairs.iter().copied().unzip();
                    assert_eq!(
                        olds.len(),
                        pairs.len(),
                        "{} -> {}: origem repetida",
                        definition.key,
                        choice.kind
                    );
                    assert_eq!(
                        news.len(),
                        pairs.len(),
                        "{} -> {}: destino repetido",
                        definition.key,
                        choice.kind
                    );
                    assert!(olds.is_subset(&before), "{} -> {}", definition.key, choice.kind);
                    assert!(news.is_subset(&after), "{} -> {}", definition.key, choice.kind);
                    assert!(
                        !pairs.is_empty(),
                        "{} -> {}: nada corresponde",
                        definition.key,
                        choice.kind
                    );
                    // Quem tem a opção também oferece a volta.
                    assert!(
                        correspondence(&to, &from).is_some(),
                        "{} <- {}",
                        definition.key,
                        choice.kind
                    );
                }
            }
        }
        assert_eq!(swaps, 382, "trocas oferecidas pelo catálogo");
    }

    #[test]
    fn a_swap_should_keep_what_means_the_same() {
        let map = |from: &str, to: &str| correspondence(&kind(from), &kind(to)).unwrap();
        let dual = "detector.inductive.npn.no_nc";
        assert_eq!(
            map("detector.inductive.npn.nc", dual),
            [("BN", "BN"), ("BU", "BU"), ("BK", "WH")]
        );
        assert_eq!(
            map(dual, "detector.inductive.npn.no"),
            [("BN", "BN"), ("BU", "BU"), ("BK", "BK")]
        );
        assert_eq!(
            map(dual, "detector.inductive.pnp.no_nc"),
            [("BN", "BN"), ("BK", "BK"), ("WH", "WH"), ("BU", "BU")]
        );
        // Aberto e fechado têm os mesmos terminais.
        assert_eq!(map("contact.aux.no", "contact.aux.nc"), [("1", "1"), ("2", "2")]);
        // O contato aberto de um par vira o aberto do outro, e o fechado o fechado.
        assert_eq!(map("contact.aux.no_nc", "contact.aux.nc"), [("21", "1"), ("22", "2")]);
        assert_eq!(
            map("contact.aux.no_nc", "contact.aux.co"),
            [("13", "11"), ("14", "14"), ("22", "12")]
        );
        assert_eq!(map("contact.aux.co", "contact.aux.no"), [("11", "1"), ("14", "2")]);
        // Sensores: o fio de saída segue, e `BU` só existe com três fios.
        assert_eq!(
            map("detector.inductive.npn.no", "detector.inductive.2w.no"),
            [("BN", "1"), ("BK", "2")]
        );
        assert_eq!(
            map("detector.inductive.npn.no", "detector.inductive.pnp.no"),
            [("BN", "BN"), ("BK", "BK"), ("BU", "BU")]
        );
        // Polos: os que existem nos dois ficam, e os outros perdem o fio.
        assert_eq!(map("protection.mcb.iiin", "protection.mcb.iii").len(), 6);
        assert_eq!(map("protection.mcb.i", "protection.mcb.iiin"), [("1", "1"), ("2", "2")]);
        // Tipos de famílias diferentes não são variações um do outro.
        assert!(correspondence(&kind("contact.aux.no"), &kind("button.momentary.nc")).is_none());
        assert!(correspondence(&kind("contact.aux.no"), &kind("contact.aux.no")).is_none());
    }
}
