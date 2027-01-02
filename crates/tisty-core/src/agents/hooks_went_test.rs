use std::cell::Cell;

use super::*;
use crate::agents::{Event, Tools, Trigger, hook_doc, hooks_folder, keep_script, yes_of};
use crate::model::DocId;
use crate::scripts::{Rest, set_rest};

const HERE: &str = "machine-here";
const FILE: &str = "guard.md";

fn name() -> &'static str {
    match <tisty_platform::Current as tisty_platform::Facts>::NAME == "Windows" {
        true => "guard.ps1",
        false => "guard.sh",
    }
}

fn yes_to(script: &str) -> (HookYes, Vec<u8>) {
    let trigger = Trigger {
        event: Event::BeforeTool,
        tools: Tools::Shell,
        timeout: 30,
        agents: vec!["claude-code".to_string()],
    };
    yes_of(&hook_doc(name(), None, &trigger, script).unwrap()).unwrap()
}

struct World {
    dir: tempfile::TempDir,
    plugin: Plugin,
    /// Whether the files that call it let go of it.
    lets_go: bool,
    /// Whether Tisty writes in the files of the assistants.
    writes: bool,
    taken_out: Cell<u32>,
    /// The scripts other entries run in its place.
    took: Vec<&'static str>,
}

impl World {
    fn new() -> Self {
        let world = Self {
            dir: tempfile::tempdir().unwrap(),
            plugin: Plugin::Keeps,
            lets_go: true,
            writes: true,
            taken_out: Cell::new(0),
            took: Vec::new(),
        };
        world.approves("exit 2\n");
        world
    }

    fn gone_over() -> Self {
        let world = Self::new();
        world.goes().unwrap();
        world
    }

    fn data(&self) -> &Path {
        self.dir.path()
    }

    fn home(&self) -> std::path::PathBuf {
        self.data().join("plugins")
    }

    fn ledger(&self) -> Ledger {
        Ledger::mine(self.data(), HERE).unwrap()
    }

    fn old(&self) -> Option<HookYes> {
        self.ledger().hook_yes(FILE).cloned()
    }

    fn approves(&self, script: &str) -> HookYes {
        let (yes, bytes) = yes_to(script);
        keep_script(&hooks_folder(self.data()), &yes, &bytes).unwrap();
        let mut ledger = self.ledger();
        ledger.register_hook(FILE, yes.clone());
        ledger.keep(self.data()).unwrap();
        yes
    }

    fn removes_it_by_the_old_road(&self) {
        let mut ledger = self.ledger();
        ledger.drop_hook(FILE);
        ledger.keep(self.data()).unwrap();
    }

    fn with<T>(&self, how: impl FnOnce(&mut HooksWent, &Ground<'_>) -> T) -> T {
        let out = |yes: &HookYes| {
            assert_eq!(self.old().as_ref(), Some(yes), "it is taken out by its yes");
            self.taken_out.set(self.taken_out.get() + 1);
            if self.lets_go {
                self.removes_it_by_the_old_road();
            }
            self.lets_go
        };
        let home = self.home();
        let ground = Ground {
            data: self.data(),
            home: &home,
            here: HERE,
            plugin: self.plugin,
            out: self.writes.then_some(&out),
            took: &|_, _| self.took.iter().map(ToString::to_string).collect(),
        };
        how(&mut HooksWent::open(self.data(), HERE).unwrap(), &ground)
    }

    fn goes(&self) -> Option<()> {
        let of = Thing::Doc(DocId::from(7));
        self.with(|went, on| went.go(on, FILE, of))
    }

    fn agrees(&self) {
        self.with(HooksWent::agree);
    }

    fn rests(&self, rest: Option<Rest>) {
        assert!(set_rest(&self.home(), OWNER, name(), rest).unwrap());
    }

    fn kept(&self) -> Kept {
        scripts::kept(&self.home(), OWNER, name())
    }

    fn rest(&self) -> Option<Rest> {
        match self.kept() {
            Kept::Here(one) => one.rest,
            other => panic!("{other:?}"),
        }
    }

    fn runs_as_a_script(&self) -> bool {
        HooksWent::answers_for(self.data(), HERE, name()).is_some()
    }

    fn back(&self) -> Option<Back> {
        let went = HooksWent::open(self.data(), HERE).unwrap();
        went.hooks.get(FILE).map(|one| one.back)
    }

    fn cut_at(&self, back: Back) {
        let mut went = HooksWent::open(self.data(), HERE).unwrap();
        let over = went.hooks[FILE].clone();
        went.marks(self.data(), FILE, &over, back).unwrap();
    }
}

#[test]
fn what_the_person_approved_goes_over_as_it_was_and_the_old_book_goes_on_saying_it() {
    let world = World::new();
    let was = world.old();
    assert!(!world.runs_as_a_script());
    world.goes().unwrap();
    assert!(world.runs_as_a_script());
    assert_eq!((world.old(), world.rest()), (was.clone(), None));
    world.agrees();
    assert_eq!((world.old(), world.back()), (was, Some(Back::Stands)));
}

#[test]
fn cut_before_its_mark_the_old_road_goes_on_and_a_pause_given_meanwhile_stays() {
    let world = World::gone_over();
    std::fs::remove_file(crate::agents::folder(world.data()).join(NAMED)).unwrap();
    assert!(!world.runs_as_a_script());
    world.rests(Some(Rest::Paused));
    world.goes().unwrap();
    assert_eq!(world.rest(), Some(Rest::Paused));
    assert!(world.runs_as_a_script());
}

#[test]
fn one_that_is_not_what_was_approved_or_cannot_be_read_stays_where_it_was() {
    let changed = World::new();
    for at in crate::agents::scripts_of(&hooks_folder(changed.data()), name()) {
        std::fs::write(at, "exit 0\n").unwrap();
    }
    assert!(changed.goes().is_none());

    let taken = World::new();
    let (yes, bytes) = yes_to("exit 0\n");
    let other = script_of(&yes, &bytes, Thing::Doc(DocId::from(7))).unwrap();
    scripts::approve(&taken.home(), &other, jiff::Timestamp::now()).unwrap();
    assert!(taken.goes().is_none());
    assert!(matches!(taken.kept(), Kept::Here(one) if one.covers(&other)));

    let removed = World::new();
    removed.removes_it_by_the_old_road();
    assert!(removed.goes().is_none());

    for world in [changed, taken, removed] {
        assert!(!world.runs_as_a_script());
        assert_eq!(world.back(), None);
    }
}

#[test]
fn one_waits_while_the_old_round_still_writes_here() {
    let world = World::new();
    let mut ledger = world.ledger();
    ledger.consent(true);
    ledger.keep(world.data()).unwrap();
    assert!(world.goes().is_none());
    ledger.go_over();
    ledger.keep(world.data()).unwrap();
    world.goes().unwrap();
}

#[test]
fn one_that_rests_leaves_the_old_book_and_comes_back_when_it_goes_on() {
    for rest in [Rest::Paused, Rest::Off] {
        let world = World::gone_over();
        let was = world.old();
        world.rests(Some(rest));
        world.agrees();
        assert_eq!((world.old(), world.back()), (None, Some(Back::Left)));
        assert!(world.runs_as_a_script(), "where it is told to rest");
        world.agrees();
        assert_eq!(world.rest(), Some(rest));
        world.rests(None);
        world.agrees();
        assert_eq!((world.old(), world.back()), (was, Some(Back::Stands)));
    }
}

#[test]
fn a_pause_is_told_by_its_document_or_its_name_and_by_no_other() {
    let world = World::gone_over();
    let told = |file: &str, name: &str| world.with(|went, on| went.is_paused(on.home, file, name));
    assert!(!told(FILE, name()));
    world.rests(Some(Rest::Paused));
    assert!(told(FILE, "renamed.sh") && told("other.md", name()));
    assert!(!told("other.md", "other.sh"));
    world.rests(Some(Rest::Off));
    assert!(!told(FILE, name()), "a switch is no pause of theirs");
}

#[test]
fn it_rests_too_while_its_plugin_may_not_have_scripts_that_run() {
    let mut world = World::gone_over();
    world.plugin = Plugin::Rests;
    world.agrees();
    assert_eq!((world.old(), world.rest()), (None, None));
    world.plugin = Plugin::Keeps;
    world.agrees();
    assert!(world.old().is_some());
}

#[test]
fn cut_halfway_in_or_out_it_runs_once_and_ends_the_same() {
    for (rest, in_the_book) in [
        (Some(Rest::Paused), true),
        (Some(Rest::Paused), false),
        (None, true),
        (None, false),
    ] {
        let world = World::gone_over();
        world.rests(rest);
        world.cut_at(Back::Moving);
        if !in_the_book {
            world.removes_it_by_the_old_road();
        }
        assert!(world.runs_as_a_script());
        world.agrees();
        assert_eq!(world.rest(), rest);
        assert_eq!(world.old().is_some(), rest.is_none());
        assert!(world.runs_as_a_script());
    }
}

#[test]
fn one_the_person_removes_goes_from_the_files_that_call_it_and_from_the_old_book() {
    for rest in [None, Some(Rest::Paused)] {
        let world = World::gone_over();
        world.rests(rest);
        world.agrees();
        scripts::forget(&world.home(), OWNER, name()).unwrap();
        assert!(world.runs_as_a_script(), "which runs nothing");
        world.agrees();
        assert_eq!((world.old(), world.back()), (None, None));
        assert_eq!(world.taken_out.get(), 1);
        assert!(world.goes().is_none());
    }
}

#[test]
fn one_removed_that_some_file_still_calls_runs_nothing_and_is_taken_out_later() {
    let mut world = World::gone_over();
    world.lets_go = false;
    scripts::forget(&world.home(), OWNER, name()).unwrap();
    world.agrees();
    assert_eq!((world.old(), world.back()), (None, Some(Back::Left)));
    assert!(world.runs_as_a_script(), "which runs nothing");
    world.writes = false;
    world.agrees();
    assert_eq!((world.old(), world.taken_out.get()), (None, 1));
    world.writes = true;
    world.lets_go = true;
    world.agrees();
    assert_eq!((world.old(), world.back()), (None, None));
}

#[test]
fn one_whose_document_is_gone_leaves_whole_also_while_it_rests_and_only_where_tisty_may_write() {
    for rest in [None, Some(Rest::Paused)] {
        let mut world = World::gone_over();
        world.rests(rest);
        world.agrees();
        world.with(|went, on| went.end(on, &|_| false));
        world.writes = false;
        world.with(|went, on| went.end(on, &|_| true));
        assert!(matches!(world.kept(), Kept::Here(_)));
        world.writes = true;
        world.with(|went, on| went.end(on, &|_| true));
        assert!(matches!(world.kept(), Kept::Absent));
        assert_eq!((world.old(), world.back()), (None, None));
        assert_eq!(world.taken_out.get(), 1);
    }
}

#[test]
fn what_the_person_says_by_the_old_road_since_wins() {
    let removed = World::gone_over();
    removed.removes_it_by_the_old_road();
    assert!(!removed.runs_as_a_script());
    removed.agrees();
    assert!(matches!(removed.kept(), Kept::Absent));
    assert_eq!(removed.back(), None);

    let paused = World::gone_over();
    paused.rests(Some(Rest::Paused));
    paused.agrees();
    for world in [World::gone_over(), paused] {
        let now = world.approves("exit 0\n");
        assert!(!world.runs_as_a_script());
        world.agrees();
        assert!(matches!(world.kept(), Kept::Absent));
        assert_eq!((world.old(), world.back()), (Some(now), None));
        world.goes().unwrap();
        assert!(world.runs_as_a_script());
    }
}

#[test]
fn one_approved_since_with_its_name_is_the_one_that_runs() {
    let world = World::gone_over();
    world.rests(Some(Rest::Paused));
    world.agrees();
    let (other, _) = yes_to("exit 3\n");
    let mut ledger = world.ledger();
    ledger.register_hook("other.md", other.clone());
    ledger.keep(world.data()).unwrap();
    assert!(!world.runs_as_a_script());
    world.agrees();
    assert_eq!((world.old(), world.back()), (None, None));
    assert!(matches!(world.kept(), Kept::Absent));
    assert_eq!(world.ledger().hook_yes("other.md"), Some(&other));
    assert_eq!(world.taken_out.get(), 0);
}

#[test]
fn back_in_the_earlier_plugin_what_ran_goes_on_by_the_old_road_and_what_rested_does_not() {
    let mut runs = World::gone_over();
    let was = runs.old();
    runs.plugin = Plugin::Rests;
    runs.agrees();
    runs.plugin = Plugin::Earlier;
    runs.agrees();
    assert_eq!((runs.old(), runs.back()), (was, None));
    assert!(matches!(runs.kept(), Kept::Absent));
    assert!(!runs.runs_as_a_script());

    let mut rests = World::gone_over();
    rests.rests(Some(Rest::Paused));
    rests.plugin = Plugin::Earlier;
    rests.agrees();
    assert_eq!((rests.old(), rests.rest()), (None, Some(Rest::Paused)));
}

#[test]
fn nothing_moves_while_either_book_cannot_be_read() {
    let world = World::gone_over();
    world.rests(Some(Rest::Paused));
    let ledger = crate::agents::folder(world.data()).join("ledger.json");
    std::fs::write(&ledger, "{").unwrap();
    world.agrees();
    assert_eq!(world.back(), Some(Back::Stands));
    assert!(world.runs_as_a_script(), "the script is approved by itself");

    std::fs::remove_file(&ledger).unwrap();
    world.agrees();
    assert_eq!(
        (world.back(), world.rest()),
        (Some(Back::Left), Some(Rest::Paused))
    );

    std::fs::write(crate::agents::folder(world.data()).join(NAMED), "{").unwrap();
    assert!(HooksWent::open(world.data(), HERE).is_none());
    assert!(!world.runs_as_a_script());
}

#[test]
fn what_went_over_on_another_computer_says_nothing_here() {
    let world = World::gone_over();
    assert!(HooksWent::answers_for(world.data(), "another", name()).is_none());
    assert!(HooksWent::open(world.data(), "another").unwrap().is_empty());
}

fn replaced() -> World {
    let mut world = World::gone_over();
    world.took = vec![name()];
    world.agrees();
    world
}

#[test]
fn one_whose_script_another_entry_runs_leaves_the_old_book_for_good_and_goes_on_there() {
    let mut world = replaced();
    for took in [vec![name()], Vec::new()] {
        world.took = took;
        world.agrees();
        assert_eq!((world.old(), world.back()), (None, Some(Back::Replaced)));
        assert!(matches!(world.kept(), Kept::Here(_)));
    }
    assert_eq!(world.taken_out.get(), 0);
}

#[test]
fn one_that_never_went_over_leaves_the_old_book_too_once_another_entry_runs_its_script() {
    let mut world = World::new();
    world.agrees();
    assert!(world.old().is_some() && world.back().is_none());
    let (yes, script) = yes_to("exit 3\n");
    let mut wanted = script_of(&yes, &script, Thing::Doc(DocId::from(7))).unwrap();
    wanted.name = "another.sh".to_owned();
    scripts::approve(&world.home(), &wanted, jiff::Timestamp::now()).unwrap();
    for took in [vec!["another.sh"], Vec::new()] {
        world.took = took;
        world.agrees();
        assert_eq!((world.old(), world.back()), (None, Some(Back::Replaced)));
    }
    assert_eq!(world.taken_out.get(), 0);

    scripts::forget(&world.home(), OWNER, "another.sh").unwrap();
    world.agrees();
    assert_eq!((world.old(), world.back()), (None, None));
    assert_eq!(world.taken_out.get(), 1);
}

#[test]
fn back_in_the_earlier_plugin_one_replaced_keeps_its_script_until_its_files_let_what_they_had_return()
 {
    let mut world = replaced();
    world.plugin = Plugin::Earlier;
    for (writes, lets_go) in [(false, true), (true, false)] {
        (world.writes, world.lets_go) = (writes, lets_go);
        world.agrees();
        assert_eq!((world.old(), world.back()), (None, Some(Back::Replaced)));
        assert!(matches!(world.kept(), Kept::Here(_)));
    }
    world.lets_go = true;
    world.agrees();
    assert!(world.back().is_none() && matches!(world.kept(), Kept::Absent));
}

#[test]
fn one_replaced_that_goes_on_after_a_pause_is_not_told_in_the_old_book_again() {
    let mut world = replaced();
    world.rests(Some(Rest::Paused));
    world.plugin = Plugin::Earlier;
    world.agrees();
    world.plugin = Plugin::Keeps;
    world.took.clear();
    world.rests(None);
    world.agrees();
    assert_eq!((world.old(), world.back()), (None, Some(Back::Replaced)));
}

#[test]
fn cut_halfway_out_of_the_old_book_it_ends_the_same() {
    let world = replaced();
    world.cut_at(Back::Moving);
    world.agrees();
    assert_eq!((world.old(), world.back()), (None, Some(Back::Replaced)));
}

#[test]
fn back_in_the_earlier_plugin_one_replaced_is_asked_again_and_what_they_had_returns() {
    for still in [true, false] {
        let mut world = replaced();
        world.plugin = Plugin::Earlier;
        if !still {
            world.took.clear();
        }
        world.agrees();
        assert_eq!((world.old(), world.back()), (None, None));
        assert!(matches!(world.kept(), Kept::Absent));
        assert_eq!(world.taken_out.get(), 1);
    }
}

#[test]
fn back_in_the_earlier_plugin_nothing_returns_for_one_replaced_and_paused() {
    for still in [true, false] {
        let mut world = replaced();
        world.rests(Some(Rest::Paused));
        world.plugin = Plugin::Earlier;
        if !still {
            world.took.clear();
        }
        world.agrees();
        world.agrees();
        assert_eq!((world.old(), world.back()), (None, Some(Back::Replaced)));
        assert_eq!(world.rest(), Some(Rest::Paused));
        assert_eq!(world.taken_out.get(), 0);
    }
}

#[test]
fn one_replaced_and_registered_again_by_the_old_road_is_as_the_person_said_last() {
    let mut world = replaced();
    world.took.clear();
    let yes = world.approves("exit 1\n");
    world.agrees();
    assert_eq!((world.old(), world.back()), (Some(yes), None));
}
