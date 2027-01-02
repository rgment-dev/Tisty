use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tisty_core::Op;
use tisty_core::api::programs::scripts;
use tisty_core::api::syncing::mirror::{
    Act, Called, Desk, Given, Grant, Half, Shell, Stood, foresee, named as mirror_of, round, signed,
};
use tisty_core::event::{DocAdd, Filed, FolderAdd, Said, Way, Whence};
use ulid::Ulid;

use super::*;
use crate::housed::Housed;
use crate::plugins::door::mirrors::as_it_stands;
use crate::plugins::kept::placed::standing::Linux;
use crate::{Session, held};

pub const HERE: &str = "one.example";
pub(crate) const EVERY: &[&str] = &["mirror.out", "mirror.in", "docs.read", "store.own"];

pub(crate) struct Room {
    pub session: Housed<Mutex<Session>>,
    pub away: tempfile::TempDir,
    pub book: Book,
}

pub(crate) fn holding(all: &[&str]) -> Installed {
    holding_as(HERE, all)
}

pub(crate) fn holding_as(plugin: &str, all: &[&str]) -> Installed {
    let one = |id: &&str| json!({ "id": id, "required": false, "reach": "everything" });
    let granted: Vec<Value> = all.iter().map(one).collect();
    let record = json!({
        "id": plugin, "name": "One", "version": "1.0.0", "api": "1.1.0", "print": "abc",
        "provenance": "reviewed", "declared": granted, "granted": granted,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

/// The same, only over what is in a folder.
pub(crate) fn holding_in(folder: Ulid, all: &[&str]) -> Installed {
    let reach = json!({ "folder": folder.to_string() });
    let one = |id: &&str| json!({ "id": id, "required": false, "reach": reach });
    let granted: Vec<Value> = all.iter().map(one).collect();
    let record = json!({
        "id": HERE, "name": "One", "version": "1.0.0", "api": "1.1.0", "print": "abc",
        "provenance": "reviewed", "declared": granted, "granted": granted,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

impl Room {
    pub fn new() -> Self {
        let session = Housed::new(|at| {
            let paths = Paths::new(at.join("data"), at.join("config"));
            std::fs::create_dir_all(paths.docs()).unwrap();
            Mutex::new(Session::at(paths).unwrap())
        });
        let book = Book::fresh(&tisty_core::machine::here().unwrap());
        // With no dot in front: agents take what is under one as orders.
        let away = tempfile::Builder::new().prefix("away").tempdir().unwrap();
        Self {
            session,
            away,
            book,
        }
    }

    pub fn folder(&self, name: &str) -> PathBuf {
        let at = self.away.path().join(name);
        std::fs::create_dir_all(&at).unwrap();
        at
    }

    /// A folder of Tisty.
    pub fn files(&self, parent: Option<Ulid>) -> Ulid {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: "Work".into(),
            order: "a0".into(),
            parent,
            icon: None,
            color: None,
            computer: None,
        };
        held(&self.session).commit(Op::FolderAdd { id, d }).unwrap();
        id
    }

    pub fn moves(&self, file: &str, folder: Ulid) {
        let id = self.known(file);
        let d = Filed {
            folder: Some(Some(folder)),
            page_of: None,
            order: None,
        };
        held(&self.session).commit(Op::DocMove { id, d }).unwrap();
    }

    pub fn doc(&mut self, title: &str) -> String {
        self.writes(&format!("# {title}\n"))
    }

    pub fn writes(&mut self, body: &str) -> String {
        let mut now = held(&self.session);
        let at = now.paths.docs();
        let made = tisty_core::docs::create(&at, &now.config.device_id, body).unwrap();
        let d = DocAdd {
            file: made.id.clone(),
            order: made.id.clone(),
            said: Some(Said::of(body)),
            ..DocAdd::default()
        };
        let id = Ulid::generate();
        now.store.words_from(Some(Whence::by(Way::Typed)));
        now.commit(Op::DocAdd { id, d }).unwrap();
        made.id
    }

    /// As the person gave it, for those uses.
    pub fn gives(&self, place: &str, at: &Path, uses: &[&str]) {
        self.gives_all(&[(place, at, uses)]);
    }

    pub fn gives_all(&self, all: &[(&str, &Path, &[&str])]) {
        let one = |(place, at, uses): &(&str, &Path, &[&str])| {
            let real = at.canonicalize().unwrap();
            json!({
                "id": place, "title": "Notes", "kind": "folder", "uses": uses, "at": at, "real": real,
            })
        };
        let all: Vec<_> = all.iter().map(one).collect();
        let kept = held(&self.session).paths.plugin_places();
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join(format!("{HERE}.json")), json!(all).to_string()).unwrap();
    }

    /// Files go and come in `notes`, and only those with that ending come.
    pub fn brings_only(&self, ending: &str) {
        let at = self.folder("notes");
        let real = at.canonicalize().unwrap();
        let kept = held(&self.session).paths.plugin_places();
        std::fs::create_dir_all(&kept).unwrap();
        let place = json!([{
            "id": "notes", "title": "Notes", "kind": "folder", "uses": ["out", "in"], "at": at,
            "real": real, "endings": [ending],
        }]);
        std::fs::write(kept.join(format!("{HERE}.json")), place.to_string()).unwrap();
    }

    pub fn keeps(&mut self, record: &Installed, union: Value) {
        self.keeps_as("notes", record, union);
    }

    pub fn keeps_as(&mut self, key: &str, record: &Installed, union: Value) {
        let union = serde_json::from_value(union).unwrap();
        let by = whose(record);
        let mut now = held(&self.session);
        let all = vec![(key.to_owned(), Some(union))];
        let (device, at) = (&now.config.device_id, jiff::Timestamp::now());
        let ops = now.state.mirroring(device, at, &by, all);
        now.commit_all(ops.unwrap()).unwrap();
        let set = now.state.mirrors().find(|set| set.key == key).unwrap();
        let (said, to) = (set.print(), set.union.unwrap().to);
        let given = crate::plugins::kept::placed::read(&now.paths.private(), HERE).unwrap();
        drop(now);
        // One not given yet is in the folder of its name, not made yet: what holds it may be led to by a link.
        let away = self.away.path().canonicalize().unwrap();
        let leads = |place: &str| {
            let given = given.get(place).map(|one| one.real.clone());
            let at = given.unwrap_or_else(|| away.join(place));
            PathBuf::from(standing::shown(&at.canonicalize().unwrap_or(at)))
        };
        let grant = Grant {
            said,
            roots: (to.iter())
                .map(|one| (one.place.clone(), leads(&one.place)))
                .collect(),
            ..Grant::default()
        };
        self.book.grant(&mirror_of(&by, key), Some(grant));
    }

    /// Something the plugin keeps for itself.
    pub fn stores(&self, key: &str, words: &str) {
        let private = held(&self.session).paths.private();
        let set = crate::plugins::kept::own::Asked::set(key, json!(words)).unwrap();
        crate::plugins::kept::own::answered(&private, HERE, set).unwrap();
    }

    pub fn on<T>(&self, look: impl FnOnce(&Computer<'_>) -> T) -> T {
        let none = |_: &str| None;
        let own = |at: &Path| at.ends_with("own");
        let linux = Linux {
            registered: &Vec::new,
            running: &Vec::new,
            inside: &|_| None,
        };
        let home = self.away.path().to_owned();
        look(&Computer::with(home, &none, &own, linux))
    }

    pub fn asks<T>(&self, record: &Installed, look: impl FnOnce(&Ground<'_>) -> T) -> T {
        let records = [record.clone()];
        let (state, paths) = self.now();
        self.on(|on| {
            look(&Ground::of(
                on,
                &paths,
                (as_it_stands, &records),
                named(&state),
            ))
        })
    }

    fn laid(&self, record: &Installed) -> Laid {
        let (state, _) = self.now();
        let here = held(&self.session).config.device_id.clone();
        self.asks(record, |ground| ground.laid(&state, &here, &self.book))
    }

    pub fn now(&self) -> (Arc<State>, Paths) {
        let now = held(&self.session);
        (Arc::clone(&now.state), now.paths.clone())
    }

    /// All there is to do, with the places judged again before each file.
    pub fn rounds(&mut self, record: &Installed) -> Vec<Stood> {
        struct Asks<'a> {
            ground: &'a Ground<'a>,
            state: &'a State,
            room: &'a Room,
            ways: BTreeMap<PathBuf, Ways>,
        }
        impl Desk for Asks<'_> {
            fn bring(&mut self, doc: &str, _: &str, words: &str) -> Result<(), Why> {
                let id: Ulid = doc.parse().map_err(|_| Why::Failed)?;
                let file = self.state.docs[&id].file.clone();
                self.room.types(&file, words);
                Ok(())
            }

            fn stands(&mut self, from: &str, _: &str, at: &Path) -> Result<(), Why> {
                // One that is left behind is of none of them.
                let (out, back) = (true, false);
                let ways = self.ways.get(at).copied().unwrap_or(Ways { out, back });
                self.ground.stands(self.state, from, at, ways)
            }
        }
        let laid = self.laid(record);
        let things: Vec<_> = laid.due.iter().map(|one| one.thing()).collect();
        let (state, paths) = self.now();
        let mut book = self.book.clone();
        book.keep(&paths.mirrors()).unwrap();
        let stood = self.asks(record, |ground| {
            let mut desk = Asks {
                ground,
                state: &state,
                room: self,
                ways: things
                    .iter()
                    .map(|one| (one.at.clone(), one.ways))
                    .collect(),
            };
            round(&paths.mirrors(), &mut book, &things, &mut desk)
        });
        self.book = book;
        stood
    }

    fn known(&self, file: &str) -> Ulid {
        let (state, _) = self.now();
        let kept = state.docs.values().find(|one| one.file == file);
        kept.unwrap().id
    }

    pub fn drops(&self, file: &str) {
        let id = self.known(file);
        held(&self.session).commit(Op::DocDelete { id }).unwrap();
    }

    pub fn archives(&self, file: &str, on: bool) {
        let id = self.known(file);
        let op = match on {
            true => Op::DocArchive { id },
            false => Op::DocUnarchive { id },
        };
        held(&self.session).commit(op).unwrap();
    }

    pub fn locks(&self, file: &str) {
        let id = self.known(file);
        held(&self.session).commit(Op::DocLock { id }).unwrap();
    }

    pub fn titles(&self, file: &str, title: &str) {
        self.types(file, &format!("# {title}\n"));
    }

    /// The person writes that in it.
    pub fn types(&self, file: &str, body: &str) {
        let id = self.known(file);
        let mut now = held(&self.session);
        let at = tisty_core::docs::resolve(&now.paths.docs(), file).unwrap();
        std::fs::write(at, body).unwrap();
        now.store.words_from(Some(Whence::by(Way::Typed)));
        let d = Said::of(body);
        now.commit(Op::DocSaid { id, d }).unwrap();
    }

    fn whys(&self, record: &Installed) -> Vec<Why> {
        let laid = self.laid(record);
        assert!(laid.due.is_empty(), "{laid:?}");
        laid.held.iter().map(|one| one.why).collect()
    }
}

pub(crate) fn to(at: &str) -> Value {
    json!({ "of": { "fields": {}, "kinds": [], "made_here": false }, "to": [{ "place": "notes", "at": at }] })
}

pub(crate) fn of_docs(room: &Room, ids: &[&str], at: &str, ways: (bool, bool)) -> Value {
    let docs: Vec<_> = ids.iter().map(|file| room.known(file)).collect();
    let mut said = to(at);
    said["of"] = json!({ "docs": docs });
    said["ways"] = json!({ "out": ways.0, "back": ways.1 });
    said
}

#[test]
fn a_folder_the_person_gave_is_written_and_no_other_is() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    room.keeps(&record, union);
    assert_eq!(room.whys(&record), [Why::Unchosen], "nobody chose it here");

    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    let laid = room.laid(&record);
    assert_eq!(laid.held, []);
    let things: Vec<_> = laid.due.iter().map(|one| one.thing()).collect();
    let home = room.away.path().join("mirrors");
    let seen = foresee(&home, &room.book, &things);
    assert_eq!(seen[0].act, Act::Write);
    let written = at.canonicalize().unwrap().join("Trip.md");
    assert_eq!(seen[0].at, PathBuf::from(standing::shown(&written)));

    std::fs::remove_dir(&at).unwrap();
    assert_eq!(room.whys(&record), [Why::NoPlace]);
}

#[test]
fn each_way_takes_its_permission_and_a_place_given_for_it() {
    let mut room = Room::new();
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    let whole = holding(EVERY);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, true));
    room.keeps(&whole, union);
    let goes = |room: &Room, record: &Installed| {
        let laid = room.laid(record);
        assert_eq!((laid.due.len(), laid.held.len()), (1, 0), "{laid:?}");
        let (ways, short) = (laid.due[0].thing().ways, laid.due[0].short());
        assert_ne!((ways.out, ways.back), (short.out, short.back), "{laid:?}");
        (ways.out, ways.back)
    };
    room.gives("notes", &at, &["read"]);
    assert_eq!(room.whys(&whole), [Why::Unagreed]);
    for (uses, ways) in [
        (["out", "read"], (true, false)),
        (["in", "read"], (false, true)),
    ] {
        room.gives("notes", &at, &uses);
        assert_eq!(goes(&room, &whole), ways, "{uses:?}");
    }
    room.gives("notes", &at, &["out", "in"]);
    assert_eq!(goes(&room, &whole), (true, true));
    let less = |one: &str| {
        let all: Vec<&str> = EVERY.iter().copied().filter(|it| *it != one).collect();
        holding(&all)
    };
    assert_eq!(goes(&room, &less("mirror.out")), (false, true));
    assert_eq!(goes(&room, &less("mirror.in")), (true, false));
    assert_eq!(room.whys(&holding(&["docs.read"])), [Why::Unagreed]);

    room.gives("notes", &at, &["out"]);
    assert_eq!(room.whys(&less("mirror.out")), [Why::Unagreed]);
}

#[test]
fn a_mirror_that_also_writes_brings_nothing_from_a_file_the_person_was_not_told_of() {
    let mut room = Room::new();
    let doc = room.doc("Trip");
    let record = holding(EVERY);
    room.brings_only("md");
    for (name, back) in [("{title}.md", true), ("{title}.txt", false)] {
        room.keeps(&record, of_docs(&room, &[&doc], name, (true, true)));
        let laid = room.laid(&record);
        assert_eq!(laid.held, []);
        let ways = laid.due[0].thing().ways;
        assert_eq!((ways.out, ways.back), (true, back), "{name}");
    }
}

#[test]
fn what_another_program_obeys_still_comes_in_without_the_permission_to_write_it() {
    let mut room = Room::new();
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "in"]);
    let union = of_docs(&room, &[&doc], "AGENTS.md", (true, true));
    room.keeps(&holding(EVERY), union);
    let laid = room.laid(&holding(EVERY));
    let ways = laid.due[0].thing().ways;
    assert_eq!((ways.out, ways.back), (false, true));
    room.rounds(&holding(EVERY));
    assert!(!at.join("AGENTS.md").exists());
}

#[test]
fn a_plugin_that_is_gone_or_came_by_hand_keeps_nothing_of_another() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    room.keeps(&record, union);
    let mut loose = record.clone();
    loose.provenance = tisty_plugin::trust::Provenance::Loose;
    assert_eq!(room.whys(&loose), [Why::Off]);
    let mut other = record;
    other.id = "two.example".into();
    assert_eq!(room.whys(&other), [Why::Off]);
}

#[test]
fn what_another_program_obeys_or_runs_takes_a_yes_of_its_own_by_the_file() {
    for (file, permission, uses) in [
        ("AGENTS.md", "mirror.obeyed", "obeyed"),
        ("ſkill.md", "mirror.obeyed", "obeyed"),
        (".cursorrules", "mirror.obeyed", "obeyed"),
        (".codex/prompts/{title}.md", "mirror.obeyed", "obeyed"),
        ("rules/{title}.mdc", "mirror.obeyed", "obeyed"),
        ("{title}.sh", "mirror.runnable", "runnable"),
        (".vscode/{title}.md", "mirror.runnable", "runnable"),
        ("settings.json", "mirror.runnable", "runnable"),
        ("package.json", "mirror.runnable", "runnable"),
        ("Cargo.toml", "mirror.runnable", "runnable"),
        ("Docker-Compose.yml", "mirror.runnable", "runnable"),
    ] {
        let mut room = Room::new();
        let doc = room.doc("Trip");
        let at = room.folder("notes");
        let more = [EVERY, &[permission]].concat();
        let union = of_docs(&room, &[&doc], file, (true, false));
        room.keeps(&holding(&more), union);
        room.gives("notes", &at, &["out", uses]);
        assert_eq!(room.whys(&holding(EVERY)), [Why::Unagreed], "{file}");
        assert_eq!(room.laid(&holding(&more)).due.len(), 1, "{file}");
        room.gives("notes", &at, &["out"]);
        assert_eq!(room.whys(&holding(&more)), [Why::Unagreed], "{file}");
    }
}

#[test]
fn a_web_page_takes_the_yes_for_what_is_obeyed_and_then_each_change_goes_out_alone() {
    let mut room = Room::new();
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    let union = of_docs(&room, &[&doc], "index.html", (true, false));
    room.keeps(&holding(EVERY), union);
    room.gives("notes", &at, &["out", "obeyed"]);
    assert_eq!(room.whys(&holding(EVERY)), [Why::Unagreed]);
    room.rounds(&holding(EVERY));
    assert!(!at.join("index.html").exists());

    let more = holding(&[EVERY, &["mirror.obeyed"]].concat());
    for title in ["Trip", "Voyage"] {
        room.titles(&doc, title);
        room.rounds(&more);
        let says = std::fs::read_to_string(at.join("index.html")).unwrap();
        assert!(says.contains(title), "{says}");
    }
}

/// Why both of these permissions may be given over all of Tisty with no question to who wrote those files before.
#[test]
fn without_a_place_given_for_it_on_this_computer_nothing_obeyed_or_run_is_reached() {
    for (file, permission, uses) in [
        ("AGENTS.md", "mirror.obeyed", "obeyed"),
        ("{title}.sh", "mirror.runnable", "runnable"),
    ] {
        let record = holding(&[EVERY, &[permission]].concat());
        let mut room = Room::new();
        let doc = room.doc("Trip");
        let at = room.folder("notes");
        room.gives("notes", &at, &["out", uses]);
        let union = of_docs(&room, &[&doc], file, (true, false));
        room.keeps(&record, union);
        assert_eq!(room.laid(&record).due.len(), 1, "{file}");

        room.gives("notes", &at, &["out"]);
        assert_eq!(
            room.whys(&record),
            [Why::Unagreed],
            "for another use: {file}"
        );
        room.gives_all(&[]);
        for _ in 0..2 {
            assert_eq!(room.whys(&record), [Why::Unchosen], "taken away: {file}");
            room.rounds(&record);
        }
        assert_eq!(std::fs::read_dir(&at).unwrap().count(), 0, "{file}");

        // The folder is given on another computer too, and the book of this one was copied to it.
        room.gives("notes", &at, &["out", uses]);
        let home = room.now().1.mirrors();
        room.book.keep(&home).unwrap();
        room.book = Book::open(&home, "dev_other").unwrap();
        assert_eq!(room.whys(&record), [Why::Unagreed], "copied: {file}");
    }
}

#[test]
fn all_that_goes_where_the_person_said_it_is_obeyed_takes_that_permission() {
    let mut room = Room::new();
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    let union = of_docs(&room, &[&doc], "{title}.txt", (true, false));
    room.keeps(&holding(EVERY), union);
    room.gives("notes", &at, &["out", "obeyed"]);
    assert_eq!(room.whys(&holding(EVERY)), [Why::Unagreed]);
    let more = holding(&[EVERY, &["mirror.obeyed"]].concat());
    assert_eq!(room.laid(&more).due.len(), 1);
}

#[test]
fn a_file_that_comes_to_be_obeyed_by_its_name_waits_and_is_never_written() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("notes");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    room.keeps(&record, union);
    room.rounds(&record);
    assert!(at.join("notes.md").exists());
    room.titles(&doc, "AGENTS");
    assert_eq!(room.whys(&record), [Why::Unagreed]);
    room.rounds(&record);
    assert!(at.join("notes.md").exists() && !at.join("AGENTS.md").exists());
}

#[test]
fn passwords_and_the_folders_of_tisty_are_never_touched() {
    let whole = holding(&[EVERY, &["mirror.obeyed", "mirror.runnable"]].concat());
    for file in ["id_rsa", ".ssh/{title}.md", "own/{title}.md", ".npmrc"] {
        let mut room = Room::new();
        let doc = room.doc("Trip");
        let at = room.folder("notes");
        room.gives("notes", &at, &["out", "in", "obeyed", "runnable"]);
        for ways in [(true, false), (false, true)] {
            let union = of_docs(&room, &[&doc], file, ways);
            room.keeps(&whole, union);
            assert_eq!(room.whys(&whole), [Why::Barred], "{file} {ways:?}");
        }
    }
}

#[test]
fn no_permission_keeps_a_file_that_connects_a_program_to_an_agent() {
    let whole = holding(&[EVERY, &["mirror.obeyed", "mirror.runnable"]].concat());
    for (file, body, why) in [
        ("mcp.json", "{}\n", Act::Wait(Why::Connects)),
        (".mcp.json", "{}\n", Act::Wait(Why::Connects)),
        (
            "settings.json",
            "{\"mcpServers\": {}}\n",
            Act::Wait(Why::Connects),
        ),
        (
            "settings.json",
            "{\"theme\": \"dark\"}\n",
            Act::Wait(Why::Asks),
        ),
        ("plans.json", "{\"theme\": \"dark\"}\n", Act::Write),
    ] {
        let mut room = Room::new();
        let doc = room.writes(body);
        let at = room.folder("notes");
        room.gives("notes", &at, &["out", "in", "obeyed", "runnable"]);
        let union = of_docs(&room, &[&doc], file, (true, true));
        room.keeps(&whole, union);
        let laid = room.laid(&whole);
        let held = laid.held.iter().map(|one| Act::Wait(one.why));
        let things: Vec<_> = laid.due.iter().map(|one| one.thing()).collect();
        let seen = foresee(&room.away.path().join("mirrors"), &room.book, &things);
        let acts: Vec<_> = held.chain(seen.iter().map(|one| one.act)).collect();
        assert_eq!(acts, [why], "{file} {body}");
        room.rounds(&whole);
        assert_eq!(at.join(file).exists(), why == Act::Write, "{file} {body}");
    }
}

#[test]
fn what_let_a_file_be_written_is_asked_again_as_it_is_then() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    room.keeps(&record, union);
    let from = signed(&mirror_of(&whose(&record), "notes"), "notes");
    let file = room.laid(&record).due[0].at().to_owned();
    let stands = |room: &Room, record: &Installed, from: &str, at: &Path| {
        let ways = Ways {
            out: true,
            back: false,
        };
        room.asks(record, |ground| {
            ground.stands(&room.now().0, from, at, ways)
        })
    };
    assert_eq!(stands(&room, &record, &from, &file), Ok(()));
    let run = file.with_file_name("run.sh");
    assert_eq!(stands(&room, &record, &from, &run), Err(Why::Unagreed));
    let out = room.away.path().join("Trip.md");
    assert_eq!(stands(&room, &record, &from, &out), Err(Why::Moved));
    let less = holding(&["docs.read"]);
    assert_eq!(stands(&room, &less, &from, &file), Err(Why::Unagreed));
    let none = signed(&mirror_of(&whose(&record), "none"), "notes");
    assert_eq!(stands(&room, &record, &none, &file), Err(Why::Unagreed));
    std::fs::remove_file(room.now().1.plugin_places().join("one.example.json")).unwrap();
    assert_eq!(stands(&room, &record, &from, &file), Err(Why::Unchosen));
}

#[test]
fn a_place_is_named_only_by_the_mirrors_of_that_plugin() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let mut union = to("{title}.md");
    union["of"] = json!({ "tags": ["none"] });
    union["ways"] = json!({ "out": true, "back": false });
    room.keeps(&record, union);
    let (state, _) = room.now();
    assert!(names(&state, &record, "notes") && !names(&state, &record, "others"));
    let mut by_hand = record.clone();
    by_hand.provenance = tisty_plugin::trust::Provenance::Loose;
    let mut another = record;
    another.id = "another.one".to_owned();
    assert!(!names(&state, &by_hand, "notes") && !names(&state, &another, "notes"));
}

/// One whose scripts can be approved, given the places of the usual one.
pub(crate) const RUNS: &str = "one-example";

impl Room {
    pub fn gives_as_well(&self) {
        let kept = held(&self.session).paths.plugin_places();
        let its = kept.join(format!("{RUNS}.json"));
        std::fs::copy(kept.join(format!("{HERE}.json")), its).unwrap();
    }
}

/// One a computer has something to run with, approved by the person for this plugin.
pub(crate) fn approves(paths: &Paths, by: &str) -> &'static str {
    use tisty_core::api::syncing::agents::{extension, hook_run};
    let runs = |name: &&str| hook_run::interpreter(extension(name).unwrap()).is_ok();
    let name = ["s.sh", "s.ps1"].into_iter().find(runs).unwrap();
    let wanted = scripts::Wanted {
        owner: by.to_owned(),
        name: name.to_owned(),
        script: "exit 0\n".to_owned(),
        place: None,
        distro: None,
        seconds: 30,
        manner: Default::default(),
    };
    scripts::approve(&paths.plugins(), &wanted, jiff::Timestamp::now()).unwrap();
    name
}

#[test]
fn a_piece_gets_the_line_of_a_script_only_while_the_person_lets_this_plugin_run_it_here() {
    let mut room = Room::new();
    let every = [EVERY, &["mirror.runnable", "processes.keep"]].concat();
    let record = holding_as(RUNS, &every);
    let paths = room.now().1;
    let name = approves(&paths, "other-example");
    let step = crate::plugins::kept::own::Asked::set("step", json!("\"{check}\"")).unwrap();
    crate::plugins::kept::own::answered(&paths.private(), RUNS, step).unwrap();
    let calls = json!([{ "instead": "{check}", "script": name }]);
    let to = json!([{
        "place": "notes", "at": "s.json", "part": { "kind": "key", "at": "run" }, "calls": calls,
    }]);
    let form =
        json!({ "own": ["step"], "of": {}, "to": to, "ways": { "out": true, "back": false } });
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "runnable"]);
    room.gives_as_well();
    room.keeps(&record, form);
    assert_eq!(room.whys(&record), [Why::Unapproved], "it is of another");

    approves(&paths, RUNS);
    let laid = room.laid(&record);
    let (one, line) = &laid.due[0].lines()[0];
    assert_eq!(one.script, name);
    let key = format!("{RUNS}:{name}");
    let given = scripts::written_for_shells(&crate::command::calling(), &key);
    let text = |line: &str| Given::Text(line.to_owned());
    assert_eq!(*line, text(&given.sh), "the very line it was given");
    let puts = |one: Called| {
        room.asks(&record, |ground| {
            ground.line(&whose(&record), "notes", &one)
        })
        .ok()
    };
    let shells = |windows| {
        puts(Called {
            windows,
            ..one.clone()
        })
    };
    let half = |gives| {
        puts(Called {
            gives: Some(gives),
            ..one.clone()
        })
    };
    assert_eq!(half(Half::Program), Some(text(&crate::command::calling())));
    assert_eq!(half(Half::Args), Some(Given::List(scripts::args(&key))));
    let there = wiring::hooks_place(None).unwrap();
    let (cmd, powershell) = match there.os {
        Os::Windows => (given.cmd, given.powershell),
        _ => (Some(given.sh.clone()), given.sh),
    };
    assert_eq!(
        (shells(Shell::Cmd), shells(Shell::Powershell)),
        (cmd.as_deref().map(text), Some(text(&powershell)))
    );
    let among = |windows| {
        puts(Called {
            windows,
            within: true,
            ..one.clone()
        })
    };
    let within = scripts::written_within(&crate::command::calling(), &key);
    let (cmd, powershell) = match there.os {
        Os::Windows => (within.cmd, within.powershell),
        _ => (Some(within.sh.clone()), within.sh),
    };
    assert_eq!(
        (among(Shell::Cmd), among(Shell::Powershell)),
        (cmd.as_deref().map(text), Some(text(&powershell)))
    );
    let words: String = serde_json::from_str(laid.due[0].thing().words).unwrap();
    assert_eq!(text(&words), *line);

    let fewer = |gone: &str| {
        let left: Vec<_> = every.iter().copied().filter(|one| *one != gone).collect();
        holding_as(RUNS, &left)
    };
    assert_eq!(room.whys(&fewer("mirror.runnable")), [Why::Unagreed]);
    assert_eq!(room.whys(&fewer("processes.keep")), [Why::Unapproved]);
    room.gives("notes", &at, &["out"]);
    room.gives_as_well();
    assert_eq!(room.whys(&record), [Why::Unagreed]);
    room.gives("notes", &at, &["out", "runnable"]);
    room.gives_as_well();
    scripts::forget(&paths.plugins(), RUNS, name).unwrap();
    assert_eq!(room.whys(&record), [Why::Unapproved]);
    let none = crate::plugins::kept::own::Asked::set("step", json!("\"other\"")).unwrap();
    crate::plugins::kept::own::answered(&paths.private(), RUNS, none).unwrap();
    assert!(room.laid(&record).due[0].thing().asks.out);
    room.gives("notes", &at, &["out"]);
    room.gives_as_well();
    assert_eq!(room.whys(&record), [Why::Unagreed], "it names none today");
    assert_eq!(std::fs::read_dir(&at).unwrap().count(), 0);
}
