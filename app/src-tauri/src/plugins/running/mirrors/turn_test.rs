use std::cell::{Cell, RefCell};
use std::process::{Command, Stdio};

use serde_json::json;
use tisty_core::api::programs::scripts;
use tisty_core::api::syncing::linked::printed;
use tisty_core::api::syncing::mirror::{Act, Answer, Grant, Pause, Set, Shape, Target, Ways};
use tisty_core::api::syncing::shaping::Cut;
use tisty_core::event::{DocAdd, Filed, FolderAdd, Said, Way, Whence};
use tisty_core::model::FolderId;
use tisty_core::selecting::Selection;
use tisty_core::{Op, Paths};
use tisty_plugin::calls::mirror::{MirrorShape, Shaped as Given, ShapedOne};
use ulid::Ulid;

use super::*;
use crate::housed::Housed;
use crate::plugins::asking::mirrors::setting::tests::{Shows, set_by_the_person};
use crate::plugins::kept::mirrors::here::tests::{RUNS, approves};
use crate::plugins::kept::passing::{Outlets, Readers, Source, SourceKind, Toward, Word, kept};
use crate::plugins::kept::placed::standing::Linux;

const MACHINE: &str = "dev_here";
const HOUSE: &str = "TISTY_MIRROR_ROOM";
const AWAY: &str = "TISTY_MIRROR_AWAY";
const WRITES: &str = "TISTY_MIRROR_WRITES";
pub(crate) const BOTH: Ways = Ways {
    out: true,
    back: true,
};
pub(crate) const OUT_ALONE: Ways = Ways {
    out: true,
    back: false,
};

pub(crate) struct Room {
    pub session: Mutex<Session>,
    at: PathBuf,
    /// Outside Tisty, and with no dot in front: agents take what is under one as orders.
    out: PathBuf,
    folder: FolderId,
    ways: Ways,
    _away: Option<tempfile::TempDir>,
    machine: String,
    /// How many times what is outside Tisty was looked at.
    looks: Cell<usize>,
    forms: RefCell<Forms>,
    /// What the page of the plugin was asked to turn.
    shapes: RefCell<Vec<String>>,
    /// Whether that page is there to be asked.
    awake: Cell<bool>,
}

fn whose() -> Whose {
    Whose {
        plugin: "one.example".into(),
        loose: false,
    }
}

fn holding(id: &str, permissions: &[&str]) -> Installed {
    let granted: Vec<_> = permissions
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = json!({
        "id": id, "name": "One", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": granted, "granted": granted,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

pub(crate) fn every_way(whose: &Whose) -> Installed {
    holding(&whose.plugin, &["docs.read", "mirror.out", "mirror.in"])
}

impl Room {
    fn at(at: &Path, out: &Path, ways: Ways) -> Self {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        let session = Mutex::new(Session::at(paths).unwrap());
        let known = held(&session).state.folders.keys().next().copied();
        let folder = known.unwrap_or_else(|| {
            let id = Ulid::generate();
            let d = FolderAdd {
                name: "Notes".into(),
                order: "a0".into(),
                parent: None,
                icon: None,
                color: None,
                computer: None,
            };
            held(&session).commit(Op::FolderAdd { id, d }).unwrap();
            id
        });
        Self {
            session,
            at: at.to_owned(),
            out: out.to_owned(),
            folder,
            ways,
            _away: None,
            machine: MACHINE.to_owned(),
            looks: Cell::new(0),
            forms: RefCell::default(),
            shapes: RefCell::default(),
            awake: Cell::new(true),
        }
    }

    pub fn new(ways: Ways) -> Housed<Self> {
        Housed::new(|at| {
            let room = Self::given_a_place(at, ways);
            room.set();
            room.agree();
            room
        })
    }

    fn given_a_place(at: &Path, ways: Ways) -> Self {
        let away = tempfile::Builder::new().prefix("away").tempdir().unwrap();
        let mut room = Self::at(at, away.path(), ways);
        room._away = Some(away);
        room.gives(&whose(), &room.out);
        room
    }

    /// One whose mirror was asked for by its plugin, with `mirror.set`, and let by the person as the window does it.
    pub fn asked(ways: Ways) -> Housed<Self> {
        Self::asked_so(
            ways,
            json!({ "to": [{ "place": "notes", "path": "{title}.md" }] }),
        )
    }

    /// One whose files only its plugin can read.
    pub fn asked_shaped() -> Housed<Self> {
        let to = json!([{ "place": "notes", "path": "{title}.log" }]);
        let so = json!({ "to": to, "shaped": true, "cut": { "lines": true } });
        Self::asked_so(BOTH, so)
    }

    fn asked_so(ways: Ways, so: serde_json::Value) -> Housed<Self> {
        Housed::new(|at| {
            let mut room = Self::given_a_place(at, ways);
            room.machine = tisty_core::machine::here().unwrap();
            let mut one = json!({
                "mirror": "notes", "way": "both", "from": { "every": { "folder": room.folder } },
            });
            let more = so.as_object().unwrap().clone();
            one.as_object_mut().unwrap().extend(more);
            let args = json!({ "mirrors": [one] });
            let on: Shows<'_> = &|look| room.on(look);
            set_by_the_person(&room.session, &every_way(&whose()), args, on);
            room
        })
    }

    /// One whose plugin puts a mark before each line of its files.
    fn shaped(ways: Ways) -> Housed<Self> {
        let room = Self::new(ways);
        let mut union = room.union();
        union.to[0].at = "{title}.log".into();
        union.shaped = Some(Cut::Lines);
        room.sets(Some(union));
        room.agree();
        room
    }

    fn union(&self) -> Union {
        Union {
            of: Selection {
                folder: Some(self.folder),
                ..Selection::default()
            },
            own: Default::default(),
            to: vec![Target {
                place: "notes".into(),
                at: "{title}.md".into(),
                when: Default::default(),
                form: Shape::default(),
                part: None,
                calls: Vec::new(),
            }],
            ways: self.ways,
            asks: Ways::default(),
            elsewhere: false,
            first: false,
            born: None,
            comes: false,
            shaped: None,
        }
    }

    /// A turn over that file was cut, and the folder it has to go back to is not here.
    fn waits_halfway(&self, named: &str) -> PathBuf {
        self.cut(named, &self.at.join("gone"), None)
    }

    /// A turn that wrote that file and was cut before it ended. `was` is what the file said before it.
    fn cut(&self, named: &str, root: &Path, was: Option<&str>) -> PathBuf {
        let print = |words: &str| printed(words.as_bytes());
        let cut = self.home().join("turn-1");
        std::fs::create_dir_all(&cut).unwrap();
        let will = self.says(named).map(|now| print(&now));
        let step = json!({
            "root": root, "at": self.shown().join(named), "was": was.map(print),
            "will": will.unwrap_or_else(|| "abc".into()),
        });
        let note = json!({ "v": 1, "steps": [step] });
        std::fs::write(cut.join("note.json"), note.to_string()).unwrap();
        if let Some(was) = was {
            std::fs::write(cut.join("0"), was).unwrap();
        }
        cut
    }

    /// The folder outside, as the round spells it.
    fn shown(&self) -> PathBuf {
        let real = self.out.canonicalize().unwrap();
        PathBuf::from(crate::plugins::kept::placed::standing::shown(&real))
    }

    fn sets(&self, union: Option<Union>) {
        self.sets_of(&whose(), union);
    }

    fn sets_of(&self, whose: &Whose, union: Option<Union>) {
        let mut now = held(&self.session);
        let by = now.store.device().clone();
        let all = vec![("notes".to_owned(), union)];
        let ops = now
            .state
            .mirroring(&by, jiff::Timestamp::now(), whose, all)
            .unwrap();
        now.commit_all(ops).unwrap();
    }

    fn set(&self) {
        self.sets(Some(self.union()));
    }

    fn agree(&self) {
        let now = held(&self.session);
        let private = now.paths.private();
        let grant = |one: Set<'_>| {
            let given = crate::plugins::kept::placed::read(&private, &one.whose.plugin).unwrap();
            let leads = |place: &str| {
                let real = &given.get(place)?.real;
                Some(PathBuf::from(
                    crate::plugins::kept::placed::standing::shown(real),
                ))
            };
            let to = one.union.iter().flat_map(|union| &union.to);
            let grant = Grant {
                said: one.print(),
                roots: to
                    .filter_map(|to| Some((to.place.clone(), leads(&to.place)?)))
                    .collect(),
                ..Grant::default()
            };
            (one.name(), grant)
        };
        let all: Vec<_> = now.state.mirrors().map(grant).collect();
        drop(now);
        self.book(|book| {
            for (name, grant) in all {
                book.grant(&name, Some(grant));
            }
        });
    }

    fn book<T>(&self, how: impl FnOnce(&mut Book) -> T) -> T {
        Book::change(&self.home(), &self.machine, how).unwrap()
    }

    fn home(&self) -> PathBuf {
        held(&self.session).paths.mirrors()
    }

    pub fn doc(&self, body: &str) -> DocId {
        let mut now = held(&self.session);
        let made = docs::create(&now.paths.docs(), &now.config.device_id, body).unwrap();
        let id = Ulid::generate();
        let d = DocAdd {
            file: made.id.clone(),
            order: made.id,
            said: Some(Said::of(body)),
            folder: Some(self.folder),
            ..DocAdd::default()
        };
        now.words_from(Whence::by(Way::Typed), |now| {
            now.commit(Op::DocAdd { id, d })
        })
        .unwrap();
        id
    }

    pub fn body(&self, id: DocId) -> String {
        let now = held(&self.session);
        docs::read(&now.paths.docs(), &now.state.docs[&id].file).unwrap()
    }

    pub fn types(&self, id: DocId, body: &str) {
        let mut now = held(&self.session);
        let file = now.state.docs[&id].file.clone();
        let print = docs::print_of_text(&docs::read(&now.paths.docs(), &file).unwrap());
        now.words_from(Whence::by(Way::Typed), |now| {
            crate::answers::laying::written_by_hand(now, file, body.into(), None, Some(print))
        })
        .unwrap();
    }

    pub fn says(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.out.join(name)).ok()
    }

    pub fn writes(&self, name: &str, words: &str) {
        std::fs::write(self.out.join(name), words).unwrap();
    }

    /// As the person gives it, for all that its mirrors do.
    fn gives(&self, whose: &Whose, at: &Path) {
        self.gives_for(whose, at, self.ways);
    }

    fn gives_for(&self, whose: &Whose, at: &Path, ways: Ways) {
        let uses: Vec<_> = needs(ways)
            .map(|one| one.trim_start_matches("mirror."))
            .collect();
        let real = at.canonicalize().unwrap();
        let all = json!([{
            "id": "notes", "title": "Notes", "kind": "folder", "uses": uses, "at": at, "real": real,
        }]);
        std::fs::create_dir_all(self.given(whose).parent().unwrap()).unwrap();
        std::fs::write(self.given(whose), all.to_string()).unwrap();
    }

    fn given(&self, whose: &Whose) -> PathBuf {
        let places = held(&self.session).paths.plugin_places();
        places.join(format!("{}.json", whose.plugin))
    }

    fn on(&self, look: Look<'_>) {
        self.looks.set(self.looks.get() + 1);
        let linux = Linux {
            registered: &Vec::new,
            running: &Vec::new,
            inside: &|_| None,
        };
        let home = self.at.join("home");
        look(&Computer::with(home, &|_| None, &|_| false, linux));
    }

    pub fn ran(
        &self,
        standing: &dyn Fn(&Whose) -> Option<Installed>,
        before: &dyn Fn(&Aside, &Path) -> BTreeSet<String>,
        wrote: &dyn Fn(Stirred),
    ) -> Ran {
        round(&Ground {
            session: &self.session,
            machine: &self.machine,
            on: &|look| self.on(look),
            standing,
            before,
            wrote,
            forms: &self.forms,
            ask: &|_, piece| match self.awake.get() {
                true => {
                    self.shapes.borrow_mut().push(piece.text.clone());
                    quoted(piece)
                }
                false => Err(Unshaped::Shut),
            },
        })
    }

    pub fn goes(&self) -> Ran {
        let (nobody, silent) = (|_: &Aside, _: &Path| BTreeSet::new(), |_| ());
        self.ran(&|one| Some(every_way(one)), &nobody, &silent)
    }

    /// What the mirrors of that plugin come to now.
    fn laid(&self, record: &Installed) -> Laid {
        let (state, paths, here) = {
            let now = held(&self.session);
            let here = now.config.device_id.clone();
            (now.state.clone(), now.paths.clone(), here)
        };
        let mut laid = None;
        self.on(&mut |on| {
            let judge = Judge::of(
                on,
                &paths,
                (as_it_stands, std::slice::from_ref(record)),
                named(&state),
            );
            laid = Some(self.book(|book| judge.laid(&state, &here, book)));
        });
        laid.unwrap()
    }

    fn round_with(&self, standing: &dyn Fn(&Whose) -> Option<Installed>) -> Told {
        done(self.ran(standing, &|_, _| BTreeSet::new(), &|_| ()))
    }

    fn round_after(&self, before: &dyn Fn(&Aside, &Path) -> BTreeSet<String>) -> Told {
        done(self.ran(&|one| Some(every_way(one)), before, &|_| ()))
    }

    /// A round in which that happens as the plugin is looked at for the nth time: the first is before any write, and
    /// each write or word brought is one more.
    fn round_as(&self, nth: usize, happens: impl Fn()) -> Told {
        let looks = Cell::new(0);
        self.round_with(&|one| {
            looks.set(looks.get() + 1);
            if looks.get() == nth {
                happens();
            }
            Some(every_way(one))
        })
    }

    fn round(&self) -> Told {
        done(self.goes())
    }

    fn acts(&self) -> Vec<Act> {
        self.round().stood.into_iter().map(|one| one.act).collect()
    }
}

/// Each line of the file is one of the document after a mark.
fn quoted(piece: &MirrorShape) -> Result<Given, Unshaped> {
    let text = match piece.into {
        ShapeInto::File => in_file(&piece.text),
        ShapeInto::Markdown => {
            let lines = piece.text.lines().filter(|one| !one.starts_with("tool "));
            let lines = lines.map(|one| one.strip_prefix("> "));
            let Some(lines) = lines.collect::<Option<Vec<_>>>() else {
                return Err(Unshaped::Refused("Not one of mine".into()));
            };
            if lines.is_empty() {
                return Err(Unshaped::Empty);
            }
            lines.join("\n") + "\n"
        }
    };
    let fields = serde_json::from_value(json!({})).unwrap();
    let one = ShapedOne {
        key: None,
        text,
        fields,
    };
    Ok(Given { items: vec![one] })
}

pub(crate) fn in_file(words: &str) -> String {
    words.lines().map(|one| format!("> {one}\n")).collect()
}

fn done(ran: Ran) -> Told {
    match ran {
        Ran::Done(told) => told,
        other => panic!("{other:?}"),
    }
}

fn acts(told: Told) -> Vec<Act> {
    told.stood.into_iter().map(|one| one.act).collect()
}

fn whys(told: &Told) -> Vec<Why> {
    told.held.iter().map(|one| one.why).collect()
}

#[test]
fn what_is_written_on_either_side_is_on_the_other_after_a_round() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    assert_eq!(room.acts(), [Act::Write]);
    assert_eq!(room.says("One.md").unwrap(), "# One\n\nFirst.\n");
    room.types(id, "# One\n\nSecond.\n");
    assert_eq!(room.acts(), [Act::Write]);
    assert_eq!(room.says("One.md").unwrap(), "# One\n\nSecond.\n");
    room.writes("One.md", "# One\n\nThird.\n");
    assert_eq!(room.acts(), [Act::Bring]);
    assert_eq!(room.body(id), "# One\n\nThird.\n");
    assert_eq!(room.acts(), [Act::Rest]);
}

const BACK_ALONE: Ways = Ways {
    out: false,
    back: true,
};

/// What a round did, and whether another has more to do right away.
fn went(room: &Room) -> (Vec<Act>, bool) {
    let told = room.round();
    let again = told.again;
    (acts(told), again)
}

#[test]
fn a_file_only_its_plugin_reads_comes_into_its_document_and_nothing_is_written_in_it() {
    let room = Room::shaped(BACK_ALONE);
    let (first, second) = ("# One\n\nFirst.\n", "# One\n\nSecond.\n");
    let id = room.doc(first);
    room.writes("One.log", &in_file(first));
    assert_eq!(went(&room), (vec![Act::Wait(Why::Stranger)], true));
    assert_eq!(went(&room), (vec![Act::Note], false), "it says the same");

    room.writes("One.log", &in_file(second));
    assert_eq!(went(&room), (vec![Act::Wait(Why::Moving)], true));
    assert_eq!(room.body(id), first);
    assert_eq!(went(&room), (vec![Act::Bring], false));
    assert_eq!(room.body(id), second);
    assert_eq!(went(&room), (vec![Act::Rest], false));
    assert_eq!(room.shapes.borrow().len(), 2);

    room.types(id, "# One\n\nMine.\n");
    went(&room);
    went(&room);
    assert_eq!(room.says("One.log").unwrap(), in_file(second));
}

#[test]
fn a_document_goes_to_a_file_as_its_plugin_writes_it_and_comes_back() {
    let room = Room::shaped(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    assert_eq!(went(&room), (vec![Act::Wait(Why::Moving)], true));
    assert_eq!(room.says("One.log"), None);
    assert_eq!(went(&room), (vec![Act::Write], false));
    assert_eq!(room.says("One.log").unwrap(), in_file("# One\n\nFirst.\n"));
    room.writes("One.log", &in_file("# One\n\nTheirs.\n"));
    went(&room);
    assert_eq!(went(&room), (vec![Act::Bring], false));
    assert_eq!(room.body(id), "# One\n\nTheirs.\n");
}

#[test]
fn a_file_a_plugin_shapes_keeps_the_password_that_came_covered_whatever_is_done_with_the_document()
{
    let room = Room::shaped(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    went(&room);
    went(&room);
    let theirs = in_file("# One\n\nghp_1234567890abcdefghijklmnopqrstuvwx\n");
    room.writes("One.log", &theirs);
    went(&room);
    assert_eq!(went(&room), (vec![Act::Bring], false));
    assert!(!room.body(id).contains("ghp_"));
    assert_eq!(went(&room), (vec![Act::Rest], false));
    room.types(id, "# One\n\nMine.\n");
    assert_eq!(went(&room), (vec![Act::Wait(Why::OnlyBack)], false));
    assert_eq!(room.says("One.log").unwrap(), theirs);
}

#[test]
fn a_password_let_in_is_given_to_the_plugin_only_until_the_person_takes_it_back_or_its_permission()
{
    for by_word in [true, false] {
        let room = Room::shaped(BOTH);
        let docs = ["One", "Two"].map(|one| room.doc(&format!("# {one}\n\nFirst.\n")));
        went(&room);
        went(&room);
        let key = concat!("ghp_", "1234567890abcdefghijklmnopqrstuvwx");
        for name in ["One", "Two"] {
            room.writes(
                &format!("{name}.log"),
                &in_file(&format!("# {name}\n\n{key}\n")),
            );
        }
        let record = holding(
            &whose().plugin,
            &["docs.read", "mirror.out", "mirror.in", "secrets.pass"],
        );
        let (paths, root) = (held(&room.session).paths.clone(), room.shown());
        let from = Source {
            toward: Toward::In,
            place: kept::source_of("notes"),
            title: "Notes".into(),
            mark: root.to_string_lossy().into_owned(),
            kind: SourceKind::Folder,
            stays: true,
        };
        let says = |word| {
            let told =
                Readers::in_a_round(&paths, &Outlets::now(&record), (Toward::In, true)).unwrap();
            crate::plugins::kept::passing::says(
                &paths.private(),
                &record.id,
                (&from, None),
                word,
                &told,
            );
        };
        says(Word::AsIs);
        let (given, passes) = (RefCell::new(Vec::new()), Cell::new(true));
        let without = holding(&whose().plugin, &["docs.read", "mirror.out", "mirror.in"]);
        let goes = |taken: bool| {
            round(&Ground {
                session: &room.session,
                machine: &room.machine,
                on: &|look| room.on(look),
                standing: &|_| Some(if passes.get() { &record } else { &without }.clone()),
                before: &|_, _| BTreeSet::new(),
                wrote: &|_| (),
                forms: &room.forms,
                ask: &|_, piece| {
                    given.borrow_mut().push(piece.text.contains(key));
                    if taken {
                        match by_word {
                            true => says(Word::Covered),
                            false => passes.set(false),
                        }
                    }
                    quoted(piece)
                },
            })
        };
        goes(true);
        assert_eq!(given.take(), [true], "the other one is not given any more");
        goes(false);
        goes(false);
        assert_eq!(given.take(), [false, false]);
        assert!(docs.iter().all(|one| !room.body(*one).contains(key)));
    }
}

#[test]
fn a_file_its_plugin_cannot_turn_waits_alone_and_is_not_asked_about_again() {
    let room = Room::shaped(BOTH);
    let ids = ["One", "Two"].map(|one| room.doc(&format!("# {one}\n\nFirst.\n")));
    went(&room);
    went(&room);
    room.writes("One.log", "nobody knows this\n");
    room.writes("Two.log", &in_file("# Two\n\nSecond.\n"));
    went(&room);
    let asked = room.shapes.borrow().len();
    let acts = |room: &Room| -> BTreeMap<String, Act> {
        let stood = room.round().stood.into_iter();
        let named = |at: &Path| at.file_name().unwrap().to_string_lossy().into_owned();
        stood.map(|one| (named(&one.at), one.act)).collect()
    };
    let now = acts(&room);
    assert_eq!(now["One.log"], Act::Wait(Why::Unshaped));
    assert_eq!(now["Two.log"], Act::Bring);
    assert_eq!(acts(&room)["One.log"], Act::Wait(Why::Unshaped));
    assert_eq!(room.shapes.borrow().len(), asked);
    assert_eq!(room.body(ids[0]), "# One\n\nFirst.\n");
    assert_eq!(room.body(ids[1]), "# Two\n\nSecond.\n");
}

#[test]
fn what_is_taken_away_while_others_are_asked_for_is_not_handed_over() {
    let put_away = |room: &Room, id: DocId| {
        held(&room.session).commit(Op::DocArchive { id }).unwrap();
    };
    let no_folder = |room: &Room, _: DocId| std::fs::remove_file(room.given(&whose())).unwrap();
    type Goes<'a> = &'a dyn Fn(&Room, DocId);
    let ways: [Goes<'_>; 2] = [&put_away, &no_folder];
    for taken in ways {
        let room = Room::shaped(BOTH);
        room.doc("# One\n\nFirst.\n");
        let two = room.doc("# Two\n\nFirst.\n");
        // The first look is before anything, and each one asked for is one more.
        room.round_as(3, || taken(&room, two));
        let asked = room.shapes.borrow();
        assert_eq!(asked.len(), 1);
        assert!(asked[0].contains("One"));
    }
}

#[test]
fn with_its_page_shut_its_files_wait_and_no_round_follows_another() {
    let room = Room::shaped(BOTH);
    room.doc("# One\n\nFirst.\n");
    room.awake.set(false);
    for _ in 0..3 {
        assert_eq!(went(&room), (vec![Act::Wait(Why::Moving)], false));
    }
    room.awake.set(true);
    assert!(went(&room).1);
    assert_eq!(went(&room), (vec![Act::Write], false));
}

#[test]
fn a_file_written_after_it_was_turned_waits_for_what_it_says_now() {
    let room = Room::shaped(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    went(&room);
    went(&room);
    room.writes("One.log", &in_file("# One\n\nSecond.\n"));
    went(&room);
    room.writes("One.log", &in_file("# One\n\nThird.\n"));
    assert_eq!(went(&room), (vec![Act::Wait(Why::Moving)], true));
    assert_eq!(room.body(id), "# One\n\nFirst.\n");
    assert_eq!(went(&room), (vec![Act::Bring], false));
    assert_eq!(room.body(id), "# One\n\nThird.\n");
}

#[test]
fn the_window_is_told_of_a_document_that_took_words_from_outside_and_of_no_other() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    room.doc("# Two\n\nFirst.\n");
    let told = RefCell::new(Vec::new());
    let ran = || {
        let tell = |one| told.borrow_mut().push(one);
        room.ran(&|one| Some(every_way(one)), &|_, _| BTreeSet::new(), &tell)
    };
    ran();
    assert!(told.borrow().is_empty());
    room.writes("One.md", "# One\n\nTheirs.\n");
    ran();
    let file = held(&room.session).state.docs[&id].file.clone();
    let one = Stirred::of(&file, "# One\n\nFirst.\n", "# One\n\nTheirs.\n");
    assert_eq!(*told.borrow(), [one]);
}

#[test]
fn words_from_outside_are_told_as_such_and_what_the_document_said_is_kept() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    room.round();
    room.writes("One.md", "# One\n\nTheirs.\n");
    room.round();
    let now = held(&room.session);
    let kept = &now.state.docs[&id];
    let signs = tisty_core::model::Hand::Mirror("one.example/notes/notes".into());
    assert!(kept.hands.contains(&signs), "{:?}", kept.hands);
    let was = docs::print_of_text("# One\n\nFirst.\n");
    let before = tisty_core::history::read(now.paths.data(), &kept.file, &was);
    assert_eq!(before.unwrap(), "# One\n\nFirst.\n");
}

#[test]
fn a_plugin_that_is_off_leaves_all_as_it_is_on_both_sides() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    room.round();
    room.types(id, "# One\n\nSecond.\n");
    let told = room.round_with(&|_| None);
    assert!(told.stood.is_empty() && told.files.is_empty());
    assert_eq!(whys(&told), [Why::Off]);
    assert_eq!(room.says("One.md").unwrap(), "# One\n\nFirst.\n");
    assert_eq!(
        room.acts(),
        [Act::Write],
        "on again, it goes on where it was"
    );
}

#[test]
fn a_plugin_put_out_between_the_look_and_the_write_writes_nothing() {
    let room = Room::new(BOTH);
    room.doc("# One\n\nFirst.\n");
    let seen = Cell::new(0);
    let told = room.round_with(&|one| {
        seen.set(seen.get() + 1);
        (seen.get() == 1).then(|| every_way(one))
    });
    assert_eq!(acts(told), [Act::Wait(Why::Off)]);
    assert!(seen.get() > 1);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn one_put_out_once_it_was_let_go_on_still_brings_nothing() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    room.round();
    room.writes("One.md", "# One\n\nTheirs.\n");
    let seen = Cell::new(0);
    let told = room.round_with(&|one| {
        seen.set(seen.get() + 1);
        (seen.get() < 3).then(|| every_way(one))
    });
    assert_eq!(acts(told), [Act::Wait(Why::Off)]);
    assert_eq!(seen.get(), 3);
    assert_eq!(room.body(id), "# One\n\nFirst.\n");
}

#[test]
fn a_permission_taken_back_stops_it_before_and_halfway() {
    let room = Room::new(BOTH);
    room.doc("# One\n\nFirst.\n");
    let fewer = || holding("one.example", &["docs.read", "mirror.out"]);
    let told = room.round_with(&|_| Some(holding("one.example", &["docs.read"])));
    assert!(told.stood.is_empty());
    assert_eq!(whys(&told), [Why::Unagreed]);
    let seen = Cell::new(0);
    let told = room.round_with(&|one| {
        seen.set(seen.get() + 1);
        Some(match seen.get() {
            1 => every_way(one),
            _ => fewer(),
        })
    });
    assert_eq!(acts(told), [Act::Wait(Why::Unagreed)]);
    assert_eq!(room.says("One.md"), None);
}

/// One whose piece names a script the person approved, with the yes to its change given, and what plugin and script are.
fn naming_a_script() -> (Housed<Room>, Installed, &'static str) {
    let name = Cell::new("");
    let mine = Whose {
        plugin: RUNS.to_owned(),
        loose: false,
    };
    let may = [
        "docs.read",
        "mirror.out",
        "mirror.runnable",
        "processes.keep",
    ];
    let record = holding(RUNS, &may);
    let room = Housed::new(|at| {
        let mut room = Room::given_a_place(at, OUT_ALONE);
        room.machine = tisty_core::machine::here().unwrap();
        let given = std::fs::read_to_string(room.given(&whose())).unwrap();
        let given = given.replace("[\"out\"]", "[\"out\",\"runnable\"]");
        std::fs::write(room.given(&mine), given).unwrap();
        name.set(approves(&held(&room.session).paths, RUNS));
        room.doc("\"{check}\"\n");
        let to = json!([{
            "place": "notes", "path": "s.json", "takes": "body",
            "part": { "kind": "key", "at": "run" },
            "calls": [{ "instead": "{check}", "script": name.get() }],
        }]);
        let args = json!({ "mirrors": [{
            "mirror": "notes", "way": "out", "to": to, "from": { "every": { "folder": room.folder } },
        }] });
        set_by_the_person(&room.session, &record, args, &|look| room.on(look));
        room
    });
    let told = room.round_with(&|_| Some(record.clone()));
    assert_eq!(acts(told), [Act::Wait(Why::Asks)]);
    let (laid, home) = (room.laid(&record), room.home());
    let thing = laid.due[0].thing();
    room.book(|book| {
        let seen = mirror::foresee(&home, book, std::slice::from_ref(&thing));
        let yes = Answer {
            keep: Side::Doc,
            here: seen[0].here.clone().unwrap(),
            there: None,
            anew: false,
        };
        book.answer(thing.spot(), yes);
    });
    (room, record, name.get())
}

#[test]
fn a_script_whose_yes_is_taken_back_halfway_is_not_written_and_its_piece_waits() {
    let (room, record, name) = naming_a_script();
    let home = held(&room.session).paths.plugins();
    let looks = Cell::new(0);
    let told = room.round_with(&|_| {
        looks.set(looks.get() + 1);
        if looks.get() == 2 {
            scripts::forget(&home, RUNS, name).unwrap();
        }
        Some(record.clone())
    });
    assert_eq!(acts(told), [Act::Wait(Why::Unapproved)]);
    assert_eq!(room.says("s.json"), None);
    let told = room.round_with(&|_| Some(record.clone()));
    assert_eq!(whys(&told), [Why::Unapproved]);

    approves(&held(&room.session).paths, RUNS);
    let told = room.round_with(&|_| Some(record.clone()));
    assert_eq!(acts(told), [Act::Write]);
    assert!(room.says("s.json").unwrap().contains("run-script"));
}

#[test]
fn a_line_that_is_another_one_by_the_time_it_is_written_waits_and_writes_nothing() {
    let (room, record, _) = naming_a_script();
    let (laid, home) = (room.laid(&record), room.home());
    let due = &laid.due[0];
    let thing = due.thing();
    let writes = |lines: Vec<Line>| {
        let ground = Ground {
            session: &room.session,
            machine: &room.machine,
            on: &|look| room.on(look),
            standing: &|_| Some(record.clone()),
            before: &|_, _| BTreeSet::new(),
            wrote: &|_| (),
            forms: &room.forms,
            ask: &|_, _| unreachable!(),
        };
        let mut book = Book::open(&home, &room.machine).unwrap();
        let owners = owners(&held(&room.session).state, &book);
        let named = (
            thing.from.to_owned(),
            thing.doc.to_owned(),
            thing.at.clone(),
        );
        let began = Began {
            ways: thing.ways,
            new: false,
            lines,
        };
        let mut table = Table {
            ground: &ground,
            owners: &owners,
            roots: BTreeMap::from([(thing.from.to_owned(), thing.root.to_owned())]),
            began: BTreeMap::from([(named, began)]),
            last: None,
            born: false,
        };
        let stood = mirror::round(&home, &mut book, std::slice::from_ref(&thing), &mut table);
        stood.into_iter().map(|one| one.act).collect::<Vec<_>>()
    };
    let mut before = due.lines().to_vec();
    before[0].1 = mirror::Given::Text("moved".to_owned());
    assert_eq!(writes(before), [Act::Wait(Why::Moving)]);
    assert_eq!(room.says("s.json"), None);
    assert_eq!(writes(due.lines().to_vec()), [Act::Write]);
}

#[test]
fn the_history_gives_who_brings_a_file_what_a_round_wrote_over() {
    let room = Room::asked(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    room.goes();
    for words in ["# One\n\nSecond.\n", "# One\n\nThird.\n"] {
        room.types(id, words);
        room.goes();
    }
    assert_eq!(room.says("One.md").unwrap(), "# One\n\nThird.\n");

    let past = |permissions: &[&str], name: &str, of: serde_json::Value| {
        let who = holding(&whose().plugin, permissions);
        crate::plugins::calls::history::tests::told(&room.session, &who, name, json!({ "of": of }))
    };
    let reads = ["history.read", "mirror.in", "docs.read"];
    let of = json!({ "place": "notes", "file": "One.md" });
    let said = past(&reads, "history.list", of.clone()).unwrap();
    let all = said["items"].as_array().unwrap();
    let says = |one: &serde_json::Value| {
        let got = past(&reads, "history.get", one["of"].clone()).unwrap();
        got["text"].as_str().unwrap().to_owned()
    };
    let says: Vec<_> = all.iter().map(says).collect();
    assert_eq!(says, ["# One\n\nSecond.\n", "# One\n\nFirst.\n"]);

    let alone = past(&["history.read", "mirror.in"], "history.list", of).unwrap();
    assert_eq!(alone["items"], said["items"], "docs.read adds nothing");
}

#[test]
fn a_folder_it_stops_seeing_halfway_is_written_no_more_though_the_document_is_seen() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    let below = Ulid::generate();
    let d = FolderAdd {
        name: "Below".into(),
        order: "a0".into(),
        parent: Some(room.folder),
        icon: None,
        color: None,
        computer: None,
    };
    let moved = Filed {
        folder: Some(Some(below)),
        page_of: None,
        order: None,
    };
    let ops = [Op::FolderAdd { id: below, d }, Op::DocMove { id, d: moved }];
    held(&room.session).commit_all(ops.into()).unwrap();
    let mut less = serde_json::to_value(every_way(&whose())).unwrap();
    for all in ["declared", "granted"] {
        less[all][0]["reach"] = json!({ "folder": below.to_string() });
    }
    let less = Installed::read(less.to_string().as_bytes()).unwrap();
    {
        let now = held(&room.session);
        assert!(StandsNow::of(&less).reaches(&now.state, &now.state.docs[&id], "mirror.out"));
    }
    let seen = Cell::new(0);
    let told = room.round_with(&|one| {
        seen.set(seen.get() + 1);
        Some(match seen.get() {
            1 => every_way(one),
            _ => less.clone(),
        })
    });
    assert_eq!(acts(told), [Act::Wait(Why::Moving)]);
    assert_eq!(room.says("One.md"), None);
}

/// Without one of its ways, taken from the plugin or from what it may do in the place.
fn with_no(room: &Room, out: bool, in_the_place: bool) -> Vec<Act> {
    if in_the_place {
        let left = Ways {
            out: !out,
            back: out,
        };
        room.gives_for(&whose(), &room.out, left);
        let told = acts(room.round());
        room.gives(&whose(), &room.out);
        return told;
    }
    let left = if out { "mirror.in" } else { "mirror.out" };
    acts(room.round_with(&|one| Some(holding(&one.plugin, &["docs.read", left]))))
}

#[test]
fn what_is_taken_back_stops_its_way_alone_and_nothing_is_lost_once_it_is_given_again() {
    const BASE: &str = "# One\n\nFirst.\n\nSecond.\n";
    const MINE: &str = "# One\n\nMine.\n\nSecond.\n";
    const THEIRS: &str = "# One\n\nFirst.\n\nTheirs.\n";
    const JOINED: &str = "# One\n\nMine.\n\nTheirs.\n";
    let begun = || {
        let room = Room::new(BOTH);
        let id = room.doc(BASE);
        assert_eq!(room.acts(), [Act::Write]);
        (room, id)
    };
    for place in [false, true] {
        let (room, id) = begun();
        room.types(id, MINE);
        assert_eq!(with_no(&room, false, place), [Act::Write], "it goes out");
        assert_eq!(room.says("One.md").unwrap(), MINE);
        room.writes("One.md", JOINED);
        assert_eq!(with_no(&room, false, place), [Act::Wait(Why::NotBack)]);
        assert_eq!(room.body(id), MINE);
        assert_eq!(room.acts(), [Act::Bring]);
        assert_eq!(room.body(id), JOINED);

        let (room, id) = begun();
        room.writes("One.md", THEIRS);
        assert_eq!(with_no(&room, true, place), [Act::Bring], "it comes in");
        assert_eq!(room.body(id), THEIRS);
        room.types(id, JOINED);
        assert_eq!(with_no(&room, true, place), [Act::Wait(Why::NotOut)]);
        assert_eq!(room.says("One.md").unwrap(), THEIRS);
        assert_eq!(room.acts(), [Act::Write]);
        assert_eq!(room.says("One.md").unwrap(), JOINED);

        for out in [false, true] {
            let (room, id) = begun();
            room.types(id, MINE);
            room.writes("One.md", THEIRS);
            assert_eq!(with_no(&room, out, place), [Act::Wait(Why::Both)]);
            assert_eq!(room.body(id), MINE);
            assert_eq!(room.says("One.md").unwrap(), THEIRS);
            assert_eq!(room.acts(), [Act::Weave]);
            assert_eq!(room.body(id), JOINED);
            assert_eq!(room.says("One.md").unwrap(), JOINED);
        }

        let (room, id) = begun();
        room.types(id, "# Other\n\nFirst.\n");
        assert_eq!(with_no(&room, true, place), [Act::Wait(Why::NotOut)]);
        assert_eq!(
            room.says("One.md").as_deref(),
            Some(BASE),
            "nothing is taken away"
        );
        assert_eq!(room.says("Other.md"), None);
    }
}

#[test]
fn a_place_with_no_folder_here_waits_and_one_that_moved_halfway_is_not_written() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let forget = || std::fs::remove_file(room.given(&whose())).unwrap();
    forget();
    let told = room.round();
    assert!(told.stood.is_empty());
    assert_eq!(whys(&told), [Why::Unchosen]);

    room.gives(&whose(), &room.out);
    let other = tempfile::Builder::new().prefix("other").tempdir().unwrap();
    let told = room.round_as(2, || room.gives(&whose(), other.path()));
    assert_eq!(acts(told), [Act::Wait(Why::Moved)]);
    assert_eq!(std::fs::read_dir(&other).unwrap().count(), 0);

    room.gives(&whose(), &room.out);
    let told = room.round_as(2, forget);
    assert_eq!(acts(told), [Act::Wait(Why::Unchosen)]);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn without_a_yes_on_this_computer_nothing_goes_out() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let name = held(&room.session).state.mirrors().next().unwrap().name();
    room.book(|book| book.grant(&name, None));
    assert_ne!(room.acts(), [Act::Write]);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn a_mirror_taken_away_halfway_writes_nothing_more() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let told = room.round_as(2, || room.sets(None));
    assert_eq!(acts(told), [Act::Wait(Why::Unagreed)]);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn one_taken_away_in_another_tisty_halfway_writes_nothing_more() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let other = Room::at(&room.at, &room.out, OUT_ALONE);
    let told = room.round_as(2, || other.sets(None));
    assert_eq!(acts(told), [Act::Wait(Why::Unagreed)]);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn a_turn_nobody_can_take_is_told_and_not_taken_for_another_tisty() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    std::fs::create_dir_all(room.home().join(TURN)).unwrap();
    let ran = room.goes();
    assert!(matches!(ran, Ran::Stuck(Stuck::Unread)), "{ran:?}");
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn a_file_left_halfway_that_cannot_go_back_is_not_written_and_another_is() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    room.doc("# Two\n\nFirst.\n");
    let cut = room.waits_halfway("One.md");
    assert_eq!(room.acts(), [Act::Wait(Why::NoPlace), Act::Write]);
    assert!(room.says("One.md").is_none() && room.says("Two.md").is_some());

    std::fs::write(cut.join("note.json"), json!({ "v": 99 }).to_string()).unwrap();
    let ran = room.goes();
    assert!(matches!(ran, Ran::Stuck(Stuck::Unread)), "{ran:?}");
}

#[test]
fn a_file_left_halfway_that_says_what_its_document_does_brings_nothing_once_it_goes_back() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nSecond.\n");
    room.writes("One.md", "# One\n\nSecond.\n");
    let was = Some("# One\n\nFirst.\n");
    room.cut("One.md", &room.at.join("away"), was);
    assert_eq!(room.acts(), [Act::Wait(Why::NoPlace)]);
    let said = "# One\n\nSecond.\n";
    assert_eq!(room.says("One.md").as_deref(), Some(said));

    room.cut("One.md", &room.shown(), was);
    room.round();
    assert_eq!(room.says("One.md").as_deref(), was);
    assert_eq!(room.body(id), "# One\n\nSecond.\n");
}

#[test]
fn a_pause_said_halfway_is_heard() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let name = held(&room.session).state.mirrors().next().unwrap().name();
    let told = room.round_as(1, || {
        room.book(|book| {
            let all = Pause {
                mirror: name.clone(),
                doc: None,
                place: None,
            };
            book.pause(all, true);
        });
    });
    assert_eq!(acts(told), [Act::Wait(Why::Paused)]);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn a_document_taken_out_on_another_computer_stands_still_here_until_it_is_let_back() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    assert_eq!(room.acts(), [Act::Write]);
    let hears = |out: bool| {
        let mut now = held(&room.session);
        let what = Pause {
            mirror: now.state.mirrors().next().unwrap().name(),
            doc: Some(id.to_string()),
            place: None,
        };
        let by = now.store.device().clone();
        let ops = (now.state).releasing(&by, Timestamp::now(), &whose(), (&[what], out));
        now.commit_all(ops.unwrap()).unwrap();
    };
    hears(true);
    room.types(id, "# One\n\nSecond.\n");
    assert_eq!(room.acts(), [Act::Wait(Why::Paused)]);
    assert_eq!(room.says("One.md").unwrap(), "# One\n\nFirst.\n");
    hears(false);
    assert_eq!(room.acts(), [Act::Wait(Why::Both)]);
    assert_eq!(room.says("One.md").unwrap(), "# One\n\nFirst.\n");
}

#[test]
fn what_the_person_typed_meanwhile_is_not_written_over() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    room.round();
    room.writes("One.md", "# One\n\nTheirs.\n");
    let told = room.round_as(2, || room.types(id, "# One\n\nMine.\n"));
    assert_eq!(acts(told), [Act::Wait(Why::Moving)]);
    assert_eq!(room.body(id), "# One\n\nMine.\n");
    assert_eq!(room.says("One.md").unwrap(), "# One\n\nTheirs.\n");
}

#[test]
fn words_that_would_make_it_another_kind_of_document_stay_outside() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    room.round();
    for head in ["diary: on", "kind: other.plugin/board"] {
        room.writes("One.md", &format!("---\n{head}\n---\n# One\n\nTheirs.\n"));
        let told = acts(room.round());
        assert_ne!(told, [Act::Bring], "{head}");
        assert_eq!(room.body(id), "# One\n\nFirst.\n", "{head}");
    }
}

#[test]
fn a_book_nobody_can_read_moves_nothing() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    std::fs::write(room.home().join("book.json"), "{").unwrap();
    let ran = room.goes();
    assert!(matches!(ran, Ran::Stuck(Stuck::Unread)), "{ran:?}");
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn what_goes_before_a_round_may_change_the_book() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let name = held(&room.session).state.mirrors().next().unwrap().name();
    let all = Pause {
        mirror: name,
        doc: None,
        place: None,
    };
    let told = room.round_after(&|seen, home| {
        assert_eq!(seen.state().mirrors().count(), 1);
        Book::change(home, MACHINE, |book| book.pause(all.clone(), true)).unwrap();
        BTreeSet::new()
    });
    assert_eq!(acts(told), [Act::Wait(Why::Paused)]);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn a_mirror_that_is_not_in_order_stands_still_and_that_of_another_plugin_goes_on() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let other = Whose {
        plugin: "two.example".into(),
        loose: false,
    };
    let mut union = room.union();
    union.to[0].at = "two/{title}.md".into();
    room.sets_of(&other, Some(union));
    room.gives(&other, &room.out);
    room.agree();
    let first = tisty_core::api::syncing::mirror::named(&whose(), "notes");
    let told = room.round_after(&|_, _| [first.clone(), "gone.example/x".into()].into());
    assert_eq!(told.unready, ["one.example".to_owned()].into());
    assert_eq!(acts(told), [Act::Write]);
    assert_eq!(room.says("One.md"), None);
    assert!(room.says("two/One.md").is_some());
    let told = room.round_after(&|_, _| BTreeSet::new());
    assert!(told.unready.is_empty());
    assert!(room.says("One.md").is_some());
}

#[test]
fn a_place_that_is_not_in_order_stands_still_and_one_that_is_away_is_not_told() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let mirror = mirror::named(&whose(), "notes");
    let told = room.round_after(&|_, _| [mirror::signed(&mirror, "notes")].into());
    assert_eq!(told.unready, ["one.example".to_owned()].into());
    assert_eq!(room.says("One.md"), None);
    let told = room.round_after(&|_, _| [mirror::signed(&mirror, "away")].into());
    assert!(told.unready.is_empty());
    assert!(room.says("One.md").is_some());
}

#[test]
fn a_file_of_one_that_is_not_in_order_is_not_for_another_to_take() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let other = Whose {
        plugin: "two.example".into(),
        loose: false,
    };
    room.sets_of(&other, Some(room.union()));
    room.gives(&other, &room.out);
    room.agree();
    let first = tisty_core::api::syncing::mirror::named(&whose(), "notes");
    let told = room.round_after(&|_, _| [first.clone()].into());
    assert!(told.stood.is_empty());
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn a_file_that_stands_still_is_not_taken_away_though_its_document_has_another() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let mut union = room.union();
    let mut second = union.to[0].clone();
    second.at = "two/{title}.md".into();
    union.to.push(second);
    room.sets(Some(union));
    room.agree();
    assert_eq!(room.acts(), [Act::Write, Act::Write]);

    let other = Whose {
        plugin: "two.example".into(),
        loose: false,
    };
    room.sets_of(&other, Some(room.union()));
    room.gives(&other, &room.out);
    room.agree();
    let theirs = mirror::named(&other, "notes");
    room.round_after(&|_, _| [theirs.clone()].into());
    assert!(room.says("One.md").is_some() && room.says("two/One.md").is_some());

    room.sets_of(&other, None);
    room.waits_halfway("One.md");
    room.goes();
    assert!(room.says("One.md").is_some() && room.says("two/One.md").is_some());
}

#[test]
fn a_file_a_document_left_stays_while_it_is_halfway() {
    let room = Room::new(OUT_ALONE);
    let id = room.doc("# One\n\nFirst.\n");
    room.round();
    room.waits_halfway("One.md");
    room.types(id, "# Two\n\nFirst.\n");
    room.goes();
    assert!(room.says("One.md").is_some() && room.says("Two.md").is_some());
}

#[test]
fn what_is_outside_is_looked_at_anew_for_each_file() {
    let room = Room::new(OUT_ALONE);
    for name in ["One", "Two"] {
        room.doc(&format!("# {name}\n\nFirst.\n"));
    }
    assert_eq!(room.acts(), [Act::Write, Act::Write]);
    assert_eq!(room.looks.get(), 3);
}

#[test]
fn the_folders_of_a_distribution_are_not_listened_to() {
    let (here, linux) = (Path::new("here"), Path::new("linux"));
    let (one, two) = (here.join("a.md"), linux.join("a.md"));
    let all = [(here, one.as_path(), false), (linux, two.as_path(), true)];
    let told = heard(all.into_iter());
    assert_eq!(told, [(here.to_owned(), vec![one.clone()])].into());
}

#[test]
fn a_round_tells_whether_the_book_is_another() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    assert!(room.round().noted);
    assert!(!room.round().noted);
}

// Started by the tests below in a process of its own: it ends right before the file it is told not to write.
#[test]
#[ignore = "run by another test"]
fn a_round_of_another_process() {
    let at = PathBuf::from(std::env::var(HOUSE).unwrap());
    let before: usize = std::env::var(WRITES).unwrap().parse().unwrap();
    let out = PathBuf::from(std::env::var(AWAY).unwrap());
    let room = Room::at(&at, &out, OUT_ALONE);
    room.round_as(before + 2, || {
        println!("\nHALFWAY");
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
        std::process::abort();
    });
}

#[test]
fn two_at_once_never_go_and_one_that_ends_halfway_is_picked_up() {
    use std::io::{BufRead, BufReader, Write};
    let room = Room::new(OUT_ALONE);
    for name in ["One", "Two", "Three"] {
        room.doc(&format!("# {name}\n\nFirst.\n"));
    }
    let mut other = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--nocapture", "a_round_of_another_process"])
        .env(HOUSE, &room.at)
        .env(AWAY, &room.out)
        .env(WRITES, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let said = BufReader::new(other.stdout.take().unwrap());
    assert!(said.lines().any(|line| line.unwrap() == "HALFWAY"));
    let written = || std::fs::read_dir(&room.out).unwrap().count();
    assert_eq!(written(), 1);

    let ran = room.goes();
    assert!(matches!(ran, Ran::Busy), "{ran:?}");
    assert_eq!(written(), 1);

    other.stdin.take().unwrap().write_all(b"\n").unwrap();
    other.wait().unwrap();
    room.round();
    assert_eq!(written(), 3);
    assert_eq!(room.acts(), [Act::Rest, Act::Rest, Act::Rest]);
}

#[path = "comes_test.rs"]
mod comes;

fn chooses(room: &Room, asking: Asking) {
    let state = held(&room.session).state.clone();
    let one = state.mirrors().next().unwrap();
    room.book(|book| {
        let mut grant = book.granted(&one.name(), &one.print()).unwrap().clone();
        grant.asking = Some(asking);
        book.grant(&one.name(), Some(grant));
    });
}

fn told_by(room: &Room) -> Vec<String> {
    let said = room.round().alone.into_iter();
    said.filter(|(_, did)| !did.is_empty())
        .map(|((_, mirror), did)| format!("{mirror}: {}", did.said("en")))
        .collect()
}

#[test]
fn a_round_tells_once_what_a_mirror_did_by_itself_and_only_to_whom_asked_for_it() {
    for (asking, told) in [(Asking::Tells, true), (Asking::Free, false)] {
        let room = Room::new(BOTH);
        chooses(&room, asking);
        let all = ["One", "Two", "Three"].map(|one| room.doc(&format!("# {one}\n\nFirst.\n")));
        let did = "notes: Brought “Notes” up to date without asking you.";
        let says = |what: &str| match told {
            true => vec![format!("{did} {what}")],
            false => Vec::new(),
        };
        assert_eq!(told_by(&room), says("Files changed: 3."));
        assert!(told_by(&room).is_empty(), "nothing changed");
        room.writes("One.md", "# One\n\nMine.\n");
        assert_eq!(told_by(&room), says("Documents changed: 1."));
        room.types(all[1], "# Other\n\nFirst.\n");
        assert_eq!(
            told_by(&room),
            says("Files changed: 2."),
            "the one it left behind counts"
        );
    }
}

#[test]
fn what_the_person_just_said_yes_to_is_nothing_it_did_by_itself() {
    let room = Room::new(BOTH);
    let doc = room.doc("# One\n\nFirst.\n");
    chooses(&room, Asking::Tells);
    room.round();
    room.writes("Two.md", "# Two\n\nAnother.\n");
    room.types(doc, "# Two\n\nFirst.\n");
    assert!(told_by(&room).is_empty(), "it waits");
    let (laid, home) = (room.laid(&every_way(&whose())), room.home());
    let thing = laid.due[0].thing();
    room.book(|book| {
        let seen = mirror::foresee(&home, book, std::slice::from_ref(&thing));
        let yes = Answer {
            keep: Side::Doc,
            here: seen[0].here.clone().unwrap(),
            there: seen[0].there.clone(),
            anew: false,
        };
        book.answer(thing.spot(), yes);
    });
    let told = room.round();
    let did: Vec<Act> = told.stood.iter().map(|one| one.act).collect();
    assert_eq!(did, [Act::Write, Act::Leave]);
    assert!(told.alone.values().all(Did::is_empty));
}
