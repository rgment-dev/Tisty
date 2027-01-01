use std::collections::BTreeMap;

use jiff::SignedDuration;
use serde_json::json;
use tisty_core::Paths;
use tisty_core::event::{DocAdd, FolderAdd, LogAdd, Op, TaskAdd};
use tisty_plugin::bridge::Method;
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, RECORDS};
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;
use crate::housed::Housed;

struct Room {
    session: Housed<Mutex<Session>>,
}

fn room() -> Room {
    let session = Housed::new(|at| {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        let mut session = Session::at(paths).unwrap();
        session.locale = Some("en-US".to_owned());
        Mutex::new(session)
    });
    Room { session }
}

impl Room {
    fn installed(&self, record: &Installed) {
        let folder = held(&self.session).paths.plugins().join(RECORDS);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join(format!("{}.json", record.id)),
            serde_json::to_vec(record).unwrap(),
        )
        .unwrap();
    }

    fn folder(&self, name: &str) -> Ulid {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: name.into(),
            order: "a0".into(),
            parent: None,
            icon: None,
            color: None,
            computer: None,
        };
        held(&self.session).commit(Op::FolderAdd { id, d }).unwrap();
        id
    }

    // A document written now: saved as the person saves one, in the folder asked for.
    fn written_doc(&self, body: &str, folder: Option<Ulid>) -> String {
        let file = {
            let mut now = held(&self.session);
            let made = tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, "# A\n")
                .unwrap();
            let id = Ulid::generate();
            let d = DocAdd {
                step_of: None,
                wrote: None,
                guest: false,
                sown: false,
                made: None,
                by: None,
                said: None,
                file: made.id.clone(),
                order: made.id.clone(),
                folder,
                page_of: None,
                task_of: None,
                edited: None,
                born_open: false,
            };
            now.commit(Op::DocAdd { id, d }).unwrap();
            made.id
        };
        let saved = crate::answers::laying::saved(
            &self.session,
            file.clone(),
            body.to_owned(),
            None,
            None,
            None,
        );
        assert!(saved.is_ok());
        file
    }

    fn wrote(&self, file: &str) -> Timestamp {
        held(&self.session)
            .state
            .docs
            .values()
            .find(|kept| kept.file == file)
            .and_then(|kept| kept.wrote)
            .unwrap()
    }

    fn jotted(&self, who: &Installed, words: &str) -> String {
        let args = json!({"kind": "ideas", "title": "Ideas", "text": words});
        let written = crate::plugins::asking::writing::testing::call(
            &self.session,
            who,
            Method::DocsAddEntry,
            &args,
            &Default::default(),
            &|| false,
        );
        let Ok(written) = written else {
            panic!("the idea was not written");
        };
        written.said["id"].as_str().unwrap().to_owned()
    }

    fn task(&self, title: &str) -> Ulid {
        let id = Ulid::generate();
        let d = TaskAdd::new(title, "a0");
        held(&self.session).commit(Op::TaskAdd { id, d }).unwrap();
        id
    }

    fn note(&self, task: Ulid, body: &str) -> Timestamp {
        let entry = Ulid::generate();
        let d = LogAdd::new(entry, body);
        let mut now = held(&self.session);
        now.commit(Op::TaskLog { id: task, d }).unwrap();
        let task = now.state.tasks.values().find(|one| one.id == task).unwrap();
        task.log.iter().find(|one| one.id == entry).unwrap().at
    }

    fn found(&self, words: &str, since: Timestamp) -> bool {
        written(&self.session, "ideas", words, since)
    }
}

fn grant(id: &str, reach: Reach) -> Grant {
    Grant {
        id: id.to_owned(),
        required: false,
        reach,
        within: None,
    }
}

fn ideas(docs: Reach) -> Installed {
    let mut granted = vec![
        grant("docs.read", docs.clone()),
        grant("docs.write", docs),
        grant("tasks.read", Reach::Everything),
    ];
    granted.push(grant("ui.sheets-others", Reach::Type("ideas".to_owned())));
    Installed {
        id: "ideas".to_owned(),
        name: "Ideas".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::ReviewedToChangeTisty,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

fn with_ideas() -> (Room, Installed) {
    let room = room();
    let who = ideas(Reach::Everything);
    room.installed(&who);
    (room, who)
}

fn a_moment_after(at: Timestamp) -> Timestamp {
    at + SignedDuration::from_millis(1)
}

#[test]
fn words_the_ideas_plugin_wrote_as_an_idea_are_found() {
    let (room, who) = with_ideas();
    let since = Timestamp::now();

    room.jotted(&who, "A shelf that reads aloud");

    assert!(room.found("A shelf that reads aloud", since));
}

#[test]
fn words_of_several_lines_the_plugin_wrote_as_an_idea_are_found() {
    let (room, who) = with_ideas();
    let since = Timestamp::now();

    room.jotted(&who, "A shelf that reads aloud\nand dusts itself");

    assert!(room.found("A shelf that reads aloud\nand dusts itself", since));
}

#[test]
fn words_of_several_lines_inside_a_quote_or_a_list_are_found() {
    let (room, _) = with_ideas();
    for body in [
        "# Notes\n\n> first line\n> second line\n",
        "# Notes\n\n- first line\n- second line\n",
    ] {
        let file = room.written_doc(body, None);

        assert!(
            room.found("first line\nsecond line", room.wrote(&file)),
            "{body:?}"
        );
    }
}

#[test]
fn words_in_a_document_that_did_not_change_since_are_not_found() {
    let (room, _) = with_ideas();
    let file = room.written_doc("# Notes\n\nsaid before\n", None);
    let wrote = room.wrote(&file);

    assert!(room.found("said before", wrote));
    assert!(!room.found("said before", a_moment_after(wrote)));
}

#[test]
fn a_part_of_a_line_or_lines_apart_are_not_the_words() {
    let (room, _) = with_ideas();
    let file = room.written_doc("# Notes\n\nbuy the red paint\nthen\nthe brush\n", None);
    let since = room.wrote(&file);

    assert!(room.found("buy the red paint", since));
    assert!(!room.found("the red paint", since));
    assert!(!room.found("buy the red paint\nthe brush", since));
}

#[test]
fn a_document_the_plugin_does_not_reach_is_not_looked_at() {
    let room = room();
    let (mine, other) = (room.folder("Mine"), room.folder("Other"));
    room.installed(&ideas(Reach::Folder(mine.to_string())));
    let outside = room.written_doc("# Notes\n\nkept apart\n", Some(other));
    let since = room.wrote(&outside);

    assert!(!room.found("kept apart", since));

    let inside = room.written_doc("# Notes\n\nkept apart\n", Some(mine));
    assert!(room.found("kept apart", room.wrote(&inside)));
}

#[test]
fn words_in_a_task_note_made_since_are_found() {
    let (room, _) = with_ideas();
    let task = room.task("Paint the fence");
    let at = room.note(task, "> the green one\n> not the blue one");

    assert!(room.found("the green one\nnot the blue one", at));
    assert!(!room.found("the green one\nnot the blue one", a_moment_after(at)));
}

#[test]
fn a_task_made_since_with_the_words_as_its_title_is_found() {
    let (room, _) = with_ideas();
    let task = room.task("Paint the fence");
    let made = Timestamp::from_millisecond(i64::try_from(task.timestamp_ms()).unwrap()).unwrap();

    assert!(room.found("  Paint the fence \n", made));
    assert!(!room.found("Paint the fence", a_moment_after(made)));
    assert!(!room.found("Paint", made));
}

#[test]
fn empty_words_are_never_found() {
    let (room, _) = with_ideas();
    let file = room.written_doc("# Notes\n\nsomething\n\nelse\n", None);
    let since = room.wrote(&file);
    let task = room.task("Paint the fence");
    room.note(task, "a note\n\nwith a gap");

    for words in ["", "  ", "\n\n", ">", "- "] {
        assert!(!room.found(words, since), "{words:?}");
    }
}

#[test]
fn a_plugin_that_is_not_installed_finds_nothing() {
    let (room, _) = with_ideas();
    let file = room.written_doc("# Notes\n\nsomething\n", None);
    let since = room.wrote(&file);

    assert!(room.found("something", since));
    assert!(!written(&room.session, "unknown", "something", since));
}
