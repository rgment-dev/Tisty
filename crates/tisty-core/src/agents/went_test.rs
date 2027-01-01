use super::super::carried::tests::*;
use super::*;
use crate::agents::{Kind, Seen, Standing, doc_of, meant_for};
use crate::event::DeviceId;
use crate::linked::printed;
use crate::mirror::{Act, Answer, Desk, Side, Why};

const SAID: &str = "machine-here";

impl World {
    pub(crate) fn going_over(&mut self, went: &mut Went) {
        let roots = self.roots();
        let rooms = rooms(&roots);
        let by = DeviceId(self.me.into());
        let now = jiff::Timestamp::from_millisecond(self.ms + 1).unwrap();
        let ops = (self.state).mirroring(
            &by,
            now,
            &whose(),
            unset(&self.ledger, &rooms, &self.state, &whose()),
        );
        for op in ops.unwrap() {
            self.apply(self.me, op);
        }
        went.agree(
            &self.ledger,
            &rooms,
            (&self.state, &whose()),
            &mut self.book,
        );
        let all = self.told().unwrap();
        went.carry(all, &mut self.book);
        (went.copied).extend(rooms.iter().map(|one| one.place.to_owned()));
        self.ledger.go_over();
    }

    fn held_back(&mut self, went: &Went) {
        let (roots, laid) = (self.roots(), self.laid());
        let at = (&self.state, &whose());
        went.hold_back(&mut self.ledger, &rooms(&roots), at, (&self.book, &laid));
    }

    /// What an earlier Tisty makes of the ledger the first time it keeps it.
    pub(crate) fn back_in_an_earlier_one(&mut self) {
        let mut said = serde_json::to_value(&self.ledger).unwrap();
        said.as_object_mut().unwrap().remove("held");
        self.ledger = serde_json::from_value(said).unwrap();
        assert!(!self.ledger.went_over());
    }

    pub(crate) fn in_a_folder_of(&mut self, computer: &str) {
        let id = ulid::Ulid::generate();
        let d = crate::event::FolderAdd {
            name: "Here".into(),
            order: "a1".into(),
            parent: Some(self.root),
            icon: None,
            color: None,
            computer: Some(DeviceId(computer.into())),
        };
        self.apply(HERE, crate::event::Op::FolderAdd { id, d });
        self.root = id;
    }

    fn takes_away(&mut self, key: &str) {
        self.sets(key, None);
    }

    fn sets(&mut self, key: &str, union: Option<Union>) {
        let by = DeviceId(self.me.into());
        let now = jiff::Timestamp::from_millisecond(self.ms + 1).unwrap();
        let all = vec![(key.to_owned(), union)];
        for op in self.state.mirroring(&by, now, &whose(), all).unwrap() {
            self.apply(self.me, op);
        }
    }

    fn agrees(&mut self, key: &str) {
        let set = self.state.mirrors().find(|one| one.key == key);
        let (name, said) = set.map(|one| (one.name(), one.print())).unwrap();
        let grant = self.yes(said);
        self.book.grant(&name, Some(grant));
    }

    /// The person lets one go out for the first time, to every place it waits for.
    pub(crate) fn yes_to(&mut self, file: &str, said: &str) {
        let id = self.id(file);
        for due in (self.laid().due.iter()).filter(|one| one.id == id) {
            let at = due.thing().at;
            let there = std::fs::read(&at).ok().map(|now| printed(&now));
            let here = printed(said.as_bytes());
            let keep = Side::Doc;
            self.book.answer(
                &at,
                Answer {
                    keep,
                    here,
                    there,
                    anew: false,
                },
            );
        }
    }

    /// Another computer with the same log and a home of its own, where Agents was let in too.
    fn another(&self) -> World {
        let mut other = world(&self.places);
        for one in std::fs::read_dir(self.docs.path()).unwrap().flatten() {
            if one.path().is_file() {
                std::fs::copy(one.path(), other.docs.path().join(one.file_name())).unwrap();
            }
        }
        other.state = State::replay(&self.log);
        other.log = self.log.clone();
        (other.root, other.ms, other.me) = (self.root, self.ms, THERE);
        other
    }
}

fn meet(one: &mut World, other: &mut World, since: usize) {
    let mut all = one.log.clone();
    all.extend(other.log[since..].iter().cloned());
    all.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
    for world in [one, other] {
        world.state = State::replay(&all);
        world.log = all.clone();
        world.ms = all.len() as i64 + 1_000;
    }
}

fn pause(key: &str, doc: Option<String>, place: Option<&str>) -> Pause {
    Pause {
        mirror: named(&whose(), key),
        doc,
        place: place.map(str::to_owned),
    }
}

fn wrote(told: impl IntoIterator<Item = Act>) -> usize {
    let quiet = |one: &Act| matches!(one, Act::Rest | Act::Note | Act::Wait(_));
    told.into_iter().filter(|one| !quiet(one)).count()
}

fn went() -> Went {
    let data = tempfile::tempdir().unwrap();
    Went::open(data.path(), SAID).unwrap()
}

#[test]
fn it_sets_only_what_has_a_folder_here_and_goes_on_as_before() {
    for (name, scene) in SCENES {
        let mut world = scene();
        world.old_round();
        let files = world.files();
        let mut went = went();
        world.going_over(&mut went);
        let set: BTreeSet<&str> = world.state.mirrors().map(|one| one.key).collect();
        let said: BTreeSet<&str> = went.links.iter().map(String::as_str).collect();
        assert_eq!(set, said, "{name}");
        assert_eq!(
            set.contains("copilot-main"),
            world.places.contains(&"copilot")
        );
        assert_eq!(wrote(world.new_round().into_values()), 0, "{name}");
        assert_eq!(world.files(), files, "{name}");
        world.old_round();
        assert_eq!(
            world.files(),
            files,
            "{name}: only one of the two may write"
        );
        let ledger = world.ledger.clone();
        world.held_back(&went);
        assert_eq!(
            world.ledger, ledger,
            "{name}: the person stopped nothing new"
        );
    }
}

impl World {
    fn now_says(&mut self, file: &str, was: &str, now: &str) {
        let body = self.body(file).replace(was, now);
        self.says(self.me, file, &body, true);
    }

    fn sets_the_links(&mut self) {
        let roots = self.roots();
        let all = unset(&self.ledger, &rooms(&roots), &self.state, &whose());
        let by = DeviceId(self.me.into());
        let now = jiff::Timestamp::from_millisecond(self.ms + 1).unwrap();
        for op in self.state.mirroring(&by, now, &whose(), all).unwrap() {
            self.apply(self.me, op);
        }
    }

    fn goes_over_until(&mut self, stage: Stage) -> bool {
        let (data, home) = (self.data.path(), self.data.path().join("mirrors"));
        let (gate, roots) = (self.gate(), self.roots());
        let (targets, rooms) = (self.targets(&gate), rooms(&roots));
        let old = Old {
            whose: &whose(),
            ledger: &self.ledger,
            gate: &gate,
            targets: &targets,
            rooms: &rooms,
        };
        let lay = |book: &Book| self.laid_by(book);
        let done = over(&old, &self.state, (data, &home, SAID), &lay, stage).is_some();
        self.ledger = Ledger::open(self.data.path(), SAID);
        self.book = Book::open(&home, SAID).unwrap();
        done
    }
}

// As if Tisty had been closed right after each thing it keeps: one of the two rounds writes, and never both.
#[test]
fn cut_anywhere_the_old_round_goes_on_and_done_again_it_ends_the_same() {
    for stage in [Stage::Nothing, Stage::Book, Stage::Went] {
        let mut world = world(&["claude"]);
        let going = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
        let stopped = world.doc(HERE, "claude/rule/b", "One.\n");
        world.old_round();
        world.ledger.refuse(&stopped);
        world.ledger.keep(world.data.path()).unwrap();
        world.sets_the_links();

        assert!(!world.goes_over_until(stage), "{stage:?}");
        assert!(not_yet(&world.ledger), "{stage:?}");
        world.now_says(&going, "One.", "Two.");
        world.now_says(&stopped, "One.", "Two.");
        world.old_round();
        let after = world.files();
        assert_eq!(after[".claude/CLAUDE.md"], "Two.\n", "{stage:?}");

        assert!(world.goes_over_until(Stage::Over), "{stage:?}");
        assert!(!not_yet(&world.ledger), "{stage:?}");
        assert_eq!(world.files(), after, "{stage:?}");
        world.now_says(&going, "Two.", "Three.");
        world.now_says(&stopped, "Two.", "Three.");
        world.old_round();
        assert_eq!(world.files(), after, "{stage:?}");
        assert_eq!(wrote(world.new_round().into_values()), 1, "{stage:?}");
        assert_eq!(world.files()[".claude/CLAUDE.md"], "Three.\n", "{stage:?}");
    }
}

#[test]
fn the_copies_kept_of_each_file_go_over_with_their_number_and_time_and_the_old_ones_stay() {
    use crate::linked::{kept, name, read_kept};
    let mut world = world(&["claude"]);
    let file = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.old_round();
    for (was, now) in [("One.", "Two."), ("Two.", "Three.")] {
        world.now_says(&file, was, now);
        world.old_round();
    }
    let agents = crate::agents::folder(world.data.path());
    let was = world.at(".claude/CLAUDE.md");
    name(&agents, &was, 2, "Mine").unwrap();
    let before = kept(&agents, &was);
    assert_eq!(before.len(), 2);

    world.sets_the_links();
    assert!(!world.goes_over_until(Stage::Book));
    assert!(world.goes_over_until(Stage::Over));
    let home = world.data.path().join("mirrors");
    let now = world.led(".claude").join("CLAUDE.md");
    assert_eq!(kept(&home, &now), before);
    assert_eq!(kept(&agents, &was), before);
    assert_eq!(read_kept(&home, &now, 1).unwrap(), b"One.\n");

    world.now_says(&file, "Three.", "Four.");
    assert_eq!(wrote(world.new_round().into_values()), 1);
    let after = kept(&home, &now);
    assert_eq!((after.len(), after[0].n), (3, 3));
    assert_eq!(read_kept(&home, &now, 3).unwrap(), b"Three.\n");
}

#[test]
fn the_copies_of_what_is_not_written_here_go_over_too_and_those_of_no_place_stay() {
    use crate::linked::{keep, kept};
    let mut world = world(&["claude", "codex"]);
    let refused = world.doc(HERE, "claude/rule/a", "One.\n");
    let moved = world.doc(HERE, "claude/rule/b", "One.\n");
    let skill = "claude/skill/tidy/SKILL.md";
    let skill = world.doc(HERE, skill, "One.\n");
    let off = world.doc(HERE, "codex/rule/AGENTS.md", "One.\n");
    world.old_round();
    for file in [&refused, &moved, &skill, &off] {
        world.now_says(file, "One.", "Two.");
    }
    world.old_round();
    let agents = crate::agents::folder(world.data.path());
    let nobody = world.at(".claude/rules/gone.md");
    let outside = world.at("elsewhere/a.md");
    for at in [&nobody, &outside] {
        keep(&agents, at, b"One.\n", None).unwrap();
    }
    world.ledger.refuse(&refused);
    world.ledger.turn("codex", false);
    world.ledger.keep(world.data.path()).unwrap();
    world.now_says(&moved, "agent: claude/", "agent: codex/");
    let was = crate::linked::shelved(&agents);
    assert_eq!(was.len(), 6, "{was:?}");

    world.sets_the_links();
    assert!(world.goes_over_until(Stage::Over));
    let home = world.data.path().join("mirrors");
    let root = world.led("");
    for at in &was {
        let inside: PathBuf = at
            .strip_prefix(world.at(""))
            .unwrap()
            .components()
            .collect();
        let went = kept(&home, &root.join(inside));
        match *at == outside {
            true => assert_eq!(went, []),
            false => assert_eq!(went, kept(&agents, at), "{at:?}"),
        }
    }
}

/// The places that could not go over yet, once those that can do.
fn arrives(world: &mut World) -> BTreeSet<String> {
    let opened = world.places.clone();
    arrives_with(world, &opened)
}

fn arrives_with(world: &mut World, opened: &[&str]) -> BTreeSet<String> {
    world.sets_the_links();
    let (data, home) = (world.data.path(), world.data.path().join("mirrors"));
    world.book.keep(&home).unwrap();
    let (gate, roots) = (world.gate(), world.roots());
    let (targets, rooms) = (world.targets(&gate), rooms(&roots));
    let old = Old {
        whose: &whose(),
        ledger: &world.ledger,
        gate: &gate,
        targets: &targets,
        rooms: &rooms,
    };
    let lay = |book: &Book| world.laid_by(book);
    let opened = opened.iter().map(|one| one.to_string()).collect();
    let at = (data, home.as_path(), SAID);
    let left = arrive(&old, &world.state, at, &lay, &opened).unwrap();
    world.book = Book::open(&home, SAID).unwrap();
    let place = |one: &String| one.rsplit_once('/').unwrap().1.to_owned();
    left.iter().map(place).collect()
}

#[derive(Default)]
struct Heard(Vec<String>);

impl Desk for Heard {
    fn bring(&mut self, _: &str, _: &str, words: &str) -> Result<(), Why> {
        self.0.push(words.to_owned());
        Ok(())
    }
}

// Nobody but the person lets in what a file says since, and what no document keeps is not even told of.
#[test]
fn a_file_changed_outside_waits_for_the_person_who_keeps_either_side() {
    for keep in [Side::Doc, Side::File] {
        let (mut world, mut heard) = (world(&["claude"]), Heard::default());
        let file = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
        world.old_round();
        world.ledger.keep(world.data.path()).unwrap();
        world.sets_the_links();
        assert!(world.goes_over_until(Stage::Over));

        world.put(".claude/CLAUDE.md", "Mine.\n");
        world.put(".claude/rules/own.md", "Never brought.\n");
        let (files, body) = (world.files(), world.body(&file));
        for _ in 0..2 {
            let told = world.new_round_to(&mut heard);
            let told: Vec<_> = told.into_iter().collect();
            let named = format!(".claude/CLAUDE.md {}", world.id(&file));
            assert_eq!(told, [(named, Act::Wait(Why::Asks))], "{keep:?}");
            assert_eq!(world.files(), files, "{keep:?}");
            assert_eq!(world.body(&file), body, "{keep:?}");
            assert!(heard.0.is_empty(), "{keep:?}");
        }

        let laid = world.laid();
        let at = laid.due[0].thing().at;
        let here = printed(b"One.\n");
        let there = Some(printed(b"Mine.\n"));
        world.book.answer(
            &at,
            Answer {
                keep,
                here,
                there,
                anew: false,
            },
        );
        let told: Vec<Act> = world.new_round_to(&mut heard).into_values().collect();
        match keep {
            Side::Doc => {
                assert_eq!(told, [Act::Write]);
                assert!(heard.0.is_empty());
                assert_eq!(world.files()[".claude/CLAUDE.md"], "One.\n");
            }
            Side::File => {
                assert_eq!(told, [Act::Bring]);
                assert!(heard.0.len() == 1 && heard.0[0].ends_with("Mine.\n"));
                assert_eq!(world.files(), files);
            }
        }
    }
}

#[test]
fn a_folder_that_was_away_ends_going_over_once_it_is_back_and_before_anything_is_written() {
    use crate::linked::{drop_kept, kept, read_kept};
    let mut world = world(&["claude", "codex"]);
    world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    let file = world.doc(HERE, "codex/rule/AGENTS.md", "One.\n");
    world.old_round();
    world.now_says(&file, "One.", "Two.");
    world.old_round();
    world.ledger.keep(world.data.path()).unwrap();
    let home = world.data.path().join("mirrors");
    let now = world.led(".codex").join("AGENTS.md");

    world.places.retain(|one| *one != "codex");
    world.sets_the_links();
    assert!(world.goes_over_until(Stage::Over));
    let away = arrives(&mut world);
    assert!(
        away.contains("codex") && !away.contains("claude"),
        "{away:?}"
    );
    assert_eq!(kept(&home, &now), []);

    world.places.push("codex");
    assert!(!arrives(&mut world).contains("codex"));
    let agents = crate::agents::folder(world.data.path());
    let was = kept(&agents, &world.at(".codex/AGENTS.md"));
    assert_eq!((was.len(), kept(&home, &now)), (1, was));

    world.now_says(&file, "Two.", "Three.");
    assert_eq!(
        wrote(world.new_round().into_values()),
        1,
        "and asks nothing"
    );
    assert_eq!(read_kept(&home, &now, 1).unwrap(), b"One.\n");
    assert_eq!(read_kept(&home, &now, 2).unwrap(), b"Two.\n");
    for n in [1, 2] {
        drop_kept(&home, &now, n).unwrap();
    }
    arrives(&mut world);
    assert_eq!(kept(&home, &now), [], "what the person threw away stays so");
}

#[test]
fn what_never_went_over_waits_for_no_folder_and_neither_does_one_the_old_round_did_not_know() {
    let mut world = world(&["claude"]);
    world.ledger.consent(false);
    assert_eq!(arrives(&mut world), BTreeSet::new());
    world.ledger.consent(true);
    world.ledger.keep(world.data.path()).unwrap();
    world.sets_the_links();
    assert!(world.goes_over_until(Stage::Over));
    let left = arrives_with(&mut world, &["claude", "codex"]);
    assert!(left.contains("kiro") && !left.contains("codex"), "{left:?}");
}

#[test]
fn a_place_whose_links_the_person_took_away_is_not_gone_through_each_time() {
    let mut world = world(&["claude"]);
    world.ledger.keep(world.data.path()).unwrap();
    world.sets_the_links();
    assert!(world.goes_over_until(Stage::Over));
    let codex = world.at(".codex");
    std::fs::create_dir_all(codex).unwrap();
    world.places.push("codex");
    world.sets_the_links();
    for key in ["codex-main", "codex-override"] {
        world.takes_away(key);
    }
    let (data, home) = (world.data.path(), world.data.path().join("mirrors"));
    let (gate, roots) = (world.gate(), world.roots());
    let (targets, rooms) = (world.targets(&gate), rooms(&roots));
    let old = Old {
        whose: &whose(),
        ledger: &world.ledger,
        gate: &gate,
        targets: &targets,
        rooms: &rooms,
    };
    let opened = ["claude", "codex"].map(str::to_owned).into();
    let lay = |_: &Book| panic!("nothing is looked at");
    let at = (data, home.as_path(), SAID);
    assert!(arrive(&old, &world.state, at, &lay, &opened).is_some());
}

#[test]
fn a_copy_the_old_round_kept_between_two_tries_goes_over_with_the_rest() {
    use crate::linked::kept;
    let mut world = world(&["claude"]);
    let file = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.old_round();
    world.now_says(&file, "One.", "Two.");
    world.old_round();
    world.ledger.keep(world.data.path()).unwrap();
    world.sets_the_links();
    assert!(!world.goes_over_until(Stage::Went));
    world.now_says(&file, "Two.", "Three.");
    world.old_round();
    assert!(world.goes_over_until(Stage::Over));
    let agents = crate::agents::folder(world.data.path());
    let was = kept(&agents, &world.at(".claude/CLAUDE.md"));
    let now = world.led(".claude");
    let now = kept(&world.data.path().join("mirrors"), &now.join("CLAUDE.md"));
    assert_eq!((was.len(), now), (2, was));
}

#[test]
fn what_the_person_resumed_is_not_paused_again_while_a_folder_is_still_to_go() {
    let mut world = world(&["claude"]);
    let one = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.ledger.keep(world.data.path()).unwrap();
    world.sets_the_links();
    assert!(world.goes_over_until(Stage::Over));
    // What was paused on the new side is told to the old book, which never takes it back.
    world.ledger.refuse(&one);
    let codex = world.at(".codex");
    std::fs::create_dir_all(codex).unwrap();
    world.places.push("codex");
    arrives(&mut world);
    assert_eq!(wrote(world.new_round().into_values()), 1);
}

#[test]
fn what_was_off_in_a_folder_that_was_away_stays_off_and_what_was_resumed_since_goes_on() {
    let mut world = world(&["claude", "codex"]);
    let mine = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    let off = world.doc(HERE, "codex/rule/AGENTS.md", "One.\n");
    world.old_round();
    world.ledger.refuse(&mine);
    world.ledger.turn("codex", false);
    world.ledger.keep(world.data.path()).unwrap();
    world.places.retain(|one| *one != "codex");
    world.sets_the_links();
    assert!(world.goes_over_until(Stage::Over));
    let doc = Some(world.id(&mine).to_string());
    world
        .book
        .pause(pause("claude-rules", doc.clone(), None), false);
    world.book.pause(pause("claude-main", doc, None), false);

    world.places.push("codex");
    arrives(&mut world);
    world.now_says(&mine, "One.", "Two.");
    world.now_says(&off, "One.", "Two.");
    world.new_round();
    let files = world.files();
    assert!(files[".claude/CLAUDE.md"].contains("Two."));
    assert!(files[".codex/AGENTS.md"].contains("One."));
}

#[test]
fn an_old_book_changed_while_it_went_over_is_not_written_over() {
    let mut world = world(&["claude"]);
    let one = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.old_round();
    world.sets_the_links();
    let mut meanwhile = world.ledger.clone();
    meanwhile.refuse(&one);
    meanwhile.keep(world.data.path()).unwrap();
    assert!(!world.goes_over_until(Stage::Over));
    assert!(world.ledger == meanwhile && not_yet(&world.ledger));
    assert!(world.goes_over_until(Stage::Over));
    world.now_says(&one, "One.", "Two.");
    assert_eq!(wrote(world.new_round().into_values()), 0);
}

#[test]
fn where_agents_was_never_let_in_there_is_nothing_to_wait_for() {
    let mut world = world(&["claude"]);
    world.ledger.consent(false);
    world.ledger.keep(world.data.path()).unwrap();
    assert!(!not_yet(&world.ledger));
    assert!(!world.goes_over_until(Stage::Over));
    assert!(!world.data.path().join("mirrors").exists());
}

#[test]
fn once_it_went_over_the_old_round_writes_no_document_nor_notes_it() {
    let mut world = world(&["claude"]);
    let file = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.old_round();
    world.ledger.go_over();
    let (files, ledger) = (world.files(), world.ledger.clone());
    let body = world.body(&file).replace("One.", "Two.");
    world.says(HERE, &file, &body, true);
    world.old_round();
    assert_eq!(world.files(), files);
    world.put(".claude/CLAUDE.md", "Two.\n");
    world.old_round();
    assert_eq!(world.ledger, ledger);
}

#[test]
fn two_computers_that_go_over_before_they_meet_both_go_on() {
    let mut one = world(&["claude", "codex"]);
    let mine = one.doc(HERE, "claude/rule/CLAUDE.md", "Claude.\n");
    let theirs = one.doc(THERE, "codex/rule/AGENTS.md", "Codex.\n");
    let mut other = one.another();
    one.ledger.take(&theirs, true);
    other.ledger.take(&mine, true);
    let since = one.log.len();
    let mut each = [went(), went()];
    for (world, went) in [&mut one, &mut other].into_iter().zip(&mut each) {
        world.old_round();
        assert_eq!(world.files().len(), 2);
        world.going_over(went);
        assert_eq!(wrote(world.new_round().into_values()), 0);
    }
    meet(&mut one, &mut other, since);
    for (world, file, at) in [
        (&mut one, &mine, ".claude/CLAUDE.md"),
        (&mut other, &theirs, ".codex/AGENTS.md"),
    ] {
        let held = world.laid().held;
        let asked = held.iter().any(|one| one.why != Why::Unchosen);
        assert!(!asked, "nobody is asked again: {held:?}");
        let body = world.body(file).replace(".\n", ".~\n");
        world.says(world.me, file, &body, true);
        assert_eq!(wrote(world.new_round().into_values()), 1);
        assert!(world.files()[at].ends_with(".~\n"));
    }
}

#[test]
fn what_the_person_took_from_another_computer_goes_over_as_let_out() {
    let mut world = world(&["claude"]);
    let took = world.doc(THERE, "claude/rule/rules/took.md", "One.\n");
    let away = world.doc(THERE, "claude/rule/rules/away.md", "One.\n");
    let never = world.doc(THERE, "claude/rule/rules/never.md", "One.\n");
    let rule = world.doc(THERE, "global/rule/rule.md", "One.\n");
    for file in [&took, &away, &rule] {
        world.ledger.take(file, true);
    }
    let id = world.id(&away);
    world.apply(HERE, crate::event::Op::DocArchive { id });
    world.going_over(&mut went());
    let been = |key: &str, file: &str| {
        let doc = world.id(file).to_string();
        world.book.been(&named(&whose(), key), &doc)
    };
    assert!(been("claude-rules", &took) && !been("codex-main", &took));
    assert!(been("claude-rules", &away) && been("codex-main", &away));
    assert!(!been("claude-rules", &never));
    assert!(!been("all-rules", &rule), "it needs its own yes");
}

#[test]
fn words_of_another_computer_for_this_one_wait_each_time() {
    let mut world = world(&["claude"]);
    world.in_a_folder_of(HERE);
    let body = meant_for(&body_of("a"), Some(&DeviceId(HERE.into()))).unwrap();
    let file = world.doc_as(HERE, &body, true);
    world.old_round();
    let before = world.files();
    world.going_over(&mut went());
    world.says(THERE, &file, &body.replace("One.", "Two."), true);
    assert_eq!(world.old_round(), []);
    assert_eq!(wrote(world.new_round().into_values()), 0);
    assert_eq!(world.files(), before);
}

#[test]
fn what_the_person_took_away_never_comes_back_by_itself() {
    let mut world = world(&["claude"]);
    let file = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.doc(HERE, "claude/rule/rules/a.md", "One.\n");
    world.old_round();
    let mut went = went();
    world.going_over(&mut went);
    world.new_round();

    world.takes_away("claude-main");
    world.book.grant(&named(&whose(), "claude-rules"), None);
    world.back_in_an_earlier_one();
    world.going_over(&mut went);
    assert!(world.state.mirrors().all(|one| one.key != "claude-main"));
    let agreed = |world: &World, key: &str| {
        let one = world.state.mirrors().find(|one| one.key == key).unwrap();
        world.book.granted(&one.name(), &one.print()).is_some()
    };
    assert!(!agreed(&world, "claude-rules") && agreed(&world, "claude-skills"));

    // Set again by whoever sets it, it waits for the person, as any other.
    world.sets("claude-main", links().mirrors.remove("claude-main"));
    went.links.remove("claude-main");
    world.going_over(&mut went);
    assert!(!agreed(&world, "claude-main"));
    let body = world.body(&file).replace("One.", "Two.");
    world.says(HERE, &file, &body, true);
    world.new_round();
    assert_eq!(world.files()[".claude/CLAUDE.md"], "One.\n");
}

#[test]
fn one_that_says_something_else_under_that_name_is_left_as_it_is_and_gets_no_yes() {
    let mut world = world(&["claude"]);
    world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.old_round();
    let mut union = links().mirrors.remove("claude-main").unwrap();
    union.to[0].at = "other.md".into();
    world.sets("claude-main", Some(union.clone()));
    world.going_over(&mut went());
    let set = world.state.mirrors().find(|one| one.key == "claude-main");
    let set = set.unwrap();
    assert_eq!(set.union, Some(union));
    assert!(world.book.granted(&set.name(), &set.print()).is_none());
}

#[test]
fn back_from_an_earlier_one_what_was_resumed_goes_on_and_what_was_refused_there_stops() {
    let mut world = world(&["claude"]);
    let resumed = world.doc(HERE, "claude/rule/rules/a.md", "One.\n");
    let refused = world.doc(HERE, "claude/rule/rules/b.md", "One.\n");
    world.old_round();
    world.ledger.take(&resumed, false);
    let mut went = went();
    world.going_over(&mut went);
    let doc = Some(world.id(&resumed).to_string());
    world.book.pause(pause("claude-rules", doc, None), false);
    // Applied on the new side alone, so the old book never heard of it.
    let later = world.doc(HERE, "global/rule/c.md", "One.\n");
    world.yes_to(&later, "One.\n");
    world.new_round();
    assert_eq!(world.files().len(), 3);

    world.back_in_an_earlier_one();
    world.ledger.take(&refused, false);
    world.going_over(&mut went);
    world.everything_edited();
    world.new_round();
    let files = world.files();
    assert_eq!(files[".claude/rules/a.md"], "One.~\n");
    assert_eq!(files[".claude/rules/b.md"], "One.\n");
    assert_eq!(files[".claude/rules/c.md"], "One.~\n", "{later}");
}

/// Each way to stop something on the new side, and a file an earlier Tisty would write if it were not told.
type Stop = (&'static str, fn(&mut World), &'static str);

const STOPS: [Stop; 8] = [
    (
        "a document",
        |w| stop_doc(w, "claude-rules", None),
        ".claude/rules/a.md",
    ),
    (
        "a document in one place",
        |w| stop_doc(w, "claude-rules", Some("claude")),
        ".claude/rules/a.md",
    ),
    (
        "a place",
        |w| {
            w.book
                .pause(pause("claude-rules", None, Some("claude")), true)
        },
        ".claude/rules/a.md",
    ),
    (
        "a document in a place paused whole",
        |w| {
            stop_doc(w, "claude-rules", None);
            w.book
                .pause(pause("claude-rules", None, Some("claude")), true);
        },
        ".claude/rules/a.md",
    ),
    (
        "a whole link",
        |w| w.book.pause(pause("claude-rules", None, None), true),
        ".claude/rules/a.md",
    ),
    (
        "the yes",
        |w| w.book.grant(&named(&whose(), "claude-rules"), None),
        ".claude/rules/a.md",
    ),
    (
        "the link",
        |w| w.takes_away("claude-rules"),
        ".claude/rules/a.md",
    ),
    (
        "a reader",
        |w| w.book.pause(pause("all-skills", None, Some("kiro")), true),
        ".kiro/skills/all/SKILL.md",
    ),
];

fn stop_doc(world: &mut World, key: &str, place: Option<&str>) {
    let file = |one: &&crate::model::Kept| world.body(&one.file).contains("rules/a.md");
    let id = world.state.docs.values().find(file).unwrap().id;
    world
        .book
        .pause(pause(key, Some(id.to_string()), place), true);
}

#[test]
fn what_is_stopped_after_going_over_stays_so_in_an_earlier_one_and_no_permission_goes_back() {
    for (name, stop, at) in STOPS {
        let mut world = world(&["claude", "codex", "kiro"]);
        world.doc(HERE, "claude/rule/rules/a.md", "One.\n");
        world.doc(HERE, "codex/rule/AGENTS.md", "One.\n");
        world.doc(HERE, "global/skill/all/SKILL.md", "One.\n");
        world.ledger.let_read("kiro", true);
        world.old_round();
        let mut went = went();
        world.going_over(&mut went);
        world.new_round();
        let before = world.ledger.clone();
        world.held_back(&went);
        assert_eq!(world.ledger, before, "{name}: nothing was stopped yet");

        stop(&mut world);
        world.held_back(&went);
        only_holds(&before, &world.ledger, name);
        let id = world
            .state
            .docs
            .values()
            .find(|one| world.body(&one.file).contains("rules/a.md"));
        let refused = world.ledger.left(&id.unwrap().file);
        assert_eq!(refused, name.starts_with("a document"), "{name}");
        let told = world.ledger.clone();
        world.back_in_an_earlier_one();
        // The reader's yes says which folders the old side has, and the scene lays them by hand.
        if world.ledger.reader_said("kiro") == Some(false) {
            world.places.retain(|one| *one != "kiro");
        }
        world.everything_edited();
        world.old_round();
        let files = world.files();
        assert_eq!(files[at], "One.\n", "{name}");
        assert_eq!(files[".codex/AGENTS.md"], "One.~\n", "{name}");

        world.ledger = told.clone();
        world.book = Book::fresh(SAID);
        for (key, _) in links().mirrors {
            let one = world.state.mirrors().find(|one| one.key == key);
            if let Some((mirror, said)) = one.map(|one| (one.name(), one.print())) {
                let grant = world.yes(said);
                world.book.grant(&mirror, Some(grant));
            }
        }
        world.held_back(&went);
        only_holds(&told, &world.ledger, "resumed");
    }
}

#[test]
fn a_place_taken_away_on_the_new_side_is_turned_off_in_the_old_book() {
    let mut world = world(&["claude", "codex"]);
    world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.old_round();
    let mut went = went();
    world.going_over(&mut went);
    let (roots, before) = (world.roots(), world.ledger.clone());
    world.places.retain(|one| *one != "claude");
    let laid = world.laid();
    let at = (&world.state, &whose());
    went.hold_back(&mut world.ledger, &rooms(&roots), at, (&world.book, &laid));
    only_holds(&before, &world.ledger, "a place");
    assert!(!world.ledger.syncs("claude") && world.ledger.syncs("codex"));
}

#[test]
fn a_link_said_another_way_with_the_yes_of_the_person_stops_nothing_in_the_old_book() {
    let mut world = world(&["claude"]);
    world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.old_round();
    let mut went = went();
    world.going_over(&mut went);
    let mut later = links().mirrors.remove("claude-main").unwrap();
    later.elsewhere = false;
    world.sets("claude-main", Some(later));
    world.agrees("claude-main");
    let before = world.ledger.clone();
    world.held_back(&went);
    assert_eq!(world.ledger, before);
}

impl World {
    /// The places of each link where nothing goes for lack of a yes.
    fn asks(&self) -> BTreeSet<String> {
        let held = self.laid().held.into_iter();
        let asks = held.filter(|one| one.why == Why::Unagreed);
        asks.map(|one| one.place.unwrap_or(one.mirror)).collect()
    }
}

#[test]
fn the_yes_from_before_is_for_the_folders_the_old_round_had_and_asks_nothing_there() {
    for (name, scene) in SCENES {
        let mut world = scene();
        world.old_round();
        world.going_over(&mut went());
        assert_eq!(world.asks(), BTreeSet::new(), "{name}");
    }

    let mut world = world(&["claude", "codex"]);
    world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.doc(HERE, "codex/rule/AGENTS.md", "One.\n");
    world.sets_the_links();
    let mut roots = world.roots();
    let before = world.at("before");
    std::fs::create_dir_all(&before).unwrap();
    for (place, root, _) in &mut roots {
        if *place == "codex" {
            root.clone_from(&before);
        }
    }
    let at = (&world.state, &whose());
    went().agree(&world.ledger, &rooms(&roots), at, &mut world.book);
    assert_eq!(world.asks(), ["codex".to_owned()].into());
}

#[test]
fn what_changes_after_going_over_is_written_where_a_round_finds_each_folder() {
    let mut world = world(&["claude", "codex"]);
    let one = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    let other = world.doc(HERE, "codex/rule/AGENTS.md", "One.\n");
    world.old_round();
    world.going_over(&mut went());

    world.now_says(&one, "One.", "Two.");
    world.now_says(&other, "One.", "Two.");
    assert_eq!(wrote(world.new_round().into_values()), 2);
    for at in [".claude/CLAUDE.md", ".codex/AGENTS.md"] {
        assert_eq!(world.files()[at], "Two.\n", "{at}");
    }
}

#[test]
fn removed_and_installed_again_nothing_goes_until_the_person_says_yes_again() {
    // Removed before it went over, as an earlier Tisty leaves it, and after.
    for over in [false, true] {
        let mut world = world(&["claude"]);
        let file = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
        world.old_round();
        world.ledger.keep(world.data.path()).unwrap();
        world.sets_the_links();
        if over {
            assert!(world.goes_over_until(Stage::Over));
            assert_eq!(world.asks(), BTreeSet::new());
        }
        let home = world.data.path().join("mirrors");
        Book::take_back(&home, SAID, |book| book.ungrant_all(&whose())).unwrap();
        spent(&home, SAID, &whose(), None).unwrap();
        world.book = Book::open(&home, SAID).unwrap();
        if !over {
            assert!(world.goes_over_until(Stage::Over));
        }
        arrives(&mut world);

        world.now_says(&file, "One.", "Two.");
        assert_eq!(wrote(world.new_round().into_values()), 0, "{over}");
        assert_eq!(world.files()[".claude/CLAUDE.md"], "One.\n", "{over}");
        world.agrees("claude-main");
        arrives(&mut world);
        assert_eq!(wrote(world.new_round().into_values()), 1, "{over}");
        assert_eq!(world.files()[".claude/CLAUDE.md"], "Two.\n", "{over}");
    }
}

#[test]
fn a_rule_for_all_let_out_before_it_was_removed_asks_its_first_time_again() {
    for removed in [false, true] {
        let mut world = world(&["claude"]);
        let file = world.doc(HERE, "global/rule/for-all.md", "One.\n");
        world.ledger.take_rule(&file, true);
        world.ledger.keep(world.data.path()).unwrap();
        world.sets_the_links();
        if removed {
            spent(&world.data.path().join("mirrors"), SAID, &whose(), None).unwrap();
        }
        assert!(world.goes_over_until(Stage::Over));
        world.agrees(FOR_ALL);
        let id = world.id(&file).to_string();
        let been = world.book.been(&named(&whose(), FOR_ALL), &id);
        assert_eq!(been, !removed);
    }
}

#[test]
fn a_place_taken_away_before_its_folder_is_back_gets_no_yes_when_it_arrives() {
    for taken in [false, true] {
        let mut world = world(&["claude", "codex"]);
        world.doc(HERE, "codex/rule/AGENTS.md", "One.\n");
        world.old_round();
        world.ledger.keep(world.data.path()).unwrap();
        world.places.retain(|one| *one != "codex");
        world.sets_the_links();
        assert!(world.goes_over_until(Stage::Over));
        arrives(&mut world);
        if taken {
            let home = world.data.path().join("mirrors");
            Book::take_back(&home, SAID, |book| book.ungrant_place(&whose(), "codex")).unwrap();
            spent(&home, SAID, &whose(), Some("codex")).unwrap();
            world.book = Book::open(&home, SAID).unwrap();
        }
        world.places.push("codex");
        arrives(&mut world);
        assert_eq!(world.asks().contains("codex"), taken);
    }
}

#[test]
fn no_link_is_set_nor_agreed_where_agents_was_not_let_in() {
    let mut world = world(&["claude"]);
    world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    let roots = world.roots();
    let rooms = rooms(&roots);
    let consented = std::mem::replace(&mut world.ledger, Ledger::fresh(SAID));
    assert_eq!(unset(&world.ledger, &rooms, &world.state, &whose()), []);
    // Another computer set them, and its yes is not one here.
    world.set();
    world.book = Book::fresh(SAID);
    let (mut went, whose) = (went(), whose());
    let at = (&world.state, &whose);
    went.agree(&world.ledger, &rooms, at, &mut world.book);
    assert_eq!((went.links.len(), &world.book), (0, &Book::fresh(SAID)));
    went.agree(&consented, &rooms, at, &mut world.book);
    assert!(!went.links.is_empty());
}

#[test]
fn what_was_refused_and_could_not_be_seen_that_day_does_not_go_out_later() {
    let mut world = world(&["claude"]);
    let away = world.doc(HERE, "claude/rule/rules/away.md", "One.\n");
    let rule = world.doc(HERE, "global/rule/for-all.md", "One.\n");
    let later = world.doc(HERE, "copilot/rule/copilot-instructions.md", "One.\n");
    for file in [&away, &later] {
        world.ledger.take(file, false);
    }
    world.old_round();
    let bodies = [&away, &rule].map(|file| (file.clone(), world.body(file)));
    for (file, _) in &bodies {
        std::fs::remove_file(world.docs.path().join(format!("{file}.md"))).unwrap();
    }
    world.going_over(&mut went());
    world.new_round();
    for (file, body) in bodies {
        std::fs::write(world.docs.path().join(format!("{file}.md")), body).unwrap();
    }
    world.places.push("copilot");
    std::fs::create_dir_all(world.at(".copilot")).unwrap();
    world.sets("copilot-main", links().mirrors.remove("copilot-main"));
    world.agrees("copilot-main");
    world.new_round();
    assert_eq!(world.files(), std::collections::BTreeMap::new());
}

#[test]
fn a_link_agreed_later_and_one_whose_folder_is_away_are_held_back_too() {
    let mut world = world(&["claude", "agents", "dsh"]);
    world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    let mut went = went();
    world.going_over(&mut went);
    assert!(!went.links.contains("codex-main"));
    world.held_back(&went);
    assert!(world.ledger.syncs("codex"), "nobody stopped it");
    world.book.pause(pause("codex-main", None, None), true);
    world.held_back(&went);
    assert!(!world.ledger.syncs("codex"));
    assert!(world.ledger.syncs("claude") && world.ledger.syncs("dsh"));

    let (mut world, mut went) = (self::world(&["claude", "agents"]), self::went());
    world.going_over(&mut went);
    world.book.pause(pause("dsh-skills", None, None), true);
    world.held_back(&went);
    assert!(!world.ledger.syncs("dsh"), "its folder may be back");
    world.sets("gemini-main", links().mirrors.remove("gemini-main"));
    world.held_back(&went);
    assert!(world.ledger.syncs("gemini"), "it only waits for a yes");
    world.takes_away("gemini-main");
    world.held_back(&went);
    assert!(!world.ledger.syncs("gemini"));
}

#[test]
fn all_off_from_before_turns_off_no_assistant_by_itself() {
    let mut world = world(&["claude", "codex"]);
    world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.ledger.turn_all(false);
    let mut went = went();
    world.going_over(&mut went);
    let before = world.ledger.clone();
    world.held_back(&went);
    assert_eq!(world.ledger, before);
    world
        .book
        .pause(pause("codex-main", None, Some("codex")), true);
    world.book.pause(pause("claude-main", None, None), true);
    world.held_back(&went);
    world.ledger.turn_all(true);
    assert!(!world.ledger.syncs("claude") && !world.ledger.syncs("codex"));
}

#[test]
fn the_old_round_sees_as_settled_what_the_mirror_wrote_and_takes_no_base() {
    let mut world = world(&["claude", "gemini"]);
    let file = world.doc(HERE, "global/rule/style.md", "One.\n");
    world.ledger.take_rule(&file, true);
    world.going_over(&mut went());
    world.yes_to(&file, "One.\n");
    let ledger = world.ledger.clone();
    assert_eq!(wrote(world.new_round().into_values()), 2);
    let told = world.old_round();
    assert_eq!(told, [Standing::UpToDate, Standing::UpToDate]);
    let target = world.targets(&world.gate()).remove(0);
    let data = world.data.path().to_path_buf();
    let took = crate::agents::adopted(&data, &mut world.ledger, &target, &file);
    assert!(!took);
    assert_eq!(world.ledger, ledger);
}

#[test]
fn a_rule_for_all_waits_its_first_time_here_and_the_old_book_is_told_nothing_of_it() {
    let mut world = world(&["claude", "gemini"]);
    let was = world.doc(HERE, "global/rule/was.md", "One.\n");
    world.ledger.take_rule(&was, true);
    let back = world.doc(HERE, "global/rule/back.md", "One.\n");
    world.ledger.take_rule(&back, true);
    world.old_round();
    world.ledger.take_rule(&back, false);
    let mut went = went();
    world.going_over(&mut went);
    let new = world.doc(HERE, "global/rule/new.md", "One.\n");
    world.everything_edited();
    let ledger = world.ledger.clone();
    world.new_round();
    let files = world.files();
    assert_eq!(files[".claude/rules/was.md"], "One.~\n");
    assert_eq!(
        files[".claude/rules/back.md"], "One.\n",
        "it was taken back"
    );
    assert_eq!(files.len(), 4, "the new one waits");
    world.held_back(&went);
    let back = std::mem::replace(&mut world.ledger, ledger);
    assert_eq!(back.rule_taken(&new), world.ledger.rule_taken(&new));
    assert!(!back.left(&new), "nobody stopped it");
    world.yes_to(&new, "One.~\n");
    world.new_round();
    assert_eq!(world.files()[".gemini/shared-new.md"], "One.~\n");
}

#[test]
fn a_rule_for_all_let_out_before_does_not_ask_again_though_its_files_were_not_written_yet() {
    let mut world = world(&["claude", "gemini"]);
    let ready = world.doc(HERE, "global/rule/ready.md", "One.\n");
    let away = world.doc(HERE, "global/rule/away.md", "One.\n");
    world.doc(HERE, "global/rule/never.md", "One.\n");
    world.ledger.take_rule(&ready, true);
    world.ledger.take_rule(&away, true);
    let id = world.id(&away);
    world.apply(HERE, crate::event::Op::DocArchive { id });
    world.going_over(&mut went());
    world.new_round();
    let written = [".claude/rules/ready.md", ".gemini/shared-ready.md"];
    assert!(world.files().keys().eq(written), "{:?}", world.files());
    world.apply(HERE, crate::event::Op::DocUnarchive { id });
    world.new_round();
    assert_eq!(world.files()[".claude/rules/away.md"], "One.\n");
    assert_eq!(world.files().len(), 4, "the one never let out waits");
}

#[test]
fn a_rule_for_all_taken_back_in_an_earlier_one_stops_and_one_let_out_here_since_goes_on() {
    let mut world = world(&["claude"]);
    let back = world.doc(HERE, "global/rule/back.md", "One.\n");
    world.ledger.take_rule(&back, true);
    let mut went = went();
    world.going_over(&mut went);
    let new = world.doc(HERE, "global/rule/new.md", "One.\n");
    world.yes_to(&new, "One.\n");
    let only_new: Vec<Act> = (world.new_round().into_iter())
        .filter(|(at, _)| at.contains("new.md"))
        .map(|(_, act)| act)
        .collect();
    assert_eq!(wrote(only_new), 1);
    world.back_in_an_earlier_one();
    world.ledger.take_rule(&back, false);
    world.going_over(&mut went);
    world.everything_edited();
    world.new_round();
    let files = world.files();
    assert_eq!(files[".claude/rules/new.md"], "One.~\n");
    assert_eq!(files[".claude/rules/back.md"], "One.\n", "taken back there");

    world.back_in_an_earlier_one();
    world.going_over(&mut went);
    let mirror = named(&whose(), "all-rules");
    let id = world.id(&back).to_string();
    assert!(world.book.paused(&mirror, &id, "claude"), "still so");
    world.book.pause(pause("all-rules", Some(id), None), false);
    world.back_in_an_earlier_one();
    world.going_over(&mut went);
    world.new_round();
    assert_eq!(world.files()[".claude/rules/back.md"], "One.~\n");
}

#[test]
fn a_rule_for_all_the_old_book_already_holds_back_is_not_refused_there() {
    let mut world = world(&["claude"]);
    let known = world.doc(HERE, "global/rule/known.md", "One.\n");
    world.ledger.take_rule(&known, true);
    let mut went = went();
    world.going_over(&mut went);
    let new = world.doc(HERE, "global/rule/new.md", "One.\n");
    for file in [&known, &new] {
        let id = world.id(file).to_string();
        world.book.pause(pause("all-rules", Some(id), None), true);
    }
    world.held_back(&went);
    assert!(world.ledger.left(&known));
    assert!(!world.ledger.left(&new), "it waits there by itself");
    world.back_in_an_earlier_one();
    assert_eq!(world.old_round(), []);
    assert!(world.files().is_empty());
}

#[test]
fn a_choice_goes_over_with_those_it_was_made_over_and_one_that_comes_later_asks_again() {
    let mut world = world(&["codex"]);
    let first = world.doc(HERE, "codex/rule/AGENTS.md", "The first.\n");
    let second = world.doc(HERE, "codex/rule/AGENTS.md", "The chosen.\n");
    let place = crate::linked::path_key(&world.at(".codex/AGENTS.md"));
    world.ledger.choose(&place, &second, [first]);
    world.old_round();
    world.going_over(&mut went());
    world.everything_edited();
    world.new_round();
    assert_eq!(world.files()[".codex/AGENTS.md"], "The chosen.~\n");
    world.doc(HERE, "codex/rule/AGENTS.md", "The third.\n");
    world.everything_edited();
    assert_eq!(wrote(world.new_round().into_values()), 0);
    assert_eq!(world.files()[".codex/AGENTS.md"], "The chosen.~\n");
}

#[test]
fn a_choice_made_again_in_an_earlier_one_is_the_one_that_stands() {
    let mut world = world(&["codex"]);
    let first = world.doc(HERE, "codex/rule/AGENTS.md", "The first.\n");
    let second = world.doc(HERE, "codex/rule/AGENTS.md", "The second.\n");
    let place = crate::linked::path_key(&world.at(".codex/AGENTS.md"));
    world.ledger.choose(&place, &first, [second.clone()]);
    world.old_round();
    let mut went = went();
    world.going_over(&mut went);
    world.new_round();
    world.back_in_an_earlier_one();
    world.ledger.choose(&place, &second, [first]);
    world.old_round();
    assert_eq!(world.files()[".codex/AGENTS.md"], "The second.\n");
    world.going_over(&mut went);
    world.new_round();
    assert_eq!(world.files()[".codex/AGENTS.md"], "The second.\n");
    world.everything_edited();
    world.new_round();
    assert_eq!(world.files()[".codex/AGENTS.md"], "The second.~\n");
}

#[test]
fn one_marked_for_this_computer_goes_on_in_its_folder_and_stops_once_marked_for_another() {
    let mut world = world(&["claude"]);
    world.in_a_folder_of(HERE);
    let body = |to: &str| meant_for(&body_of("a"), Some(&DeviceId(to.into()))).unwrap();
    let file = world.doc_as(HERE, &body(HERE), true);
    world.old_round();
    world.going_over(&mut went());
    world.everything_edited();
    world.new_round();
    assert_eq!(world.files()[".claude/rules/a.md"], "One.~\n");
    let there = body(THERE).replace("One.", "Of the other.");
    world.says(HERE, &file, &there, true);
    world.new_round();
    assert_eq!(world.files()[".claude/rules/a.md"], "One.~\n");
}

fn only_holds(was: &Ledger, now: &Ledger, name: &str) {
    let read = |one: &Ledger| serde_json::to_value(one).unwrap();
    let (was, now) = (read(was), read(now));
    for (key, said) in was.as_object().unwrap() {
        let list = |one: &serde_json::Value| -> BTreeSet<String> {
            let all = one.as_array().unwrap().iter();
            all.map(|one| one.as_str().unwrap().to_owned()).collect()
        };
        match key.as_str() {
            "left" | "off" => assert!(list(&now[key]).is_superset(&list(said)), "{name}: {key}"),
            "readers" => {
                for (reader, yes) in now[key].as_object().unwrap() {
                    assert!(
                        !yes.as_bool().unwrap() || said[reader] == *yes,
                        "{name}: {reader}"
                    );
                }
            }
            _ => assert_eq!(now[key], *said, "{name}: {key}"),
        }
    }
    assert_eq!(
        was.as_object().unwrap().len(),
        now.as_object().unwrap().len()
    );
}

#[test]
fn an_old_book_that_would_lose_something_is_never_written() {
    let data = tempfile::tempdir().unwrap();
    let at = crate::agents::folder(data.path()).join("ledger.json");
    assert_eq!(Ledger::whole(data.path(), SAID), None);
    let mut ledger = Ledger::fresh(SAID);
    ledger.consent(true);
    ledger.keep(data.path()).unwrap();
    let mine = Ledger::whole(data.path(), SAID).unwrap();
    assert!(mine.consented() && !mine.went_over());
    assert_eq!(Ledger::whole(data.path(), "machine-other"), None);
    assert_eq!(Ledger::whole(data.path(), ""), None);

    let was = std::fs::read_to_string(&at).unwrap();
    ledger.go_over();
    ledger.keep(data.path()).unwrap();
    assert!(Ledger::whole(data.path(), SAID).unwrap().went_over());
    let now = std::fs::read_to_string(&at).unwrap();
    assert_eq!(
        now.replace(",\n  \"held\": true", ""),
        was,
        "the mark alone"
    );

    let mut reached = ledger.clone();
    let (name, home) = ("Ubuntu".into(), "/home/p".into());
    reached.reached_by(crate::agents::Reach { name, home });
    reached.keep(data.path()).unwrap();
    assert_eq!(Ledger::whole(data.path(), SAID), Some(reached));
    let whole = std::fs::read_to_string(&at).unwrap();
    let inside = whole.replacen("\"Ubuntu\"", "\"Ubuntu\",\n    \"later\": 1", 1);
    assert_ne!(inside, whole);
    let above = was.replacen('{', "{\n  \"later\": 1,", 1);
    for bad in ["{", &above, &inside] {
        std::fs::write(&at, bad).unwrap();
        assert_eq!(Ledger::whole(data.path(), SAID), None);
    }
}

#[test]
fn what_went_over_is_read_only_by_the_computer_it_is_of() {
    let data = tempfile::tempdir().unwrap();
    let mut one = Went::open(data.path(), SAID).unwrap();
    one.links.insert("claude-main".into());
    one.keep(data.path()).unwrap();
    assert_eq!(Went::open(data.path(), SAID), Some(one));
    assert_eq!(
        Went::open(data.path(), "machine-other")
            .unwrap()
            .links
            .len(),
        0
    );
    assert_eq!(Went::open(data.path(), ""), None);
    std::fs::write(crate::agents::folder(data.path()).join(NAMED), "{").unwrap();
    assert_eq!(Went::open(data.path(), SAID), None);
}

/// Each reason 1.61.1 gives in `gate.rs` not to write a document, made before going over and again after it.
type Reason = (&'static str, fn(&mut World, &str) -> String, Seen);

const REASONS: [Reason; 12] = [
    ("of another computer", of_another, Seen::OtherComputer),
    ("not approved", not_approved, Seen::NotAgreed),
    ("placed by an agent", by_an_agent, Seen::PlacedByAgent),
    (
        "a memory made elsewhere",
        memory_there,
        Seen::OtherComputersMemory,
    ),
    (
        "a card for a computer in a common folder",
        apart,
        Seen::Apart,
    ),
    (
        "a card approved without knowing of computers",
        unknowing,
        Seen::NotAgreed,
    ),
    (
        "the same in the folder of this computer",
        unknowing_in_its_folder,
        Seen::NotAgreed,
    ),
    ("a hook", hook, Seen::HookWaiting),
    ("refused here", refused, Seen::DeclinedHere),
    (
        "for all and nobody applied it",
        |w, n| w.doc(HERE, &format!("global/rule/{n}.md"), "One.\n"),
        Seen::WaitingHere,
    ),
    (
        "approved elsewhere",
        |w, n| w.doc(THERE, &rule(n), "One.\n"),
        Seen::WaitingHere,
    ),
    ("a flag nobody knows", flagged, Seen::Plain),
];

/// What a document made after going over still gets past. It may not be turned on while there is any.
const OPEN: [&str; 1] = ["a flag nobody knows"];

fn rule(name: &str) -> String {
    format!("claude/rule/rules/{name}.md")
}

fn body_of(name: &str) -> String {
    let name = format!("rules/{name}.md");
    doc_of("claude", Kind::Rule, &name, b"One.\n").unwrap()
}

fn of_another(world: &mut World, name: &str) -> String {
    let id = ulid::Ulid::generate();
    let d = crate::event::FolderAdd {
        name: "There".into(),
        order: "a1".into(),
        parent: Some(world.root),
        icon: None,
        color: None,
        computer: Some(DeviceId(THERE.into())),
    };
    world.apply(THERE, crate::event::Op::FolderAdd { id, d });
    let root = std::mem::replace(&mut world.root, id);
    let file = world.doc(HERE, &rule(name), "One.\n");
    world.root = root;
    file
}

// The words are the person's by now, and where it is still is not.
fn by_an_agent(world: &mut World, name: &str) -> String {
    let file = world.doc_as(AGENT, &body_of(name), false);
    world.says(HERE, &file, &body_of(name), true);
    file
}

fn not_approved(world: &mut World, name: &str) -> String {
    world.doc_as(HERE, &body_of(name), false)
}

fn memory_there(world: &mut World, name: &str) -> String {
    let at = format!("projects/{name}/memory/MEMORY.md");
    let body = doc_of("claude", Kind::Memory, &at, b"One.\n").unwrap();
    world.doc_as(THERE, &body, true)
}

fn apart(world: &mut World, name: &str) -> String {
    let body = meant_for(&body_of(name), Some(&DeviceId(THERE.into()))).unwrap();
    world.doc_as(HERE, &body, true)
}

fn unknowing(world: &mut World, name: &str) -> String {
    let body = meant_for(&body_of(name), Some(&DeviceId(HERE.into()))).unwrap();
    let file = world.doc_as(HERE, &body, false);
    let mut d = crate::event::Said::of(&body).agreed();
    d.knows_computers = false;
    let id = world.id(&file);
    world.apply(HERE, crate::event::Op::DocSaid { id, d });
    file
}

fn unknowing_in_its_folder(world: &mut World, name: &str) -> String {
    let root = std::mem::replace(&mut world.root, ulid::Ulid::generate());
    let d = crate::event::FolderAdd {
        name: "Here".into(),
        order: "a1".into(),
        parent: Some(root),
        icon: None,
        color: None,
        computer: Some(DeviceId(HERE.into())),
    };
    let id = world.root;
    world.apply(HERE, crate::event::Op::FolderAdd { id, d });
    let file = unknowing(world, name);
    world.root = root;
    file
}

fn hook(world: &mut World, name: &str) -> String {
    let trigger = crate::agents::Trigger {
        event: crate::agents::Event::BeforeTool,
        tools: crate::agents::Tools::Any,
        timeout: 20,
        agents: vec!["claude-code".into()],
    };
    let body = crate::agents::hook_doc(&format!("{name}.sh"), None, &trigger, "exit 0\n");
    world.doc_as(HERE, &body.unwrap(), true)
}

fn refused(world: &mut World, name: &str) -> String {
    let file = world.doc(HERE, &rule(name), "One.\n");
    world.ledger.take(&file, false);
    let id = world.id(&file).to_string();
    world
        .book
        .pause(pause("claude-rules", Some(id), None), true);
    file
}

fn flagged(world: &mut World, name: &str) -> String {
    let line = format!("agent: claude/rule/rules/{name}.md");
    let now = format!("agent: [claude/rule/rules/{name}.md, sideways]");
    let body = body_of(name).replace(&line, &now);
    world.doc_as(HERE, &body, true)
}

#[test]
fn each_reason_1_61_1_has_not_to_write_holds_on_the_new_side() {
    let mut open = Vec::new();
    for (name, make, seen) in REASONS {
        let mut world = world(&["claude"]);
        let before = make(&mut world, "before");
        world.old_round();
        assert_eq!(world.gate().seen(&before), Some(seen), "{name}");
        world.going_over(&mut went());
        world.new_round();
        assert_eq!(world.files().len(), 0, "{name}");

        let after = make(&mut world, "after");
        assert_eq!(world.gate().seen(&after), Some(seen), "{name}");
        world.new_round();
        if !world.files().is_empty() {
            open.push(name);
        }
    }
    assert_eq!(open, OPEN);
}
