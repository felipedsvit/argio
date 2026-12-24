//! Idiomas da interface (ADR-007).
//!
//! Cada idioma tem um catálogo em texto, incluído no executável. Uma mensagem é um método de
//! [`Texts`], com um parâmetro para cada valor que entra nela. Usar uma mensagem que não existe não
//! compila, e os testes comparam os três catálogos com a lista de mensagens.

use crate::command::Verb;
use argio_app::files::Preferences;
use argio_tools::Code;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// Um idioma da interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Portuguese,
    Spanish,
    /// A referência, usada também quando falta uma tradução.
    English,
}

impl Language {
    /// Na ordem do menu.
    pub const ALL: [Self; 3] = [Self::Portuguese, Self::Spanish, Self::English];

    /// Como o idioma é guardado nas preferências.
    const fn tag(self) -> &'static str {
        match self {
            Self::Portuguese => "pt-BR",
            Self::Spanish => "es",
            Self::English => "en",
        }
    }

    /// O nome no próprio idioma.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Portuguese => "Português (Brasil)",
            Self::Spanish => "Español",
            Self::English => "English",
        }
    }

    /// O idioma da interface para o do sistema, como `es-MX`. Qualquer variante serve. Sem tradução
    /// para ele, ou sem informação, é o inglês.
    fn of_system(tag: Option<&str>) -> Self {
        let base = tag.and_then(|tag| tag.split(['-', '_']).next()).unwrap_or_default();
        match base.to_ascii_lowercase().as_str() {
            "pt" => Self::Portuguese,
            "es" => Self::Spanish,
            _ => Self::English,
        }
    }

    /// Forma do plural para uma quantidade inteira, pelas regras do Unicode CLDR.
    const fn form(self, count: usize) -> &'static str {
        match (self, count) {
            (Self::Portuguese, 0 | 1) | (Self::Spanish | Self::English, 1) => "one",
            (Self::Portuguese | Self::Spanish | Self::English, _) => "other",
        }
    }

    fn catalog(self) -> &'static Catalog {
        static PORTUGUESE: LazyLock<Catalog> =
            LazyLock::new(|| Catalog::parse(include_str!("i18n/pt-BR.txt")));
        static SPANISH: LazyLock<Catalog> =
            LazyLock::new(|| Catalog::parse(include_str!("i18n/es.txt")));
        static ENGLISH: LazyLock<Catalog> =
            LazyLock::new(|| Catalog::parse(include_str!("i18n/en.txt")));
        match self {
            Self::Portuguese => &PORTUGUESE,
            Self::Spanish => &SPANISH,
            Self::English => &ENGLISH,
        }
    }
}

/// O que a pessoa escolheu, ou o sistema.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    system: Language,
    /// `None` segue o sistema.
    pub manual: Option<Language>,
}

impl Choice {
    /// `system` é o idioma informado pelo sistema, como `pt-PT`. Uma preferência desconhecida
    /// equivale a nenhuma.
    pub fn new(system: Option<&str>, preferences: &Preferences) -> Self {
        let chosen = preferences.language.as_deref();
        let manual = Language::ALL.into_iter().find(|language| chosen == Some(language.tag()));
        Self { system: Language::of_system(system), manual }
    }

    pub fn preferences(self) -> Preferences {
        Preferences {
            language: self.manual.map(|language| language.tag().to_owned()),
            ..Preferences::default()
        }
    }

    pub fn texts(self) -> Texts {
        Texts::of(self.manual.unwrap_or(self.system))
    }
}

/// As mensagens de um idioma, uma por linha, como `chave = texto`.
struct Catalog(BTreeMap<&'static str, &'static str>);

impl Catalog {
    fn parse(text: &'static str) -> Self {
        let lines = text.lines().filter(|line| !line.starts_with('#'));
        Self(lines.filter_map(|line| line.split_once(" = ")).collect())
    }
}

/// Mostrada se a mensagem faltar até em inglês, o que os testes não deixam acontecer.
const UNAVAILABLE: &str = "Text not available";

/// Os textos da interface em um idioma.
#[derive(Clone, Copy)]
pub struct Texts {
    language: Language,
    catalog: &'static Catalog,
}

/// Troca `{nome}` pelos valores, em uma única passagem: um rótulo com chaves é só texto.
fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((name, after)) = after.split_once('}') else { break };
        out.push_str(before);
        let value = values.iter().find(|(known, _)| *known == name);
        out.push_str(value.map_or("", |(_, value)| *value));
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Declara as mensagens: as que são só texto, as que recebem valores e as que variam com uma
/// quantidade.
macro_rules! messages {
    (
        plain: $($plain:ident)+;
        filled: $($filled:ident($($value:ident),+))+;
        counted: $($counted:ident)+;
    ) => {
        impl Texts {
            $(pub fn $plain(self) -> &'static str {
                self.find(stringify!($plain))
            })+
            $(pub fn $filled(self, $($value: &str),+) -> String {
                fill(self.find(stringify!($filled)), &[$((stringify!($value), $value)),+])
            })+
            $(pub fn $counted(self, count: usize) -> String {
                self.count(stringify!($counted), count)
            })+
        }

        /// Todas as chaves que os catálogos precisam ter, com os valores que cada texto recebe.
        #[cfg(test)]
        fn required() -> BTreeMap<String, Vec<&'static str>> {
            let mut all = BTreeMap::new();
            $(all.insert(stringify!($plain).to_owned(), vec![]);)+
            $(all.insert(stringify!($filled).to_owned(), vec![$(stringify!($value)),+]);)+
            for key in [$(stringify!($counted)),+] {
                for form in ["one", "other"] {
                    all.insert(format!("{key}[{form}]"), vec!["count"]);
                }
            }
            for field in argio_app::model::DisplayField::ALL {
                all.insert(format!("display.{}", field.key()), vec![]);
            }
            for code in Code::ALL {
                all.insert(format!("problem.{}", code.as_str()), vec![]);
            }
            for definition in argio_app::model::definitions() {
                all.insert(format!("kind.{}", definition.key), vec![]);
                for color in definition.role.colors() {
                    all.insert(format!("color.{color}"), vec![]);
                    all.insert(format!("color.{color}.mark"), vec![]);
                }
            }
            for verb in crate::command::Verb::ALL {
                all.insert(format!("command.{}", verb.key()), vec![]);
                all.insert(format!("usage.{}", verb.key()), vec![]);
            }
            for axis in argio_app::model::Axis::ALL {
                all.insert(format!("variation.{}", axis.name()), vec![]);
                for option in axis.options() {
                    all.insert(format!("option.{option}"), vec![]);
                }
            }
            for conductor in argio_app::model::CONDUCTORS {
                all.insert(format!("conductor.{conductor}"), vec![]);
                all.insert(format!("conductor.{conductor}.mark"), vec![]);
            }
            all
        }
    };
}

messages! {
    plain:
        menu_help about menu_update check_update updates
        weekly license licenses missing_licenses
        unknown_package never_checked checking current_version available
        update_notes install install_confirm install_ready installing
        manual_only portable_help dmg_help system_help no_channel
        offline transfer_failed update_invalid no_package update_storage
        update_cancelled installer_failed update_privacy
        save_package saving_package package_manual
        menu_file new_project open save save_as quit
        export_pdf print exported print_opened print_failed nothing_to_print
        sheet_data sheet_title sheet_apply sheet_field_title sheet_field_client sheet_field_number
        sheet_field_designer sheet_field_responsible sheet_field_approver sheet_field_date
        sheet_field_revision sheet_program sheet_scale sheet_no_scale sheet_format sheet_number
        menu_edit undo redo rotate remove reroute arrange_selection arrange_all
        menu_assistant menu_preferences menu_language follow_system show_numbers terminals_title variation_wires_removed
        menu_layers layers_colors layers_show_all layer_hidden
        command_line command_label command_hint command_done command_help command_empty
        show_all simulate stop simulating
        wire junction properties nothing_selected label coil no_coil color conductor default_color plain_wire
        unlinked energized lit locked
        drawing open_state closed pressed released not_energized unlit sounding silent actuated at_rest blown intact switched_on switched_off detected undetected conducting not_conducting emitting not_emitting tripped
        symbol_heading iec_60617 status_draft status_review status_verified pending none_given
        unconnected a_junction a_wire nothing_here simulation_started simulation_stopped
        menu_bar status_bar
        group_general group_time
        show_grid snap_always hidden_selection display_values show_values
        document_tabs start_page tab_limit open_in_other_tab recent_projects no_recent_projects
        theme_menu theme_dark theme_light
        variation_values_removed variation_wires_and_values_removed
        no_problems history
        hint_insert hint_wire_start hint_wire_end hint_join hint_press hint_select
        hint_insert_keys hint_wire_start_keys hint_wire_end_keys hint_join_keys hint_press_keys
        hint_select_keys
        saving opening saved saved_unconfirmed open_cancelled no_recovery preferences_not_saved
        untitled project_file cancel close
        unsaved_title dont_save replace_title replace
        recovery_title recovery_body recover discard decide_later
        never_saved damaged_copy copy_not_recovered moments_ago
        finishing close_without_waiting
        accept_assistants assistants_need_permission assistants_unavailable
        permission_warning allow refuse disconnect assistant_changed
        delay_on delay_off advance_time unit_ms retained not_retained selector_first selector_second
        turning_right turning_left turning stopped star delta
        fault_missing_phase fault_repeated_phase fault_winding fault_unearthed
        fault_missing_field fault_both_windings fault_rotor_open fault_missing_capacitor fault_wrong_current
        speed_low speed_high brake_released brake_applied
        section_supply section_protection section_switching section_components
        section_sensors group_ac group_dc group_conductors group_joints group_terminals
        group_fuses group_disconnectors group_breakers group_motor_protection
        group_surge group_contactors group_switches group_contacts group_actuators
        group_motors group_coils group_signals group_power group_inductive
        group_capacitive group_photoelectric group_magnetic group_physical group_proximity short_names brief_names
        section_options group_modify group_zoom group_simulation group_tidy
        group_show group_sheet select_tool move_tool pan_tool
        zoom_window zoom_selection short_grid short_numbers short_values
        short_fit hint_move_start hint_move_end hint_zoom_start hint_zoom_end
        hint_pan hint_move_start_keys hint_move_end_keys hint_zoom_start_keys hint_zoom_end_keys
        hint_pan_keys
        title_bar menu_titles close_window maximize restore minimize list_commands
        open_preferences open_library search_symbol library nothing_found side_panel
        minimize_console fit_drawing zoom_in zoom_out mode_edit mode_simulation
        chip_grid chip_snap chip_numbers chip_values view_top view_top_fit world_axes
        north south east west axis_x axis_y;
    filled:
        installed_version(version) update_last(time) offer_version(size, version) download_progress(percent)
        package_saved(path)
        symbol_key(key) symbol_standard(name) symbol_legacy(reference) symbol_official(reference)
        unsaved_body(name)
        components_selected(count) wires_selected(count)
        connected_to(names) and_more(count, list) cursor_at(what, x, y) terminal_number_of(name) layers_hidden(count)
        close_document(name) active_document(name) grid_coordinates(x, y) command_unknown(word) command_not_number(word) command_usage(usage)
        permission_to_edit(name) permission_to_save(name) assistant_connected(name)
        elapsed(time)
        counter_value(count) steps_at(count) more_of(count, group) zoom_reset(percent);
    counted:
        problems minutes_ago hours_ago days_ago;
}

impl Texts {
    pub fn system_name(self) -> &'static str {
        match std::env::consts::OS {
            "macos" => "macOS",
            "windows" => "Windows",
            "linux" => "Linux",
            other => other,
        }
    }

    pub fn tag(self) -> &'static str {
        self.language.tag()
    }

    pub fn of(language: Language) -> Self {
        Self { language, catalog: language.catalog() }
    }

    fn get(self, key: &str) -> Option<&'static str> {
        self.catalog.0.get(key).copied()
    }

    /// Explicação de um problema.
    pub fn problem(self, code: Code) -> &'static str {
        self.find(&format!("problem.{}", code.as_str()))
    }

    /// Nome de um tipo de componente.
    pub fn display_field(self, field: argio_app::model::DisplayField) -> &'static str {
        self.find(&format!("display.{}", field.key()))
    }

    pub fn kind(self, key: &str) -> &'static str {
        self.find(&format!("kind.{key}"))
    }

    /// Nome de uma cor de componente.
    pub fn color_name(self, key: &str) -> &'static str {
        self.find(&format!("color.{key}"))
    }

    /// Sigla de uma cor, que acompanha o desenho para a cor não ser a única diferença.
    pub fn color_mark(self, key: &str) -> &'static str {
        self.find(&format!("color.{key}.mark"))
    }

    /// As palavras que chamam um comando da linha de comando, nos três idiomas e em minúsculas.
    pub fn command_words(self, verb: Verb) -> Vec<String> {
        let key = format!("command.{}", verb.key());
        let words = Language::ALL.into_iter().filter_map(|language| Self::of(language).get(&key));
        words.flat_map(str::split_whitespace).map(str::to_lowercase).collect()
    }

    /// Como escrever um comando.
    pub fn command_form(self, verb: Verb) -> &'static str {
        self.find(&format!("usage.{}", verb.key()))
    }

    /// Nome do aspecto em que um componente pode ser trocado, como o contato ou os polos.
    pub fn variation_name(self, axis: &str) -> &'static str {
        self.find(&format!("variation.{axis}"))
    }

    /// Nome de uma opção de um aspecto, como `NA` ou `3 polos`.
    pub fn option_name(self, option: &str) -> &'static str {
        self.find(&format!("option.{option}"))
    }

    /// Nome de um tipo de condutor.
    pub fn conductor_name(self, key: &str) -> &'static str {
        self.find(&format!("conductor.{key}"))
    }

    /// Sigla de um tipo de condutor, escrita sobre o fio.
    pub fn conductor_mark(self, key: &str) -> &'static str {
        self.find(&format!("conductor.{key}.mark"))
    }

    /// Só a mensagem que faltar sai em inglês. A chave nunca aparece.
    fn find(self, key: &str) -> &'static str {
        self.get(key).or_else(|| Self::of(Language::English).get(key)).unwrap_or(UNAVAILABLE)
    }

    fn count(self, key: &str, count: usize) -> String {
        // Na falta da tradução, a forma também é a do inglês.
        let text = [self, Self::of(Language::English)]
            .into_iter()
            .find_map(|texts| texts.get(&format!("{key}[{}]", texts.language.form(count))));
        fill(text.unwrap_or(UNAVAILABLE), &[("count", &count.to_string())])
    }
}

#[cfg(test)]
impl Texts {
    /// Os mesmos textos sem uma das mensagens, como se a tradução dela tivesse sido esquecida.
    pub fn without(self, key: &str) -> Self {
        let mut catalog = self.catalog.0.clone();
        assert!(catalog.remove(key).is_some(), "{key}");
        Self { catalog: Box::leak(Box::new(Catalog(catalog))), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCES: [&str; 3] =
        [include_str!("i18n/pt-BR.txt"), include_str!("i18n/es.txt"), include_str!("i18n/en.txt")];

    /// Os valores que um texto recebe, em ordem.
    fn values(text: &str) -> Vec<&str> {
        let mut found: Vec<_> =
            text.split('{').skip(1).filter_map(|part| Some(part.split_once('}')?.0)).collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    #[test]
    fn catalogs_should_have_the_same_messages_with_the_same_values() {
        let required = required();
        for source in SOURCES {
            let language = source.lines().next().unwrap();
            let lines = source.lines().filter(|line| !line.is_empty() && !line.starts_with('#'));
            let mut seen = BTreeMap::new();
            for line in lines {
                let (key, text) = line.split_once(" = ").unwrap_or_else(|| panic!("{line}"));
                assert!(!text.trim().is_empty() && text.trim() == text, "{language} {line}");
                assert_eq!(text.matches('{').count(), text.matches('}').count(), "{line}");
                assert!(seen.insert(key.to_owned(), values(text)).is_none(), "repetida: {line}");
            }
            for (key, values) in &required {
                assert_eq!(seen.get(key), Some(values), "{language} {key}");
            }
            let extra = seen.keys().find(|key| !required.contains_key(*key));
            assert_eq!(extra, None, "{language}");
        }
    }

    #[test]
    fn system_language_should_lead_to_the_closest_translation() {
        for (system, expected) in [
            (Some("pt-PT"), Language::Portuguese),
            (Some("pt-BR"), Language::Portuguese),
            (Some("pt"), Language::Portuguese),
            (Some("es-MX"), Language::Spanish),
            (Some("ES_ar"), Language::Spanish),
            (Some("en-US"), Language::English),
            (Some("fr-FR"), Language::English),
            (Some("pts"), Language::English),
            (Some("C"), Language::English),
            (Some(""), Language::English),
            (None, Language::English),
        ] {
            let choice = Choice::new(system, &Preferences::default());
            assert_eq!(choice.texts().language, expected, "{system:?}");
            assert_eq!(choice.preferences(), Preferences::default());
        }
    }

    #[test]
    fn only_known_choices_should_replace_the_system_language() {
        for (saved, expected) in [
            ("es", Language::Spanish),
            ("en", Language::English),
            ("pt-BR", Language::Portuguese),
            ("pt", Language::Portuguese),
            ("es-MX", Language::Portuguese),
            ("", Language::Portuguese),
            ("../en", Language::Portuguese),
        ] {
            let preferences =
                Preferences { language: Some(saved.to_owned()), ..Preferences::default() };
            let choice = Choice::new(Some("pt-PT"), &preferences);
            assert_eq!(choice.texts().language, expected, "{saved}");
        }
    }

    #[test]
    fn missing_message_should_be_the_only_one_in_english() {
        let (spanish, english) = (Texts::of(Language::Spanish), Texts::of(Language::English));
        let broken = spanish.without("problem.unlinked_contact").without("problems[one]");
        let code = Code::UnlinkedContact;
        assert_eq!(broken.problem(code), english.problem(code));
        assert_ne!(spanish.problem(code), english.problem(code));
        assert_eq!(broken.save(), spanish.save());
        assert_eq!(broken.problems(1), "1 problem");
        assert_eq!(broken.problems(2), spanish.problems(2));
        // A forma é a do inglês, que tem outra regra para zero.
        let broken = Texts::of(Language::Portuguese).without("days_ago[one]");
        assert_eq!(broken.days_ago(0), "0 days ago");
        // Um tipo que não existe no catálogo não chega aqui, e mesmo assim não mostra a chave.
        assert_eq!(english.kind("motor.three_phase"), UNAVAILABLE);
    }

    #[test]
    fn plural_should_follow_each_language() {
        let shown = |language, count| Texts::of(language).days_ago(count);
        assert_eq!(
            [0, 1, 2].map(|n| shown(Language::Portuguese, n)),
            ["há 0 dia", "há 1 dia", "há 2 dias"]
        );
        assert_eq!(
            [0, 1, 2].map(|n| shown(Language::Spanish, n)),
            ["hace 0 días", "hace 1 día", "hace 2 días"]
        );
        assert_eq!(
            [0, 1, 2].map(|n| shown(Language::English, n)),
            ["0 days ago", "1 day ago", "2 days ago"]
        );
    }

    #[test]
    fn value_with_message_syntax_should_be_shown_literally() {
        let texts = Choice::new(Some("en"), &Preferences::default()).texts();
        for name in ["{name}", "{count} = {", "}{", "a = b", "# c", "{", "%s $1 \\n"] {
            assert_eq!(
                texts.unsaved_body(name),
                format!("{name} has changes that were not saved.")
            );
        }
        assert_eq!(fill("{a}{b}", &[("a", "{b}"), ("b", "2")]), "{b}2");
    }
}
