use super::*;
use crate::i18n::{Language, Texts};
use argio_tools::Operation;

fn texts() -> Texts {
    Texts::of(Language::Portuguese)
}

fn one(text: &str) -> Operation {
    let mut parsed =
        parse(text, texts()).unwrap_or_else(|mistake| unreachable!("{text}: {mistake:?}"));
    assert_eq!(parsed.len(), 1, "{text}");
    parsed.remove(0)
}

fn s(text: &str) -> String {
    text.to_owned()
}

#[test]
fn every_command_should_become_the_operation_of_the_tools() {
    assert_eq!(
        one("inserir coil.relay K7 10 -4"),
        Operation::Insert {
            kind: s("coil.relay"),
            label: Some(s("K7")),
            coil: None,
            color: None,
            at: Some([10, -4]),
            rotation: None
        }
    );
    assert_eq!(
        one("inserir coil.relay 3 4"),
        Operation::Insert {
            kind: s("coil.relay"),
            label: None,
            coil: None,
            color: None,
            at: Some([3, 4]),
            rotation: None
        }
    );
    assert_eq!(
        one("inserir coil.relay K2"),
        Operation::Insert {
            kind: s("coil.relay"),
            label: Some(s("K2")),
            coil: None,
            color: None,
            at: None,
            rotation: None
        }
    );
    assert_eq!(
        one("inserir lamp.pilot"),
        Operation::Insert {
            kind: s("lamp.pilot"),
            label: None,
            coil: None,
            color: None,
            at: None,
            rotation: None
        }
    );
    assert_eq!(
        one("ligar S1.2 K1.A1"),
        Operation::Connect { from: s("S1.2"), to: s("K1.A1"), conductor: None }
    );
    assert_eq!(
        one("ligar S1.2 K1.A1 phase"),
        Operation::Connect { from: s("S1.2"), to: s("K1.A1"), conductor: Some(s("phase")) }
    );
    assert_eq!(one("mover K1 5 -2"), Operation::Move { component: s("K1"), at: [5, -2] });
    assert_eq!(one("girar K1"), Operation::Rotate { component: s("K1") });
    assert_eq!(one("remover K1"), Operation::Remove { component: s("K1") });
    assert_eq!(one("renomear K1 K9"), Operation::Rename { component: s("K1"), label: s("K9") });
    assert_eq!(
        one("trocar S1 button.momentary.nc"),
        Operation::Retype { component: s("S1"), to: s("button.momentary.nc") }
    );
    assert_eq!(
        one("numerar S1.1 13"),
        Operation::Number { terminal: s("S1.1"), number: Some(s("13")) }
    );
    assert_eq!(one("numerar S1.1 -"), Operation::Number { terminal: s("S1.1"), number: None });
    assert_eq!(one("soltar S1.1"), Operation::Disconnect { terminal: s("S1.1") });
    assert_eq!(
        one("cor H1 green"),
        Operation::Color { component: s("H1"), color: Some(s("green")) }
    );
    assert_eq!(one("cor H1 -"), Operation::Color { component: s("H1"), color: None });
    assert_eq!(one("vincular C1 K1"), Operation::Link { contact: s("C1"), coil: Some(s("K1")) });
    assert_eq!(one("vincular C1 -"), Operation::Link { contact: s("C1"), coil: None });
    assert_eq!(one("arrumar"), Operation::Arrange { components: None });
}

#[test]
fn the_words_of_the_three_languages_should_work_in_any_of_them() {
    for text in ["remover K1", "eliminar K1", "remove K1", "REMOVER   K1  "] {
        assert_eq!(one(text), Operation::Remove { component: s("K1") }, "{text}");
    }
    for language in Language::ALL {
        let texts = Texts::of(language);
        for verb in Verb::ALL {
            assert!(!texts.command_words(verb).is_empty(), "{verb:?}");
            assert!(!texts.command_form(verb).is_empty(), "{verb:?}");
        }
    }
    // Duas palavras nunca chamam comandos diferentes.
    let mut seen: Vec<(String, Verb)> = Vec::new();
    for verb in Verb::ALL {
        for word in texts().command_words(verb) {
            if let Some((_, other)) = seen.iter().find(|(known, _)| *known == word) {
                assert_eq!(*other, verb, "{word}");
            }
            seen.push((word, verb));
        }
    }
}

#[test]
fn a_bad_line_should_say_what_is_wrong() {
    let mistake = |text: &str| parse(text, texts()).unwrap_err();
    assert_eq!(mistake(""), Mistake::Empty);
    assert_eq!(mistake("   "), Mistake::Empty);
    assert_eq!(mistake("?"), Mistake::Help);
    assert_eq!(mistake("voar K1"), Mistake::Unknown(s("voar")));
    assert_eq!(mistake("girar"), Mistake::Usage(Verb::Rotate));
    assert_eq!(mistake("girar K1 K2"), Mistake::Usage(Verb::Rotate));
    assert_eq!(mistake("ligar A.1"), Mistake::Usage(Verb::Connect));
    assert_eq!(mistake("ligar A.1 B.1 phase extra"), Mistake::Usage(Verb::Connect));
    assert_eq!(mistake("mover K1 5"), Mistake::Usage(Verb::Move));
    assert_eq!(mistake("mover K1 cinco 2"), Mistake::Number(s("cinco")));
    assert_eq!(mistake("inserir"), Mistake::Usage(Verb::Insert));
    assert_eq!(mistake("inserir coil.relay a b c d"), Mistake::Usage(Verb::Insert));
    assert_eq!(mistake("arrumar tudo"), Mistake::Usage(Verb::Arrange));
}
