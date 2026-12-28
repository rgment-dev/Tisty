use std::sync::Mutex;

use serde_json::Value;
use tisty_core::api::syncing::agents::Kind;

use super::*;
use crate::answers::agent_docs::{card_naming, card_of};
use crate::answers::agents_sync::round_here;
use crate::answers::agents_sync::tests::{
    HERE, Room, doc_here, doc_of_file, from_another_computer, put, room, shared_readers_room,
    twin_pair,
};

struct Asked {
    session: Mutex<Session>,
    homes: Homes,
    home: std::path::PathBuf,
    _tmp: tempfile::TempDir,
}

fn asked(room: Room) -> Asked {
    Asked {
        session: Mutex::new(room.session),
        homes: room.homes,
        home: room.home,
        _tmp: room._tmp,
    }
}

impl Asked {
    fn card(&self, file: &str) -> Value {
        let seen = Aside::of(&held(&self.session));
        let card = card_naming(&self.session, &seen, &self.homes, HERE, file, &|_| true);
        serde_json::to_value(card.unwrap()).unwrap()
    }

    fn weighed_again(&self, file: &str) -> Value {
        let card = card_of(&held(&self.session), Some(&self.homes), HERE, file);
        serde_json::to_value(card.unwrap()).unwrap()
    }

    // Kept fresh, so what is told right after rests on what was weighed before and not on the time gone by.
    fn warmed(&self, file: &str) -> Value {
        let card = self.card(file);
        let place = held(&self.session).ground.clone();
        let now = Instant::now();
        if let Some(kept) = kept_in(&place).as_mut() {
            (kept.since, kept.asked) = (now, now);
        }
        card
    }

    fn ledger(&self, change: impl FnOnce(&mut Ledger)) {
        let data = held(&self.session).paths.data().to_path_buf();
        let mut ledger = Ledger::open(&data, HERE);
        change(&mut ledger);
        ledger.keep(&data).unwrap();
    }

    fn rewritten(&self, file: &str, was: &str, now: &str) {
        let docs = held(&self.session).paths.docs();
        let body = docs::read(&docs, file).unwrap();
        assert!(body.contains(was), "{body}");
        put(
            &docs::resolve(&docs, file).unwrap(),
            &body.replace(was, now),
        );
    }

    fn changes(&self, file: &str, what: &str, change: impl FnOnce(&Self)) {
        let before = self.warmed(file);
        change(self);
        let told = self.card(file);
        assert_eq!(told, self.weighed_again(file), "{what}");
        assert_ne!(told, before, "{what} changed nothing on the card");
    }
}

fn skill(room: &mut Room, name: &str, said: &str) -> String {
    doc_here(
        room,
        "claude",
        Kind::Skill,
        &format!("{name}/SKILL.md"),
        said,
    )
}

#[test]
fn many_cards_in_a_row_read_the_documents_once_and_not_once_for_each() {
    const MANY: u64 = 24;
    let mut room = room();
    room.bring(&[]);
    let files: Vec<String> = (0..MANY)
        .map(|n| skill(&mut room, &format!("things-{n}"), "Body.\n"))
        .collect();
    let all = asked(room);
    tisty_core::counting::from_now();
    for file in &files {
        assert!(all.card(file).is_object());
    }
    let opened = tisty_core::counting::from_now();
    assert!(opened < MANY * MANY / 2, "{opened}");
}

#[test]
fn a_card_asked_again_at_once_says_what_changed_since() {
    let mut room = room();
    room.bring(&[]);
    let file = skill(&mut room, "plan", "Body.\n");
    round_here(&mut room.session, &room.homes, HERE).unwrap();
    let id = doc_of_file(&room, &file);
    let all = asked(room);
    let at = all.home.join(".claude/skills/plan/SKILL.md");

    all.changes(&file, "the file of the assistant", |_| put(&at, "Other.\n"));
    all.changes(&file, "that file gone", |_| {
        std::fs::remove_file(&at).unwrap()
    });
    all.changes(&file, "the document, written by another hand", |all| {
        all.rewritten(&file, "Body.", "By hand.");
    });
    all.changes(&file, "the document back as it was", |all| {
        all.rewritten(&file, "By hand.", "Body.");
    });
    all.changes(&file, "the sync paused", |all| {
        all.ledger(|one| one.turn("claude", false));
    });
    all.changes(&file, "left out on this computer", |all| {
        all.ledger(|one| one.take(&file, false));
    });
    all.changes(&file, "deleted", |all| {
        held(&all.session)
            .commit(tisty_core::Op::DocDelete { id })
            .unwrap();
    });
}

#[test]
fn a_document_made_for_the_same_place_shows_at_once_as_its_rival() {
    let mut room = room();
    room.bring(&[]);
    let rule = |room: &mut Room, said| doc_here(room, "claude", Kind::Rule, "CLAUDE.md", said);
    let file = rule(&mut room, "Body.\n");
    let ledger = Ledger::open(room.session.paths.data(), HERE);
    *kept_in(&room.session.ground) = Some(Shared {
        state: Arc::downgrade(&room.session.state),
        since: Instant::now(),
        asked: Instant::now(),
        ground: Arc::new(Ground::of(&room.session, Some(&room.homes), &ledger)),
        homes: room.homes.clone(),
        ledger,
    });
    rule(&mut room, "Another.\n");
    let all = asked(room);
    let told = all.card(&file);
    assert_eq!(told, all.weighed_again(&file));
    assert_eq!(told["rivals"].as_array().unwrap().len(), 1, "{told}");
}

#[test]
fn one_written_by_its_twin_says_at_once_that_the_twin_changed() {
    let mut room = shared_readers_room();
    room.bring(&[]);
    let made = twin_pair(&mut room, ["More.\n", "More.\n"]);
    round_here(&mut room.session, &room.homes, HERE).unwrap();
    let (codex, harness) = (&made[0], &made[2]);
    let all = asked(room);
    for file in [codex, harness] {
        assert_eq!(all.warmed(file), all.weighed_again(file));
    }
    for (file, twin) in [(harness, codex), (codex, harness)] {
        all.changes(file, "its twin", |all| {
            all.rewritten(twin, "Body.", "By hand.");
        });
        all.rewritten(twin, "By hand.", "Body.");
    }
}

#[test]
fn a_ground_answers_for_a_moment_only_while_cards_follow_one_another_and_is_let_go_then() {
    let mut room = room();
    room.bring(&[]);
    let ledger = Ledger::open(room.session.paths.data(), HERE);
    let state = room.session.state.clone();
    let start = Instant::now();
    let place = Mutex::new(Some(Shared {
        state: Arc::downgrade(&state),
        since: start,
        asked: start,
        ground: Arc::new(Ground::of(&room.session, Some(&room.homes), &ledger)),
        homes: room.homes.clone(),
        ledger: ledger.clone(),
    }));
    let holds = |asked: Duration, now: Duration| {
        let mut kept = kept_in(&place);
        let one = kept.as_mut().unwrap();
        one.asked = start + asked;
        one.holds(&state, &ledger, &room.homes, start + now)
    };
    let instant = Duration::from_millis(1);
    assert!(holds(Duration::ZERO, IN_A_ROW - instant));
    assert!(!holds(Duration::ZERO, IN_A_ROW));
    assert!(holds(SHARED_FOR - instant, SHARED_FOR - instant));
    assert!(!holds(SHARED_FOR, SHARED_FOR));

    let_go(&place, start + SHARED_FOR - instant);
    assert!(kept_in(&place).is_some());
    let_go(&place, start + SHARED_FOR);
    assert!(kept_in(&place).is_none());
}

#[test]
fn every_card_says_the_same_as_when_weighed_on_its_own() {
    let mut room = shared_readers_room();
    room.bring(&[".claude/CLAUDE.md"]);
    twin_pair(&mut room, ["More.\n", "More.\n"]);
    let rule = doc_here(&mut room, "claude", Kind::Rule, "CLAUDE.md", "Spanish.\n");
    let left = doc_here(&mut room, "claude", Kind::Rule, "CLAUDE.md", "French.\n");
    let mine = skill(&mut room, "plan", "Mine.\n");
    doc_here(
        &mut room,
        "global",
        Kind::Skill,
        "plan/SKILL.md",
        "For all.\n",
    );
    doc_here(&mut room, "global", Kind::Rule, "for-all.md", "For all.\n");
    let theirs = from_another_computer(&mut room, Kind::Rule, "rules/there.md", "There.\n");
    put(
        &room.home.join(".claude/skills/taken/SKILL.md"),
        "Not ours.\n",
    );
    skill(&mut room, "taken", "Ours.\n");
    round_here(&mut room.session, &room.homes, HERE).unwrap();
    let files: Vec<String> = room
        .session
        .state
        .docs
        .values()
        .map(|one| one.file.clone())
        .collect();
    let all = asked(room);
    all.ledger(|one| one.take(&left, false));
    all.rewritten(&mine, "Mine.", "By hand.");
    put(&all.home.join(".claude/CLAUDE.md"), "Changed there.\n");

    let told: Vec<Value> = files.iter().map(|one| all.card(one)).collect();
    let alone: Vec<Value> = files.iter().map(|one| all.weighed_again(one)).collect();
    assert_eq!(told, alone);
    let here = |file: &str| {
        let at = files.iter().position(|one| one == file).unwrap();
        told[at]["here"].as_str().unwrap().to_owned()
    };
    assert_eq!(here(&left), "declined");
    assert_eq!(here(&theirs), "waiting");
    assert_eq!(here(&mine), "notAgreed");
    assert_eq!(here(&rule), "contested");
}
