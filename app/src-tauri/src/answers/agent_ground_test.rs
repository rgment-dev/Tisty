use std::sync::Mutex;

use serde_json::Value;
use tisty_core::api::syncing::agents::Kind;

use super::*;
use crate::answers::agent_docs::{card_naming, card_of};
use crate::answers::agents_sync::round_here;
use crate::answers::agents_sync::tests::{
    HERE, Room, doc_here, doc_of_file, put, room, shared_readers_room, twin_pair,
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
        self.aged(Duration::ZERO, Duration::ZERO);
        card
    }

    fn aged(&self, weighed: Duration, asked: Duration) {
        let mut session = held(&self.session);
        let kept = session.ground.as_mut().unwrap();
        let now = Instant::now();
        kept.since = now.checked_sub(weighed).unwrap();
        kept.asked = now.checked_sub(asked).unwrap();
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
    room.session.ground = Some(Shared {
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
fn what_was_weighed_is_let_go_after_a_moment_or_when_no_card_follows() {
    let mut room = room();
    room.bring(&[]);
    let file = skill(&mut room, "plan", "Body.\n");
    let all = asked(room);
    let kept = || held(&all.session).ground.as_ref().unwrap().ground.clone();
    all.card(&file);
    for (weighed, asked, stays) in [
        (Duration::ZERO, Duration::ZERO, true),
        (SHARED_FOR, Duration::ZERO, false),
        (IN_A_ROW, IN_A_ROW, false),
    ] {
        let before = kept();
        all.aged(weighed, asked);
        all.card(&file);
        assert_eq!(
            Arc::ptr_eq(&before, &kept()),
            stays,
            "{weighed:?} {asked:?}"
        );
    }
}
