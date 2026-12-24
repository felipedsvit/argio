//! Onde cada tipo do catálogo aparece: a aba e o grupo da faixa, que são também as seções da
//! biblioteca. O grupo sai da chave do tipo, e um teste confere que todo tipo tem lugar.

use crate::i18n::Texts;
use argio_app::model::definitions;
use std::sync::OnceLock;

/// Uma aba da faixa.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Section {
    Supply,
    Protection,
    Switching,
    Components,
    Sensors,
    /// As ações sobre o desenho. Não tem tipos.
    Options,
}

impl Section {
    /// As abas da faixa.
    pub(super) const RIBBON: [Self; 6] = [
        Self::Options,
        Self::Supply,
        Self::Protection,
        Self::Switching,
        Self::Components,
        Self::Sensors,
    ];
    /// As que têm tipos do catálogo, que são também as seções da biblioteca.
    pub(super) const ALL: [Self; 5] =
        [Self::Supply, Self::Protection, Self::Switching, Self::Components, Self::Sensors];

    pub(super) fn title(self, texts: Texts) -> &'static str {
        match self {
            Self::Supply => texts.section_supply(),
            Self::Protection => texts.section_protection(),
            Self::Switching => texts.section_switching(),
            Self::Components => texts.section_components(),
            Self::Sensors => texts.section_sensors(),
            Self::Options => texts.section_options(),
        }
    }

    /// Os grupos da aba, na ordem da faixa.
    pub(super) const fn groups(self) -> &'static [Group] {
        match self {
            Self::Supply => {
                &[Group::Ac, Group::Dc, Group::Conductors, Group::Joints, Group::Terminals]
            }
            Self::Protection => &[
                Group::Fuses,
                Group::Disconnectors,
                Group::Breakers,
                Group::MotorProtection,
                Group::Surge,
            ],
            Self::Switching => {
                &[Group::Actuators, Group::Contacts, Group::Contactors, Group::Switches]
            }
            Self::Components => &[Group::Motors, Group::Coils, Group::Signals, Group::Power],
            Self::Sensors => &[
                Group::Inductive,
                Group::Capacitive,
                Group::Photoelectric,
                Group::Magnetic,
                Group::Proximity,
                Group::Physical,
            ],
            Self::Options => &[
                Group::Modify,
                Group::Zoom,
                Group::Simulation,
                Group::Tidy,
                Group::Show,
                Group::Sheet,
            ],
        }
    }
}

/// Um grupo de tipos ou, na aba de opções, de ações.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Group {
    Ac,
    Dc,
    Conductors,
    Joints,
    Terminals,
    Fuses,
    Disconnectors,
    Breakers,
    MotorProtection,
    Surge,
    Contactors,
    Switches,
    Contacts,
    Actuators,
    Motors,
    Coils,
    Signals,
    Power,
    Inductive,
    Capacitive,
    Photoelectric,
    Magnetic,
    Physical,
    Proximity,
    Modify,
    Zoom,
    Simulation,
    Tidy,
    Show,
    Sheet,
}

impl Group {
    pub(super) fn title(self, texts: Texts) -> &'static str {
        match self {
            Self::Ac => texts.group_ac(),
            Self::Dc => texts.group_dc(),
            Self::Conductors => texts.group_conductors(),
            Self::Joints => texts.group_joints(),
            Self::Terminals => texts.group_terminals(),
            Self::Fuses => texts.group_fuses(),
            Self::Disconnectors => texts.group_disconnectors(),
            Self::Breakers => texts.group_breakers(),
            Self::MotorProtection => texts.group_motor_protection(),
            Self::Surge => texts.group_surge(),
            Self::Contactors => texts.group_contactors(),
            Self::Switches => texts.group_switches(),
            Self::Contacts => texts.group_contacts(),
            Self::Actuators => texts.group_actuators(),
            Self::Motors => texts.group_motors(),
            Self::Coils => texts.group_coils(),
            Self::Signals => texts.group_signals(),
            Self::Power => texts.group_power(),
            Self::Inductive => texts.group_inductive(),
            Self::Capacitive => texts.group_capacitive(),
            Self::Photoelectric => texts.group_photoelectric(),
            Self::Magnetic => texts.group_magnetic(),
            Self::Physical => texts.group_physical(),
            Self::Proximity => texts.group_proximity(),
            Self::Modify => texts.group_modify(),
            Self::Zoom => texts.group_zoom(),
            Self::Simulation => texts.group_simulation(),
            Self::Tidy => texts.group_tidy(),
            Self::Show => texts.group_show(),
            Self::Sheet => texts.group_sheet(),
        }
    }

    /// Os tipos que a faixa mostra grandes, de um a três (RF-54). Os condutores e as junções mostram
    /// a ferramenta deles, e os grupos de ações contam as suas em `Command::large`.
    pub(super) const fn big(self) -> &'static [&'static str] {
        match self {
            Self::Ac => &["source.ac.ln", "source.ac.3lpe", "supply.transformer"],
            Self::Dc => &["source.dc2", "supply.psu.1ph"],
            Self::Terminals => &["terminal_block.round.2"],
            Self::Fuses => &["protection.fuse.i", "protection.fuse.iii"],
            Self::Disconnectors => &["switch.disconnector.iii", "protection.fuse_disconnector.iii"],
            Self::Breakers => &["protection.mcb.i", "protection.mcb.iii"],
            Self::MotorProtection => &["protection.motor_breaker.iii", "protection.overload"],
            Self::Surge => &["protection.spd.iiin"],
            Self::Actuators => {
                &["button.momentary.no", "button.momentary.nc", "button.emergency.nc"]
            }
            Self::Contacts => &["contact.aux.no", "contact.aux.nc"],
            Self::Contactors => &["contactor.iii"],
            Self::Switches => &["switch.maintained.no"],
            Self::Motors => &["motor.ac.3ph", "motor.ac.3ph.star_delta", "motor.ac.1ph"],
            Self::Coils => &["coil.relay"],
            Self::Signals => &["lamp.pilot", "signal.siren"],
            Self::Power => &["power.soft_starter", "power.drive.ac.iii"],
            Self::Inductive => &["detector.inductive.pnp.no"],
            Self::Capacitive => &["detector.capacitive.pnp.no"],
            Self::Photoelectric => &["detector.photo.pnp.no", "detector.reflex.pnp.no"],
            Self::Magnetic => &["detector.magnetic.pnp.no"],
            Self::Proximity => &["detector.proximity.pnp.no"],
            Self::Physical => &["detector.thermostat.no", "detector.pressure.no"],
            Self::Conductors
            | Self::Joints
            | Self::Modify
            | Self::Zoom
            | Self::Simulation
            | Self::Tidy
            | Self::Show
            | Self::Sheet => &[],
        }
    }

    /// Os que vêm primeiro nas miniaturas. Os demais seguem na ordem do catálogo.
    pub(super) const fn first(self) -> &'static [&'static str] {
        match self {
            Self::Ac => &["source.ac.lnpe", "source.ac.earth", "supply.socket"],
            Self::Dc => &["source.dc.pair", "source.battery", "supply.rectifier"],
            Self::Disconnectors => &[
                "switch.disconnector.i",
                "protection.fuse_disconnector.i",
                "switch.disconnector.ii",
            ],
            Self::Breakers => &["protection.rcd.iiin", "protection.rcd.in", "protection.mcb.ii"],
            Self::Contacts => &[
                "contact.aux.no_nc",
                "contact.aux.co",
                "contact.timed_on.no",
                "contact.timed_on.nc",
                "contact.timed_off.no",
                "contact.timed_off.nc",
            ],
            Self::Actuators => &[
                "button.mushroom.no",
                "switch.limit.no",
                "switch.selector.2",
                "button.momentary.no_nc",
                "switch.limit.nc",
                "switch.selector.3",
            ],
            Self::Inductive => &[
                "detector.inductive.pnp.nc",
                "detector.inductive.npn.no",
                "detector.inductive.2w.no",
            ],
            Self::Capacitive => &[
                "detector.capacitive.pnp.nc",
                "detector.capacitive.npn.no",
                "detector.capacitive.2w.no",
            ],
            Self::Magnetic => {
                &["detector.magnetic.pnp.nc", "detector.magnetic.npn.no", "detector.magnetic.2w.no"]
            }
            Self::Proximity => &[
                "detector.proximity.pnp.nc",
                "detector.proximity.npn.no",
                "detector.proximity.2w.no",
            ],
            Self::Conductors
            | Self::Joints
            | Self::Terminals
            | Self::Fuses
            | Self::MotorProtection
            | Self::Surge
            | Self::Contactors
            | Self::Switches
            | Self::Motors
            | Self::Coils
            | Self::Signals
            | Self::Power
            | Self::Photoelectric
            | Self::Physical
            | Self::Modify
            | Self::Zoom
            | Self::Simulation
            | Self::Tidy
            | Self::Show
            | Self::Sheet => &[],
        }
    }

    /// Começos de chave dos tipos do grupo.
    const fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Ac => {
                &["source.ac.", "supply.socket", "supply.transformer", "power.autotransformer."]
            }
            Self::Dc => {
                &["source.dc", "source.battery", "supply.rectifier", "supply.psu.", "power.diode"]
            }
            Self::Conductors => &["cable."],
            Self::Joints => &["connector."],
            Self::Terminals => &["terminal_block."],
            Self::Fuses => &["protection.fuse."],
            Self::Disconnectors => &["switch.disconnector.", "protection.fuse_disconnector."],
            Self::Breakers => &["protection.mcb.", "protection.rcd."],
            Self::MotorProtection => &["protection.motor_breaker.", "protection.overload"],
            Self::Surge => &["protection.spd."],
            Self::Contactors => &["contactor."],
            Self::Switches => &["switch.maintained.", "switch.manual."],
            Self::Contacts => &["contact."],
            Self::Actuators => &["button.", "switch.limit.", "switch.selector."],
            Self::Motors => &["motor."],
            Self::Coils => &["coil.", "relay.", "signal.pulse_counter"],
            Self::Signals => {
                &["lamp.", "signal.siren", "signal.buzzer", "signal.bell", "signal.horn"]
            }
            Self::Power => &[
                "power.resistor.",
                "power.soft_starter",
                "power.drive.",
                "power.rectifier.",
                "power.controller.",
            ],
            Self::Inductive => &["detector.inductive."],
            Self::Capacitive => &["detector.capacitive."],
            Self::Photoelectric => &["detector.photo.", "detector.reflex."],
            Self::Proximity => &["detector.proximity."],
            Self::Magnetic => &["detector.magnetic."],
            Self::Physical => &["detector.thermostat.", "detector.pressure.", "detector.vacuum."],
            Self::Modify
            | Self::Zoom
            | Self::Simulation
            | Self::Tidy
            | Self::Show
            | Self::Sheet => &[],
        }
    }
}

/// Os tipos de um grupo, na ordem do catálogo.
pub(super) fn types_in(group: Group) -> &'static [&'static str] {
    static ALL: OnceLock<Vec<(Group, Vec<&'static str>)>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let groups = Section::ALL.into_iter().flat_map(Section::groups).copied();
        let of = |group: Group| {
            let keys = definitions().iter().map(|definition| definition.key);
            keys.filter(|key| group.keys().iter().any(|start| key.starts_with(start))).collect()
        };
        groups.map(|group| (group, of(group))).collect()
    });
    all.iter().find(|(found, _)| *found == group).map_or(&[], |(_, types)| types)
}

/// O nome sem o que o grupo já diz, para caber embaixo do ícone: “Alimentação L+N” vira “L+N”.
pub(super) fn short_name(name: &str, texts: Texts) -> String {
    let starts = texts.short_names().split('|');
    let rest = starts.filter_map(|start| name.strip_prefix(start)?.strip_prefix(' '));
    let rest = rest.min_by_key(|rest| rest.len()).unwrap_or(name);
    let mut letters = rest.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// O nome curto abreviado, para caber ao lado de uma miniatura (RF-54). As abreviações são uma
/// lista `longo=curto|…` de cada idioma, aplicada na ordem.
pub(super) fn brief_name(name: &str, texts: Texts) -> String {
    let pairs = texts.brief_names().split('|').filter_map(|pair| pair.split_once('='));
    pairs.fold(short_name(name, texts), |brief, (long, short)| brief.replace(long, short))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_type_should_have_exactly_one_place() {
        let groups = Section::ALL.into_iter().flat_map(Section::groups).copied();
        let placed: Vec<_> = groups.flat_map(|group| types_in(group).iter().copied()).collect();
        let distinct: BTreeSet<_> = placed.iter().copied().collect();
        assert_eq!(placed.len(), distinct.len());
        let known: BTreeSet<_> = definitions().iter().map(|definition| definition.key).collect();
        assert_eq!(distinct, known);
    }

    #[test]
    fn featured_types_should_belong_to_their_group_and_appear_once() {
        for group in Section::ALL.into_iter().flat_map(Section::groups) {
            let featured: Vec<_> = group.big().iter().chain(group.first()).collect();
            assert!(group.big().len() <= 3, "{group:?}");
            assert!(featured.iter().all(|key| types_in(*group).contains(key)), "{group:?}");
            let distinct: BTreeSet<_> = featured.iter().collect();
            assert_eq!(distinct.len(), featured.len(), "{group:?}");
        }
    }

    #[test]
    fn brief_names_should_be_short_and_tell_the_types_of_a_group_apart() {
        use crate::i18n::Language;
        for texts in Language::ALL.map(Texts::of) {
            for group in Section::ALL.into_iter().flat_map(Section::groups) {
                let types = types_in(*group);
                let names: BTreeSet<_> =
                    types.iter().map(|key| brief_name(texts.kind(key), texts)).collect();
                assert_eq!(names.len(), types.len(), "{group:?}: {names:?}");
                let long: Vec<_> = names.iter().filter(|name| name.chars().count() > 17).collect();
                assert!(long.is_empty(), "{group:?}: {long:?}");
            }
        }
    }

    #[test]
    fn short_names_should_still_tell_the_types_of_a_group_apart() {
        use crate::i18n::Language;
        for texts in Language::ALL.map(Texts::of) {
            for group in Section::ALL.into_iter().flat_map(Section::groups) {
                let types = types_in(*group);
                let names: BTreeSet<_> =
                    types.iter().map(|key| short_name(texts.kind(key), texts)).collect();
                assert_eq!(names.len(), types.len(), "{group:?}: {names:?}");
            }
        }
    }
}
