//! Cenários de aceite do PRD que não dependem de interface.
//!
//! O nome de cada teste começa com o cenário que ele cobre. Quando o cenário também tem uma parte
//! visual, o comentário informa o que falta.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "funções auxiliares de teste ficam fora de `#[test]`"
)]

use argio_app::editor::{Anchor, Edit, EditError, Editor, Selection};
use argio_app::{Action, ActionError, Origin, Project};
use argio_catalog::{CONDUCTORS, CatalogError, ChangeError, CheckedDocument, check};
use argio_domain::{
    Component, ComponentId, Delays, Designation, Document, DomainError, Endpoint, Point, Rotation,
    Wire,
};
use argio_simulation::{
    Blocker, Connection, Fault, Halt, Motion, Session, Speed, Spin, Warning, compile,
};
use argio_storage::{ReadError, read, write};
use std::collections::BTreeSet;
use uuid::Uuid;

const SEAL: &str = include_str!("../../../docs/exemplos/selo.aio");

/// Um componente: identificador, tipo e bobina associada.
type Part<'a> = (&'a str, &'a str, &'a str);

const SOURCE: Part<'_> = ("v", "source.dc2", "");
const NO: &str = "contact.aux.no";
const NC: &str = "contact.aux.nc";
const PUSH: &str = "button.momentary.no";
const COIL: &str = "coil.relay";
const LAMP: &str = "lamp.pilot";

fn cid(text: &str) -> ComponentId {
    text.try_into().unwrap()
}

/// Monta um esquema validado. Cada texto de `wires` lista terminais ligados em sequência.
fn schematic(parts: &[Part<'_>], wires: &[&str]) -> CheckedDocument {
    check(draft(parts, wires)).unwrap()
}

/// Monta o documento sem validar, para os casos que `check` deve recusar.
fn draft(parts: &[Part<'_>], wires: &[&str]) -> Document {
    let components = parts.iter().map(|&(id, kind, coil)| {
        let component = Component {
            kind: kind.into(),
            label: id.try_into().unwrap(),
            at: Point::new(0, 0).unwrap(),
            rotation: Rotation::R0,
            coil: (!coil.is_empty()).then(|| cid(coil)),
            color: None,
            delays: None,
            display: Default::default(),
            numbers: std::collections::BTreeMap::new(),
        };
        (cid(id), component)
    });
    let end = |text: &str| {
        let (component, terminal) = text.split_once('.').unwrap();
        Endpoint::Terminal(cid(component), terminal.try_into().unwrap())
    };
    let wires = wires.iter().flat_map(|line| {
        let ends: Vec<_> = line.split(' ').map(end).collect();
        ends.windows(2)
            .map(|pair| Wire {
                from: pair[0].clone(),
                to: pair[1].clone(),
                points: vec![],
                conductor: None,
            })
            .collect::<Vec<_>>()
    });
    let wires = wires.enumerate().map(|(i, w)| (format!("w{i}").as_str().try_into().unwrap(), w));
    Document::new(components, [], wires).unwrap()
}

fn seal() -> CheckedDocument {
    check(read(SEAL.as_bytes()).unwrap()).unwrap()
}

/// Executa os eventos. Cada texto lista os botões pressionados naquele momento.
fn run(document: &CheckedDocument, events: &[&str]) -> Result<String, Halt> {
    let circuit = compile(document).expect("o esquema deveria iniciar");
    let mut session = Session::start(circuit)?;
    for event in events {
        let pressed: BTreeSet<_> = event.split_whitespace().map(cid).collect();
        session = session.press(&pressed)?;
    }
    Ok(session.active().map(ComponentId::as_str).collect::<Vec<_>>().join(" "))
}

fn active(text: &str) -> Result<String, Halt> {
    Ok(text.to_owned())
}

fn ids(text: &str) -> Vec<ComponentId> {
    text.split_whitespace().map(cid).collect()
}

/// Exercício de referência: S1 comanda K1, e um contato de K1 comanda H1.
fn reference(contact: &str) -> CheckedDocument {
    schematic(
        &[SOURCE, ("s1", PUSH, ""), ("k1", COIL, ""), ("c1", contact, "k1"), ("h1", LAMP, "")],
        &["v.+ s1.1 c1.1", "s1.2 k1.A1", "c1.2 h1.X1", "v.- k1.A2 h1.X2"],
    )
}

#[test]
fn ca_01_reference_exercise_follows_the_contact_type() {
    let open = reference(NO);
    assert_eq!(run(&open, &[]), active(""));
    assert_eq!(run(&open, &["s1"]), active("h1 k1"));
    assert_eq!(run(&open, &["s1", ""]), active(""));
    let closed = reference(NC);
    assert_eq!(run(&closed, &[]), active("h1"));
    assert_eq!(run(&closed, &["s1"]), active("k1"));
    assert_eq!(run(&closed, &["s1", ""]), active("h1"));
}

#[test]
fn ca_02_seal_holds_until_stop_is_pressed() {
    assert_eq!(run(&seal(), &["s1", ""]), active("h1 k1"));
    assert_eq!(run(&seal(), &["s1", "", "s0"]), active(""));
    assert_eq!(run(&seal(), &["s1", "", "s0", ""]), active(""));
    assert_eq!(run(&seal(), &["s1", "", "s0", "", "s1", ""]), active("h1 k1"));
}

/// Abre um documento no editor, com identificadores em sequência.
fn editor(document: CheckedDocument) -> Editor<impl FnMut() -> Uuid> {
    let mut count = 0;
    Editor::new(document, move || {
        count += 1;
        Uuid::from_u128(count)
    })
}

/// Executa ações em um projeto com a simulação já iniciada.
fn perform(document: &CheckedDocument, actions: &[Action]) -> Project<fn() -> Uuid> {
    let mut project: Project<fn() -> Uuid> = Project::new(document.clone(), Uuid::new_v4);
    for action in [Action::Start].iter().chain(actions) {
        project.perform(action).unwrap();
    }
    project
}

fn press(id: &str, by: Origin) -> Action {
    Action::Press(cid(id), by)
}

fn release(id: &str, by: Origin) -> Action {
    Action::Release(cid(id), by)
}

/// Bobinas energizadas e lâmpadas acesas do projeto em simulação.
fn lit(project: &Project<fn() -> Uuid>) -> String {
    let simulation = project.simulation().expect("a simulação deveria continuar");
    simulation.active().map(ComponentId::as_str).collect::<Vec<_>>().join(" ")
}

fn only(id: &str) -> Selection {
    Selection { components: [cid(id)].into(), ..Selection::default() }
}

#[test]
fn ca_03_crossing_wires_join_only_with_a_junction() {
    // A lâmpada depende do fio vertical, que só cruza o horizontal vindo do positivo.
    let crossing = schematic(
        &[SOURCE, ("h1", LAMP, ""), ("s1", PUSH, ""), ("s2", PUSH, "")],
        &["v.+ s1.1", "s2.2 h1.X1", "h1.X2 v.-", "s1.2 s2.1"],
    );
    let mut editor = editor(crossing);
    let moved = editor.batch(|batch| {
        let places = [("v", -10, 0), ("s2", 0, -20), ("s1", 10, 0), ("h1", 0, 20)];
        places.into_iter().try_for_each(|(id, dx, dy)| {
            batch.edit(&Edit::Move { selection: only(id), dx, dy }).map(drop)
        })
    });
    assert_eq!(moved, Ok(()));
    let separate = editor.document().clone();
    assert_eq!(run(&separate, &[]), active(""));
    let junction = editor.edit(&Edit::Join(Point::new(0, -2).unwrap())).unwrap();
    assert_eq!((junction.junctions.len(), junction.wires.len()), (1, 4));
    assert_eq!(run(editor.document(), &[]), active("h1"));
    assert!(editor.undo().unwrap());
    assert_eq!(editor.document(), &separate);
    assert_eq!(run(editor.document(), &[]), active(""));
}

#[test]
fn ca_04_removing_the_coil_is_diagnosed_and_reversible() {
    let original = seal();
    let mut editor = editor(original.clone());
    editor.edit(&Edit::Remove(only("k1"))).unwrap();
    let blockers = compile(editor.document()).err().unwrap();
    let unlinked: Vec<_> = blockers
        .iter()
        .filter_map(|b| if let Blocker::UnlinkedContact(id) = b { Some(id.as_str()) } else { None })
        .collect();
    assert_eq!(unlinked, ["k1-lamp", "k1-selo"]);
    let bytes = write(editor.document().document()).unwrap();
    assert!(read(&bytes).is_ok(), "o esquema incompleto deve abrir");
    assert!(editor.undo().unwrap());
    assert_eq!(**editor.document(), original);
    let bytes = write(editor.document().document()).unwrap();
    assert_eq!(bytes, write(original.document()).unwrap());
    assert_eq!(run(editor.document(), &["s1", ""]), active("h1 k1"));
}

#[test]
fn ca_05_self_interrupting_relay_oscillates() {
    let buzzer = schematic(
        &[SOURCE, ("c", NC, "k1"), ("k1", COIL, "")],
        &["v.+ c.1", "c.2 k1.A1", "k1.A2 v.-"],
    );
    assert_eq!(run(&buzzer, &[]), Err(Halt::Oscillation(ids("k1"))));
}

#[test]
fn ca_07_short_and_series_are_told_apart() {
    let short = schematic(&[SOURCE, ("h1", LAMP, "")], &["v.+ h1.X1", "h1.X2 v.- v.+"]);
    assert_eq!(run(&short, &[]), Err(Halt::Short(vec![])));
    let series = schematic(
        &[SOURCE, ("h1", LAMP, ""), ("h2", LAMP, ""), ("h3", LAMP, "")],
        &["v.+ h1.X1 h3.X1", "h1.X2 h2.X1", "h2.X2 h3.X2 v.-"],
    );
    assert_eq!(run(&series, &[]), Err(Halt::Series(ids("h1 h2"))));
}

#[test]
fn ca_08_faults_that_appear_on_a_button_end_the_session() {
    let short = schematic(
        &[SOURCE, ("h1", LAMP, ""), ("s1", PUSH, ""), ("s2", PUSH, "")],
        &["v.+ h1.X1 s1.1 s2.1", "v.- h1.X2 s1.2", "s2.2 h1.X1"],
    );
    assert_eq!(run(&short, &[]), active("h1"));
    assert_eq!(run(&short, &["s1 s2"]), Err(Halt::Short(ids("s1"))));
    let series = schematic(
        &[SOURCE, ("h1", LAMP, ""), ("h2", LAMP, ""), ("s1", PUSH, "")],
        &["v.+ h1.X1", "h1.X2 s1.1", "s1.2 h2.X1", "h2.X2 v.-"],
    );
    assert_eq!(run(&series, &[]), active(""));
    assert_eq!(run(&series, &["s1"]), Err(Halt::Series(ids("h1 h2"))));
    let mut project = perform(&series, &[]);
    let rename = Action::Edit(Edit::Rename { id: cid("h1"), label: "H9".try_into().unwrap() });
    assert_eq!(project.perform(&rename), Err(ActionError::Running));
    let halted = project.perform(&press("s1", Origin::Pointer));
    assert_eq!(halted, Err(ActionError::Halted(Halt::Series(ids("h1 h2")))));
    assert!(project.simulation().is_none());
    project.perform(&release("s1", Origin::Pointer)).unwrap();
    project.perform(&rename).unwrap();
}

#[test]
fn ca_09_locked_button_survives_the_loss_of_focus() {
    let lamps = schematic(
        &[SOURCE, ("h1", LAMP, ""), ("h2", LAMP, ""), ("s1", PUSH, ""), ("s2", PUSH, "")],
        &["v.+ s1.1 s2.1", "s1.2 h1.X1", "s2.2 h2.X1", "h1.X2 h2.X2 v.-"],
    );
    let lock = Action::ToggleLock(cid("s1"));
    let mut project = perform(&lamps, &[lock, press("s2", Origin::Pointer)]);
    assert_eq!(lit(&project), "h1 h2");
    project.perform(&Action::ReleaseUnlocked).unwrap();
    assert_eq!(lit(&project), "h1");
    assert_eq!(*project.simulation().unwrap().locked(), [cid("s1")].into());
    // Um novo clique desfaz a trava.
    project.perform(&press("s1", Origin::Pointer)).unwrap();
    assert_eq!(lit(&project), "h1");
    project.perform(&release("s1", Origin::Pointer)).unwrap();
    assert_eq!(lit(&project), "");
}

#[test]
fn ca_10_cross_interlock_on_one_button_has_no_stable_state() {
    let interlock = schematic(
        &[
            SOURCE,
            ("s1", PUSH, ""),
            ("a", NC, "k2"),
            ("b", NC, "k1"),
            ("k1", COIL, ""),
            ("k2", COIL, ""),
        ],
        &["v.+ s1.1", "s1.2 a.1 b.1", "a.2 k1.A1", "b.2 k2.A1", "k1.A2 k2.A2 v.-"],
    );
    assert_eq!(run(&interlock, &[]), active(""));
    assert_eq!(run(&interlock, &["s1"]), Err(Halt::Oscillation(ids("k1 k2"))));
}

#[test]
fn ca_17_focus_loss_releases_together() {
    assert_eq!(run(&seal(), &["s1", "s0 s1"]), active(""));
    assert_eq!(run(&seal(), &["s1", "s0 s1", ""]), active(""));
    // Soltar em dois eventos daria outro resultado quando S0 é solto primeiro.
    assert_eq!(run(&seal(), &["s1", "s0 s1", "s1", ""]), active("h1 k1"));
    assert_eq!(run(&seal(), &["s1", "s0 s1", "s0", ""]), active(""));
    let held = [press("s1", Origin::Pointer), press("s0", Origin::Keyboard)];
    let mut project = perform(&seal(), &held);
    project.perform(&Action::ReleaseUnlocked).unwrap();
    assert_eq!(lit(&project), "");
    assert!(project.simulation().unwrap().pressed().is_empty());
    let again = [press("s1", Origin::Pointer), release("s1", Origin::Pointer)];
    again.iter().for_each(|action| drop(project.perform(action).unwrap()));
    assert_eq!(lit(&project), "h1 k1");
}

#[test]
fn ca_18_pending_link_opens_but_wrong_links_are_refused() {
    let link = "\"params\": {},\n      \"coil\": \"k1\"";
    assert!(SEAL.contains(link));
    let with = |text: &str| SEAL.replacen(link, text, 1);
    let pending = check(read(with("\"params\": {}").as_bytes()).unwrap()).unwrap();
    assert!(matches!(&compile(&pending).err().unwrap()[..], [Blocker::UnlinkedContact(_)]));
    let lamp = read(with("\"params\": {}, \"coil\": \"h1\"").as_bytes()).unwrap();
    assert!(
        matches!(check(lamp), Err(CatalogError::NotACoil { target, .. }) if target == cid("h1"))
    );
    assert!(matches!(
        read(with("\"params\": {}, \"coil\": \"zz\"").as_bytes()),
        Err(ReadError::Domain(DomainError::UnknownComponent(id))) if id == cid("zz")
    ));
}

#[test]
fn ca_23_button_stays_pressed_until_every_origin_releases_it() {
    let reference = reference(NO);
    let mut project = perform(&reference, &[press("s1", Origin::Keyboard)]);
    for (action, expected) in [
        (press("s1", Origin::Pointer), "h1 k1"),
        (release("s1", Origin::Pointer), "h1 k1"),
        (release("s1", Origin::Keyboard), ""),
    ] {
        project.perform(&action).unwrap();
        assert_eq!(lit(&project), expected, "{action:?}");
    }
}

#[test]
fn ca_24_moving_turning_and_renaming_keep_the_links() {
    let original = seal();
    let mut editor = editor(original.clone());
    let edits = [
        Edit::Move { selection: only("k1"), dx: 3, dy: 1 },
        Edit::Rotate([cid("k1")].into()),
        Edit::Rename { id: cid("k1"), label: "K9".try_into().unwrap() },
    ];
    for edit in &edits {
        editor.edit(edit).unwrap();
        assert_eq!(run(editor.document(), &["s1", ""]), active("h1 k1"), "{edit:?}");
    }
    assert_eq!(editor.document().document().components()[&cid("k1")].label.as_str(), "K9");
    for _ in &edits {
        assert!(editor.undo().unwrap());
        assert_eq!(run(editor.document(), &["s1", ""]), active("h1 k1"));
    }
    assert!(!editor.can_undo(), "cada ação deve ocupar uma etapa");
    assert_eq!(**editor.document(), original);
}

#[test]
fn ca_26_each_blocker_has_its_own_diagnostic() {
    let lamp = ("h1", LAMP, "");
    let blockers = |parts: &[Part<'_>], wires: &[&str]| compile(&schematic(parts, wires)).err();
    assert_eq!(blockers(&[lamp], &["h1.X1 h1.X2"]), Some(vec![Blocker::MissingSource]));
    assert_eq!(
        blockers(&[SOURCE, ("v2", "source.dc2", ""), lamp], &["v.+ v2.+ h1.X1", "v.- v2.- h1.X2"]),
        Some(vec![Blocker::MultipleSources(ids("v v2"))])
    );
    assert_eq!(
        blockers(&[SOURCE, lamp], &["v.+ h1.X1", "v.- v.-"]),
        Some(vec![Blocker::LooseTerminal(cid("h1"), "X2")])
    );
    let repeated = SEAL.replacen(r#""label": "H1""#, r#""label": "K1""#, 1);
    let repeated = check(read(repeated.as_bytes()).unwrap()).unwrap();
    assert_eq!(
        compile(&repeated).err(),
        Some(vec![Blocker::DuplicateLabel("K1".try_into().unwrap(), ids("h1 k1"))])
    );
}

/// Cobre o motor. O desenho, as palavras e o JSON estão em `argio-desktop` e `argio-cli`.
#[test]
fn ca_55_single_poles_should_be_one_source_and_supply_the_new_loads() {
    const PLUS: &str = "source.dc.plus";
    const MINUS: &str = "source.dc.minus";
    let circuit = schematic(
        &[
            ("p1", PLUS, ""),
            ("p2", PLUS, ""),
            ("n1", MINUS, ""),
            ("s1", PUSH, ""),
            ("h1", LAMP, ""),
            ("r1", "power.resistor.i", ""),
            ("e1", "detector.photo.emitter", ""),
        ],
        &[
            "p1.+ s1.1",
            "s1.2 h1.X1",
            "h1.X2 n1.-",
            "p2.+ r1.1",
            "r1.2 n1.-",
            "p2.+ e1.BN",
            "e1.BU n1.-",
        ],
    );
    assert_eq!(run(&circuit, &[]), active("e1 r1"));
    assert_eq!(run(&circuit, &["s1"]), active("e1 h1 r1"));
    assert_eq!(run(&circuit, &["s1", ""]), active("e1 r1"));

    let lamp = ("h1", LAMP, "");
    let blockers = |parts: &[Part<'_>], wires: &[&str]| compile(&schematic(parts, wires)).err();
    assert_eq!(
        blockers(&[("p1", PLUS, ""), ("p2", PLUS, ""), lamp], &["p1.+ h1.X1", "h1.X2 p2.+"]),
        Some(vec![Blocker::MissingSource])
    );
    assert_eq!(
        blockers(&[SOURCE, ("n1", MINUS, ""), lamp], &["v.+ h1.X1", "h1.X2 v.- n1.-"]),
        Some(vec![Blocker::MultipleSources(ids("n1 v"))])
    );
    let series = schematic(
        &[("p1", PLUS, ""), ("n1", MINUS, ""), ("r1", "power.resistor.i", ""), lamp],
        &["p1.+ r1.1", "r1.2 h1.X1", "h1.X2 n1.-"],
    );
    assert_eq!(run(&series, &[]), Err(Halt::Series(ids("h1 r1"))));
    let short = schematic(&[("p1", PLUS, ""), ("n1", MINUS, "")], &["p1.+ n1.-"]);
    assert_eq!(run(&short, &[]), Err(Halt::Short(vec![])));
}

/// Cobre o comportamento. Shift+clique, Shift+Espaço e as palavras estão em `argio-desktop`.
#[test]
fn ca_56_tripped_protection_should_stay_open_until_reset() {
    let tripped = |project: &Project<fn() -> Uuid>| {
        let simulation = project.simulation().expect("a simulação deveria continuar");
        simulation.tripped().iter().map(ComponentId::as_str).collect::<Vec<_>>().join(" ")
    };
    for kind in ["protection.mcb.i", "protection.motor_breaker.i", "protection.fuse_disconnector.i"]
    {
        let circuit = schematic(
            &[SOURCE, ("q1", kind, ""), ("h1", LAMP, "")],
            &["v.+ q1.1", "q1.2 h1.X1", "h1.X2 v.-"],
        );
        let once = [press("q1", Origin::Pointer), release("q1", Origin::Pointer)];
        let mut project = perform(&circuit, &once);
        assert_eq!(lit(&project), "h1", "{kind} ligado");
        project.perform(&Action::Trip(cid("q1"))).unwrap();
        assert_eq!((lit(&project), tripped(&project)), (String::new(), "q1".to_owned()), "{kind}");
        project.perform(&Action::ReleaseUnlocked).unwrap();
        assert_eq!(tripped(&project), "q1", "{kind} continua disparado ao perder o foco");
        for action in &once {
            project.perform(action).unwrap();
        }
        assert_eq!((lit(&project), tripped(&project)), (String::new(), String::new()), "{kind}");
        for action in &once {
            project.perform(action).unwrap();
        }
        assert_eq!(lit(&project), "h1", "{kind} ligado de novo");
    }
    // Um comando que não admite disparo continua como estava.
    let circuit = schematic(
        &[SOURCE, ("s1", "switch.maintained.no", ""), ("h1", LAMP, "")],
        &["v.+ s1.1", "s1.2 h1.X1", "h1.X2 v.-"],
    );
    let mut project = perform(&circuit, &[press("s1", Origin::Pointer)]);
    project.perform(&Action::Trip(cid("s1"))).unwrap();
    assert_eq!((lit(&project), tripped(&project)), ("h1".to_owned(), String::new()));
}

const PLUS: &str = "source.dc.plus";
const MINUS: &str = "source.dc.minus";

/// Duas lâmpadas ligadas a um componente de vários caminhos: uma em cada.
fn two_lamps(kind: &str, coil: &str, wires: &[&str]) -> CheckedDocument {
    schematic(
        &[
            ("p1", PLUS, ""),
            ("n1", MINUS, ""),
            ("x1", kind, coil),
            ("h1", LAMP, ""),
            ("h2", LAMP, ""),
        ],
        wires,
    )
}

/// Pares que abrem e fecham juntos: NA+NF, comutado, polos de contator, dispositivos multipolares,
/// bornes e detectores de três fios. Cobre o motor. O desenho e as palavras estão em
/// `argio-desktop`.
#[test]
fn ca_57_paths_of_one_component_should_change_together() {
    // NA+NF: o par NF conduz em repouso, e o NA, acionado.
    let pairs = ["p1.+ x1.13 x1.21", "x1.14 h1.X1", "x1.22 h2.X1", "h1.X2 h2.X2 n1.-"];
    let button = two_lamps("button.momentary.no_nc", "", &pairs);
    assert_eq!(run(&button, &[]), active("h2"));
    assert_eq!(run(&button, &["x1"]), active("h1"));
    assert_eq!(run(&button, &["x1", ""]), active("h2"));
    let mushroom = two_lamps("button.mushroom.no_nc", "", &pairs);
    assert_eq!(run(&mushroom, &["x1"]), active("h1"));

    // Comutado: o comum passa de 12 para 14.
    let changeover = two_lamps(
        "button.momentary.co",
        "",
        &["p1.+ x1.11", "x1.12 h1.X1", "x1.14 h2.X1", "h1.X2 h2.X2 n1.-"],
    );
    assert_eq!(run(&changeover, &[]), active("h1"));
    assert_eq!(run(&changeover, &["x1"]), active("h2"));

    // Contato comutado de uma bobina.
    let relay = schematic(
        &[
            ("p1", PLUS, ""),
            ("n1", MINUS, ""),
            ("s1", PUSH, ""),
            ("k1", COIL, ""),
            ("x1", "contact.aux.co", "k1"),
            ("h1", LAMP, ""),
            ("h2", LAMP, ""),
        ],
        &[
            "p1.+ s1.1 x1.11",
            "s1.2 k1.A1",
            "k1.A2 n1.-",
            "x1.12 h1.X1",
            "x1.14 h2.X1",
            "h1.X2 h2.X2 n1.-",
        ],
    );
    assert_eq!(run(&relay, &[]), active("h1"));
    assert_eq!(run(&relay, &["s1"]), active("h2 k1"));

    // Contator de três polos: uma bobina fecha os três juntos.
    let contactor = schematic(
        &[
            ("p1", PLUS, ""),
            ("n1", MINUS, ""),
            ("s1", PUSH, ""),
            ("k1", COIL, ""),
            ("x1", "contactor.iii", "k1"),
            ("h1", LAMP, ""),
            ("h2", LAMP, ""),
            ("h3", LAMP, ""),
        ],
        &[
            "p1.+ s1.1 x1.1 x1.3 x1.5",
            "s1.2 k1.A1",
            "k1.A2 n1.-",
            "x1.2 h1.X1",
            "x1.4 h2.X1",
            "x1.6 h3.X1",
            "h1.X2 h2.X2 h3.X2 n1.-",
        ],
    );
    assert_eq!(run(&contactor, &[]), active(""));
    assert_eq!(run(&contactor, &["s1"]), active("h1 h2 h3 k1"));

    // Dispositivo multipolar: os dois polos ligam e desligam juntos, e disparam juntos.
    let breaker = two_lamps(
        "protection.mcb.ii",
        "",
        &["p1.+ x1.1 x1.3", "x1.2 h1.X1", "x1.4 h2.X1", "h1.X2 h2.X2 n1.-"],
    );
    assert_eq!(run(&breaker, &[]), active(""));
    assert_eq!(run(&breaker, &["x1"]), active("h1 h2"));
    let mut project =
        perform(&breaker, &[press("x1", Origin::Pointer), release("x1", Origin::Pointer)]);
    assert_eq!(lit(&project), "h1 h2");
    project.perform(&Action::Trip(cid("x1"))).unwrap();
    assert_eq!(lit(&project), "");

    // Fusível multipolar: fechado até atuar, e atua nos dois polos.
    let fuse = two_lamps(
        "protection.fuse.in",
        "",
        &["p1.+ x1.1 x1.N1", "x1.2 h1.X1", "x1.N2 h2.X1", "h1.X2 h2.X2 n1.-"],
    );
    assert_eq!(run(&fuse, &[]), active("h1 h2"));
    assert_eq!(run(&fuse, &["x1"]), active(""));

    // Borne: todas as conexões são o mesmo ponto.
    let block = two_lamps(
        "terminal_block.round.3",
        "",
        &["p1.+ x1.1", "x1.2 h1.X1", "x1.3 h2.X1", "h1.X2 h2.X2 n1.-"],
    );
    assert_eq!(run(&block, &[]), active("h1 h2"));
}

/// Detector de três fios: NPN comuta o negativo, e PNP, o positivo. Sem detecção, o NA não
/// conduz, e o NF conduz. A alimentação do detector não é simulada.
#[test]
fn ca_57_three_wire_detector_should_switch_its_output_to_the_chosen_pole() {
    let lit_by = |kind: &str, negative: bool| {
        let (load, supply) =
            if negative { ("p1.+ h1.X1", "h1.X2 b1.BK") } else { ("n1.- h1.X2", "h1.X1 b1.BK") };
        let wires = [load, supply, "b1.BN p1.+", "b1.BU n1.-"];
        let circuit = schematic(
            &[("p1", PLUS, ""), ("n1", MINUS, ""), ("b1", kind, ""), ("h1", LAMP, "")],
            &wires,
        );
        (run(&circuit, &[]).unwrap(), run(&circuit, &["b1"]).unwrap())
    };
    for principle in ["magnetic", "capacitive", "inductive", "photo"] {
        let found = |tech: &str, state: &str, negative| {
            lit_by(&format!("detector.{principle}.{tech}.{state}"), negative)
        };
        assert_eq!(found("npn", "no", true), (String::new(), "h1".to_owned()), "{principle}");
        assert_eq!(found("npn", "nc", true), ("h1".to_owned(), String::new()), "{principle}");
        assert_eq!(found("pnp", "no", false), (String::new(), "h1".to_owned()), "{principle}");
        assert_eq!(found("pnp", "nc", false), ("h1".to_owned(), String::new()), "{principle}");
    }
}

#[test]
fn ca_82_dual_detectors_should_switch_both_outputs_and_expose_wiring_faults() {
    for family in ["inductive", "capacitive", "magnetic", "photo"] {
        for (mode, opposite) in [("npn", "v.+"), ("pnp", "v.-")] {
            let kind = format!("detector.{family}.{mode}.no_nc");
            let parts = [SOURCE, ("b1", kind.as_str(), ""), ("h1", LAMP, ""), ("h2", LAMP, "")];
            let common = format!("{opposite} h1.X1 h2.X1");
            let base = ["v.+ b1.BN", "v.- b1.BU", &common, "b1.BK h1.X2"];
            let intact = schematic(&parts, &[&base[..], &["b1.WH h2.X2"]].concat());
            assert_eq!(run(&intact, &[]), active("h2"), "{kind}");
            assert_eq!(run(&intact, &["b1"]), active("h1"), "{kind}");
            assert_eq!(run(&intact, &["b1", ""]), active("h2"), "{kind}");

            let broken = schematic(&parts, &base);
            let blockers = compile(&broken).err().unwrap();
            assert!(blockers.contains(&Blocker::LooseTerminal(cid("b1"), "WH")), "{kind}");

            let misplaced = format!("b1.BK {opposite}");
            let shorted = schematic(&parts, &[&base[..], &["b1.WH h2.X2", &misplaced]].concat());
            assert_eq!(run(&shorted, &[]), active("h2"), "{kind}");
            assert_eq!(run(&shorted, &["b1"]), Err(Halt::Short(ids("b1"))), "{kind}");
        }
    }
}

/// `Hold` define, em um único evento, o que está acionado e o que está disparado.
#[test]
fn ca_56_hold_should_set_pressed_and_tripped_in_one_event() {
    let circuit = schematic(
        &[SOURCE, ("q1", "protection.mcb.i", ""), ("s1", PUSH, ""), ("h1", LAMP, "")],
        &["v.+ q1.1", "q1.2 s1.1", "s1.2 h1.X1", "h1.X2 v.-"],
    );
    let hold = |pressed: &str, tripped: &str| Action::Hold {
        pressed: ids(pressed).into_iter().collect(),
        tripped: ids(tripped).into_iter().collect(),
    };
    let tripped = |project: &Project<fn() -> Uuid>| {
        let simulation = project.simulation().expect("a simulação deveria continuar");
        simulation.tripped().iter().map(ComponentId::as_str).collect::<Vec<_>>().join(" ")
    };
    let mut project = perform(&circuit, &[hold("q1 s1", "")]);
    assert_eq!((lit(&project), tripped(&project)), ("h1".to_owned(), String::new()));
    project.perform(&hold("s1", "q1")).unwrap();
    assert_eq!((lit(&project), tripped(&project)), (String::new(), "q1".to_owned()));
    project.perform(&hold("s1", "")).unwrap();
    assert_eq!((lit(&project), tripped(&project)), (String::new(), String::new()));
    // Na lista dos dois, vale o disparo.
    project.perform(&hold("q1 s1", "q1")).unwrap();
    assert_eq!((lit(&project), tripped(&project)), (String::new(), "q1".to_owned()));
    // Só quem admite disparo pode ser disparado, e a recusa não deixa nada pela metade.
    let refused = project.perform(&hold("q1 s1", "s1")).unwrap_err();
    assert_eq!(refused, ActionError::CannotTrip(cid("s1")));
    assert_eq!(tripped(&project), "q1");
    let lamp = project.perform(&hold("", "h1")).unwrap_err();
    assert_eq!(lamp, ActionError::NotAButton(cid("h1")));
}

#[test]
fn loose_junction_should_warn_without_blocking() {
    let text = SEAL.replacen(
        "\"junctions\": [",
        "\"junctions\": [{\"id\": \"solta\", \"x\": 0, \"y\": 90},",
        1,
    );
    let document = check(read(text.as_bytes()).unwrap()).unwrap();
    let circuit = compile(&document).unwrap();
    assert_eq!(circuit.warnings(), [Warning::LooseJunction("solta".try_into().unwrap())]);
}

/// ADR-004: o resultado não depende da ordem interna, que segue os identificadores.
#[test]
fn renaming_ids_to_reverse_their_order_should_not_change_results() {
    let names = ["s0", "s1", "k1", "h1"];
    let reversed = ["z9", "y8", "b2", "a1"];
    let mut text = SEAL.to_owned();
    for (from, to) in names.iter().zip(reversed) {
        text = text.replace(&format!("\"{from}\""), &format!("\"{to}\""));
    }
    let document = check(read(text.as_bytes()).unwrap()).unwrap();
    for events in [vec!["s1", ""], vec!["s1", "", "s0", ""], vec!["s1", "s0 s1", ""]] {
        let renamed: Vec<_> =
            events.iter().map(|e| e.replace("s0", "z9").replace("s1", "y8")).collect();
        let renamed: Vec<_> = renamed.iter().map(String::as_str).collect();
        let expected = run(&seal(), &events).unwrap().is_empty();
        assert_eq!(run(&document, &renamed).unwrap().is_empty(), expected, "{events:?}");
    }
}

/// Cobre o motor. Falta automatizar a parte visível: desenho, leitor de tela e o campo `sounding`.
#[test]
fn ca_50_battery_should_supply_siren_and_buzzer_while_pressed() {
    let circuit = schematic(
        &[
            ("g1", "source.battery", ""),
            ("s1", PUSH, ""),
            ("h1", "signal.siren", ""),
            ("h2", "signal.buzzer", ""),
        ],
        &["g1.+ s1.1", "s1.2 h1.X1 h2.X1", "g1.- h1.X2 h2.X2"],
    );
    assert_eq!(run(&circuit, &[]), active(""));
    assert_eq!(run(&circuit, &["s1"]), active("h1 h2"));
    assert_eq!(run(&circuit, &["s1", ""]), active(""));
}

/// Cobre o comportamento. O clique na janela e o teclado estão em `argio-desktop`.
#[test]
fn ca_51_retained_controls_should_keep_their_position_until_actuated_again() {
    for kind in ["switch.maintained.no", "button.mushroom.no"] {
        let circuit = schematic(
            &[SOURCE, ("s1", kind, ""), ("h1", LAMP, "")],
            &["v.+ s1.1", "s1.2 h1.X1", "h1.X2 v.-"],
        );
        let once = [press("s1", Origin::Pointer), release("s1", Origin::Pointer)];
        let mut project = perform(&circuit, &once);
        assert_eq!(lit(&project), "h1", "{kind}");
        project.perform(&Action::ReleaseUnlocked).unwrap();
        assert_eq!(lit(&project), "h1", "{kind} continua ao perder o foco");
        for action in &once {
            project.perform(action).unwrap();
        }
        assert_eq!(lit(&project), "", "{kind}");
    }
}

/// Cobre o comportamento. O desenho, as palavras e o clique estão em `argio-desktop`.
#[test]
fn ca_52_protection_and_isolating_devices_should_follow_their_rest_position() {
    let at_rest = [
        ("protection.fuse.i", "h1"),
        ("switch.disconnector.i", ""),
        ("protection.fuse_disconnector.i", ""),
        ("protection.mcb.i", ""),
        ("protection.motor_breaker.i", ""),
    ];
    for (kind, lit_at_rest) in at_rest {
        let circuit = schematic(
            &[SOURCE, ("q1", kind, ""), ("h1", LAMP, "")],
            &["v.+ q1.1", "q1.2 h1.X1", "h1.X2 v.-"],
        );
        let once = [press("q1", Origin::Pointer), release("q1", Origin::Pointer)];
        let mut project = perform(&circuit, &[]);
        assert_eq!(lit(&project), lit_at_rest, "{kind} em repouso");
        for action in &once {
            project.perform(action).unwrap();
        }
        let changed = if lit_at_rest.is_empty() { "h1" } else { "" };
        assert_eq!(lit(&project), changed, "{kind} acionado");
        project.perform(&Action::ReleaseUnlocked).unwrap();
        assert_eq!(lit(&project), changed, "{kind} ao perder o foco");
        for action in &once {
            project.perform(action).unwrap();
        }
        assert_eq!(lit(&project), lit_at_rest, "{kind} acionado de novo");
    }
}

#[test]
fn ca_53_limit_switch_manual_switch_and_detectors_should_follow_their_rest_position() {
    let normally_open = [
        "switch.manual.i",
        "switch.limit.no",
        "detector.thermostat.no",
        "detector.vacuum.no",
        "detector.pressure.no",
        "detector.magnetic.2w.no",
        "detector.capacitive.2w.no",
        "detector.inductive.2w.no",
        "detector.photo.2w.no",
    ];
    let normally_closed = [
        "switch.limit.nc",
        "detector.thermostat.nc",
        "detector.vacuum.nc",
        "detector.pressure.nc",
        "detector.magnetic.2w.nc",
        "detector.capacitive.2w.nc",
        "detector.inductive.2w.nc",
        "detector.photo.2w.nc",
    ];
    let kinds = normally_open
        .iter()
        .map(|kind| (*kind, ""))
        .chain(normally_closed.iter().map(|kind| (*kind, "h1")));
    for (kind, lit_at_rest) in kinds {
        let circuit = schematic(
            &[SOURCE, ("b1", kind, ""), ("h1", LAMP, "")],
            &["v.+ b1.1", "b1.2 h1.X1", "h1.X2 v.-"],
        );
        let once = [press("b1", Origin::Pointer), release("b1", Origin::Pointer)];
        let mut project = perform(&circuit, &[]);
        assert_eq!(lit(&project), lit_at_rest, "{kind} em repouso");
        for action in &once {
            project.perform(action).unwrap();
        }
        let changed = if lit_at_rest.is_empty() { "h1" } else { "" };
        assert_eq!(lit(&project), changed, "{kind} acionado");
        project.perform(&Action::ReleaseUnlocked).unwrap();
        assert_eq!(lit(&project), changed, "{kind} ao perder o foco");
        for action in &once {
            project.perform(action).unwrap();
        }
        assert_eq!(lit(&project), lit_at_rest, "{kind} acionado de novo");
    }
}

fn choice(text: &str) -> argio_domain::Choice {
    text.try_into().unwrap()
}

/// Insere um componente e devolve o identificador dele.
fn put(
    editor: &mut Editor<impl FnMut() -> Uuid>,
    kind: &str,
    label: &str,
    (x, y): (i32, i32),
) -> ComponentId {
    let insert = Edit::Insert {
        kind: kind.into(),
        label: label.try_into().unwrap(),
        at: Point::new(x, y).unwrap(),
        rotation: Rotation::R0,
    };
    editor.edit(&insert).unwrap().components.into_iter().next().unwrap()
}

fn terminal(id: &ComponentId, name: &str) -> Endpoint {
    Endpoint::Terminal(id.clone(), name.try_into().unwrap())
}

/// Os fios que tocam um terminal.
fn at_terminal(editor: &Editor<impl FnMut() -> Uuid>, end: &Endpoint) -> Vec<Wire> {
    let wires = editor.document().document().wires();
    wires.values().filter(|wire| wire.ends().contains(&end)).cloned().collect()
}

/// CA-58, parte do motor e do editor: a cor e o tipo de condutor vêm do catálogo, a edição se
/// desfaz, o fio mantém o tipo ao ser dividido e retraçado, e o arquivo guarda os dois. O painel,
/// a linha de comando e o MCP estão em `argio-desktop`, `argio-cli` e `argio-tools`.
#[test]
fn ca_58_color_and_conductor_should_come_from_the_catalog_and_be_kept() {
    let mut editor = editor(CheckedDocument::default());
    let source = put(&mut editor, "source.dc2", "G1", (-10, 0));
    let lamp = put(&mut editor, LAMP, "H1", (10, 0));
    let contact = put(&mut editor, NO, "K1", (0, 20));
    let connect = |editor: &mut Editor<_>, from: Endpoint, to: Endpoint| {
        let (from, to) = (Anchor::Existing(from), Anchor::Existing(to));
        editor.edit(&Edit::Connect { from, to, points: vec![] }).unwrap()
    };
    let wire = connect(&mut editor, terminal(&source, "+"), terminal(&lamp, "X1"));
    connect(&mut editor, terminal(&source, "-"), terminal(&lamp, "X2"));
    let wire = wire.wires.into_iter().next().unwrap();

    // Cada cor do catálogo é aceita pelo tipo que a tem.
    for color in ["red", "green", "amber"] {
        let edit = Edit::Color { id: lamp.clone(), color: Some(choice(color)) };
        editor.edit(&edit).unwrap();
    }
    let refused = |result: Result<Selection, EditError>| {
        matches!(result, Err(EditError::Refused(ChangeError::Catalog(error)))
            if matches!(error, CatalogError::UnknownColor { .. } | CatalogError::UnknownConductor { .. }))
    };
    let unknown = Edit::Color { id: lamp.clone(), color: Some(choice("purple")) };
    assert!(refused(editor.edit(&unknown)));
    let none = Edit::Color { id: contact, color: Some(choice("red")) };
    assert!(refused(editor.edit(&none)));
    let color = |editor: &Editor<_>| editor.document().document().components()[&lamp].color.clone();
    assert_eq!(color(&editor), Some(choice("amber")));
    assert!(editor.undo().unwrap());
    assert_eq!(color(&editor), Some(choice("green")));

    // Cada tipo de condutor é aceito, e um desconhecido não.
    for conductor in CONDUCTORS {
        let edit = Edit::Conduct { wire: wire.clone(), conductor: Some(choice(conductor)) };
        editor.edit(&edit).unwrap();
    }
    let unknown = Edit::Conduct { wire: wire.clone(), conductor: Some(choice("copper")) };
    assert!(refused(editor.edit(&unknown)));
    let phase = Some(choice("phase"));
    editor.edit(&Edit::Conduct { wire, conductor: phase.clone() }).unwrap();

    // Dividido por uma junção, o fio mantém o tipo nos dois pedaços.
    editor.edit(&Edit::Join(Point::new(0, -2).unwrap())).unwrap();
    let mut pieces = at_terminal(&editor, &terminal(&source, "+"));
    pieces.extend(at_terminal(&editor, &terminal(&lamp, "X1")));
    assert_eq!(pieces.len(), 2);
    assert!(pieces.iter().all(|wire| wire.conductor == phase));

    // Retraçado com a lâmpada, o fio que sai dela continua do mesmo tipo.
    let lamps = Selection { components: [lamp.clone()].into(), ..Selection::default() };
    editor.edit(&Edit::Arrange(lamps)).unwrap();
    let redrawn = at_terminal(&editor, &terminal(&lamp, "X1"));
    assert!(!redrawn.is_empty() && redrawn.iter().all(|wire| wire.conductor == phase));

    // O arquivo guarda a cor e o condutor, e a leitura devolve o mesmo projeto.
    let saved = write(editor.document().document()).unwrap();
    let text = String::from_utf8(saved.clone()).unwrap();
    assert!(text.contains(r#""params":{"color":"green"}"#), "{text}");
    assert!(text.contains(r#""conductor":"phase""#), "{text}");
    let reopened = check(read(&saved).unwrap()).unwrap();
    assert_eq!(&reopened, editor.document().as_ref());
}

/// CA-58: o motor trata as três cores de sinalizador da mesma forma.
#[test]
fn ca_58_lamp_colors_should_not_change_the_simulation() {
    let paint = |color: Option<&str>| {
        let mut editor = editor(schematic(
            &[("p1", PLUS, ""), ("n1", MINUS, ""), ("h1", LAMP, "")],
            &["p1.+ h1.X1", "h1.X2 n1.-"],
        ));
        let color = color.map(choice);
        editor.edit(&Edit::Color { id: cid("h1"), color }).unwrap();
        run(editor.document(), &[])
    };
    let plain = paint(None);
    for color in ["red", "green", "amber"] {
        assert_eq!(paint(Some(color)), plain, "{color}");
    }
}

/// CA-59, parte do motor. A janela e as ferramentas exercitam o mesmo disparo.
#[test]
fn ca_59_overload_should_trip_every_path_and_reset_manually() {
    let circuit = schematic(
        &[
            SOURCE,
            ("q1", "protection.overload", ""),
            ("h1", LAMP, ""),
            ("h2", LAMP, ""),
            ("h3", LAMP, ""),
            ("h4", LAMP, ""),
            ("h5", LAMP, ""),
        ],
        &[
            "v.+ q1.1 q1.3 q1.5 q1.95 q1.97",
            "q1.2 h1.X1",
            "q1.4 h2.X1",
            "q1.6 h3.X1",
            "q1.96 h4.X1",
            "q1.98 h5.X1",
            "v.- h1.X2 h2.X2 h3.X2 h4.X2 h5.X2",
        ],
    );
    let q1 = cid("q1");
    let mut project = perform(&circuit, &[]);
    assert_eq!(lit(&project), "h1 h2 h3 h4");
    project.perform(&press("q1", Origin::Pointer)).unwrap();
    assert_eq!(lit(&project), "h1 h2 h3 h4");

    project.perform(&Action::Trip(q1.clone())).unwrap();
    assert_eq!(lit(&project), "h5");
    assert!(project.simulation().unwrap().tripped().contains(&q1));
    project.perform(&Action::ReleaseUnlocked).unwrap();
    assert_eq!(lit(&project), "h5");

    project.perform(&press("q1", Origin::Keyboard)).unwrap();
    assert_eq!(lit(&project), "h1 h2 h3 h4");
    assert!(project.simulation().unwrap().tripped().is_empty());

    project
        .perform(&Action::Hold { pressed: [q1.clone()].into(), tripped: [q1.clone()].into() })
        .unwrap();
    assert_eq!(lit(&project), "h5");
    project.perform(&Action::Hold { pressed: BTreeSet::new(), tripped: BTreeSet::new() }).unwrap();
    assert_eq!(lit(&project), "h1 h2 h3 h4");
}

/// CA-60, parte do motor. Todos os pares conduzem, inclusive a última via de cada tamanho.
#[test]
fn ca_60_cables_and_connectors_should_keep_every_channel_independent() {
    for family in ["cable.multicore", "cable.multicore.entry", "connector.in", "connector.out"] {
        for ways in 2..=5 {
            let kind = format!("{family}.{ways}");
            let parts = [SOURCE, ("x1", kind.as_str(), ""), ("h1", LAMP, "")];
            for way in 1..=ways {
                let mut wires = vec!["h1.X2 v.-".to_owned()];
                for pin in 1..=ways {
                    if pin == way {
                        wires.extend([format!("v.+ x1.A{pin}"), format!("x1.B{pin} h1.X1")]);
                    } else {
                        wires.extend([format!("v.- x1.A{pin}"), format!("v.- x1.B{pin}")]);
                    }
                }
                let wires: Vec<_> = wires.iter().map(String::as_str).collect();
                let circuit = schematic(&parts, &wires);
                assert_eq!(run(&circuit, &[]), active("h1"), "{kind}, via {way}");
            }
            let feed = (1..=ways).map(|pin| format!("x1.A{pin}")).collect::<Vec<_>>().join(" ");
            let return_ = (1..=ways).map(|pin| format!("x1.B{pin}")).collect::<Vec<_>>().join(" ");
            let feed = format!("v.+ {feed}");
            let return_ = format!("v.- {return_}");
            let short = schematic(&parts[..2], &[&feed, &return_]);
            assert!(matches!(run(&short, &[]), Err(Halt::Short(_))), "{kind}");
        }
    }
}

/// Esquema com S1, uma bobina K1 com atrasos, um contato `kind` comandado por K1 e uma lâmpada.
fn timed(kind: &str, on_ms: u32, off_ms: u32) -> CheckedDocument {
    let document = schematic(
        &[SOURCE, ("s1", PUSH, ""), ("k1", COIL, ""), ("c1", kind, "k1"), ("h1", LAMP, "")],
        &["v.+ s1.1 c1.1", "s1.2 k1.A1", "c1.2 h1.X1", "v.- k1.A2 h1.X2"],
    );
    let mut edits = editor(document);
    let delays = Some(Delays::new(on_ms, off_ms).unwrap());
    edits.edit(&Edit::Delays { id: cid("k1"), delays }).unwrap();
    edits.document().as_ref().clone()
}

/// Liga a sessão e aperta ou solta S1, sem tempo passar.
fn pressed(session: Session, on: bool) -> Result<Session, Halt> {
    let set: BTreeSet<_> = if on { [cid("s1")].into() } else { BTreeSet::new() };
    session.press(&set)
}

fn sim_lit(session: &Session) -> String {
    session.active().map(ComponentId::as_str).collect::<Vec<_>>().join(" ")
}

#[test]
fn ca_61_timed_on_contact_should_act_only_after_the_coil_delay() {
    let document = timed("contact.timed_on.no", 1500, 0);
    let session = Session::start(compile(&document).unwrap()).unwrap();
    let session = pressed(session, true).unwrap();
    assert_eq!((session.elapsed_ms(), sim_lit(&session)), (0, "k1".to_owned()));
    let session = session.wait(1499).unwrap();
    assert_eq!(sim_lit(&session), "k1");
    let session = session.wait(1).unwrap();
    assert_eq!((session.elapsed_ms(), sim_lit(&session)), (1500, "h1 k1".to_owned()));
}

#[test]
fn ca_61_releasing_before_the_delay_should_not_switch_the_timed_contact() {
    let document = timed("contact.timed_on.no", 1500, 0);
    let session = pressed(Session::start(compile(&document).unwrap()).unwrap(), true).unwrap();
    let session = session.wait(1000).unwrap();
    let session = pressed(session, false).unwrap();
    let session = session.wait(5000).unwrap();
    assert_eq!((session.elapsed_ms(), sim_lit(&session)), (6000, String::new()));
}

#[test]
fn ca_61_off_delay_should_hold_the_contact_after_the_coil_drops() {
    // Atraso só na desenergização: o contato atua na hora ao energizar e solta depois do atraso.
    let document = timed("contact.timed_off.no", 0, 1000);
    let session = pressed(Session::start(compile(&document).unwrap()).unwrap(), true).unwrap();
    assert_eq!(sim_lit(&session), "h1 k1");
    let session = pressed(session, false).unwrap();
    let session = session.wait(999).unwrap();
    assert_eq!(sim_lit(&session), "h1");
    let session = session.wait(1).unwrap();
    assert_eq!(sim_lit(&session), "");
}

#[test]
fn ca_61_both_delays_should_apply_to_a_normally_closed_contact_in_each_direction() {
    // Em repouso fechado: abre depois de 300 ms ao energizar e fecha 700 ms depois de soltar.
    let document = timed("contact.timed_on_off.nc", 300, 700);
    let session = Session::start(compile(&document).unwrap()).unwrap();
    assert_eq!(sim_lit(&session), "h1");
    let session = pressed(session, true).unwrap().wait(300).unwrap();
    assert_eq!(sim_lit(&session), "k1");
    let session = pressed(session, false).unwrap().wait(699).unwrap();
    assert_eq!(sim_lit(&session), "");
    let session = session.wait(1).unwrap();
    assert_eq!(sim_lit(&session), "h1");
}

#[test]
fn ca_61_zero_delays_should_behave_like_an_instant_contact() {
    let timed_contact = timed("contact.timed_on_off.no", 0, 0);
    let instant = timed("contact.aux.no", 0, 0);
    for document in [&timed_contact, &instant] {
        let session = pressed(Session::start(compile(document).unwrap()).unwrap(), true).unwrap();
        assert_eq!(sim_lit(&session), "h1 k1");
        let session = session.wait(10_000).unwrap();
        assert_eq!(sim_lit(&session), "h1 k1");
    }
}

#[test]
fn ca_61_time_should_pass_only_when_asked_and_keep_the_buttons() {
    let document = timed("contact.timed_on.no", 1500, 0);
    let session = pressed(Session::start(compile(&document).unwrap()).unwrap(), true).unwrap();
    let session = session.wait(0).unwrap();
    assert_eq!((session.elapsed_ms(), sim_lit(&session)), (0, "k1".to_owned()));
    let session = session.wait(1500).unwrap();
    assert_eq!(sim_lit(&session), "h1 k1");
    let session = session.wait(60_000).unwrap();
    assert_eq!((session.elapsed_ms(), sim_lit(&session)), (61_500, "h1 k1".to_owned()));
}

#[test]
fn ca_61_a_timed_loop_should_keep_blinking_and_an_instant_one_should_halt() {
    // A bobina solta o próprio contato NF temporizado. Com atraso, ela pisca; sem, oscila.
    let blinking = schematic(
        &[SOURCE, ("s1", PUSH, ""), ("k1", COIL, ""), ("c1", "contact.timed_on.nc", "k1")],
        &["v.+ c1.1", "c1.2 s1.1", "s1.2 k1.A1", "k1.A2 v.-"],
    );
    let mut first = editor(blinking);
    first
        .edit(&Edit::Delays { id: cid("k1"), delays: Some(Delays::new(100, 0).unwrap()) })
        .unwrap();
    let blinking = first.document().as_ref().clone();
    let session = pressed(Session::start(compile(&blinking).unwrap()).unwrap(), true).unwrap();
    assert_eq!(sim_lit(&session), "k1");
    let session = session.wait(1000).unwrap();
    assert_eq!(session.elapsed_ms(), 1000);
    // Um atraso de 1 ms faz 100 000 mudanças em 100 s, e o limite as conta: a espera para.
    let fast = schematic(
        &[SOURCE, ("s1", PUSH, ""), ("k1", COIL, ""), ("c1", "contact.timed_on.nc", "k1")],
        &["v.+ c1.1", "c1.2 s1.1", "s1.2 k1.A1", "k1.A2 v.-"],
    );
    let mut second = editor(fast);
    second.edit(&Edit::Delays { id: cid("k1"), delays: Some(Delays::new(1, 0).unwrap()) }).unwrap();
    let fast = second.document().as_ref().clone();
    let session = pressed(Session::start(compile(&fast).unwrap()).unwrap(), true).unwrap();
    assert!(matches!(session.wait(100_000), Err(Halt::LimitReached(10_000))));
    // Sem atraso, a mesma realimentação oscila sem tempo algum.
    let instant = schematic(
        &[SOURCE, ("s1", PUSH, ""), ("k1", COIL, ""), ("c1", "contact.aux.nc", "k1")],
        &["v.+ c1.1", "c1.2 s1.1", "s1.2 k1.A1", "k1.A2 v.-"],
    );
    let circuit = compile(&instant).unwrap();
    let session = Session::start(circuit).unwrap();
    assert!(matches!(pressed(session, true), Err(Halt::Oscillation(_))));
}

#[test]
fn ca_61_delays_should_be_refused_on_types_that_do_not_take_them() {
    let document = schematic(&[SOURCE, ("h1", LAMP, "")], &["v.+ h1.X1", "h1.X2 v.-"]);
    let mut edits = editor(document);
    let refused =
        edits.edit(&Edit::Delays { id: cid("h1"), delays: Some(Delays::new(10, 0).unwrap()) });
    assert!(matches!(
        refused,
        Err(EditError::Refused(ChangeError::Catalog(CatalogError::DelayNotAccepted(id))))
            if id == cid("h1")
    ));
    assert!(Delays::new(3_600_001, 0).is_err());
}

/// Um contador: S1 conta, S2 zera. A entrada de contagem fica em A1-A2 e a de zerar em R1-R2.
fn counter() -> CheckedDocument {
    schematic(
        &[SOURCE, ("s1", PUSH, ""), ("s2", PUSH, ""), ("p1", "signal.pulse_counter", "")],
        &["v.+ s1.1 s2.1", "s1.2 p1.A1", "s2.2 p1.R1", "p1.A2 v.-", "p1.R2 v.-"],
    )
}

/// Uma bobina biestável: S1 liga em A1-A2, S2 desliga em B1-B2, e o contato NA e a lâmpada seguem.
fn latch() -> CheckedDocument {
    schematic(
        &[
            SOURCE,
            ("s1", PUSH, ""),
            ("s2", PUSH, ""),
            ("k1", "coil.latching", ""),
            ("c1", NO, "k1"),
            ("h1", LAMP, ""),
        ],
        &[
            "v.+ s1.1 s2.1 c1.1",
            "s1.2 k1.A1",
            "s2.2 k1.B1",
            "k1.A2 v.-",
            "k1.B2 v.-",
            "c1.2 h1.X1",
            "h1.X2 v.-",
        ],
    )
}

/// Os botões pressionados ao mesmo tempo, sem tempo passar.
fn held(ids: &[&str]) -> BTreeSet<ComponentId> {
    ids.iter().map(|id| cid(id)).collect()
}

/// A contagem de `p1` na sessão.
fn count_of(session: &Session) -> u32 {
    session.counts().find(|(id, _)| id.as_str() == "p1").map_or(0, |(_, count)| count)
}

/// Os rótulos das bobinas biestáveis ligadas.
fn latched_of(session: &Session) -> Vec<&str> {
    session.latched().map(ComponentId::as_str).collect()
}

#[test]
fn ca_62_pulse_counter_should_add_one_per_energization_and_clear_when_asked() {
    let mut session = Session::start(compile(&counter()).unwrap()).unwrap();
    assert_eq!(count_of(&session), 0);
    for _ in 0..3 {
        session = session.press(&held(&["s1"])).unwrap();
        session = session.press(&held(&[])).unwrap();
    }
    assert_eq!(count_of(&session), 3);
    let session = session.press(&held(&["s2"])).unwrap();
    assert_eq!(count_of(&session), 0);
    let session = session.press(&held(&[])).unwrap();
    assert_eq!(count_of(&session), 0);
    let session = session.press(&held(&["s1"])).unwrap();
    assert_eq!(count_of(&session), 1);
}

#[test]
fn ca_62_holding_the_input_should_count_once_even_as_time_passes() {
    let session = Session::start(compile(&counter()).unwrap()).unwrap();
    let session = session.press(&held(&["s1"])).unwrap();
    // Outro evento com o botão ainda segurado não é uma energização nova.
    let session = session.press(&held(&["s1"])).unwrap();
    let session = session.wait(5_000).unwrap();
    assert_eq!(count_of(&session), 1);
}

#[test]
fn ca_62_clear_and_count_together_should_leave_zero_and_no_pulse_should_be_lost_after() {
    let mut session = Session::start(compile(&counter()).unwrap()).unwrap();
    for _ in 0..2 {
        session = session.press(&held(&["s1"])).unwrap().press(&held(&[])).unwrap();
    }
    assert_eq!(count_of(&session), 2);
    // Zerar vence: com os dois energizados, a contagem fica em zero.
    let session = session.press(&held(&["s1", "s2"])).unwrap();
    assert_eq!(count_of(&session), 0);
    let session = session.press(&held(&[])).unwrap();
    assert_eq!(count_of(&session), 0);
    let session = session.press(&held(&["s1"])).unwrap();
    assert_eq!(count_of(&session), 1);
}

#[test]
fn ca_62_restarting_the_simulation_should_start_the_count_at_zero() {
    let session = Session::start(compile(&counter()).unwrap()).unwrap();
    let session = session.press(&held(&["s1"])).unwrap().press(&held(&[])).unwrap();
    assert_eq!(count_of(&session), 1);
    let restarted = Session::start(compile(&counter()).unwrap()).unwrap();
    assert_eq!(count_of(&restarted), 0);
}

#[test]
fn ca_63_latching_coil_should_stay_on_after_the_set_button_is_released() {
    let session = Session::start(compile(&latch()).unwrap()).unwrap();
    assert!(latched_of(&session).is_empty());
    let session = session.press(&held(&["s1"])).unwrap();
    assert_eq!(latched_of(&session), ["k1"]);
    assert_eq!(sim_lit(&session), "h1 k1");
    // Solto, a bobina não tem mais o enrolamento de ligar energizado, mas segue ligada.
    let session = session.press(&held(&[])).unwrap().wait(10_000).unwrap();
    assert_eq!(latched_of(&session), ["k1"]);
    assert_eq!(sim_lit(&session), "h1");
}

#[test]
fn ca_63_reset_button_should_switch_off_and_the_coil_should_stay_off() {
    let session = Session::start(compile(&latch()).unwrap()).unwrap();
    let session = session.press(&held(&["s1"])).unwrap().press(&held(&[])).unwrap();
    // Com S2 apertado, o enrolamento de desligar está energizado; a bobina já não segura.
    let session = session.press(&held(&["s2"])).unwrap();
    assert!(latched_of(&session).is_empty());
    assert_eq!(sim_lit(&session), "k1");
    let session = session.press(&held(&[])).unwrap();
    assert!(latched_of(&session).is_empty());
    assert_eq!(sim_lit(&session), "");
}

#[test]
fn ca_63_both_pairs_together_should_switch_off_because_reset_wins() {
    let session = Session::start(compile(&latch()).unwrap()).unwrap();
    // Dos dois energizados, com a bobina desligada, ela continua desligada.
    let session = session.press(&held(&["s1", "s2"])).unwrap();
    assert!(latched_of(&session).is_empty());
    // Ligada, o mesmo par a desliga.
    let session = session.press(&held(&[])).unwrap().press(&held(&["s1"])).unwrap();
    assert_eq!(latched_of(&session), ["k1"]);
    let session = session.press(&held(&["s1", "s2"])).unwrap();
    assert!(latched_of(&session).is_empty());
    assert_eq!(sim_lit(&session), "k1");
}

#[test]
fn ca_63_restarting_the_simulation_should_start_unlatched() {
    let session = Session::start(compile(&latch()).unwrap()).unwrap();
    let session = session.press(&held(&["s1"])).unwrap();
    assert_eq!(latched_of(&session), ["k1"]);
    let restarted = Session::start(compile(&latch()).unwrap()).unwrap();
    assert!(latched_of(&restarted).is_empty());
    assert_eq!(sim_lit(&restarted), "");
}

#[test]
fn ca_62_counter_already_energized_at_start_should_count_one() {
    let document = schematic(
        &[SOURCE, ("p1", "signal.pulse_counter", "")],
        &["v.+ p1.A1", "p1.A2 v.-", "p1.R1 v.-", "p1.R2 v.-"],
    );
    let session = Session::start(compile(&document).unwrap()).unwrap();
    assert_eq!(count_of(&session), 1);
}

#[test]
fn ca_62_contact_linked_to_a_counter_should_be_refused() {
    let document = draft(&[SOURCE, ("p1", "signal.pulse_counter", ""), ("c1", NO, "p1")], &[]);
    assert!(matches!(check(document), Err(CatalogError::NotACoil { .. })));
}

/// Monta uma alimentação de corrente alternada `g` do tipo dado e as ligações pedidas.
fn mains(kind: &str, extra: &[Part<'_>], wires: &[&str]) -> CheckedDocument {
    let mut parts = vec![("g", kind, "")];
    parts.extend_from_slice(extra);
    schematic(&parts, wires)
}

/// O que acende, em ordem, na partida de `document`.
fn started(document: &CheckedDocument) -> String {
    let session = Session::start(compile(document).unwrap()).unwrap();
    session.active().map(ComponentId::as_str).collect::<Vec<_>>().join(" ")
}

/// Por que a simulação de `document` não parte, ou `None` se parte.
fn start_halt(document: &CheckedDocument) -> Option<Halt> {
    Session::start(compile(document).unwrap()).err()
}

#[test]
fn ca_64_every_alternating_source_should_light_a_load_between_two_live_conductors() {
    let cases: &[(&str, &[(&str, &str)])] = &[
        ("source.ac.ln", &[("L", "N")]),
        ("source.ac.lnpe", &[("L", "N")]),
        ("source.ac.3l", &[("L1", "L2"), ("L2", "L3"), ("L1", "L3"), ("L3", "L1")]),
        ("source.ac.3lpe", &[("L1", "L2"), ("L3", "L2")]),
        ("source.ac.3ln", &[("L1", "N"), ("L2", "N"), ("L3", "N"), ("N", "L1"), ("L1", "L2")]),
        ("source.ac.3lnpe", &[("L1", "N"), ("L2", "L3"), ("N", "L3")]),
    ];
    for &(kind, pairs) in cases {
        for &(one, other) in pairs {
            let first = format!("g.{one} h1.X1");
            let second = format!("h1.X2 g.{other}");
            let document = mains(kind, &[("h1", LAMP, "")], &[&first, &second]);
            assert_eq!(started(&document), "h1", "{kind}: {one}-{other}");
        }
    }
}

#[test]
fn ca_64_single_conductor_sources_should_be_one_supply_together() {
    let document = schematic(
        &[("g1", "source.ac.l", ""), ("g2", "source.ac.n", ""), ("h1", LAMP, "")],
        &["g1.L h1.X1", "h1.X2 g2.N"],
    );
    assert_eq!(started(&document), "h1");
    // Duas fontes que nomeiam o mesmo condutor são o mesmo ponto.
    let twice = schematic(
        &[
            ("g1", "source.ac.ln", ""),
            ("g2", "source.ac.ln", ""),
            ("h1", LAMP, ""),
            ("h2", LAMP, ""),
        ],
        &["g1.L h1.X1", "h1.X2 g1.N", "g2.L h2.X1", "h2.X2 g2.N"],
    );
    assert_eq!(started(&twice), "h1 h2");
}

#[test]
fn ca_64_a_single_live_conductor_or_earth_alone_should_not_supply_anything() {
    for kind in ["source.ac.l", "source.ac.n", "source.ac.pe"] {
        let document = schematic(&[("g", kind, "")], &[]);
        assert_eq!(compile(&document).err(), Some(vec![Blocker::MissingSource]), "{kind}");
    }
    let earth_and_one = schematic(&[("g1", "source.ac.l", ""), ("g2", "source.ac.pe", "")], &[]);
    assert_eq!(compile(&earth_and_one).err(), Some(vec![Blocker::MissingSource]));
}

#[test]
fn ca_64_unwired_conductors_of_a_source_should_not_block_the_simulation() {
    let document = mains("source.ac.3lnpe", &[("h1", LAMP, "")], &["g.L1 h1.X1", "h1.X2 g.N"]);
    assert_eq!(started(&document), "h1");
}

#[test]
fn ca_64_parallel_loads_on_the_phases_should_not_count_as_series() {
    let document = mains(
        "source.ac.3ln",
        &[("h1", LAMP, ""), ("h2", LAMP, ""), ("h3", LAMP, ""), ("h4", LAMP, "")],
        &["g.L1 h1.X1 h4.X1", "g.L2 h2.X1", "g.L3 h3.X1", "g.N h1.X2 h2.X2 h3.X2", "h4.X2 g.L2"],
    );
    assert_eq!(started(&document), "h1 h2 h3 h4");
}

#[test]
fn ca_64_loads_in_series_between_two_conductors_should_still_halt() {
    let document = mains(
        "source.ac.ln",
        &[("h1", LAMP, ""), ("h2", LAMP, "")],
        &["g.L h1.X1", "h1.X2 h2.X1", "h2.X2 g.N"],
    );
    assert_eq!(start_halt(&document), Some(Halt::Series(ids("h1 h2"))));
}

#[test]
fn ca_64_relays_and_contacts_should_work_on_alternating_current() {
    let document = mains(
        "source.ac.ln",
        &[("s1", PUSH, ""), ("k1", COIL, ""), ("c1", NO, "k1"), ("h1", LAMP, "")],
        &["g.L s1.1 c1.1", "s1.2 k1.A1", "k1.A2 g.N", "c1.2 h1.X1", "h1.X2 g.N"],
    );
    assert_eq!(run(&document, &[]), Ok(String::new()));
    assert_eq!(run(&document, &["s1"]), Ok("h1 k1".to_owned()));
    assert_eq!(run(&document, &["s1", ""]), Ok(String::new()));
}

#[test]
fn ca_65_a_load_on_earth_should_not_light_and_should_be_diagnosed() {
    for (one, other) in [("L", "PE"), ("PE", "N"), ("N", "PE")] {
        let first = format!("g.{one} h1.X1");
        let second = format!("h1.X2 g.{other}");
        let document = mains("source.ac.lnpe", &[("h1", LAMP, "")], &[&first, &second]);
        assert_eq!(started(&document), "", "{one}-{other}");
        let warnings = compile(&document).unwrap().warnings().to_vec();
        assert_eq!(warnings, vec![Warning::EarthLoad(cid("h1"))], "{one}-{other}");
    }
    // Uma carga entre L e N, ao lado, continua alimentada e sem aviso.
    let beside = mains(
        "source.ac.lnpe",
        &[("h1", LAMP, ""), ("h2", LAMP, "")],
        &["g.L h1.X1 h2.X1", "h1.X2 g.PE", "h2.X2 g.N"],
    );
    assert_eq!(started(&beside), "h2");
}

#[test]
fn ca_65_phase_to_phase_and_phase_to_neutral_wires_should_stop_with_a_short() {
    let phases = mains("source.ac.3l", &[], &["g.L1 g.L2"]);
    assert_eq!(start_halt(&phases), Some(Halt::Short(vec![])));
    let neutral = mains("source.ac.ln", &[], &["g.L g.N"]);
    assert_eq!(start_halt(&neutral), Some(Halt::Short(vec![])));
}

#[test]
fn ca_65_a_closed_button_between_conductors_should_stop_with_the_cause() {
    let document = mains(
        "source.ac.3l",
        &[("s1", PUSH, ""), ("s2", PUSH, "")],
        &["g.L1 s1.1", "s1.2 s2.1", "s2.2 g.L3"],
    );
    let session = Session::start(compile(&document).unwrap()).unwrap();
    let session = session.press(&held(&["s1"])).unwrap();
    assert_eq!(session.press(&held(&["s1", "s2"])).err(), Some(Halt::Short(ids("s1 s2"))));
}

#[test]
fn ca_65_a_live_conductor_joined_to_earth_should_stop_with_an_earth_short() {
    let by_wire = mains("source.ac.lnpe", &[], &["g.L g.PE"]);
    assert_eq!(start_halt(&by_wire), Some(Halt::EarthShort(vec![])));
    let neutral = mains("source.ac.lnpe", &[], &["g.N g.PE"]);
    assert_eq!(start_halt(&neutral), Some(Halt::EarthShort(vec![])));
    let by_button = mains(
        "source.ac.3lpe",
        &[("s1", PUSH, ""), ("h1", LAMP, "")],
        &["g.L1 s1.1 h1.X1", "s1.2 g.PE", "h1.X2 g.L2"],
    );
    let session = Session::start(compile(&by_button).unwrap()).unwrap();
    assert_eq!(session.press(&held(&["s1"])).err(), Some(Halt::EarthShort(ids("s1"))));
}

#[test]
fn ca_65_earth_should_be_named_even_when_other_live_conductors_join_the_same_net() {
    let document = mains("source.ac.lnpe", &[], &["g.L g.N g.PE"]);
    assert_eq!(start_halt(&document), Some(Halt::EarthShort(vec![])));
}

#[test]
fn ca_66_a_surge_protector_should_divert_to_earth_only_when_the_overvoltage_is_indicated() {
    for (kind, source, lines) in [
        (
            "protection.spd.in",
            "source.ac.lnpe",
            &["g.L q1.1 h1.X1", "g.N q1.N h1.X2", "g.PE q1.PE"][..],
        ),
        (
            "protection.spd.iiin",
            "source.ac.3lnpe",
            &["g.L1 q1.1 h1.X1", "g.L2 q1.3", "g.L3 q1.5", "g.N q1.N h1.X2", "g.PE q1.PE"][..],
        ),
    ] {
        let document = mains(source, &[("q1", kind, ""), ("h1", LAMP, "")], lines);
        let session = Session::start(compile(&document).unwrap()).unwrap();
        assert_eq!(session.active().map(ComponentId::as_str).collect::<Vec<_>>(), ["h1"], "{kind}");
        let tripped = session.act(&held(&[]), &held(&["q1"])).err();
        assert_eq!(tripped, Some(Halt::EarthShort(ids("q1"))), "{kind}");
    }
}

#[test]
fn ca_66_a_surge_diverted_to_earth_should_end_the_simulation_and_leave_it_editable() {
    let document = mains(
        "source.ac.lnpe",
        &[("q1", "protection.spd.in", ""), ("h1", LAMP, "")],
        &["g.L q1.1 h1.X1", "g.N q1.N h1.X2", "g.PE q1.PE"],
    );
    let mut project = perform(&document, &[]);
    assert_eq!(lit(&project), "h1");
    let error = project.perform(&Action::Trip(cid("q1")));
    assert!(matches!(error, Err(ActionError::Halted(Halt::EarthShort(_)))));
    assert!(project.simulation().is_none());
}

#[test]
fn ca_66_the_socket_should_pass_every_conductor_through() {
    let document = mains(
        "source.ac.lnpe",
        &[("x1", "supply.socket", ""), ("h1", LAMP, "")],
        &["g.L x1.L", "g.N x1.N", "g.PE x1.PE", "x1.L h1.X1", "h1.X2 x1.N"],
    );
    assert_eq!(started(&document), "h1");
    // Uma carga ligada ao PE da tomada é diagnosticada como uma ligada ao PE da fonte.
    let earth = mains(
        "source.ac.lnpe",
        &[("x1", "supply.socket", ""), ("h1", LAMP, "")],
        &["g.L x1.L", "g.N x1.N", "g.PE x1.PE", "x1.L h1.X1", "h1.X2 x1.PE"],
    );
    assert_eq!(started(&earth), "");
    assert_eq!(compile(&earth).unwrap().warnings().to_vec(), vec![Warning::EarthLoad(cid("h1"))]);
}

#[test]
fn ca_66_direct_and_alternating_current_should_not_mix() {
    let document = schematic(&[SOURCE, ("g", "source.ac.ln", "")], &[]);
    let blockers = compile(&document).err().unwrap();
    assert!(blockers.contains(&Blocker::MixedSupplies(ids("g v"))), "{blockers:?}");
    let poles = schematic(
        &[("p", "source.dc.plus", ""), ("m", "source.dc.minus", ""), ("g", "source.ac.l", "")],
        &[],
    );
    let blockers = compile(&poles).err().unwrap();
    assert!(blockers.contains(&Blocker::MixedSupplies(ids("g m p"))), "{blockers:?}");
}

#[test]
fn ca_66_every_path_of_the_surge_protector_should_divert_on_its_own() {
    /// Tipo do limitador, da alimentação e dos pares terminal e condutor.
    type Case<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);
    let cases: [Case<'_>; 2] = [
        ("protection.spd.in", "source.ac.lnpe", &[("1", "L"), ("N", "N")]),
        (
            "protection.spd.iiin",
            "source.ac.3lnpe",
            &[("1", "L1"), ("3", "L2"), ("5", "L3"), ("N", "N")],
        ),
    ];
    for (kind, source, paths) in cases {
        for &(terminal, conductor) in paths {
            // Só este terminal vai à fonte; os outros ficam em bornes, fora de qualquer condutor.
            let spares: Vec<&str> =
                paths.iter().map(|(t, _)| *t).filter(|t| *t != terminal).collect();
            let names: Vec<String> = (0..spares.len()).map(|n| format!("b{n}")).collect();
            let mut parts: Vec<Part<'_>> = vec![("q1", kind, "")];
            parts.extend(names.iter().map(|name| (name.as_str(), "terminal_block.round.2", "")));
            let mut wires = vec![format!("g.{conductor} q1.{terminal}"), "g.PE q1.PE".to_owned()];
            for (spare, name) in spares.iter().zip(&names) {
                wires.push(format!("q1.{spare} {name}.1 {name}.2"));
            }
            let lines: Vec<&str> = wires.iter().map(String::as_str).collect();
            let document = mains(source, &parts, &lines);
            let session = Session::start(compile(&document).unwrap()).unwrap();
            let halt = session.act(&held(&[]), &held(&["q1"])).err();
            assert_eq!(halt, Some(Halt::EarthShort(ids("q1"))), "{kind}: {terminal}");
        }
    }
}

#[test]
fn ca_65_loads_chained_through_the_earth_should_be_warned_and_not_counted_as_series() {
    let document = mains(
        "source.ac.3lpe",
        &[("h1", LAMP, ""), ("h2", LAMP, ""), ("h3", LAMP, "")],
        &["g.L1 h1.X1", "h1.X2 h2.X1", "h2.X2 g.PE h3.X1", "h3.X2 g.L2"],
    );
    assert_eq!(start_halt(&document), None);
    assert_eq!(started(&document), "");
    let warnings = compile(&document).unwrap().warnings().to_vec();
    assert_eq!(warnings, vec![Warning::EarthLoad(cid("h2")), Warning::EarthLoad(cid("h3"))]);
}

const THREE_PHASE: &str = "contactor.iii";

/// O estado do motor `m1` na sessão.
fn motion(session: &Session) -> Motion {
    session.motors().find(|(id, _)| id.as_str() == "m1").map(|(_, motion)| motion).unwrap()
}

fn spin(spin: Spin) -> Motion {
    Motion { spin, connection: None, speed: None, steps: None, fault: None }
}

fn broken(fault: Fault) -> Motion {
    Motion { spin: Spin::Stopped, connection: None, speed: None, steps: None, fault: Some(fault) }
}

/// Um motor trifásico `m1`, alimentado pelos condutores dados, em `U1`, `V1` e `W1`.
fn motor_on(source: &str, kind: &str, lines: [&str; 3], earth: &str) -> CheckedDocument {
    let wires = [
        format!("g.{} m1.U1", lines[0]),
        format!("g.{} m1.V1", lines[1]),
        format!("g.{} m1.W1", lines[2]),
        earth.to_owned(),
    ];
    let wires: Vec<&str> = wires.iter().map(String::as_str).collect();
    mains(source, &[("m1", kind, "")], &wires)
}

fn motor_started(document: &CheckedDocument) -> Motion {
    motion(&Session::start(compile(document).unwrap()).unwrap())
}

/// Partida direta: S1 energiza K1 entre L1 e L2, e C1 liga os três polos ao motor.
fn direct_start() -> CheckedDocument {
    mains(
        "source.ac.3lpe",
        &[
            ("s1", PUSH, ""),
            ("k1", COIL, ""),
            ("c1", THREE_PHASE, "k1"),
            ("m1", "motor.ac.3ph", ""),
        ],
        &[
            "g.L1 s1.1 c1.1",
            "g.L2 c1.3 k1.A2",
            "g.L3 c1.5",
            "s1.2 k1.A1",
            "c1.2 m1.U1",
            "c1.4 m1.V1",
            "c1.6 m1.W1",
            "g.PE m1.PE",
        ],
    )
}

/// Inversão: C2 troca L2 e L3, e S2 o comanda.
fn reversing() -> CheckedDocument {
    mains(
        "source.ac.3lpe",
        &[
            ("s1", PUSH, ""),
            ("s2", PUSH, ""),
            ("k1", COIL, ""),
            ("k2", COIL, ""),
            ("c1", THREE_PHASE, "k1"),
            ("c2", THREE_PHASE, "k2"),
            ("m1", "motor.ac.3ph", ""),
        ],
        &[
            "g.L1 s1.1 s2.1 c1.1 c2.1",
            "g.L2 k1.A2 k2.A2 c1.3 c2.5",
            "g.L3 c1.5 c2.3",
            "s1.2 k1.A1",
            "s2.2 k2.A1",
            "c1.2 c2.2 m1.U1",
            "c1.4 c2.4 m1.V1",
            "c1.6 c2.6 m1.W1",
            "g.PE m1.PE",
        ],
    )
}

#[test]
fn ca_67_direct_start_should_turn_right_while_the_button_is_held() {
    let session = Session::start(compile(&direct_start()).unwrap()).unwrap();
    assert_eq!(motion(&session), spin(Spin::Stopped));
    let session = session.press(&held(&["s1"])).unwrap();
    assert_eq!(motion(&session), spin(Spin::Right));
    let session = session.press(&held(&[])).unwrap();
    assert_eq!(motion(&session), spin(Spin::Stopped));
}

#[test]
fn ca_67_every_cyclic_order_should_turn_right_and_every_swapped_order_left() {
    let earth = "g.PE m1.PE";
    for lines in [["L1", "L2", "L3"], ["L2", "L3", "L1"], ["L3", "L1", "L2"]] {
        let document = motor_on("source.ac.3lpe", "motor.ac.3ph", lines, earth);
        assert_eq!(motor_started(&document), spin(Spin::Right), "{lines:?}");
    }
    for lines in [["L1", "L3", "L2"], ["L3", "L2", "L1"], ["L2", "L1", "L3"]] {
        let document = motor_on("source.ac.3lpe", "motor.ac.3ph", lines, earth);
        assert_eq!(motor_started(&document), spin(Spin::Left), "{lines:?}");
    }
}

#[test]
fn ca_67_two_contactors_should_reverse_the_motor_and_together_should_short_the_phases() {
    let session = Session::start(compile(&reversing()).unwrap()).unwrap();
    let right = session.press(&held(&["s1"])).unwrap();
    assert_eq!(motion(&right), spin(Spin::Right));
    let left = right.press(&held(&["s2"])).unwrap();
    assert_eq!(motion(&left), spin(Spin::Left));
    let stopped = left.press(&held(&[])).unwrap();
    assert_eq!(motion(&stopped), spin(Spin::Stopped));
    let both = stopped.press(&held(&["s1", "s2"])).err();
    assert_eq!(both, Some(Halt::Short(ids("c1 c2"))));
}

#[test]
fn ca_67_a_missing_phase_should_not_turn_and_should_say_so() {
    let document = mains(
        "source.ac.3lpe",
        &[("m1", "motor.ac.3ph", ""), ("b1", "terminal_block.round.2", "")],
        &["g.L1 m1.U1", "g.L2 m1.V1", "m1.W1 b1.1 b1.2", "g.PE m1.PE"],
    );
    assert_eq!(motor_started(&document), broken(Fault::MissingPhase));
    // Uma fase e o neutro não fazem as três fases: o neutro não conta.
    let neutral = motor_on("source.ac.3lnpe", "motor.ac.3ph", ["L1", "L2", "N"], "g.PE m1.PE");
    assert_eq!(motor_started(&neutral), broken(Fault::MissingPhase));
}

#[test]
fn ca_67_repeated_phases_should_not_turn_and_should_say_so() {
    let document = motor_on("source.ac.3lpe", "motor.ac.3ph", ["L1", "L2", "L2"], "g.PE m1.PE");
    assert_eq!(motor_started(&document), broken(Fault::RepeatedPhase));
}

#[test]
fn ca_67_a_motor_without_power_should_be_stopped_without_a_fault() {
    let document = mains(
        "source.ac.3lpe",
        &[("m1", "motor.ac.3ph", ""), ("b1", "terminal_block.round.4", "")],
        &["m1.U1 b1.1", "m1.V1 b1.2", "m1.W1 b1.3", "g.PE m1.PE b1.4"],
    );
    assert_eq!(motor_started(&document), spin(Spin::Stopped));
}

#[test]
fn ca_67_a_motor_not_connected_to_the_earth_of_the_supply_should_turn_and_warn() {
    let earthless = mains(
        "source.ac.3lpe",
        &[("m1", "motor.ac.3ph", ""), ("b1", "terminal_block.round.2", "")],
        &["g.L1 m1.U1", "g.L2 m1.V1", "g.L3 m1.W1", "m1.PE b1.1 b1.2"],
    );
    let found = motor_started(&earthless);
    assert_eq!((found.spin, found.fault), (Spin::Right, Some(Fault::Unearthed)));
    let single = mains(
        "source.ac.lnpe",
        &[("m1", "motor.ac.1ph", ""), ("b1", "terminal_block.round.2", "")],
        &["g.L m1.U1", "g.N m1.U2", "m1.PE b1.1 b1.2"],
    );
    let found = motor_started(&single);
    assert_eq!((found.spin, found.fault), (Spin::On, Some(Fault::Unearthed)));
    // Sem PE na alimentação, não há a que ligar o terminal, e não se avisa.
    let without = mains(
        "source.ac.3l",
        &[("m1", "motor.ac.3ph", ""), ("b1", "terminal_block.round.2", "")],
        &["g.L1 m1.U1", "g.L2 m1.V1", "g.L3 m1.W1", "m1.PE b1.1 b1.2"],
    );
    assert_eq!(motor_started(&without), spin(Spin::Right));
}

#[test]
fn ca_67_single_phase_motor_should_turn_between_line_and_neutral_only() {
    let wires = ["g.L m1.U1", "g.N m1.U2", "g.PE m1.PE"];
    let on = mains("source.ac.lnpe", &[("m1", "motor.ac.1ph", "")], &wires);
    let session = Session::start(compile(&on).unwrap()).unwrap();
    assert_eq!(motion(&session), spin(Spin::On));
    // O motor monofásico é uma carga que gira: não aparece entre as acesas.
    assert_eq!(session.active().count(), 0);
    let open = mains(
        "source.ac.lnpe",
        &[("m1", "motor.ac.1ph", ""), ("b1", "terminal_block.round.2", "")],
        &["g.L m1.U1", "m1.U2 b1.1 b1.2", "g.PE m1.PE"],
    );
    assert_eq!(motor_started(&open), spin(Spin::Stopped));
    let on_earth =
        mains("source.ac.lnpe", &[("m1", "motor.ac.1ph", "")], &["g.L m1.U1", "g.PE m1.U2 m1.PE"]);
    assert_eq!(motor_started(&on_earth), spin(Spin::Stopped));
    assert_eq!(
        compile(&on_earth).unwrap().warnings().to_vec(),
        vec![Warning::EarthLoad(cid("m1"))]
    );
}

/// Estrela-triângulo: C1 liga a linha, C2 fecha a estrela e C3 o triângulo.
fn star_delta() -> CheckedDocument {
    let buttons = [("s1", PUSH, ""), ("s2", PUSH, ""), ("s3", PUSH, "")];
    let coils = [("k1", COIL, ""), ("k2", COIL, ""), ("k3", COIL, "")];
    let contactors =
        [("c1", THREE_PHASE, "k1"), ("c2", THREE_PHASE, "k2"), ("c3", THREE_PHASE, "k3")];
    let mut parts: Vec<Part<'_>> = vec![("m1", "motor.ac.3ph.star_delta", "")];
    parts.extend(buttons);
    parts.extend(coils);
    parts.extend(contactors);
    mains(
        "source.ac.3lpe",
        &parts,
        &[
            "g.L1 s1.1 s2.1 s3.1 c1.1",
            "g.L2 k1.A2 k2.A2 k3.A2 c1.3",
            "g.L3 c1.5",
            "s1.2 k1.A1",
            "s2.2 k2.A1",
            "s3.2 k3.A1",
            "c1.2 c3.1 m1.U1",
            "c1.4 c3.3 m1.V1",
            "c1.6 c3.5 m1.W1",
            "m1.U2 c2.1 c3.4",
            "m1.V2 c2.3 c3.6",
            "m1.W2 c2.5 c3.2",
            "c2.2 c2.4 c2.6",
            "g.PE m1.PE",
        ],
    )
}

#[test]
fn ca_68_star_delta_should_turn_in_star_and_in_delta_and_not_with_the_line_alone() {
    let session = Session::start(compile(&star_delta()).unwrap()).unwrap();
    assert_eq!(motion(&session), spin(Spin::Stopped));
    let line = session.press(&held(&["s1"])).unwrap();
    assert_eq!(motion(&line), broken(Fault::Winding));
    let star = line.press(&held(&["s1", "s2"])).unwrap();
    let wanted = |connection| Motion {
        spin: Spin::Right,
        connection: Some(connection),
        speed: None,
        steps: None,
        fault: None,
    };
    assert_eq!(motion(&star), wanted(Connection::Star));
    let delta = star.press(&held(&["s1", "s3"])).unwrap();
    assert_eq!(motion(&delta), wanted(Connection::Delta));
    // Estrela e triângulo juntos ligam duas fases pelos enrolamentos: curto.
    let both = delta.press(&held(&["s1", "s2", "s3"])).err();
    assert!(matches!(both, Some(Halt::Short(_))), "{both:?}");
    // Sem a linha, os fechamentos sozinhos não alimentam nada.
    let session = Session::start(compile(&star_delta()).unwrap()).unwrap();
    let alone = session.press(&held(&["s2", "s3"])).unwrap();
    assert_eq!(motion(&alone), spin(Spin::Stopped));
}

#[test]
fn ca_68_swapping_two_lines_should_reverse_the_star_delta_motor_in_star_and_in_delta() {
    let star: &[&str] = &["m1.U2 m1.V2 m1.W2"];
    let delta: &[&str] = &["m1.U1 m1.W2", "m1.V1 m1.U2", "m1.W1 m1.V2"];
    for (lines, closing, connection, turn) in [
        (["L1", "L2", "L3"], star, Connection::Star, Spin::Right),
        (["L1", "L3", "L2"], star, Connection::Star, Spin::Left),
        (["L1", "L2", "L3"], delta, Connection::Delta, Spin::Right),
        (["L1", "L3", "L2"], delta, Connection::Delta, Spin::Left),
    ] {
        let mut wires = vec![
            format!("g.{} m1.U1", lines[0]),
            format!("g.{} m1.V1", lines[1]),
            format!("g.{} m1.W1", lines[2]),
            "g.PE m1.PE".to_owned(),
        ];
        wires.extend(closing.iter().map(|wire| (*wire).to_owned()));
        let wires: Vec<&str> = wires.iter().map(String::as_str).collect();
        let document = mains("source.ac.3lpe", &[("m1", "motor.ac.3ph.star_delta", "")], &wires);
        let found = motor_started(&document);
        assert_eq!(found.spin, turn, "{lines:?} {connection:?}");
        assert_eq!(found.connection, Some(connection), "{lines:?}");
    }
}

/// Uma estrela que fecha em uma fase não é estrela: os enrolamentos ficam ligados a ela.
#[test]
fn ca_68_a_star_point_on_a_phase_should_not_close_the_windings() {
    let wires = ["g.L1 m1.U1", "g.L2 m1.V1", "g.L3 m1.W1", "g.PE m1.PE", "m1.U2 m1.V2 m1.W2 g.L1"];
    let document = mains("source.ac.3lpe", &[("m1", "motor.ac.3ph.star_delta", "")], &wires);
    let found = motor_started(&document);
    assert_eq!((found.spin, found.fault), (Spin::Stopped, Some(Fault::Winding)));
}

#[test]
fn ca_67_alternating_motors_should_not_mix_with_direct_current() {
    let document = schematic(&[SOURCE, ("m1", "motor.ac.1ph", "")], &[]);
    let blockers = compile(&document).err().unwrap();
    assert!(blockers.contains(&Blocker::MixedSupplies(ids("m1 v"))), "{blockers:?}");
    let alone = schematic(&[("m1", "motor.ac.1ph", "")], &[]);
    assert!(compile(&alone).err().unwrap().contains(&Blocker::MissingSource));
}

/// O que está alimentado agora, com a parte de cada um quando o componente tem várias:
/// `r1.1` é o segundo elemento de `r1`.
fn parts(session: &Session) -> String {
    let found = session.active_parts().map(|(id, part)| format!("{}.{part}", id.as_str()));
    found.collect::<Vec<_>>().join(" ")
}

/// Transformador com o botão `s1` no primário e uma lâmpada `h1` no secundário.
fn transformer(extra: &[Part<'_>], wires: &[&str]) -> CheckedDocument {
    let mut parts = vec![("s1", PUSH, ""), ("t1", "supply.transformer", ""), ("h1", LAMP, "")];
    parts.extend_from_slice(extra);
    let mut all = vec!["g.L s1.1", "s1.2 t1.A1", "t1.A2 g.N", "t1.B1 h1.X1", "t1.B2 h1.X2"];
    all.extend_from_slice(wires);
    mains("source.ac.ln", &parts, &all)
}

#[test]
fn ca_69_secondary_should_be_powered_only_while_the_primary_is() {
    let document = transformer(&[], &[]);
    let session = Session::start(compile(&document).unwrap()).unwrap();
    assert_eq!(parts(&session), "");
    let session = session.press(&held(&["s1"])).unwrap();
    assert_eq!(parts(&session), "h1.0 t1.0");
    let session = session.press(&held(&[])).unwrap();
    assert_eq!(parts(&session), "");
}

#[test]
fn ca_69_secondary_should_be_isolated_from_the_supply() {
    // H2 entre o secundário e o neutro da fonte nunca recebe corrente: são sistemas diferentes.
    let document = transformer(&[("h2", LAMP, "")], &["t1.B1 h2.X1", "h2.X2 g.N"]);
    let session = Session::start(compile(&document).unwrap()).unwrap();
    let session = session.press(&held(&["s1"])).unwrap();
    assert_eq!(parts(&session), "h1.0 t1.0");
}

#[test]
fn ca_69_a_secondary_that_is_shorted_or_tied_to_the_supply_should_halt() {
    let shorted = transformer(&[("s2", PUSH, "")], &["t1.B1 s2.1", "s2.2 t1.B2"]);
    let session = Session::start(compile(&shorted).unwrap()).unwrap();
    assert_eq!(session.press(&held(&["s1", "s2"])).err(), Some(Halt::Short(ids("s2"))));
    // Sem apertar s2, o secundário segue em operação.
    let session = Session::start(compile(&shorted).unwrap()).unwrap();
    assert!(session.press(&held(&["s1"])).is_ok());
    // O secundário ligado ao neutro da fonte junta os dois sistemas, e só vale com o primário.
    let tied = transformer(&[], &["t1.B2 g.N"]);
    let session = Session::start(compile(&tied).unwrap()).unwrap();
    assert_eq!(session.press(&held(&["s1"])).err(), Some(Halt::Short(vec![])));
}

#[test]
fn ca_69_a_secondary_tied_to_the_earth_should_end_with_an_earth_short() {
    let document = mains(
        "source.ac.lnpe",
        &[("t1", "supply.transformer", ""), ("h1", LAMP, "")],
        &["g.L t1.A1", "t1.A2 g.N", "t1.B1 h1.X1", "h1.X2 t1.B2 g.PE"],
    );
    assert!(matches!(start_halt(&document), Some(Halt::EarthShort(_))));
}

#[test]
fn ca_69_transformers_should_chain_and_a_primary_in_series_should_halt() {
    let chained = mains(
        "source.ac.ln",
        &[("t1", "supply.transformer", ""), ("t2", "supply.transformer", ""), ("h1", LAMP, "")],
        &["g.L t1.A1", "t1.A2 g.N", "t1.B1 t2.A1", "t1.B2 t2.A2", "t2.B1 h1.X1", "t2.B2 h1.X2"],
    );
    assert_eq!(started(&chained), "h1 t1 t2");
    let series = mains(
        "source.ac.ln",
        &[("t1", "supply.transformer", ""), ("h1", LAMP, "")],
        &["g.L h1.X1", "h1.X2 t1.A1", "t1.A2 g.N", "t1.B1 t1.B2"],
    );
    assert_eq!(start_halt(&series), Some(Halt::Series(ids("h1 t1"))));
}

#[test]
fn ca_69_a_transformer_should_not_mix_with_direct_current() {
    let document = schematic(
        &[SOURCE, ("t1", "supply.transformer", ""), ("h1", LAMP, "")],
        &["v.+ t1.A1", "t1.A2 v.-", "t1.B1 h1.X1", "h1.X2 t1.B2"],
    );
    let blockers = compile(&document).err().unwrap();
    assert!(blockers.contains(&Blocker::MixedSupplies(ids("t1 v"))), "{blockers:?}");
}

#[test]
fn ca_70_autotransformer_should_pass_the_phase_order_to_the_motor() {
    let build = |outputs: [&str; 3]| {
        let wires = [
            "g.L1 a1.L1",
            "g.L2 a1.L2",
            "g.L3 a1.L3",
            "a1.T1 m1.U1",
            "a1.T2 m1.V1",
            "a1.T3 m1.W1",
            "g.PE m1.PE",
        ];
        let mut wires: Vec<String> = wires.iter().map(|w| (*w).to_owned()).collect();
        wires[3] = format!("a1.{} m1.U1", outputs[0]);
        wires[4] = format!("a1.{} m1.V1", outputs[1]);
        wires[5] = format!("a1.{} m1.W1", outputs[2]);
        let wires: Vec<&str> = wires.iter().map(String::as_str).collect();
        mains(
            "source.ac.3lpe",
            &[("a1", "power.autotransformer.iii", ""), ("m1", "motor.ac.3ph", "")],
            &wires,
        )
    };
    // O ponto zero fica sem fio e a simulação parte.
    assert_eq!(motor_started(&build(["T1", "T2", "T3"])), spin(Spin::Right));
    assert_eq!(motor_started(&build(["T1", "T3", "T2"])), spin(Spin::Left));
}

#[test]
fn ca_70_resistor_bank_should_conduct_per_element_in_delta_and_in_star() {
    let delta = mains(
        "source.ac.3lpe",
        &[("r1", "power.resistor.iii", "")],
        &["g.L1 r1.U1 r1.W2", "g.L2 r1.V1 r1.U2", "g.L3 r1.W1 r1.V2"],
    );
    assert_eq!(parts(&Session::start(compile(&delta).unwrap()).unwrap()), "r1.0 r1.1 r1.2");
    // Em estrela, o ponto comum flutua e os elementos conduzem, sem série.
    let star = mains(
        "source.ac.3lpe",
        &[("r1", "power.resistor.iii", ""), ("s1", PUSH, "")],
        &["g.L1 r1.U1", "g.L2 r1.V1", "g.L3 s1.1", "s1.2 r1.W1", "r1.U2 r1.V2 r1.W2"],
    );
    let session = Session::start(compile(&star).unwrap()).unwrap();
    // Com duas fases, os dois elementos ligados a elas ficam em série pelo ponto comum.
    assert_eq!(parts(&session), "r1.0 r1.1");
    let session = session.press(&held(&["s1"])).unwrap();
    assert_eq!(parts(&session), "r1.0 r1.1 r1.2");
    // Com uma fase só, a estrela não fecha caminho e nenhum elemento conduz.
    let single = mains(
        "source.ac.3lpe",
        &[("r1", "power.resistor.iii", ""), ("b1", "terminal_block.round.2", "")],
        &["g.L1 r1.U1", "r1.V1 b1.1", "r1.W1 b1.2", "r1.U2 r1.V2 r1.W2"],
    );
    assert_eq!(parts(&Session::start(compile(&single).unwrap()).unwrap()), "");
    // Uma lâmpada em série com um elemento da estrela continua sendo série.
    let series = mains(
        "source.ac.3lpe",
        &[("r1", "power.resistor.iii", ""), ("h1", LAMP, "")],
        &["g.L1 r1.U1", "g.L2 r1.V1", "g.L3 h1.X1", "h1.X2 r1.W1", "r1.U2 r1.V2 r1.W2"],
    );
    assert_eq!(start_halt(&series), Some(Halt::Series(ids("h1 r1"))));
}

#[test]
fn ca_69_a_motor_on_a_secondary_should_see_it_only_while_the_primary_is_powered() {
    let document = mains(
        "source.ac.lnpe",
        &[
            ("s1", PUSH, ""),
            ("t1", "supply.transformer", ""),
            ("m1", "motor.ac.3ph", ""),
            ("b1", "terminal_block.round.2", ""),
        ],
        &[
            "g.L s1.1",
            "s1.2 t1.A1",
            "t1.A2 g.N",
            "t1.B1 m1.U1 m1.W1",
            "t1.B2 m1.V1",
            "m1.PE b1.1 b1.2",
        ],
    );
    let session = Session::start(compile(&document).unwrap()).unwrap();
    assert_eq!(motion(&session), spin(Spin::Stopped));
    let session = session.press(&held(&["s1"])).unwrap();
    assert_eq!(motion(&session), broken(Fault::RepeatedPhase));
}

/// Um motor de corrente contínua `m1` ligado à fonte `v` pelos fios dados.
fn dc_motor(kind: &str, wires: &[&str]) -> CheckedDocument {
    schematic(&[SOURCE, ("m1", kind, "")], wires)
}

#[test]
fn ca_71_permanent_magnet_motor_should_turn_by_the_polarity() {
    let right = dc_motor("motor.dc.pm", &["v.+ m1.A1", "v.- m1.A2"]);
    assert_eq!(motor_started(&right), spin(Spin::Right));
    let left = dc_motor("motor.dc.pm", &["v.+ m1.A2", "v.- m1.A1"]);
    assert_eq!(motor_started(&left), spin(Spin::Left));
}

#[test]
fn ca_71_a_motor_should_stop_when_the_button_is_released() {
    let document = schematic(
        &[SOURCE, ("s1", PUSH, ""), ("m1", "motor.dc.pm", "")],
        &["v.+ s1.1", "s1.2 m1.A1", "v.- m1.A2"],
    );
    let session = Session::start(compile(&document).unwrap()).unwrap();
    assert_eq!(motion(&session), spin(Spin::Stopped));
    let session = session.press(&held(&["s1"])).unwrap();
    assert_eq!(motion(&session), spin(Spin::Right));
    let session = session.press(&held(&[])).unwrap();
    assert_eq!(motion(&session), spin(Spin::Stopped));
}

#[test]
fn ca_71_separately_excited_motor_should_need_the_armature_and_the_field() {
    let build = |wires: &[&str]| {
        let mut all = vec!["v.+ s1.1 s2.1", "s1.2 m1.A1", "v.- m1.A2 m1.F2"];
        all.extend_from_slice(wires);
        schematic(
            &[SOURCE, ("s1", PUSH, ""), ("s2", PUSH, ""), ("m1", "motor.dc.separate", "")],
            &all,
        )
    };
    let document = build(&["s2.2 m1.F1"]);
    let session = Session::start(compile(&document).unwrap()).unwrap();
    // Só a armadura: não gira e avisa que falta o campo.
    let armature = session.press(&held(&["s1"])).unwrap();
    assert_eq!(motion(&armature), broken(Fault::MissingField));
    // Só o campo: parado, sem defeito.
    let field = armature.press(&held(&["s2"])).unwrap();
    assert_eq!(motion(&field), spin(Spin::Stopped));
    // Os dois: gira.
    let both = field.press(&held(&["s1", "s2"])).unwrap();
    assert_eq!(motion(&both), spin(Spin::Right));
}

#[test]
fn ca_71_reversing_the_armature_or_the_field_should_reverse_a_separately_excited_motor() {
    let cases = [
        (["v.+ m1.A1", "v.- m1.A2", "v.+ m1.F1", "v.- m1.F2"], Spin::Right),
        (["v.+ m1.A2", "v.- m1.A1", "v.+ m1.F1", "v.- m1.F2"], Spin::Left),
        (["v.+ m1.A1", "v.- m1.A2", "v.+ m1.F2", "v.- m1.F1"], Spin::Left),
        (["v.+ m1.A2", "v.- m1.A1", "v.+ m1.F2", "v.- m1.F1"], Spin::Right),
    ];
    for (wires, expected) in cases {
        let document = dc_motor("motor.dc.separate", &wires);
        assert_eq!(motor_started(&document), spin(expected), "{wires:?}");
    }
}

#[test]
fn ca_71_a_motor_in_series_with_a_lamp_should_halt_and_a_dc_motor_should_not_mix_with_ac() {
    let series = schematic(
        &[SOURCE, ("h1", LAMP, ""), ("m1", "motor.dc.pm", "")],
        &["v.+ h1.X1", "h1.X2 m1.A1", "m1.A2 v.-"],
    );
    assert_eq!(start_halt(&series), Some(Halt::Series(ids("h1 m1"))));
    let mixed = mains("source.ac.ln", &[("m1", "motor.dc.pm", "")], &["g.L m1.A1", "g.N m1.A2"]);
    let blockers = compile(&mixed).err().unwrap();
    assert!(blockers.contains(&Blocker::MixedSupplies(ids("g m1"))), "{blockers:?}");
}

#[test]
fn ca_72_brake_should_be_released_only_while_powered() {
    let document = schematic(
        &[SOURCE, ("s1", PUSH, ""), ("y1", "motor.brake", "")],
        &["v.+ s1.1", "s1.2 y1.B1", "y1.B2 v.-"],
    );
    let session = Session::start(compile(&document).unwrap()).unwrap();
    assert_eq!(parts(&session), "");
    let session = session.press(&held(&["s1"])).unwrap();
    assert_eq!(parts(&session), "y1.0");
    // Em corrente alternada, o freio é uma carga como qualquer outra.
    let ac = mains("source.ac.ln", &[("y1", "motor.brake", "")], &["g.L y1.B1", "g.N y1.B2"]);
    assert_eq!(started(&ac), "y1");
}

/// Um motor que gira em uma das duas velocidades.
fn at(spin: Spin, speed: Speed) -> Motion {
    Motion { spin, connection: None, speed: Some(speed), steps: None, fault: None }
}

/// O motor `m1` de `kind` com os fios dados, mais o PE ligado.
fn wired_motor(source: &str, kind: &str, wires: &[&str]) -> Motion {
    let mut all = wires.to_vec();
    all.push("g.PE m1.PE");
    motor_started(&mains(source, &[("m1", kind, "")], &all))
}

#[test]
fn ca_73_two_speed_motor_should_turn_in_the_winding_that_is_fed() {
    let kind = "motor.ac.two_speed";
    let low = ["g.L1 m1.1U", "g.L2 m1.1V", "g.L3 m1.1W", "m1.2U m1.2V m1.2W"];
    assert_eq!(wired_motor("source.ac.3lpe", kind, &low), at(Spin::Right, Speed::Low));
    let high = ["g.L1 m1.2U", "g.L2 m1.2V", "g.L3 m1.2W", "m1.1U m1.1V m1.1W"];
    assert_eq!(wired_motor("source.ac.3lpe", kind, &high), at(Spin::Right, Speed::High));
    let swapped = ["g.L1 m1.2U", "g.L3 m1.2V", "g.L2 m1.2W", "m1.1U m1.1V m1.1W"];
    assert_eq!(wired_motor("source.ac.3lpe", kind, &swapped), at(Spin::Left, Speed::High));
    // Os dois enrolamentos alimentados juntos não giram: defeito, e não curto.
    let both = ["g.L1 m1.1U m1.2U", "g.L2 m1.1V m1.2V", "g.L3 m1.1W m1.2W"];
    assert_eq!(wired_motor("source.ac.3lpe", kind, &both), broken(Fault::BothWindings));
    // Um enrolamento alimentado com fase faltando ou repetida segue as regras do trifásico.
    let missing = ["g.L1 m1.1U", "g.L2 m1.1V", "g.N m1.1W", "m1.2U m1.2V m1.2W"];
    assert_eq!(wired_motor("source.ac.3lnpe", kind, &missing), broken(Fault::MissingPhase));
    let repeated = ["g.L1 m1.1U m1.1V", "g.L2 m1.1W", "m1.2U m1.2V m1.2W"];
    assert_eq!(wired_motor("source.ac.3lpe", kind, &repeated), broken(Fault::RepeatedPhase));
}

#[test]
fn ca_73_two_contactors_should_choose_the_speed_and_together_should_fault() {
    let document = mains(
        "source.ac.3lpe",
        &[
            ("s1", PUSH, ""),
            ("s2", PUSH, ""),
            ("k1", COIL, ""),
            ("k2", COIL, ""),
            ("c1", THREE_PHASE, "k1"),
            ("c2", THREE_PHASE, "k2"),
            ("m1", "motor.ac.two_speed", ""),
        ],
        &[
            "g.L1 s1.1 s2.1 c1.1 c2.1",
            "g.L2 k1.A2 k2.A2 c1.3 c2.3",
            "g.L3 c1.5 c2.5",
            "s1.2 k1.A1",
            "s2.2 k2.A1",
            "c1.2 m1.1U",
            "c1.4 m1.1V",
            "c1.6 m1.1W",
            "c2.2 m1.2U",
            "c2.4 m1.2V",
            "c2.6 m1.2W",
            "g.PE m1.PE",
        ],
    );
    let session = Session::start(compile(&document).unwrap()).unwrap();
    assert_eq!(motion(&session), spin(Spin::Stopped));
    let low = session.press(&held(&["s1"])).unwrap();
    assert_eq!(motion(&low), at(Spin::Right, Speed::Low));
    let high = low.press(&held(&["s2"])).unwrap();
    assert_eq!(motion(&high), at(Spin::Right, Speed::High));
    let both = high.press(&held(&["s1", "s2"])).unwrap();
    assert_eq!(motion(&both), broken(Fault::BothWindings));
}

#[test]
fn ca_73_dahlander_should_need_the_other_winding_free_or_tied() {
    let kind = "motor.ac.dahlander";
    let low = ["g.L1 m1.1U", "g.L2 m1.1V", "g.L3 m1.1W", "m1.2U m1.2V m1.2W"];
    assert_eq!(wired_motor("source.ac.3lpe", kind, &low), at(Spin::Right, Speed::Low));
    let high = ["g.L1 m1.2U", "g.L2 m1.2V", "g.L3 m1.2W", "m1.1U m1.1V m1.1W"];
    assert_eq!(wired_motor("source.ac.3lpe", kind, &high), at(Spin::Right, Speed::High));
    // A alta com o outro enrolamento solto, e não ligado entre si, não fecha: defeito.
    let open = ["g.L1 m1.2U m1.1U", "g.L2 m1.2V", "g.L3 m1.2W", "m1.1V m1.1W"];
    assert_eq!(wired_motor("source.ac.3lpe", kind, &open), broken(Fault::BothWindings));
    let split = ["g.L1 m1.2U", "g.L2 m1.2V", "g.L3 m1.2W", "m1.1U m1.1V", "m1.1W g.PE"];
    assert_eq!(wired_motor("source.ac.3lpe", kind, &split), broken(Fault::Winding));
}

#[test]
fn ca_74_wound_rotor_should_turn_only_with_the_rotor_closed() {
    let kind = "motor.ac.wound_rotor";
    let stator = ["g.L1 m1.U1", "g.L2 m1.V1", "g.L3 m1.W1"];
    let build = |rotor: &[&str], extra: &[Part<'_>]| {
        let mut all: Vec<&str> = stator.to_vec();
        all.extend_from_slice(rotor);
        all.push("g.PE m1.PE");
        let mut parts = vec![("m1", kind, "")];
        parts.extend_from_slice(extra);
        motor_started(&mains("source.ac.3lpe", &parts, &all))
    };
    // Rotor em curto: velocidade alta.
    assert_eq!(build(&["m1.K m1.L m1.M"], &[]), at(Spin::Right, Speed::High));
    // Rotor fechado por resistores: velocidade baixa.
    let resistors = ["m1.K r1.U1", "m1.L r1.V1", "m1.M r1.W1", "r1.U2 r1.V2 r1.W2"];
    assert_eq!(build(&resistors, &[("r1", "power.resistor.iii", "")]), at(Spin::Right, Speed::Low));
    // Rotor aberto: três blocos separados, sem caminho entre K, L e M.
    let open = ["m1.K b1.1 b1.2", "m1.L b2.1 b2.2", "m1.M b3.1 b3.2"];
    let blocks = [
        ("b1", "terminal_block.round.2", ""),
        ("b2", "terminal_block.round.2", ""),
        ("b3", "terminal_block.round.2", ""),
    ];
    assert_eq!(build(&open, &blocks), broken(Fault::RotorOpen));
    // Um terminal do rotor numa fase é defeito dos enrolamentos.
    assert_eq!(build(&["m1.K g.L1", "m1.L m1.M"], &[]), broken(Fault::Winding));
    // Resistores de dois terminais também fecham o rotor: baixa velocidade.
    let singles = ["m1.K r1.1", "r1.2 m1.L", "m1.L r2.1", "r2.2 m1.M"];
    let two = [("r1", "power.resistor.i", ""), ("r2", "power.resistor.i", "")];
    assert_eq!(build(&singles, &two), at(Spin::Right, Speed::Low));
    // Dois terminais em curto e o terceiro por resistor ainda é baixa velocidade.
    let partly = ["m1.K m1.L r1.U1", "m1.M r1.V1", "r1.U2 r1.V2", "r1.W1 r1.W2"];
    let bank = [("r1", "power.resistor.iii", "")];
    assert_eq!(build(&partly, &bank), at(Spin::Right, Speed::Low));
}

#[test]
fn ca_73_ca_74_ca_75_a_motor_without_earth_should_turn_with_the_fault() {
    let turning = |kind: &str, wires: &[&str], speed: Option<Speed>| {
        let mut all = wires.to_vec();
        all.push("m1.PE b1.1 b1.2");
        let parts = [("m1", kind, ""), ("b1", "terminal_block.round.2", "")];
        let found = motor_started(&mains("source.ac.3lpe", &parts, &all));
        (found.spin, found.speed, found.fault) == (Spin::Right, speed, Some(Fault::Unearthed))
    };
    let low = ["g.L1 m1.1U", "g.L2 m1.1V", "g.L3 m1.1W", "m1.2U m1.2V m1.2W"];
    assert!(turning("motor.ac.two_speed", &low, Some(Speed::Low)));
    assert!(turning("motor.ac.dahlander", &low, Some(Speed::Low)));
    let rotor = ["g.L1 m1.U1", "g.L2 m1.V1", "g.L3 m1.W1", "m1.K m1.L m1.M"];
    assert!(turning("motor.ac.wound_rotor", &rotor, Some(Speed::High)));
    let single = ["g.L1 m1.U1 m1.W1", "g.L2 m1.V1"];
    assert!(turning("motor.ac.3ph.as_1ph", &single, None));
}

#[test]
fn ca_75_three_phase_as_single_phase_should_reverse_with_the_capacitor_terminal() {
    let kind = "motor.ac.3ph.as_1ph";
    let right = ["g.L m1.U1 m1.W1", "g.N m1.V1"];
    assert_eq!(wired_motor("source.ac.lnpe", kind, &right), spin(Spin::Right));
    let left = ["g.L m1.U1", "g.N m1.V1 m1.W1"];
    assert_eq!(wired_motor("source.ac.lnpe", kind, &left), spin(Spin::Left));
    // Entre duas fases também vale.
    let phases = ["g.L1 m1.U1 m1.W1", "g.L2 m1.V1"];
    assert_eq!(wired_motor("source.ac.3lpe", kind, &phases), spin(Spin::Right));
    let repeated = ["g.L m1.U1 m1.V1 m1.W1"];
    assert_eq!(wired_motor("source.ac.lnpe", kind, &repeated), broken(Fault::RepeatedPhase));
    // O capacitor precisa chegar a um dos dois condutores do motor.
    let third = ["g.L1 m1.U1", "g.L2 m1.V1", "g.L3 m1.W1"];
    assert_eq!(wired_motor("source.ac.3lpe", kind, &third), broken(Fault::MissingCapacitor));
}

/// Um motor de passo e o que ele fez até agora: o giro do último estado e a posição.
fn stepped(spin: Spin, steps: i32) -> Motion {
    Motion { spin, connection: None, speed: None, steps: Some(steps), fault: None }
}

/// Um motor de passo bipolar `m1`, com uma comutação de dois botões por bobina: `a1` e `a2` na
/// bobina `A`, e `b1` e `b2` na `B`. Soltos, os dois terminais de cada bobina estão no negativo.
/// Pressionar o `1` põe o positivo em `+`, e o `2`, em `-`.
fn bipolar() -> Session {
    let co = "button.momentary.co";
    let parts = [
        SOURCE,
        ("a1", co, ""),
        ("a2", co, ""),
        ("b1", co, ""),
        ("b2", co, ""),
        ("m1", "motor.stepper.bipolar", ""),
    ];
    let wires = [
        "v.+ a1.14 a2.14 b1.14 b2.14",
        "v.- a1.12 a2.12 b1.12 b2.12",
        "a1.11 m1.A+",
        "a2.11 m1.A-",
        "b1.11 m1.B+",
        "b2.11 m1.B-",
    ];
    Session::start(compile(&schematic(&parts, &wires)).unwrap()).unwrap()
}

/// O motor `m1` da sessão.
fn stepper(session: &Session) -> Motion {
    motion(session)
}

#[test]
fn ca_76_a_bipolar_stepper_should_follow_the_sequence_of_the_coils() {
    let session = bipolar();
    assert_eq!(stepper(&session), stepped(Spin::Stopped, 0));
    // O primeiro campo só alinha o rotor.
    let session = session.press(&held(&["a1", "b1"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Stopped, 0));
    // Passo inteiro: `A` inverte, e o rotor anda dois meios-passos à direita.
    let session = session.press(&held(&["a2", "b1"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Right, 2));
    let session = session.press(&held(&["a2", "b2"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Right, 4));
    // Repetir o mesmo estado não move, e a posição fica.
    let session = session.press(&held(&["b2", "a2"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Stopped, 4));
    // Sem corrente nas bobinas, o rotor fica onde está.
    let session = session.press(&held(&[])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Stopped, 4));
    // Voltando pela sequência, anda para a esquerda.
    let session = session.press(&held(&["a2", "b1"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Left, 2));
    let session = session.press(&held(&["a1", "b1"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Left, 0));
    // Seguindo a sequência de novo, o último passo vale para a esquerda e depois para a direita.
    let session = session.press(&held(&["a2", "b1"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Right, 2));
}

#[test]
fn ca_76_half_steps_and_a_reversed_field_should_move_the_rotor_by_the_short_way() {
    let session = bipolar().press(&held(&["a1"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Stopped, 0));
    // De `A` para `A` com `B`: meio-passo à direita. Depois, `B` sozinha: outro.
    let session = session.press(&held(&["a1", "b1"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Right, 1));
    let session = session.press(&held(&["b1"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Right, 2));
    // Um campo que vira meia volta de uma vez não diz para que lado: o rotor fica.
    let session = session.press(&held(&["b2"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Stopped, 2));
    // E o rotor, que ficou onde estava, segue o campo seguinte pelo caminho mais curto: se tivesse
    // ido para o lado oposto, esse passo seria para a direita.
    let session = session.press(&held(&["a1", "b2"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Left, -1));
}

#[test]
fn ca_77_an_unipolar_stepper_should_step_by_the_halves_of_its_coils() {
    let parts = [
        SOURCE,
        ("a1", PUSH, ""),
        ("a2", PUSH, ""),
        ("b1", PUSH, ""),
        ("b2", PUSH, ""),
        ("m1", "motor.stepper.unipolar", ""),
    ];
    let wires = [
        "v.+ m1.AC m1.BC",
        "v.- a1.1 a2.1 b1.1 b2.1",
        "a1.2 m1.A1",
        "a2.2 m1.A2",
        "b1.2 m1.B1",
        "b2.2 m1.B2",
    ];
    let session = Session::start(compile(&schematic(&parts, &wires)).unwrap()).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Stopped, 0));
    // Uma metade de cada vez, em onda: `A1`, `B1`, `A2`, `B2`.
    let session = session.press(&held(&["a1"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Stopped, 0));
    let session = session.press(&held(&["b1"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Right, 2));
    let session = session.press(&held(&["a2"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Right, 4));
    let session = session.press(&held(&["b2"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Right, 6));
    // As duas metades de uma bobina se anulam: só a outra manda, e o campo dela fica oposto ao do
    // rotor, que por isso não se move.
    let session = session.press(&held(&["a1", "a2", "b1"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Stopped, 6));
    // Sem nenhuma metade, o rotor fica.
    let session = session.press(&held(&[])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Stopped, 6));
    // A volta pela sequência anda para a esquerda.
    let session = session.press(&held(&["a2"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Left, 4));
}

#[test]
fn ca_78_a_stepper_should_not_mix_with_alternating_current_or_share_the_current() {
    let mixed = mains(
        "source.ac.ln",
        &[("m1", "motor.stepper.bipolar", "")],
        &["g.L m1.A+ m1.B+", "g.N m1.A- m1.B-"],
    );
    let blockers = compile(&mixed).err().unwrap();
    assert!(blockers.contains(&Blocker::MixedSupplies(ids("g m1"))), "{blockers:?}");
    // Uma bobina em série com uma lâmpada é carga em série.
    let series = schematic(
        &[SOURCE, ("h1", LAMP, ""), ("m1", "motor.stepper.bipolar", "")],
        &["v.+ h1.X1", "h1.X2 m1.A+", "m1.A- v.-", "m1.B+ m1.B-"],
    );
    assert_eq!(start_halt(&series), Some(Halt::Series(ids("h1 m1"))));
}

#[test]
fn ca_77_each_coil_of_an_unipolar_stepper_should_use_its_own_centre_tap() {
    // A derivação central da `A` no positivo, e a da `B` no negativo: cada metade conduz pelo seu
    // lado, e a polaridade não muda o campo.
    let parts = [
        SOURCE,
        ("a1", PUSH, ""),
        ("a2", PUSH, ""),
        ("b1", PUSH, ""),
        ("b2", PUSH, ""),
        ("m1", "motor.stepper.unipolar", ""),
    ];
    let wires = [
        "v.+ m1.AC b1.1 b2.1",
        "v.- m1.BC a1.1 a2.1",
        "a1.2 m1.A1",
        "a2.2 m1.A2",
        "b1.2 m1.B1",
        "b2.2 m1.B2",
    ];
    let session = Session::start(compile(&schematic(&parts, &wires)).unwrap()).unwrap();
    let session = session.press(&held(&["a1"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Stopped, 0));
    let session = session.press(&held(&["b1"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Right, 2));
    let session = session.press(&held(&["a2"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Right, 4));
    let session = session.press(&held(&["b2"])).unwrap();
    assert_eq!(stepper(&session), stepped(Spin::Right, 6));
}

#[test]
fn ca_76_the_polarity_of_one_bipolar_coil_alone_should_reverse_the_sequence() {
    // `A` positiva e `B` positiva, depois `A` invertida: anda dois meios-passos para a direita. Com
    // `B` invertida em vez de `A`, anda dois para a esquerda.
    let forward = bipolar().press(&held(&["a1", "b1"])).unwrap();
    let forward = forward.press(&held(&["a2", "b1"])).unwrap();
    assert_eq!(stepper(&forward), stepped(Spin::Right, 2));
    let backward = bipolar().press(&held(&["a1", "b1"])).unwrap();
    let backward = backward.press(&held(&["a1", "b2"])).unwrap();
    assert_eq!(stepper(&backward), stepped(Spin::Left, -2));
}

fn designation(text: &str) -> Designation {
    text.try_into().unwrap()
}

#[test]
fn ca_79_a_terminal_number_should_change_only_what_is_shown() {
    let document = schematic(
        &[SOURCE, ("s1", PUSH, ""), ("m1", "motor.dc.pm", "")],
        &["v.+ s1.1", "s1.2 m1.A1", "v.- m1.A2"],
    );
    let before = started(&document);
    let mut editor = editor(document);
    editor
        .edit(&Edit::Number {
            id: cid("s1"),
            terminal: "1".try_into().unwrap(),
            number: Some(designation("13")),
        })
        .unwrap();
    let numbered = editor.document().as_ref().clone();
    let shown = &numbered.document().components()[&cid("s1")].numbers;
    assert_eq!(shown.get(&"1".try_into().unwrap()), Some(&designation("13")));
    // O fio e a simulação seguem pelo nome do catálogo.
    assert_eq!(started(&numbered), before);
    let pressed = Session::start(compile(&numbered).unwrap()).unwrap();
    let pressed = pressed.press(&held(&["s1"])).unwrap();
    assert_eq!(motion(&pressed), spin(Spin::Right));
    // Desfazer devolve o nome do catálogo, e `None` também.
    editor.undo().unwrap();
    assert!(editor.document().document().components()[&cid("s1")].numbers.is_empty());
    editor.redo().unwrap();
    editor
        .edit(&Edit::Number { id: cid("s1"), terminal: "1".try_into().unwrap(), number: None })
        .unwrap();
    assert!(editor.document().document().components()[&cid("s1")].numbers.is_empty());
}

#[test]
fn ca_79_a_number_for_a_terminal_the_type_does_not_have_should_be_refused() {
    let document = schematic(&[SOURCE, ("k1", COIL, "")], &["v.+ k1.A1", "k1.A2 v.-"]);
    let mut editor = editor(document);
    let refused = editor.edit(&Edit::Number {
        id: cid("k1"),
        terminal: "X9".try_into().unwrap(),
        number: Some(designation("1")),
    });
    assert!(refused.is_err());
    assert!(editor.document().document().components()[&cid("k1")].numbers.is_empty());
}

fn retype(
    editor: &mut Editor<impl FnMut() -> Uuid>,
    id: &str,
    kind: &str,
) -> Result<(), EditError> {
    editor.edit(&Edit::Retype { id: cid(id), kind: kind.into() }).map(|_| ())
}

/// Um editor com o desenho espalhado, porque os fixtures põem tudo na mesma posição.
fn spread(document: CheckedDocument) -> Editor<impl FnMut() -> Uuid> {
    let mut editor = editor(document);
    let all = Selection {
        components: editor.document().document().components().keys().cloned().collect(),
        wires: editor.document().document().wires().keys().cloned().collect(),
        ..Selection::default()
    };
    editor.edit(&Edit::Arrange(all)).unwrap();
    editor
}

fn wired(editor: &Editor<impl FnMut() -> Uuid>) -> usize {
    editor.document().document().wires().len()
}

#[test]
fn ca_80_swapping_open_for_closed_should_keep_the_wires_and_change_the_behaviour() {
    let document = schematic(
        &[SOURCE, ("s1", PUSH, ""), ("k1", COIL, "")],
        &["v.+ s1.1", "s1.2 k1.A1", "k1.A2 v.-"],
    );
    assert_eq!(started(&document), "");
    let mut editor = spread(document);
    let before = editor.document().document().clone();
    retype(&mut editor, "s1", "button.momentary.nc").unwrap();
    let swapped = editor.document().as_ref().clone();
    let s1 = &swapped.document().components()[&cid("s1")];
    assert_eq!(s1.kind.as_str(), "button.momentary.nc");
    assert_eq!(s1.label.as_str(), "s1");
    assert_eq!(swapped.document().wires().len(), 3);
    assert_eq!(started(&swapped), "k1");
    // Uma etapa só: desfazer devolve o documento, e refazer, a troca.
    assert!(editor.undo().unwrap());
    assert_eq!(editor.document().document(), &before);
    assert!(editor.redo().unwrap());
    assert_eq!(
        editor.document().document().components()[&cid("s1")].kind.as_str(),
        "button.momentary.nc"
    );
}

#[test]
fn ca_80_a_swap_should_remove_the_wires_of_a_terminal_the_new_type_lacks_and_undo_in_one_step() {
    let document = schematic(
        &[SOURCE, ("s1", "button.momentary.no_nc", ""), ("k1", COIL, "")],
        &["v.+ s1.13", "s1.14 k1.A1", "k1.A2 v.-", "s1.21 k1.A1"],
    );
    let before = document.document().clone();
    let mut editor = editor(document);
    editor
        .edit(&Edit::Number {
            id: cid("s1"),
            terminal: "13".try_into().unwrap(),
            number: Some(designation("A")),
        })
        .unwrap();
    let numbered = editor.document().document().clone();
    retype(&mut editor, "s1", "button.momentary.nc").unwrap();
    let swapped = editor.document().document();
    // O par fechado (21, 22) passa a ser (1, 2). O par aberto não existe e perde os fios.
    let ends: BTreeSet<_> = swapped.wires().values().flat_map(|wire| wire.ends()).collect();
    let on_s1 =
        |name: &str| ends.contains(&Endpoint::Terminal(cid("s1"), name.try_into().unwrap()));
    assert!(on_s1("1") && !on_s1("2"), "{ends:?}");
    assert!(!on_s1("13") && !on_s1("14") && !on_s1("21"));
    assert_eq!(swapped.wires().len(), 2);
    // O número de um terminal que sumiu some com ele.
    assert!(swapped.components()[&cid("s1")].numbers.is_empty());
    assert!(editor.undo().unwrap());
    assert_eq!(editor.document().document(), &numbered);
    assert!(editor.undo().unwrap());
    assert_eq!(editor.document().document(), &before);
    assert_eq!(wired(&editor), 4);
}

#[test]
fn ca_80_a_swap_should_keep_the_coil_link_and_follow_the_numbers_of_the_terminals() {
    let document = schematic(
        &[SOURCE, ("s1", PUSH, ""), ("k1", COIL, ""), ("c1", NO, "k1"), ("k2", COIL, "")],
        &["v.+ s1.1", "s1.2 k1.A1", "k1.A2 v.-", "v.+ c1.1", "c1.2 k2.A1", "k2.A2 v.-"],
    );
    let mut editor = spread(document);
    editor
        .edit(&Edit::Number {
            id: cid("c1"),
            terminal: "1".try_into().unwrap(),
            number: Some(designation("13")),
        })
        .unwrap();
    retype(&mut editor, "c1", "contact.aux.nc").unwrap();
    let c1 = &editor.document().document().components()[&cid("c1")];
    assert_eq!(c1.coil, Some(cid("k1")));
    assert_eq!(c1.numbers.get(&"1".try_into().unwrap()), Some(&designation("13")));
    // Sem a bobina acionada, o contato NF fecha: k2 acende e a simulação confere o vínculo.
    assert_eq!(started(editor.document()), "k2");
    retype(&mut editor, "c1", "contact.aux.co").unwrap();
    let c1 = &editor.document().document().components()[&cid("c1")];
    assert_eq!(c1.coil, Some(cid("k1")));
    assert_eq!(wired(&editor), 6);
}

#[test]
fn ca_80_sensors_should_swap_the_output_and_lose_only_the_blue_wire_with_two_wires() {
    let document = schematic(
        &[SOURCE, ("b1", "detector.inductive.npn.no", ""), ("k1", COIL, "")],
        &["v.+ b1.BN", "b1.BK k1.A1", "k1.A2 v.-", "b1.BU v.-"],
    );
    let mut editor = spread(document);
    let start = wired(&editor);
    retype(&mut editor, "b1", "detector.inductive.pnp.no").unwrap();
    assert_eq!(wired(&editor), start);
    retype(&mut editor, "b1", "detector.inductive.2w.no").unwrap();
    // O fio de BU, que a rede não precisa, sai, e a rede de `v.-` continua ligada ao resto.
    assert!(wired(&editor) < start);
    let wires = editor.document().document().wires();
    let ends: BTreeSet<_> = wires.values().flat_map(|wire| wire.ends()).collect();
    let on_b1 =
        |name: &str| ends.contains(&Endpoint::Terminal(cid("b1"), name.try_into().unwrap()));
    assert!(on_b1("1") && on_b1("2"));
    let nets = argio_app::editor::connections(editor.document().document());
    let net = nets.iter().find(|net| net.contains(&(cid("k1"), "A2".try_into().unwrap())));
    assert!(net.is_some_and(|net| net.contains(&(cid("v"), "-".try_into().unwrap()))));
}

#[test]
fn ca_80_a_swap_that_is_not_a_variation_should_be_refused_and_change_nothing() {
    let document = schematic(
        &[SOURCE, ("s1", PUSH, ""), ("k1", COIL, "")],
        &["v.+ s1.1", "s1.2 k1.A1", "k1.A2 v.-"],
    );
    let mut editor = spread(document);
    let before = editor.document().document().clone();
    let undo_before = editor.can_undo();
    for kind in
        ["contact.aux.nc", "coil.relay", "button.momentary.no", "nonexistent", "protection.mcb.i"]
    {
        let refused = retype(&mut editor, "s1", kind);
        assert!(matches!(refused, Err(EditError::NotAVariation(_))), "{kind}: {refused:?}");
    }
    assert!(retype(&mut editor, "zz", "button.momentary.nc").is_err());
    assert_eq!(editor.can_undo(), undo_before);
    assert_eq!(editor.document().document(), &before);
}

/// Os projetos anteriores à versão 21 abrem com os fios retos até os terminais que mudaram de
/// lugar, e com o mesmo resultado na simulação. A leitura de cada caso está em
/// `argio-storage/tests/format.rs`.
#[test]
fn ca_86_projects_with_detectors_from_older_versions_should_stay_connected_and_straight() {
    for seed in [
        include_str!("../../../fuzz/seeds/aio-v19-detector.aio"),
        include_str!("../../../fuzz/seeds/aio-v20-values.aio"),
        include_str!("../../../fuzz/seeds/aio-v20-sensor.aio"),
    ] {
        let document = read(seed.as_bytes()).unwrap();
        let place = |end: &Endpoint| match end {
            Endpoint::Junction(id) => {
                let at = document.junctions()[id].at;
                (at.x(), at.y())
            }
            Endpoint::Terminal(id, name) => {
                let component = &document.components()[id];
                let mut found = argio_catalog::terminals(component);
                found.find(|(key, _)| *key == name.as_str()).unwrap().1
            }
        };
        for (id, wire) in document.wires() {
            let mut line = vec![place(&wire.from)];
            line.extend(wire.points.iter().map(|at| (at.x(), at.y())));
            line.push(place(&wire.to));
            for pair in line.windows(2) {
                let [a, b] = pair else { unreachable!() };
                assert!(a != b && (a.0 == b.0 || a.1 == b.1), "{}: {line:?}", id.as_str());
            }
        }
        let (rest, detected) = (check(document.clone()).unwrap(), check(document).unwrap());
        let detector = rest.document().components().iter();
        let detector = detector.filter(|(_, part)| part.kind.as_str().starts_with("detector."));
        let detector = detector.map(|(id, _)| id.as_str().to_owned()).next().unwrap();
        assert_ne!(run(&rest, &[]).unwrap(), run(&detected, &[&detector]).unwrap());
    }
}

/// O estado depois de apertar os botões dados, a partir do repouso.
fn after(document: &CheckedDocument, buttons: &[&str]) -> Result<Session, Halt> {
    Session::start(compile(document).unwrap())?.press(&held(buttons))
}

/// Uma fonte de alimentação ou retificador monofásico `t1`, com o botão `s1` na entrada.
fn rectified(kind: &str, extra: &[Part<'_>], wires: &[&str]) -> CheckedDocument {
    let mut parts = vec![("s1", PUSH, ""), ("t1", kind, "")];
    parts.extend_from_slice(extra);
    let mut all = vec!["g.L s1.1", "s1.2 t1.L", "t1.N g.N"];
    all.extend_from_slice(wires);
    mains("source.ac.lnpe", &parts, &all)
}

#[test]
fn ca_88_supplies_should_give_direct_current_only_while_the_input_is_powered() {
    for kind in ["supply.rectifier", "supply.psu.1ph"] {
        let document = rectified(
            kind,
            &[("h1", LAMP, ""), ("m1", "motor.dc.pm", ""), ("m2", "motor.dc.pm", "")],
            &["t1.+ h1.X1 m1.A1 m2.A2", "t1.- h1.X2 m1.A2 m2.A1"],
        );
        let rest = after(&document, &[]).unwrap();
        assert_eq!(parts(&rest), "", "{kind}");
        let on = after(&document, &["s1"]).unwrap();
        assert_eq!(parts(&on), "h1.0 t1.0", "{kind}");
        // O sentido vem da polaridade, como em uma fonte de corrente contínua.
        let spins: Vec<_> = on.motors().map(|(_, motion)| motion.spin).collect();
        assert_eq!(spins, [Spin::Right, Spin::Left], "{kind}");
    }
}

#[test]
fn ca_88_a_three_phase_supply_should_need_the_three_phases() {
    let build = |lines: [&str; 3]| {
        let input = lines.iter().zip(["L1", "L2", "L3"]);
        let input: Vec<_> = input.map(|(from, to)| format!("g.{from} t1.{to}")).collect();
        let mut wires: Vec<&str> = input.iter().map(String::as_str).collect();
        wires.extend(["t1.+ h1.X1", "t1.- h1.X2"]);
        mains("source.ac.3ln", &[("t1", "supply.psu.3ph", ""), ("h1", LAMP, "")], &wires)
    };
    assert_eq!(started(&build(["L1", "L2", "L3"])), "h1 t1");
    assert_eq!(started(&build(["L3", "L1", "L2"])), "h1 t1");
    assert_eq!(started(&build(["L1", "L2", "L2"])), "");
    assert_eq!(started(&build(["L1", "L2", "N"])), "");
}

#[test]
fn ca_88_the_output_should_be_isolated_and_a_short_in_it_should_halt() {
    let lamp = ("h1", LAMP, "");
    // Entre o positivo da fonte e o neutro da rede não há corrente.
    let apart = rectified(
        "supply.psu.1ph",
        &[lamp, ("h2", LAMP, "")],
        &["t1.+ h1.X1 h2.X1", "h1.X2 g.N", "h2.X2 t1.-"],
    );
    assert_eq!(parts(&after(&apart, &["s1"]).unwrap()), "h2.0 t1.0");
    let shorted = rectified("supply.psu.1ph", &[("s2", PUSH, "")], &["t1.+ s2.1", "s2.2 t1.-"]);
    assert_eq!(after(&shorted, &["s1", "s2"]).err(), Some(Halt::Short(ids("s2"))));
    assert!(after(&shorted, &["s2"]).is_ok());
    let earthed = rectified("supply.psu.1ph", &[lamp], &["t1.+ h1.X1", "h1.X2 t1.- g.PE"]);
    assert!(matches!(after(&earthed, &["s1"]), Err(Halt::EarthShort(_))));
}

#[test]
fn ca_88_a_motor_on_the_wrong_kind_of_current_should_not_turn() {
    let on_direct = |kind: &str| {
        let wires = ["t1.+ m1.U1", "t1.- m1.U2", "g.PE m1.PE"];
        motion(&after(&rectified("supply.psu.1ph", &[("m1", kind, "")], &wires), &["s1"]).unwrap())
    };
    assert_eq!(on_direct("motor.ac.1ph"), broken(Fault::WrongCurrent));
    let lamp = ("h1", LAMP, "");
    let wires = ["t1.+ h1.X1", "t1.- h1.X2", "g.L m1.A1", "g.N m1.A2"];
    let document = rectified("supply.psu.1ph", &[lamp, ("m1", "motor.dc.pm", "")], &wires);
    assert_eq!(motion(&after(&document, &[]).unwrap()), broken(Fault::WrongCurrent));
    // Um transformador alimentado com corrente contínua não tem secundário.
    let document = rectified(
        "supply.psu.1ph",
        &[("t2", "supply.transformer", ""), lamp],
        &["t1.+ t2.A1", "t1.- t2.A2", "t2.B1 h1.X1", "t2.B2 h1.X2"],
    );
    assert_eq!(parts(&after(&document, &["s1"]).unwrap()), "t1.0 t2.0");
}

#[test]
fn ca_88_a_supply_should_feed_the_relays_that_command_the_mains() {
    let document = rectified(
        "supply.psu.1ph",
        &[("k1", COIL, ""), ("c1", NO, "k1"), ("h1", LAMP, "")],
        &["t1.+ k1.A1", "t1.- k1.A2", "g.L c1.1", "c1.2 h1.X1", "h1.X2 g.N"],
    );
    assert_eq!(parts(&after(&document, &["s1"]).unwrap()), "h1.0 k1.0 t1.0");
    // Uma fonte e uma bateria no mesmo esquema continuam recusadas.
    let mixed = schematic(&[SOURCE, ("t1", "supply.psu.1ph", "")], &[]);
    let blockers = compile(&mixed).err().unwrap();
    assert!(blockers.contains(&Blocker::MixedSupplies(ids("t1 v"))), "{blockers:?}");
}

/// Motor trifásico `m1` depois de uma partida eletrônica ou variador trifásico `q1`.
fn driven(kind: &str, outputs: [&str; 3], extra: &[Part<'_>], wires: &[&str]) -> CheckedDocument {
    let mut parts =
        vec![("q1", kind, ""), ("m1", "motor.ac.3ph", ""), ("s1", PUSH, ""), ("s2", PUSH, "")];
    parts.extend_from_slice(extra);
    let lines = outputs.iter().zip(["U1", "V1", "W1"]);
    let lines: Vec<_> = lines.map(|(from, to)| format!("q1.{from} m1.{to}")).collect();
    let mut all = vec!["g.L1 q1.L1 s1.1 s2.1", "g.L2 q1.L2", "g.L3 q1.L3", "g.PE m1.PE"];
    all.extend(lines.iter().map(String::as_str));
    all.extend_from_slice(wires);
    mains("source.ac.3lnpe", &parts, &all)
}

#[test]
fn ca_89_soft_starter_should_run_the_motor_while_commanded_and_accept_a_bypass() {
    let command = ["s1.2 q1.A1", "q1.A2 g.N"];
    let mut wires = command.to_vec();
    wires.push("s2.2 s1.2");
    let document = driven("power.soft_starter", ["T1", "T2", "T3"], &[], &wires);
    assert_eq!(motion(&after(&document, &[]).unwrap()), spin(Spin::Stopped));
    let on = after(&document, &["s1"]).unwrap();
    assert_eq!((motion(&on), parts(&on).as_str()), (spin(Spin::Right), "q1.0"));
    // O contator de desvio liga cada entrada à própria saída, sem curto.
    let bypass = [("k1", COIL, ""), ("c1", THREE_PHASE, "k1")];
    let mut wires = command.to_vec();
    wires.extend(["s2.2 k1.A1", "k1.A2 g.N", "g.L1 c1.1", "g.L2 c1.3", "g.L3 c1.5"]);
    wires.extend(["c1.2 q1.T1", "c1.4 q1.T2", "c1.6 q1.T3"]);
    let document = driven("power.soft_starter", ["T1", "T2", "T3"], &bypass, &wires);
    for buttons in [&["s1"][..], &["s2"], &["s1", "s2"]] {
        assert_eq!(motion(&after(&document, buttons).unwrap()), spin(Spin::Right), "{buttons:?}");
    }
}

#[test]
fn ca_89_ac_drive_should_turn_the_way_it_is_told() {
    let commands = ["s1.2 q1.FWD", "s2.2 q1.REV", "q1.COM g.N"];
    let document = driven("power.drive.ac.iii", ["U", "V", "W"], &[], &commands);
    let cases: [(&[&str], Spin, &str); 4] = [
        (&[], Spin::Stopped, ""),
        (&["s1"], Spin::Right, "q1.0"),
        (&["s2"], Spin::Left, "q1.0"),
        (&["s1", "s2"], Spin::Stopped, ""),
    ];
    for (buttons, expected, active) in cases {
        let session = after(&document, buttons).unwrap();
        assert_eq!(motion(&session), spin(expected), "{buttons:?}");
        assert_eq!(parts(&session), active, "{buttons:?}");
    }
    // Trocar dois fios do motor também inverte.
    let swapped = driven("power.drive.ac.iii", ["V", "U", "W"], &[], &commands);
    assert_eq!(motion(&after(&swapped, &["s1"]).unwrap()), spin(Spin::Left));
    // O outro sentido pode ficar sem fio. A entrada monofásica dá as mesmas três fases.
    let single = mains(
        "source.ac.lnpe",
        &[("q1", "power.drive.ac.ii", ""), ("m1", "motor.ac.3ph", ""), ("s1", PUSH, "")],
        &[
            "g.L q1.L s1.1",
            "g.N q1.N q1.COM",
            "s1.2 q1.FWD",
            "q1.U m1.U1",
            "q1.V m1.V1",
            "q1.W m1.W1",
            "g.PE m1.PE",
        ],
    );
    assert_eq!(motion(&after(&single, &["s1"]).unwrap()), spin(Spin::Right));
}

#[test]
fn ca_89_a_drive_output_tied_to_the_mains_should_halt() {
    let commands = ["s1.2 q1.FWD", "q1.COM g.N", "s2.2 q1.U"];
    let document = driven("power.drive.ac.iii", ["U", "V", "W"], &[], &commands);
    assert_eq!(after(&document, &["s1", "s2"]).err(), Some(Halt::Short(ids("s2"))));
}

#[test]
fn ca_89_dc_drive_should_reverse_the_polarity() {
    for (kind, source, input) in [
        ("power.drive.dc.ii", "source.ac.ln", &["g.L q1.L s1.1 s2.1", "g.N q1.N q1.COM"][..]),
        (
            "power.drive.dc.iii",
            "source.ac.3ln",
            &["g.L1 q1.L1 s1.1 s2.1", "g.L2 q1.L2", "g.L3 q1.L3", "g.N q1.COM"],
        ),
    ] {
        let mut wires = input.to_vec();
        wires.extend(["s1.2 q1.FWD", "s2.2 q1.REV", "q1.A1 m1.A1", "q1.A2 m1.A2"]);
        let parts =
            [("q1", kind, ""), ("m1", "motor.dc.pm", ""), ("s1", PUSH, ""), ("s2", PUSH, "")];
        let document = mains(source, &parts, &wires);
        let turning = |buttons: &[&str]| motion(&after(&document, buttons).unwrap()).spin;
        assert_eq!(turning(&[]), Spin::Stopped, "{kind}");
        assert_eq!(turning(&["s1"]), Spin::Right, "{kind}");
        assert_eq!(turning(&["s2"]), Spin::Left, "{kind}");
        assert_eq!(turning(&["s1", "s2"]), Spin::Stopped, "{kind}");
    }
}

/// Um variador que desliga o próprio comando não estabiliza, e isso encerra em vez de travar.
#[test]
fn ca_89_a_drive_that_cuts_its_own_command_should_be_reported_as_oscillation() {
    let document = mains(
        "source.ac.ln",
        &[("q1", "power.drive.dc.ii", ""), ("k1", COIL, ""), ("c1", NC, "k1")],
        &["g.L q1.L c1.1", "g.N q1.N q1.COM", "c1.2 q1.FWD", "q1.A1 k1.A1", "q1.A2 k1.A2"],
    );
    assert!(matches!(start_halt(&document), Some(Halt::Oscillation(_))));
}

/// Lâmpadas `h1` e `h2`, botões `s1` e `s2` e diodos, em corrente contínua.
fn with_diodes(diodes: &[&str], wires: &[&str]) -> CheckedDocument {
    let mut parts = vec![SOURCE, ("s1", PUSH, ""), ("s2", PUSH, "")];
    parts.extend([("h1", LAMP, ""), ("h2", LAMP, "")]);
    parts.extend(diodes.iter().map(|id| (*id, "power.diode", "")));
    let mut all = vec!["v.+ s1.1 s2.1"];
    all.extend_from_slice(wires);
    schematic(&parts, &all)
}

#[test]
fn ca_90_diode_should_conduct_only_from_the_anode_to_the_cathode() {
    // Um diodo a favor e outro contra, cada um antes da sua lâmpada, e depois no negativo delas.
    for wires in [
        ["s1.2 d1.A d2.K", "s2.2 s1.2", "d1.K h1.X1", "d2.A h2.X1", "h1.X2 h2.X2 v.-"],
        ["s1.2 h1.X1 h2.X1", "s2.2 s1.2", "h1.X2 d1.A", "h2.X2 d2.K", "d1.K d2.A v.-"],
    ] {
        let document = with_diodes(&["d1", "d2"], &wires);
        assert_eq!(parts(&after(&document, &[]).unwrap()), "", "{wires:?}");
        assert_eq!(parts(&after(&document, &["s1"]).unwrap()), "h1.0", "{wires:?}");
    }
}

#[test]
fn ca_90_diodes_should_keep_two_commands_apart() {
    // S1 acende as duas lâmpadas, e S2, só H2: o diodo não deixa a corrente voltar.
    let document = with_diodes(&["d1"], &["s1.2 h1.X1 d1.A", "d1.K s2.2 h2.X1", "h1.X2 h2.X2 v.-"]);
    assert_eq!(parts(&after(&document, &["s1"]).unwrap()), "h1.0 h2.0");
    assert_eq!(parts(&after(&document, &["s2"]).unwrap()), "h2.0");
    assert_eq!(parts(&after(&document, &["s1", "s2"]).unwrap()), "h1.0 h2.0");
}

#[test]
fn ca_90_a_diode_across_a_coil_should_be_harmless_and_the_other_way_around_a_short() {
    let build = |ends: [&str; 2]| {
        let (up, down) =
            (format!("s1.2 h1.X1 h2.X1 {}", ends[0]), format!("h1.X2 h2.X2 {} v.-", ends[1]));
        with_diodes(&["d1"], &[&up, &down, "s2.2 s1.2"])
    };
    let flyback = build(["d1.K", "d1.A"]);
    assert_eq!(parts(&after(&flyback, &["s1"]).unwrap()), "h1.0 h2.0");
    let reversed = build(["d1.A", "d1.K"]);
    let found = after(&reversed, &["s1"]).err();
    // S2 está em paralelo com S1, mas aberto.
    assert_eq!(found, Some(Halt::Short(ids("d1 s1"))));
}

#[test]
fn ca_90_loads_in_series_through_a_diode_should_halt_only_when_it_conducts() {
    let build = |ends: [&str; 2]| {
        let (one, other) = (format!("h1.X2 {}", ends[0]), format!("{} h2.X1", ends[1]));
        with_diodes(&["d1"], &["s1.2 s2.2 h1.X1", &one, &other, "h2.X2 v.-"])
    };
    assert_eq!(after(&build(["d1.A", "d1.K"]), &["s1"]).err(), Some(Halt::Series(ids("h1 h2"))));
    assert_eq!(parts(&after(&build(["d1.K", "d1.A"]), &["s1"]).unwrap()), "");
}

#[test]
fn ca_90_two_supplies_should_share_a_load_through_diodes() {
    let document = mains(
        "source.ac.ln",
        &[
            ("t1", "supply.psu.1ph", ""),
            ("t2", "supply.psu.1ph", ""),
            ("s1", PUSH, ""),
            ("s2", PUSH, ""),
            ("d1", "power.diode", ""),
            ("d2", "power.diode", ""),
            ("d3", "power.diode", ""),
            ("d4", "power.diode", ""),
            ("h1", LAMP, ""),
        ],
        &[
            "g.L s1.1 s2.1",
            "s1.2 t1.L",
            "s2.2 t2.L",
            "g.N t1.N t2.N",
            "t1.+ d1.A",
            "t2.+ d2.A",
            "d1.K d2.K h1.X1",
            "h1.X2 d3.A d4.A",
            "d3.K t1.-",
            "d4.K t2.-",
        ],
    );
    for (buttons, active) in [
        (&["s1"][..], "h1.0 t1.0"),
        (&["s2"], "h1.0 t2.0"),
        (&["s1", "s2"], "h1.0 t1.0 t2.0"),
        (&[], ""),
    ] {
        assert_eq!(parts(&after(&document, buttons).unwrap()), active, "{buttons:?}");
    }
}

#[test]
fn ca_90_a_diode_without_direct_current_should_warn_and_a_solenoid_should_be_a_load() {
    let document = mains(
        "source.ac.ln",
        &[("d1", "power.diode", ""), ("h1", LAMP, ""), ("y1", "coil.solenoid", "")],
        &["g.L d1.A y1.A1", "d1.K h1.X1", "h1.X2 y1.A2 g.N"],
    );
    let warnings = compile(&document).unwrap().warnings().to_vec();
    assert_eq!(warnings, vec![Warning::DiodeWithoutDirect(cid("d1"))]);
    assert_eq!(started(&document), "y1");
}

#[test]
fn ca_93_impulse_relay_should_change_its_contacts_once_per_pulse() {
    let document = schematic(
        &[SOURCE, ("s1", PUSH, ""), ("k1", "coil.impulse", ""), ("c1", NO, "k1"), ("h1", LAMP, "")],
        &["v.+ s1.1 c1.1", "s1.2 k1.A1", "c1.2 h1.X1", "v.- k1.A2 h1.X2"],
    );
    assert_eq!(run(&document, &[]), active(""));
    assert_eq!(run(&document, &["s1"]), active("h1 k1"));
    assert_eq!(run(&document, &["s1", ""]), active("h1"));
    assert_eq!(run(&document, &["s1", "s1"]), active("h1 k1"));
    assert_eq!(run(&document, &["s1", "", "s1"]), active("k1"));
    assert_eq!(run(&document, &["s1", "", "s1", ""]), active(""));
}

#[test]
fn ca_93_complete_relay_should_close_its_own_contact() {
    let document = schematic(
        &[SOURCE, ("s1", PUSH, ""), ("k1", "relay.complete", ""), ("h1", LAMP, "")],
        &["v.+ s1.1 k1.13", "s1.2 k1.A1", "k1.14 h1.X1", "v.- k1.A2 h1.X2"],
    );
    assert_eq!(run(&document, &[]), active(""));
    assert_eq!(run(&document, &["s1"]), active("h1 k1"));
    assert_eq!(run(&document, &["s1", ""]), active(""));
}

#[test]
fn ca_93_three_position_selector_should_close_only_the_chosen_side() {
    let circuit = schematic(
        &[SOURCE, ("s1", "switch.selector.3", ""), ("h1", LAMP, ""), ("h2", LAMP, "")],
        &["v.+ s1.13 s1.23", "s1.14 h1.X1", "s1.24 h2.X1", "h1.X2 h2.X2 v.-"],
    );
    let click = [press("s1", Origin::Pointer), release("s1", Origin::Pointer)];
    let turn = |project: &mut Project<fn() -> Uuid>| {
        for action in &click {
            project.perform(action).unwrap();
        }
        lit(project)
    };
    let second = Action::Trip(cid("s1"));
    let mut project = perform(&circuit, &[]);
    assert_eq!(lit(&project), "");
    assert_eq!(turn(&mut project), "h1");
    // De `I` direto para `II`, e o mesmo gesto volta a `0`.
    project.perform(&second).unwrap();
    assert_eq!(lit(&project), "h2");
    project.perform(&second).unwrap();
    assert_eq!(lit(&project), "");
    // De `II`, o clique também volta a `0`.
    project.perform(&second).unwrap();
    assert_eq!(turn(&mut project), "");
    assert_eq!(turn(&mut project), "h1");
}

/// Um motor no secundário do transformador `t1`, com as fases nos terminais dados.
fn behind_transformer(primary: [&str; 3], secondary: [&str; 3]) -> CheckedDocument {
    let wires = [
        format!("g.{} t1.1", primary[0]),
        format!("g.{} t1.2", primary[1]),
        format!("g.{} t1.3", primary[2]),
        format!("t1.{} m1.U1", secondary[0]),
        format!("t1.{} m1.V1", secondary[1]),
        format!("t1.{} m1.W1", secondary[2]),
        "g.PE m1.PE".to_owned(),
    ];
    let wires: Vec<&str> = wires.iter().map(String::as_str).collect();
    let parts = [("t1", "supply.transformer.iii", ""), ("m1", "motor.ac.3ph", "")];
    mains("source.ac.3lpe", &parts, &wires)
}

#[test]
fn ca_93_three_phase_transformer_should_keep_the_order_of_the_phases() {
    let straight = ["L1", "L2", "L3"];
    let swapped = ["L2", "L1", "L3"];
    for (primary, secondary, expected) in [
        (straight, ["4", "5", "6"], Spin::Right),
        (straight, ["5", "4", "6"], Spin::Left),
        (swapped, ["4", "5", "6"], Spin::Left),
        (swapped, ["5", "4", "6"], Spin::Right),
    ] {
        let document = behind_transformer(primary, secondary);
        assert_eq!(motor_started(&document), spin(expected), "{primary:?} {secondary:?}");
    }
}

#[test]
fn ca_93_new_supplies_stops_and_loads_should_behave_like_their_families() {
    // A alimentação + − alimenta como a fonte CC, e a parada de emergência abre enquanto acionada.
    let document = schematic(
        &[
            ("v", "source.dc.pair", ""),
            ("s0", "button.emergency.nc", ""),
            ("h1", "lamp.indicator", ""),
            ("h2", "lamp.flashing", ""),
            ("h3", "signal.bell", ""),
            ("h4", "signal.horn", ""),
        ],
        &["v.+ s0.1", "s0.2 h1.X1 h2.X1 h3.X1 h4.X1", "v.- h1.X2 h2.X2 h3.X2 h4.X2"],
    );
    assert_eq!(run(&document, &[]), active("h1 h2 h3 h4"));
    assert_eq!(run(&document, &["s0"]), active(""));
    // A barreira em um componente alimenta o emissor e fecha o contato do receptor.
    let barrier = schematic(
        &[SOURCE, ("b1", "detector.photo.barrier.no", ""), ("h1", LAMP, "")],
        &["v.+ b1.BN b1.1", "b1.2 h1.X1", "v.- b1.BU h1.X2"],
    );
    assert_eq!(run(&barrier, &[]), active(""));
    assert_eq!(run(&barrier, &["b1"]), active("h1"));
}

#[test]
fn ca_93_earth_should_be_the_protective_conductor_and_blocks_should_rectify() {
    let earthed = mains(
        "source.ac.ln",
        &[("g2", "source.ac.earth", ""), ("h1", LAMP, "")],
        &["g.L h1.X1", "h1.X2 g2.PE"],
    );
    assert_eq!(started(&earthed), "");
    let warnings = compile(&earthed).unwrap().warnings().to_vec();
    assert_eq!(warnings, vec![Warning::EarthLoad(cid("h1"))]);
    let rectified = mains(
        "source.ac.3lpe",
        &[("t1", "power.rectifier.3x2", ""), ("h1", LAMP, "")],
        &["g.L1 t1.L1", "g.L2 t1.L2", "g.L3 t1.L3", "t1.+ h1.X1", "h1.X2 t1.-"],
    );
    assert_eq!(started(&rectified), "h1 t1");
}

#[test]
fn ca_93_emergency_stop_should_stay_pressed_until_clicked_again() {
    let circuit = schematic(
        &[SOURCE, ("s0", "button.emergency.nc", ""), ("h1", LAMP, "")],
        &["v.+ s0.1", "s0.2 h1.X1", "h1.X2 v.-"],
    );
    let click = [press("s0", Origin::Pointer), release("s0", Origin::Pointer)];
    let mut project = perform(&circuit, &[]);
    for expected in ["", "h1"] {
        for action in &click {
            project.perform(action).unwrap();
        }
        assert_eq!(lit(&project), expected);
        // Perder o foco não destrava.
        project.perform(&Action::ReleaseUnlocked).unwrap();
        assert_eq!(lit(&project), expected);
    }
}
