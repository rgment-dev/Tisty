use super::super::carried::tests::*;
use super::*;
use crate::agents::{Kind, Seen, Went, doc_of, meant_for};
use crate::event::DeviceId;
use crate::mirror::{Act, Why};

impl World {
    fn in_the_distro(&self, holds: &Ledger) -> Gate {
        let asked = Asked {
            state: &self.state,
            docs: self.docs.path(),
            root: Some(self.root),
            ledger: &self.ledger,
            me: &DeviceId(HERE.into()),
        };
        gate_of_distro(&asked, holds, &whose(), &self.book)
    }

    fn distro(&self) -> Ledger {
        let mut one = Ledger::of_distro(self.data.path(), "machine-here", "abc-12").unwrap();
        one.consent(true);
        one
    }

    fn reaches(&self, file: &str) -> Option<Seen> {
        self.in_the_distro(&self.distro()).seen(file)
    }
}

fn gone_over(places: &[&'static str]) -> World {
    let mut world = world(places);
    let data = tempfile::tempdir().unwrap();
    let mut went = Went::open(data.path(), "machine-here").unwrap();
    world.going_over(&mut went);
    world
}

#[test]
fn a_rule_for_all_let_out_since_reaches_the_distro_and_none_before() {
    let mut world = gone_over(&["claude"]);
    let file = world.doc(HERE, "global/rule/new.md", "One.\n");
    world.new_round();
    assert_eq!(world.reaches(&file), Some(Seen::WaitingHere));
    let ledger = world.ledger.clone();
    world.yes_to(&file, "One.\n");
    world.new_round();
    assert_eq!(world.reaches(&file), Some(Seen::Admitted));
    assert_eq!(world.ledger, ledger, "the old book gets no permission");
}

#[test]
fn a_skill_another_computer_approved_reaches_the_distro_once_it_is_let_out_here() {
    let mut world = gone_over(&["claude"]);
    let file = world.doc(THERE, "claude/skill/tidy/SKILL.md", "One.\n");
    assert!(world.new_round().values().eq([&Act::Wait(Why::Elsewhere)]));
    assert_eq!(world.reaches(&file), Some(Seen::WaitingHere));
    let ledger = world.ledger.clone();
    world.yes_to(&file, "One.\n");
    world.new_round();
    assert_eq!(world.reaches(&file), Some(Seen::Admitted));
    assert_eq!(world.ledger, ledger);
}

#[test]
fn words_another_computer_approved_for_this_one_reach_the_distro_only_as_they_were_let_out() {
    let mut world = gone_over(&["claude"]);
    world.in_a_folder_of(HERE);
    let body = doc_of("claude", Kind::Rule, "rules/a.md", b"One.\n").unwrap();
    let body = meant_for(&body, Some(&DeviceId(HERE.into()))).unwrap();
    let file = world.doc_as(THERE, &body, true);
    world.new_round();
    assert_eq!(world.reaches(&file), Some(Seen::WaitingHere));
    world.yes_to(&file, "One.\n");
    world.new_round();
    assert_eq!(world.reaches(&file), Some(Seen::Admitted));
    world.says(THERE, &file, &body.replace("One.", "Two."), true);
    world.new_round();
    assert_eq!(world.files()[".claude/rules/a.md"], "One.\n");
    assert_eq!(world.reaches(&file), Some(Seen::WaitingHere));
}

#[test]
fn what_is_stopped_here_does_not_reach_the_distro_and_leaves_what_it_has() {
    let mut world = gone_over(&["claude", "gemini"]);
    let rule = world.doc(HERE, "global/rule/new.md", "One.\n");
    let own = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.yes_to(&rule, "One.\n");
    world.new_round();
    let mut distro = world.distro();
    distro.applied_to(
        std::path::Path::new("/home/rina/.claude/a.md"),
        [rule.clone()],
    );
    for (file, key) in [(&rule, FOR_ALL), (&own, "claude-main")] {
        assert_eq!(world.reaches(file), Some(Seen::Admitted));
        let stop = Pause {
            mirror: named(&whose(), key),
            doc: Some(world.id(file).to_string()),
            place: None,
        };
        world.book.pause(stop.clone(), true);
        assert_eq!(world.reaches(file), Some(Seen::WaitingHere));
        assert_eq!(world.in_the_distro(&distro).held(file), *file == rule);
        // The old book keeps it stopped for an earlier Tisty, and here the person let it go on.
        world.ledger.take(file, false);
        world.book.pause(stop, false);
        assert_eq!(world.reaches(file), Some(Seen::Admitted));
    }
}

#[test]
fn an_assistant_turned_off_here_says_nothing_of_the_distro() {
    let mut world = gone_over(&["claude"]);
    let file = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.new_round();
    let whole = Pause {
        mirror: named(&whose(), "claude-main"),
        doc: None,
        place: Some("claude".into()),
    };
    world.book.pause(whole, true);
    assert_eq!(world.reaches(&file), Some(Seen::Admitted));
}

#[test]
fn what_agents_left_alone_in_a_folder_here_says_nothing_of_the_distro() {
    let mut world = gone_over(&["claude"]);
    let file = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.new_round();
    let id = world.id(&file).to_string();
    let part = |doc: Option<&str>, place: Option<&str>| Pause {
        mirror: named(&whose(), "claude-main"),
        doc: doc.map(str::to_owned),
        place: place.map(str::to_owned),
    };
    for one in [part(None, None), part(Some(&id), Some("claude"))] {
        world.book.pause_aside(one.clone(), true);
        assert_eq!(world.reaches(&file), Some(Seen::Admitted));
        world.book.pause(one.clone(), true);
        assert_eq!(world.reaches(&file), Some(Seen::WaitingHere));
        world.book.pause(one, false);
    }
    world
        .book
        .pause_aside(part(Some(&id), Some("claude")), true);
    world.ledger.take(&file, false);
    assert_eq!(world.reaches(&file), Some(Seen::WaitingHere));
}

#[test]
fn before_going_over_only_the_old_book_is_asked() {
    let mut world = gone_over(&["claude"]);
    let file = world.doc(HERE, "global/rule/new.md", "One.\n");
    world.yes_to(&file, "One.\n");
    world.new_round();
    world.back_in_an_earlier_one();
    assert_eq!(world.reaches(&file), Some(Seen::WaitingHere));
}
