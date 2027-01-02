use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use serde_json::json;
use tisty_core::api::syncing::agents::Kind;
use tisty_core::api::syncing::mirror::named as called;

use super::*;
use crate::answers::agents_readers::{readers_said, theirs_chosen};
use crate::answers::agents_sync::tests::{HERE, Room as Old61, doc_here, doc_in, put, room};
use crate::answers::agents_sync::{round_here, turned};
use crate::plugins::asking::placed::testing::CALLED;
use crate::plugins::kept::mirrors::going_over::busy;
use crate::plugins::kept::placed::{read, standing::Linux};
use crate::plugins::running::mirrors::forming::Forms;
use crate::plugins::running::mirrors::shape::Unshaped;
use crate::plugins::running::mirrors::turn::{Ground as Round, Ran, Told, round};

pub(super) const ALL: &[&str] = &[
    "docs.read",
    "docs.write",
    "mirror.out",
    "mirror.in",
    "mirror.obeyed",
    "mirror.runnable",
    "ui.cards",
];

pub(super) fn agents_of(api: &str, provenance: &str, permissions: &[&str]) -> Installed {
    let all: Vec<_> = (permissions.iter())
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = json!({
        "id": "agents", "name": "Agents", "version": "1.1.0", "api": api, "print": "abc",
        "provenance": provenance, "declared": all, "granted": all,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

pub(super) fn next() -> Installed {
    agents_of("1.1.0", "reviewed-to-change-tisty", ALL)
}

/// The switches go by the name of this computer, whatever they are told.
pub(super) fn machine() -> String {
    tisty_core::machine::here().unwrap()
}

pub(super) type Files = BTreeMap<PathBuf, Vec<u8>>;

fn files_in(under: &Path, all: &mut Files) {
    for entry in std::fs::read_dir(under).into_iter().flatten().flatten() {
        let at = entry.path();
        match at.is_dir() {
            true => files_in(&at, all),
            false => {
                all.insert(at.clone(), std::fs::read(&at).unwrap_or_default());
            }
        }
    }
}

pub(super) struct Lab {
    pub(super) session: Mutex<Session>,
    pub(super) homes: Homes,
    pub(super) home: PathBuf,
    pub(super) record: RefCell<Option<Installed>>,
    pub(super) tries: Tries,
    looks: Cell<usize>,
    _tmp: tempfile::TempDir,
}

impl Lab {
    pub(super) fn of(room: Old61) -> Self {
        let at = agents::folder(room.session.paths.data()).join("ledger.json");
        if let Ok(said) = std::fs::read_to_string(&at) {
            std::fs::write(&at, said.replace(HERE, &machine())).unwrap();
        }
        Self {
            session: Mutex::new(room.session),
            homes: room.homes,
            home: room.home,
            record: RefCell::new(Some(next())),
            tries: Tries::default(),
            looks: Cell::new(0),
            _tmp: room._tmp,
        }
    }

    pub(super) fn paths(&self) -> Paths {
        held(&self.session).paths.clone()
    }

    pub(super) fn with<T>(&self, how: impl FnOnce(&Crossing<'_>) -> T) -> T {
        how(&Crossing {
            session: &self.session,
            machine: &machine(),
            homes: &self.homes,
            on: &|look| self.on(look),
            standing: &|_| self.record.borrow().clone(),
            called: CALLED,
            tries: &self.tries,
        })
    }

    pub(super) fn on(&self, look: Look<'_>) {
        self.looks.set(self.looks.get() + 1);
        let linux = Linux {
            registered: &Vec::new,
            running: &Vec::new,
            inside: &|_| None,
        };
        look(&Computer::with(
            self.home.clone(),
            &|_| None,
            &|_| false,
            linux,
        ));
    }

    pub(super) fn goes(&self) -> Crossed {
        self.with(|one| one.goes())
    }

    /// A round of the mirrors, as Tisty goes round.
    pub(super) fn mirrors(&self) -> Told {
        let forms = RefCell::new(Forms::default());
        let ran = round(&Round {
            session: &self.session,
            machine: &machine(),
            on: &|look| self.on(look),
            standing: &|_| self.record.borrow().clone(),
            before: &|seen, home| self.with(|one| one.before(seen, home)),
            wrote: &|_| (),
            forms: &forms,
            ask: &|_, _| Err(Unshaped::Shut),
        });
        let told = match ran {
            Ran::Done(told) => told,
            Ran::Nothing => Told::default(),
            _ => panic!("no round went"),
        };
        self.with(|one| one.after());
        told
    }

    pub(super) fn old_round(&self) {
        round_here(&mut held(&self.session), &self.homes, &machine()).unwrap();
    }

    pub(super) fn ledger(&self) -> Ledger {
        Ledger::whole(self.paths().data(), &machine()).unwrap()
    }

    pub(super) fn ledger_at(&self) -> PathBuf {
        agents::folder(self.paths().data()).join("ledger.json")
    }

    pub(super) fn waits(&self) -> bool {
        busy(&self.tries, (self.paths().data(), &machine()), &next())
    }

    pub(super) fn over(&self) -> bool {
        self.ledger().went_over()
    }

    pub(super) fn book(&self) -> Book {
        Book::open(&self.paths().mirrors(), &machine()).unwrap()
    }

    pub(super) fn says(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.home.join(name)).ok()
    }

    /// Every byte of Tisty and of the folders of the assistants.
    pub(super) fn files(&self) -> Files {
        let mut all = Files::new();
        files_in(self._tmp.path(), &mut all);
        all
    }

    /// What the assistants read.
    pub(super) fn theirs(&self) -> Files {
        let mut all = Files::new();
        files_in(&self.home, &mut all);
        all
    }

    pub(super) fn places(&self) -> Vec<String> {
        let all = read(&self.paths().private(), "agents").unwrap();
        let known = agents::links().places.into_keys();
        known.filter(|one| all.get(one).is_some()).collect()
    }

    pub(super) fn types(&self, was: &str, now: &str) {
        let mut session = held(&self.session);
        let docs = session.paths.docs();
        let says = |file: &str| tisty_core::docs::read(&docs, file).unwrap();
        let mut all = session.state.docs.values().map(|one| one.file.clone());
        let file = all.find(|one| says(one).contains(was)).unwrap();
        let body = says(&file).replace(was, now);
        crate::answers::papers::written_by_hand(&mut session, file, body, None, None).unwrap();
    }
}

/// What 1.61 left: a yes, and a rule of each assistant written by the old round.
pub(super) fn from_1_61() -> Lab {
    let mut room = room();
    room.bring(&[
        ".claude/CLAUDE.md",
        ".claude/rules/tone.md",
        ".codex/AGENTS.md",
        ".copilot/copilot-instructions.md",
    ]);
    let lab = Lab::of(room);
    lab.old_round();
    lab
}

#[test]
fn off_or_still_1_0_nothing_moves_and_no_byte_changes() {
    let official = "reviewed-to-change-tisty";
    let all = [
        None,
        Some(agents_of("1.0.0", official, ALL)),
        Some(agents_of("1.0.0", official, &["ui.cards"])),
        Some(agents_of("1.1.0", "loose", ALL)),
    ];
    let lab = from_1_61();
    let was = lab.files();
    for record in all {
        *lab.record.borrow_mut() = record.clone();
        for _ in 0..=TRIES {
            assert_eq!(lab.goes(), Crossed::Settled, "{record:?}");
        }
        assert!(record.is_none_or(|one| {
            let at = lab.paths();
            !busy(&lab.tries, (at.data(), &machine()), &one)
        }));
        assert!(lab.files() == was);
    }
    assert_eq!(lab.looks.get(), 0);

    // The old round goes on as it did.
    lab.types("Tests first.", "Tests last.");
    lab.old_round();
    assert_eq!(
        lab.says(".claude/CLAUDE.md").unwrap(),
        "# Claude\nTests last.\n"
    );
}

#[test]
fn a_computer_the_old_round_never_wrote_in_has_nothing_to_wait_for() {
    let lab = Lab::of(room());
    let was = lab.files();
    assert_eq!(lab.goes(), Crossed::Settled);
    assert!(lab.files() == was);

    // Nor one that only holds the old book of another computer.
    let lab = from_1_61();
    let at = agents::folder(lab.paths().data()).join("ledger.json");
    let said = std::fs::read_to_string(&at).unwrap();
    std::fs::write(&at, said.replace(&machine(), "another-computer")).unwrap();
    let was = lab.files();
    assert_eq!(lab.goes(), Crossed::Settled);
    assert!(!busy(&lab.tries, (lab.paths().data(), &machine()), &next()));
    assert!(lab.files() == was);
}

#[test]
fn what_1_61_wrote_goes_over_with_no_byte_moved_and_goes_on_from_there() {
    let lab = from_1_61();
    let was = lab.theirs();
    let data = lab.paths();
    assert!(busy(&lab.tries, (data.data(), &machine()), &next()));

    assert_eq!(lab.goes(), Crossed::Settled);

    assert!(lab.over());
    assert!(!busy(&lab.tries, (data.data(), &machine()), &next()));
    assert_eq!(lab.places(), ["claude", "codex", "copilot"]);
    assert!(lab.theirs() == was);
    let told = lab.mirrors();
    assert!(told.unready.is_empty());
    assert!(lab.theirs() == was, "the first round has nothing to write");

    lab.types("Tests first.", "Tests last.");
    lab.mirrors();
    assert_eq!(
        lab.says(".claude/CLAUDE.md").unwrap(),
        "# Claude\nTests last.\n"
    );
    let now = lab.files();
    assert_eq!(lab.goes(), Crossed::Settled);
    assert!(lab.files() == now, "done again it says nothing new");
}

#[test]
fn an_assistant_turned_off_goes_over_with_its_folder_and_stays_as_it_was() {
    let lab = from_1_61();
    turned(
        &held(&lab.session),
        &lab.homes,
        &machine(),
        Some("codex"),
        false,
    )
    .map(drop)
    .unwrap();
    lab.types("Codex rules.", "Other rules.");
    lab.old_round();

    assert_eq!(lab.goes(), Crossed::Settled);

    assert!(lab.places().contains(&"codex".to_owned()));
    let main = called(&whose(), "codex-main");
    assert!(lab.book().paused(&main, "any", "codex"));
    lab.mirrors();
    assert_eq!(lab.says(".codex/AGENTS.md").unwrap(), "Codex rules.\n");

    turned(
        &held(&lab.session),
        &lab.homes,
        &machine(),
        Some("codex"),
        true,
    )
    .map(drop)
    .unwrap();
    lab.mirrors();
    assert_eq!(lab.says(".codex/AGENTS.md").unwrap(), "Other rules.\n");
}

/// The last thing it kept before it was cut. The pauses go with the yes of each link, in the same write.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Cut {
    Places,
    Links,
    Book,
    Went,
}

pub(super) fn cut(lab: &Lab, after: Cut) {
    let (paths, machine) = (lab.paths(), machine());
    let at = |name: &str| agents::folder(paths.data()).join(name);
    let was = std::fs::read(at("ledger.json")).unwrap();
    match after {
        Cut::Places => lab.on(&mut |here| {
            let at = (&paths, machine.as_str());
            keep_used(here, &next(), at, CALLED).map(drop).unwrap();
        }),
        Cut::Links => lab.on(&mut |here| {
            let ledger = lab.ledger();
            lab.with(|one| one.opens(here, &next(), &ledger)).unwrap();
        }),
        Cut::Book | Cut::Went => {
            lab.goes();
            std::fs::write(at("ledger.json"), was).unwrap();
            if after == Cut::Book {
                std::fs::remove_file(at("went.json")).unwrap();
            }
        }
    }
}

#[test]
fn cut_anywhere_it_is_as_before_or_over_and_done_again_it_ends_the_same() {
    let whole = from_1_61();
    whole.goes();
    whole.mirrors();
    for after in [Cut::Places, Cut::Links, Cut::Book, Cut::Went] {
        let lab = from_1_61();
        let was = lab.theirs();
        cut(&lab, after);

        assert!(!lab.over());
        lab.mirrors();
        assert!(lab.theirs() == was, "the mirrors stand still");
        lab.types("Tests first.", "Tests last.");
        lab.old_round();
        assert_eq!(
            lab.says(".claude/CLAUDE.md").unwrap(),
            "# Claude\nTests last.\n"
        );
        lab.types("Tests last.", "Tests first.");
        lab.old_round();

        assert_eq!(lab.goes(), Crossed::Settled);
        assert!(lab.over());
        lab.mirrors();
        assert_eq!(lab.places(), whole.places());
        assert!(lab.theirs() == was);
        let signs = |lab: &Lab| {
            let book = lab.book();
            let all = book.rows().map(|row| row.from.clone());
            all.collect::<BTreeSet<_>>()
        };
        assert_eq!(signs(&lab), signs(&whole), "{after:?}");
        assert!(!signs(&lab).is_empty());
    }
}

#[test]
fn a_book_nobody_can_open_now_is_tried_a_few_times_then_told_and_goes_once_it_reads() {
    let lab = from_1_61();
    let at = lab.ledger_at();
    let away = at.with_file_name("away");
    std::fs::rename(&at, &away).unwrap();
    std::fs::create_dir(&at).unwrap();
    let was = lab.theirs();

    for _ in 1..TRIES {
        assert_eq!(lab.goes(), Crossed::Again);
        assert!(lab.waits());
    }
    for _ in 0..2 {
        assert_eq!(lab.goes(), Crossed::Stuck);
        assert!(!lab.waits(), "nothing is left waiting for good");
    }
    lab.mirrors();
    assert!(lab.theirs() == was);
    assert!(at.is_dir(), "left as it was found");

    std::fs::remove_dir(&at).unwrap();
    std::fs::rename(&away, &at).unwrap();
    assert_eq!(lab.goes(), Crossed::Settled);
    assert!(lab.over());
    assert!(lab.theirs() == was);
}

#[test]
fn one_that_breaks_halfway_counts_as_one_that_could_not_go() {
    let lab = from_1_61();
    let was = lab.theirs();
    let breaks = || {
        lab.with(|one| {
            let on = |_: Look<'_>| panic!("the computer could not be looked at");
            Crossing { on: &on, ..*one }.goes()
        })
    };
    for _ in 1..TRIES {
        assert_eq!(breaks(), Crossed::Again);
    }
    assert_eq!(breaks(), Crossed::Stuck);
    assert!(!busy(&lab.tries, (lab.paths().data(), &machine()), &next()));
    assert!(!lab.over() && lab.theirs() == was);

    assert_eq!(lab.goes(), Crossed::Settled);
    assert!(lab.over());
}

#[test]
fn while_another_goes_round_it_waits_and_that_is_no_failure() {
    let lab = from_1_61();
    let other = turn::turn(&lab.paths().mirrors()).unwrap();
    for _ in 0..=TRIES {
        assert_eq!(lab.goes(), Crossed::Again);
    }
    assert!(!lab.over());
    drop(other);
    assert_eq!(lab.goes(), Crossed::Settled);
    assert!(lab.over());
}

#[test]
fn a_folder_that_is_not_there_that_day_goes_over_when_it_is_back() {
    let lab = from_1_61();
    let (codex, away) = (lab.home.join(".codex"), lab.home.join("away"));
    std::fs::rename(&codex, &away).unwrap();

    assert_eq!(lab.goes(), Crossed::Settled);

    assert!(lab.over());
    assert!(!lab.places().contains(&"codex".to_owned()));
    lab.types("Tests first.", "Tests last.");
    lab.types("Codex rules.", "Other rules.");
    let told = lab.mirrors();
    assert!(told.unready.is_empty(), "the rest goes on");
    assert_eq!(
        lab.says(".claude/CLAUDE.md").unwrap(),
        "# Claude\nTests last.\n"
    );

    std::fs::rename(&away, &codex).unwrap();
    assert_eq!(lab.goes(), Crossed::Settled);
    lab.mirrors();
    assert!(lab.places().contains(&"codex".to_owned()));
    assert_eq!(lab.says(".codex/AGENTS.md").unwrap(), "Other rules.\n");
}

#[test]
fn a_skill_the_mirrors_wrote_for_an_assistant_is_never_taken_for_somebody_elses() {
    let mut room = room();
    std::fs::create_dir_all(room.home.join(".kiro")).unwrap();
    std::fs::create_dir_all(room.home.join(".cline")).unwrap();
    room.bring(&[".claude/CLAUDE.md"]);
    doc_here(&mut room, "global", Kind::Skill, "x/SKILL.md", "Body.\n");
    for one in ["kiro", "cline"] {
        crate::answers::agents_readers::reader_let(&room.session, &room.homes, HERE, one, true)
            .unwrap();
    }
    round_here(&mut room.session, &room.homes, HERE).unwrap();
    doc_here(&mut room, "global", Kind::Skill, "y/SKILL.md", "Another.\n");
    doc_here(&mut room, "global", Kind::Skill, "z/SKILL.md", "Mine.\n");
    doc_here(&mut room, "global", Kind::Skill, "z/more.md", "More.\n");
    let lab = Lab::of(room);
    assert_eq!(lab.goes(), Crossed::Settled);
    assert_eq!(lab.says(".kiro/skills/y/SKILL.md"), None);
    put(&lab.home.join(".kiro/skills/z/SKILL.md"), "By hand.\n");

    lab.mirrors();

    let ledger = lab.ledger();
    for folder in [".kiro/skills/y", ".cline/skills/y"] {
        let at = lab.home.join(folder);
        assert_eq!(
            lab.says(&format!("{folder}/SKILL.md")).as_deref(),
            Some("Another.\n"),
            "{folder}"
        );
        assert_eq!(ledger.kept_theirs(&at), Some(false), "{folder}");
    }
    assert_eq!(
        ledger.kept_theirs(&lab.home.join(".kiro/skills/z")),
        None,
        "one written by hand is still theirs"
    );
    let said = readers_said(&*held(&lab.session), &lab.homes, &machine());
    let clashes = |id: &str| {
        let one = said.iter().find(|one| one.id == id);
        one.unwrap().clashes.clone()
    };
    assert_eq!(clashes("kiro"), ["z"]);
    assert!(clashes("cline").is_empty());
    assert_eq!(lab.says(".kiro/skills/z/SKILL.md").unwrap(), "By hand.\n");
}

#[test]
fn what_comes_later_to_a_skill_left_to_its_assistant_stays_out_of_it() {
    let mut room = room();
    std::fs::create_dir_all(room.home.join(".kiro")).unwrap();
    room.bring(&[".claude/CLAUDE.md"]);
    crate::answers::agents_readers::reader_let(&room.session, &room.homes, HERE, "kiro", true)
        .unwrap();
    doc_here(&mut room, "global", Kind::Skill, "x/SKILL.md", "Body.\n");
    put(&room.home.join(".kiro/skills/z/SKILL.md"), "By hand.\n");
    doc_here(&mut room, "global", Kind::Skill, "z/SKILL.md", "Mine.\n");
    round_here(&mut room.session, &room.homes, HERE).unwrap();
    let lab = Lab::of(room);
    assert_eq!(lab.goes(), Crossed::Settled);
    lab.mirrors();
    let adds = |name: &str| {
        let mut session = held(&lab.session);
        doc_in(&mut session, "global", Kind::Skill, name, "More.\n");
    };
    adds("z/early.md");
    lab.mirrors();
    assert!(lab.says(".kiro/skills/z/early.md").is_some());
    let at = lab.home.join(".kiro/skills/z/SKILL.md");
    theirs_chosen(&held(&lab.session), &lab.homes, &machine(), &at, true).unwrap();

    adds("z/more.md");
    lab.mirrors();

    assert_eq!(lab.says(".kiro/skills/z/more.md"), None);
    assert_eq!(lab.says(".kiro/skills/z/SKILL.md").unwrap(), "By hand.\n");
}
