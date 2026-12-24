//! Posição e traçado automáticos, e edições em lote.

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

mod common;

use argio_app::editor::{Anchor, Batch, Edit, EditError, Editor, Selection};
use argio_catalog::{CheckedDocument, check, terminals};
use argio_domain::{Component, ComponentId, Document, Endpoint, MAX_COORDINATE, Point, Rotation};
use argio_storage::read;
use common::{Nets, assert_readable, groups, line, nets};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

const SEAL: &str = include_str!("../../../docs/exemplos/selo.aio");

const NO: &str = "contact.aux.no";
const NC: &str = "contact.aux.nc";
const PUSH: &str = "button.momentary.no";
const STOP: &str = "button.momentary.nc";
const COIL: &str = "coil.relay";
const LAMP: &str = "lamp.pilot";
const SOURCE: Part<'_> = ("G1", "source.dc2");

type Part<'a> = (&'a str, &'a str);
type Open = Editor<fn() -> Uuid>;

const REVERSING: ([Part<'_>; 14], [&str; 9]) = (
    [
        SOURCE,
        ("S0", STOP),
        ("S1", PUSH),
        ("S2", PUSH),
        ("K1", COIL),
        ("K2", COIL),
        ("K1.1", NO),
        ("K1.2", NC),
        ("K1.3", NO),
        ("K2.1", NO),
        ("K2.2", NC),
        ("K2.3", NO),
        ("H1", LAMP),
        ("H2", LAMP),
    ],
    [
        "G1.+ S0.1 K1.3.1 K2.3.1",
        "S0.2 S1.1 K1.1.1 S2.1 K2.1.1",
        "S1.2 K1.1.2 K2.2.1",
        "S2.2 K2.1.2 K1.2.1",
        "K2.2.2 K1.A1",
        "K1.2.2 K2.A1",
        "K1.3.2 H1.X1",
        "K2.3.2 H2.X1",
        "G1.- K1.A2 K2.A2 H1.X2 H2.X2",
    ],
);

fn empty() -> Open {
    Editor::new(check(Document::new([], [], []).unwrap()).unwrap(), Uuid::new_v4)
}

fn seal() -> Open {
    Editor::new(check(read(SEAL.as_bytes()).unwrap()).unwrap(), Uuid::new_v4)
}

fn id_of(document: &Document, label: &str) -> ComponentId {
    let mut found = document.components().iter().filter(|(_, c)| c.label.as_str() == label);
    found.next().unwrap().0.clone()
}

fn end(document: &Document, text: &str) -> Endpoint {
    let (label, terminal) = text.rsplit_once('.').unwrap();
    Endpoint::Terminal(id_of(document, label), terminal.try_into().unwrap())
}

/// Insere, liga e organiza, como faz quem não conhece posições.
fn add<F: FnMut() -> Uuid>(
    batch: &mut Batch<'_, F>,
    parts: &[Part<'_>],
    nets: &[impl AsRef<str>],
) -> Result<(), EditError> {
    let mut new = Selection::default();
    for (label, kind) in parts {
        let (kind, label) = ((*kind).into(), (*label).try_into().unwrap());
        let (at, rotation) = (Point::new(0, 0).unwrap(), Rotation::R0);
        new.components.extend(batch.edit(&Edit::Insert { kind, label, at, rotation })?.components);
    }
    for net in nets {
        let ends: Vec<_> = net.as_ref().split(' ').collect();
        for pair in ends.windows(2) {
            let document = batch.document().document();
            let [from, to] = [pair[0], pair[1]].map(|text| Anchor::Existing(end(document, text)));
            new.wires.extend(batch.edit(&Edit::Connect { from, to, points: vec![] })?.wires);
        }
    }
    batch.edit(&Edit::Arrange(new)).map(drop)
}

fn build(parts: &[Part<'_>], nets: &[impl AsRef<str>]) -> Open {
    let mut editor = empty();
    editor.batch(|batch| add(batch, parts, nets)).unwrap();
    editor
}

fn expected(nets: &[impl AsRef<str>]) -> Nets {
    nets.iter().map(|net| net.as_ref().split(' ').map(str::to_owned).collect()).collect()
}

/// Posição de cada componente, por rótulo.
fn positions(document: &Document) -> BTreeMap<String, (i32, i32, u16)> {
    let at = |c: &Component| (c.at.x(), c.at.y(), c.rotation.degrees());
    document.components().values().map(|c| (c.label.as_str().to_owned(), at(c))).collect()
}

#[test]
fn ca_34_circuit_without_positions_should_become_a_readable_drawing() {
    let (parts, connections) = REVERSING;
    let editor = build(&parts, &connections);
    let document = editor.document().document();
    assert_eq!(nets(document), expected(&connections));
    assert_readable(document);
    let at = positions(document);
    let row = |label: &str| at[label].1;
    assert!(row("S0") < row("S1") && row("S1") < row("K2.2") && row("K2.2") < row("K1"));
    for load in ["K2", "H1", "H2"] {
        assert_eq!(row(load), row("K1"), "as cargas ficam na mesma linha");
    }
    assert_eq!(at["S1"].0, at["K1"].0, "o ramo desce em uma coluna");
}

#[test]
fn same_request_should_give_the_same_drawing() {
    let (parts, connections) = REVERSING;
    let drawing = |editor: &Open| {
        let document = editor.document().document();
        let lines: BTreeSet<_> = document.wires().values().map(|w| line(document, w)).collect();
        (positions(document), lines)
    };
    let first = drawing(&build(&parts, &connections));
    for _ in 0..20 {
        assert_eq!(drawing(&build(&parts, &connections)), first);
    }
    let mut reversed = parts;
    reversed.reverse();
    assert_eq!(drawing(&build(&reversed, &connections)), first);
}

#[test]
fn ca_34_new_component_should_stay_close_without_moving_the_others() {
    let mut editor = seal();
    let before = editor.document().document().clone();
    editor.batch(|batch| add(batch, &[("S2", PUSH)], &["S2.1 S1.1", "S2.2 S1.2"])).unwrap();
    let document = editor.document().document();
    for (id, component) in before.components() {
        assert_eq!(&document.components()[id], component);
    }
    let (s1, s2) = (positions(document)["S1"], positions(document)["S2"]);
    assert!((s1.0 - s2.0).abs() + (s1.1 - s2.1).abs() <= 30, "{s1:?} e {s2:?}");
    let group = groups(document);
    for terminal in ["1", "2"] {
        let of = |label: &str| group[&end(document, &format!("{label}.{terminal}"))];
        assert_eq!(of("S1"), of("S2"));
    }
    editor.undo().unwrap();
    assert_eq!(editor.document().document(), &before, "o lote é uma única etapa");
    assert!(!editor.can_undo());
}

#[test]
fn arranging_everything_should_keep_the_connections() {
    let mut editor = seal();
    let before = nets(editor.document().document());
    let components = editor.document().document().components().keys().cloned().collect();
    editor.edit(&Edit::Arrange(Selection { components, ..Selection::default() })).unwrap();
    let document = editor.document().document();
    assert_eq!(nets(document), before);
    assert_readable(document);
}

#[test]
fn disconnecting_should_keep_the_rest_of_the_net() {
    let connections = ["G1.+ S1.1 S2.1 H1.X1", "S1.2 S2.2 H1.X2", "G1.- H1.X2"];
    let mut editor = build(&[SOURCE, ("S1", PUSH), ("S2", PUSH), ("H1", LAMP)], &connections);
    let Endpoint::Terminal(id, terminal) = end(editor.document().document(), "S1.1") else {
        unreachable!()
    };
    editor.edit(&Edit::Disconnect(id.clone(), terminal)).unwrap();
    let document = editor.document().document();
    let wanted = ["G1.+ S2.1 H1.X1", "G1.- S1.2 S2.2 H1.X2"];
    assert_eq!(nets(document), expected(&wanted));
    assert_readable(document);
    let unknown = Edit::Disconnect(id, "9".try_into().unwrap());
    assert!(editor.edit(&unknown).is_err());
}

#[test]
fn component_should_not_be_placed_over_the_drawing() {
    let (parts, connections) = REVERSING;
    let mut editor = build(&parts, &connections);
    for number in 3..30 {
        let label = format!("S{number}");
        let near = [format!("S1.1 {label}.1"), format!("S1.2 {label}.2")];
        editor.batch(|batch| add(batch, &[(&label, PUSH)], &near)).unwrap();
        assert_readable(editor.document().document());
    }
}

#[test]
fn loose_end_left_by_the_user_should_stay_where_it_is() {
    let mut editor = build(&[("S1", PUSH)], &[""; 0]);
    let at = Point::new(30, 9).unwrap();
    let from = Anchor::Existing(end(editor.document().document(), "S1.2"));
    editor.edit(&Edit::Connect { from, to: Anchor::At(at), points: vec![] }).unwrap();
    let s1 = id_of(editor.document().document(), "S1");
    editor
        .edit(&Edit::Arrange(Selection { components: [s1].into(), ..Selection::default() }))
        .unwrap();
    let document = editor.document().document();
    assert_eq!((document.junctions().len(), document.wires().len()), (1, 1));
    assert_eq!(document.junctions().values().next().unwrap().at, at);
    assert_readable(document);
}

#[test]
fn unwired_components_should_not_overlap() {
    let labels: Vec<_> = (1..=20).map(|n| format!("S{n}")).collect();
    let parts: Vec<_> = labels.iter().map(|label| (label.as_str(), PUSH)).collect();
    let mut editor = build(&parts, &[""; 0]);
    editor.batch(|batch| add(batch, &[("H1", LAMP), SOURCE], &[""; 0])).unwrap();
    assert_eq!(editor.document().document().components().len(), 22);
    assert_readable(editor.document().document());
}

#[test]
fn drawing_at_the_edge_should_still_connect() {
    let mut editor = empty();
    let insert = |label: &str, x, y| Edit::Insert {
        kind: PUSH.into(),
        label: label.try_into().unwrap(),
        at: Point::new(x, y).unwrap(),
        rotation: Rotation::R0,
    };
    editor.edit(&insert("S1", MAX_COORDINATE - 3, MAX_COORDINATE - 3)).unwrap();
    editor.edit(&insert("S2", 3 - MAX_COORDINATE, 3 - MAX_COORDINATE)).unwrap();
    let connections = ["S1.2 S2.1", "S1.1 S3.1"];
    let result = editor.batch(|batch| add(batch, &[("S3", PUSH)], &connections));
    assert_eq!(result, Ok(()));
    assert_eq!(nets(editor.document().document()), expected(&connections));
    for wire in editor.document().document().wires().values() {
        let line = line(editor.document().document(), wire);
        assert!(line.windows(2).all(|pair| pair[0].0 == pair[1].0 || pair[0].1 == pair[1].1));
    }
    // Um terminal fora da área não tem por onde ser ligado.
    let before = editor.document().clone();
    editor.edit(&insert("S4", 0, MAX_COORDINATE)).unwrap();
    let from = Anchor::Existing(end(editor.document().document(), "S4.2"));
    let to = Anchor::Existing(end(&before.document().clone(), "S1.1"));
    let refused = editor.edit(&Edit::Connect { from, to, points: vec![] });
    assert!(matches!(refused, Err(EditError::NoRoute(..))), "{refused:?}");
    editor.undo().unwrap();
    assert_eq!(editor.document(), &before);
}

#[test]
fn failed_batch_should_change_nothing() {
    let mut editor = seal();
    let before = editor.document().clone();
    let revision = editor.revision();
    let result = editor.batch(|batch| {
        add(batch, &[("S7", PUSH)], &["S7.1 S1.1"])?;
        assert_eq!(batch.document().document().components().len(), 8);
        add(batch, &[("S7", PUSH)], &[""; 0])
    });
    assert!(matches!(result, Err(EditError::LabelInUse(_))));
    assert_eq!(editor.document(), &before);
    assert_eq!((editor.revision(), editor.can_undo()), (revision, false));
    let nothing = editor.batch(|_| Ok::<_, EditError>(()));
    assert_eq!((nothing, editor.can_undo()), (Ok(()), false));
}

/// Circuitos ao acaso, com semente fixa: as ligações pedidas são as do desenho.
#[test]
fn any_circuit_should_be_drawn_with_its_own_connections() {
    drawn_with_its_own_connections(&[PUSH, STOP, COIL, LAMP, NO, NC], 14);
}

/// Dispositivos multipolares, contatos comutados, detectores de três fios e bornes.
#[test]
fn ca_57_components_with_many_terminals_should_be_drawn_readably() {
    // Cada um tem muitos terminais, então o desenho enche com menos componentes.
    drawn_with_its_own_connections(
        &[
            "protection.mcb.iii",
            "protection.fuse.in",
            "contactor.ii",
            "button.momentary.co",
            "contact.aux.no_nc",
            "detector.inductive.npn.no",
            "detector.photo.pnp.nc",
            "terminal_block.round.4",
            "switch.manual.iiii",
            LAMP,
            COIL,
            PUSH,
        ],
        5,
    );
}

#[test]
fn ca_60_arranging_and_turning_should_keep_independent_channels() {
    let (a, b) = ("G1.+ X1.A1", "G1.- X1.A2 H1.X2");
    let connections = [a, b, "X1.B1 H1.X1", "X1.B2 H2.X2", "G1.+ H2.X1"];
    let mut editor =
        build(&[SOURCE, ("X1", "connector.out.2"), ("H1", LAMP), ("H2", LAMP)], &connections);
    let x1 = id_of(editor.document().document(), "X1");
    editor.edit(&Edit::Rotate([x1].into())).unwrap();
    let document = editor.document().document();
    assert_eq!(nets(document), expected(&["G1.+ X1.A1 H2.X1", b, connections[2], connections[3]]));
    assert_readable(document);
    assert_eq!(positions(document)["X1"].2, 90);
}

fn drawn_with_its_own_connections(kinds: &[&str], most: usize) {
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    let mut below = |limit: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % u64::try_from(limit).unwrap()).unwrap()
    };
    for round in 0..60 {
        let count = 2 + below(most);
        let labels: Vec<_> = (0..count).map(|n| format!("X{n}")).collect();
        let mut parts: Vec<Part<'_>> = vec![SOURCE];
        parts.extend(labels.iter().map(|label| (label.as_str(), kinds[below(kinds.len())])));
        let mut nodes: Vec<Vec<String>> = vec![vec![]; 2 + below(count)];
        nodes[0].push("G1.+".to_owned());
        nodes[1].push("G1.-".to_owned());
        for (label, kind) in &parts[1..] {
            let names: CheckedDocument =
                build(&[(label, kind)], &[""; 0]).document().as_ref().clone();
            let component = names.document().components().values().next().unwrap();
            for (terminal, _) in terminals(component) {
                let node = below(nodes.len());
                nodes[node].push(format!("{label}.{terminal}"));
            }
        }
        let wanted: Vec<_> =
            nodes.iter().filter(|net| net.len() > 1).map(|net| net.join(" ")).collect();
        let half = wanted.len() / 2;
        let mut editor = build(&parts, &wanted[..half]);
        assert_eq!(nets(editor.document().document()), expected(&wanted[..half]), "{round}");
        assert_readable(editor.document().document());
        editor.batch(|batch| add(batch, &[], &wanted[half..])).unwrap();
        assert_eq!(nets(editor.document().document()), expected(&wanted), "{round}");
        assert_readable(editor.document().document());
    }
}

/// Alimentação de corrente alternada, tomada e limitador de sobretensão: componentes de mais de
/// dois terminais, ou de um só, que a organização deixa com os soltos e liga pelo roteador.
#[test]
fn ca_64_alternating_sources_should_be_drawn_readably() {
    let cases: [(&str, &[&str]); 3] = [
        ("source.ac.3lnpe", &["G1.L1 S1.1 Q1.1", "S1.2 H1.X1", "H1.X2 G1.N Q1.N", "G1.PE Q1.PE"]),
        ("source.ac.ln", &["G1.L S1.1", "S1.2 H1.X1", "H1.X2 G1.N"]),
        ("source.ac.l", &["G1.L S1.1", "S1.2 H1.X1"]),
    ];
    for (source, nets) in cases {
        let mut parts = vec![("G1", source), ("S1", PUSH), ("H1", LAMP)];
        if source == "source.ac.3lnpe" {
            parts.push(("Q1", "protection.spd.in"));
        }
        let wanted: Vec<_> = nets.iter().map(|net| (*net).to_owned()).collect();
        let editor = build(&parts, &wanted);
        assert_eq!(nets_of(&editor), expected(&wanted), "{source}");
        assert_readable(editor.document().document());
    }
    let socket = ["G1.L X1.L", "G1.N X1.N", "G1.PE X1.PE"];
    let editor = build(&[("G1", "source.ac.lnpe"), ("X1", "supply.socket")], &socket);
    assert_eq!(nets_of(&editor), expected(&socket));
    assert_readable(editor.document().document());
}

/// Motores com a alimentação trifásica, direto e pela estrela-triângulo: cada um tem até sete
/// terminais, e a organização precisa ligá-los sem fio sobre componente.
#[test]
fn ca_67_motors_should_be_drawn_readably() {
    let direct = [
        "G1.L1 M1.U1 M2.U1",
        "G1.L2 M1.V1 M2.V1",
        "G1.L3 M1.W1 M2.W1",
        "G1.PE M1.PE M2.PE",
        "M2.U2 M2.V2 M2.W2",
    ];
    let parts =
        [("G1", "source.ac.3lpe"), ("M1", "motor.ac.3ph"), ("M2", "motor.ac.3ph.star_delta")];
    let wanted: Vec<_> = direct.iter().map(|net| (*net).to_owned()).collect();
    let editor = build(&parts, &wanted);
    assert_eq!(nets_of(&editor), expected(&wanted));
    assert_readable(editor.document().document());
    let single = ["G1.L M1.U1", "G1.N M1.U2", "G1.PE M1.PE"];
    let editor = build(&[("G1", "source.ac.lnpe"), ("M1", "motor.ac.1ph")], &single);
    assert_eq!(nets_of(&editor), expected(&single));
    assert_readable(editor.document().document());
}

/// Transformador, autotransformador e banco de resistores: componentes de quatro a sete
/// terminais, ligados pelo roteador.
#[test]
fn ca_69_transformers_and_resistor_banks_should_be_drawn_readably() {
    let wired = [
        "G1.L1 T1.A1 R1.U1 A1.L1",
        "G1.L2 T1.A2 R1.V1 A1.L2",
        "G1.L3 R1.W1 A1.L3",
        "T1.B1 H1.X1",
        "T1.B2 H1.X2",
        "R1.U2 R1.V2 R1.W2",
        "A1.T1 M1.U1",
        "A1.T2 M1.V1",
        "A1.T3 M1.W1",
        "G1.PE M1.PE",
    ];
    let parts = [
        ("G1", "source.ac.3lpe"),
        ("T1", "supply.transformer"),
        ("H1", LAMP),
        ("R1", "power.resistor.iii"),
        ("A1", "power.autotransformer.iii"),
        ("M1", "motor.ac.3ph"),
    ];
    let wanted: Vec<_> = wired.iter().map(|net| (*net).to_owned()).collect();
    let editor = build(&parts, &wanted);
    assert_eq!(nets_of(&editor), expected(&wanted));
    assert_readable(editor.document().document());
}

/// Motores de corrente contínua e freio, com o campo embaixo.
#[test]
fn ca_71_dc_motors_and_brake_should_be_drawn_readably() {
    let wired = ["V1.+ S1.1", "S1.2 M1.A1 M2.A1 Y1.B1 M2.F1", "V1.- M1.A2 M2.A2 Y1.B2 M2.F2"];
    let parts = [
        ("V1", "source.dc2"),
        ("S1", PUSH),
        ("M1", "motor.dc.pm"),
        ("M2", "motor.dc.separate"),
        ("Y1", "motor.brake"),
    ];
    let wanted: Vec<_> = wired.iter().map(|net| (*net).to_owned()).collect();
    let editor = build(&parts, &wanted);
    assert_eq!(nets_of(&editor), expected(&wanted));
    assert_readable(editor.document().document());
}

/// Fonte, partida eletrônica, variador, diodo e eletroválvula: a entrada em cima, a saída embaixo e
/// o comando ao lado.
#[test]
fn ca_88_ca_89_ca_90_converters_should_be_drawn_readably() {
    let wired = [
        "G1.L1 T1.L Q1.L1 T2.L1 S1.1",
        "G1.L2 Q1.L2 T2.L2",
        "G1.L3 Q1.L3 T2.L3",
        "G1.N T1.N Q1.A2 T2.COM",
        "S1.2 Q1.A1 T2.FWD",
        "Q1.T1 M1.U1",
        "Q1.T2 M1.V1",
        "Q1.T3 M1.W1",
        "T2.U M2.U1",
        "T2.V M2.V1",
        "T2.W M2.W1",
        "G1.PE M1.PE M2.PE",
        "T1.+ Y1.A1 V1.K",
        "T1.- Y1.A2 V1.A",
    ];
    let parts = [
        ("G1", "source.ac.3lnpe"),
        ("T1", "supply.psu.1ph"),
        ("Q1", "power.soft_starter"),
        ("T2", "power.drive.ac.iii"),
        ("S1", PUSH),
        ("M1", "motor.ac.3ph"),
        ("M2", "motor.ac.3ph"),
        ("Y1", "coil.solenoid"),
        ("V1", "power.diode"),
    ];
    let wanted: Vec<_> = wired.iter().map(|net| (*net).to_owned()).collect();
    let editor = build(&parts, &wanted);
    assert_eq!(nets_of(&editor), expected(&wanted));
    assert_readable(editor.document().document());
}

/// Motores de duas velocidades, Dahlander, rotor bobinado e trifásico como monofásico: de quatro a
/// sete terminais, com o PE ao lado.
#[test]
fn ca_73_multi_speed_motors_should_be_drawn_readably() {
    let wired = [
        "G1.L1 M1.1U M2.2U M3.U1 M4.U1 M4.W1",
        "G1.L2 M1.1V M2.2V M3.V1 M4.V1",
        "G1.L3 M1.1W M2.2W M3.W1",
        "M1.2U M1.2V M1.2W",
        "M2.1U M2.1V M2.1W",
        "M3.K M3.L M3.M",
        "G1.PE M1.PE M2.PE M3.PE M4.PE",
    ];
    let parts = [
        ("G1", "source.ac.3lpe"),
        ("M1", "motor.ac.two_speed"),
        ("M2", "motor.ac.dahlander"),
        ("M3", "motor.ac.wound_rotor"),
        ("M4", "motor.ac.3ph.as_1ph"),
    ];
    let wanted: Vec<_> = wired.iter().map(|net| (*net).to_owned()).collect();
    let editor = build(&parts, &wanted);
    assert_eq!(nets_of(&editor), expected(&wanted));
    assert_readable(editor.document().document());
}

/// Motores de passo: de quatro a seis terminais, as bobinas dos dois lados.
#[test]
fn ca_76_stepper_motors_should_be_drawn_readably() {
    let wired = ["V1.+ M1.A+ M1.B+ M2.AC M2.BC", "V1.- M1.A- M1.B- M2.A1 M2.A2 M2.B1 M2.B2"];
    let parts =
        [("V1", "source.dc2"), ("M1", "motor.stepper.bipolar"), ("M2", "motor.stepper.unipolar")];
    let wanted: Vec<_> = wired.iter().map(|net| (*net).to_owned()).collect();
    let editor = build(&parts, &wanted);
    assert_eq!(nets_of(&editor), expected(&wanted));
    assert_readable(editor.document().document());
}

fn nets_of(editor: &Open) -> Nets {
    nets(editor.document().document())
}
