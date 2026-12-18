//! Ações sobre o projeto aberto: simulação, acionamentos e bloqueio da edição.

#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

use argio_app::editor::{Edit, EditError, Selection};
use argio_app::files::{self, Expected, OpenError};
use argio_app::{Action, ActionError, Blocker, Halt, Origin, Project, Simulation};
use argio_catalog::{CheckedDocument, check};
use argio_domain::{ComponentId, Document};
use argio_storage::{read, write};
use std::collections::BTreeSet;
use uuid::Uuid;

const SEAL: &str = include_str!("../../../docs/exemplos/selo.aio");

fn seal() -> CheckedDocument {
    check(read(SEAL.as_bytes()).unwrap()).unwrap()
}

fn open(document: CheckedDocument) -> Project<fn() -> Uuid> {
    Project::new(document, Uuid::new_v4)
}

fn running() -> Project<fn() -> Uuid> {
    let mut project = open(seal());
    project.perform(&Action::Start).unwrap();
    project
}

fn cid(text: &str) -> ComponentId {
    text.try_into().unwrap()
}

fn set(text: &str) -> BTreeSet<ComponentId> {
    text.split_whitespace().map(cid).collect()
}

fn hold(text: &str) -> Action {
    Action::Hold { pressed: set(text), tripped: BTreeSet::new() }
}

fn active(project: &Project<fn() -> Uuid>) -> BTreeSet<ComponentId> {
    project.simulation().unwrap().active().cloned().collect()
}

fn closed(simulation: &Simulation) -> BTreeSet<ComponentId> {
    simulation.closed().map(|(id, _)| id.clone()).collect()
}

fn remove(id: &str) -> Edit {
    Edit::Remove(Selection { components: set(id), ..Selection::default() })
}

#[test]
fn closed_contacts_should_follow_the_coil_and_the_buttons() {
    let mut project = running();
    for (buttons, expected) in [
        ("", "s0"),
        ("s1", "k1-lamp k1-selo s0 s1"),
        ("", "k1-lamp k1-selo s0"),
        ("s0", ""),
        ("", "s0"),
    ] {
        project.perform(&hold(buttons)).unwrap();
        assert_eq!(closed(project.simulation().unwrap()), set(expected), "{buttons}");
    }
}

#[test]
fn editing_should_be_refused_until_the_simulation_stops() {
    let mut project = open(seal());
    let edit = Action::Edit(Edit::Rename { id: cid("k1"), label: "K9".try_into().unwrap() });
    project.perform(&edit).unwrap();
    project.perform(&Action::Undo).unwrap();
    project.perform(&Action::Start).unwrap();
    for action in [&edit, &Action::Undo, &Action::Redo, &Action::Start] {
        assert_eq!(project.perform(action), Err(ActionError::Running), "{action:?}");
    }
    assert_eq!(project.preview(&remove("k1")), Err(ActionError::Running));
    assert_eq!(project.batch(|_| Ok(())), Err(ActionError::Running));
    assert_eq!(**project.editor().document(), seal());
    project.perform(&Action::Stop).unwrap();
    project.perform(&Action::Redo).unwrap();
    assert_ne!(**project.editor().document(), seal());
}

#[test]
fn simulating_should_leave_the_document_and_the_history_alone() {
    let mut project = running();
    let revision = project.editor().revision();
    project.perform(&hold("s1")).unwrap();
    project.perform(&hold("")).unwrap();
    project.perform(&Action::Stop).unwrap();
    assert_eq!(project.editor().revision(), revision);
    assert!(!project.editor().can_undo());
    let bytes = |document: &Document| write(document).unwrap();
    assert_eq!(bytes(project.editor().document().document()), bytes(seal().document()));
}

#[test]
fn starting_again_should_begin_at_rest() {
    let mut project = running();
    project.perform(&Action::Press(cid("s1"), Origin::Keyboard)).unwrap();
    assert_eq!(active(&project), set("h1 k1"));
    project.perform(&Action::Stop).unwrap();
    assert!(project.simulation().is_none());
    project.perform(&Action::Start).unwrap();
    assert_eq!(active(&project), set(""));
    // A tecla da simulação anterior é solta só agora.
    project.perform(&Action::Release(cid("s1"), Origin::Keyboard)).unwrap();
    assert_eq!(active(&project), set(""));
}

#[test]
fn incomplete_schematic_should_not_start_and_stays_editable() {
    let mut project = open(seal());
    project.perform(&Action::Edit(remove("k1"))).unwrap();
    let error = project.perform(&Action::Start).unwrap_err();
    let ActionError::Blocked(blockers) = error else { panic!("{error:?}") };
    assert!(blockers.contains(&Blocker::UnlinkedContact(cid("k1-lamp"))));
    assert!(project.simulation().is_none());
    project.perform(&Action::Undo).unwrap();
    project.perform(&Action::Start).unwrap();
}

#[test]
fn schematic_that_is_unstable_at_rest_should_not_start() {
    let closed = SEAL.replace("contact.aux.no", "contact.aux.nc");
    assert_ne!(closed, SEAL);
    let mut project = open(check(read(closed.as_bytes()).unwrap()).unwrap());
    let error = project.perform(&Action::Start).unwrap_err();
    assert_eq!(error, ActionError::Halted(Halt::Oscillation(vec![cid("k1")])));
    assert!(project.simulation().is_none());
}

#[test]
fn only_buttons_of_a_running_simulation_should_be_pressed() {
    let mut project = open(seal());
    let press = |id: &str| Action::Press(cid(id), Origin::Pointer);
    let lock = |id: &str| Action::ToggleLock(cid(id));
    for action in [press("s1"), lock("s1"), hold("s1"), hold("")] {
        assert_eq!(project.perform(&action), Err(ActionError::NotRunning), "{action:?}");
    }
    project.perform(&Action::ReleaseUnlocked).unwrap();
    project.perform(&Action::Stop).unwrap();
    project.perform(&Action::Start).unwrap();
    for (action, id) in [(press("k1"), "k1"), (lock("nada"), "nada"), (hold("s1 h1"), "h1")] {
        assert_eq!(project.perform(&action), Err(ActionError::NotAButton(cid(id))));
        assert!(project.simulation().unwrap().pressed().is_empty(), "{action:?}");
    }
}

#[test]
fn holding_a_set_should_be_one_event() {
    let mut project = running();
    project.perform(&Action::Press(cid("s1"), Origin::Pointer)).unwrap();
    project.perform(&hold("s0 s1")).unwrap();
    project.perform(&hold("")).unwrap();
    assert_eq!(active(&project), set(""), "S0 e S1 devem ser soltos juntos");
    assert!(project.simulation().unwrap().locked().is_empty());
}

#[test]
fn refused_edit_should_report_the_reason() {
    let mut project = open(seal());
    let rename = Edit::Rename { id: cid("k1"), label: "H1".try_into().unwrap() };
    let refused = project.perform(&Action::Edit(rename));
    assert_eq!(refused, Err(ActionError::Edit(EditError::LabelInUse(cid("h1")))));
}

/// Pasta temporária apagada ao fim do teste.
struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("argio-app-{}", Uuid::new_v4()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

fn rename(label: &str) -> Action {
    Action::Edit(Edit::Rename { id: cid("k1"), label: label.try_into().unwrap() })
}

#[test]
fn changes_made_while_saving_should_stay_pending() {
    let folder = Folder::new();
    let path = folder.0.join("selo.aio");
    let mut project = open(seal());
    assert!(!project.has_unsaved_changes());
    project.perform(&rename("K2")).unwrap();
    assert!(project.has_unsaved_changes());
    let (saving, version) = (project.editor().document().clone(), project.version());
    project.perform(&rename("K3")).unwrap();
    let saved = files::save(&path, &saving, Expected::Anything).unwrap();
    project.record_save(version, path.clone(), &saved);
    assert!(project.has_unsaved_changes(), "K3 não está no arquivo");
    project.perform(&Action::Undo).unwrap();
    assert!(!project.has_unsaved_changes(), "desfazer volta ao que foi gravado");
    let (document, file) = files::open(&path).unwrap();
    assert_eq!((&document, Some(&file)), (&*saving, project.file()));
    let reopened: Project<fn() -> Uuid> = Project::from_file(document, file, Uuid::new_v4);
    assert!(!reopened.has_unsaved_changes());
}

#[test]
fn save_of_another_project_should_be_ignored() {
    let folder = Folder::new();
    let path = folder.0.join("selo.aio");
    let (first, mut second) = (open(seal()), open(seal()));
    assert_ne!(first.version(), second.version());
    second.perform(&rename("K2")).unwrap();
    let saved = files::save(&path, &seal(), Expected::Anything).unwrap();
    second.record_save(first.version(), path, &saved);
    assert!(second.has_unsaved_changes());
    assert_eq!(second.file(), None);
}

#[test]
fn file_refused_by_the_catalog_should_not_open() {
    let folder = Folder::new();
    let path = folder.0.join("selo.aio");
    std::fs::write(&path, SEAL.replacen("coil.relay", "coil.unknown", 1)).unwrap();
    let error = files::open(&path).unwrap_err();
    assert!(matches!(error, OpenError::Catalog(_)), "{error}");
    assert!(matches!(files::open(&folder.0.join("nada.aio")), Err(OpenError::File(_))));
}

#[test]
fn recovered_project_should_be_pending_until_saved() {
    let project: Project<fn() -> Uuid> = Project::recovered(seal(), None, Uuid::new_v4);
    assert!(project.has_unsaved_changes());
}

#[test]
fn unconfirmed_save_should_keep_the_project_pending() {
    let mut project = open(seal());
    project.perform(&rename("K2")).unwrap();
    let folder = Folder::new();
    let path = folder.0.join("selo.aio");
    let mut saved = files::save(&path, project.editor().document(), Expected::Absent).unwrap();
    saved.unconfirmed = Some(std::io::ErrorKind::Other.into());
    let version = project.version();
    project.record_save(version, path, &saved);
    assert!(project.has_unsaved_changes());
    assert_eq!(project.file().map(|file| file.fingerprint), Some(saved.fingerprint));
}

/// O arquivo já tem o conteúdo novo. Voltar ao que estava salvo antes não é voltar ao arquivo.
#[test]
fn undoing_after_an_unconfirmed_save_should_keep_the_project_pending() {
    let folder = Folder::new();
    let path = folder.0.join("selo.aio");
    let mut project = open(seal());
    let first = files::save(&path, project.editor().document(), Expected::Absent).unwrap();
    project.record_save(project.version(), path.clone(), &first);
    assert!(!project.has_unsaved_changes());
    project.perform(&rename("K2")).unwrap();
    let expected = project.expected(&path, false);
    let mut second = files::save(&path, project.editor().document(), expected).unwrap();
    second.unconfirmed = Some(std::io::ErrorKind::Other.into());
    project.record_save(project.version(), path, &second);
    project.perform(&Action::Undo).unwrap();
    assert!(project.has_unsaved_changes());
}
