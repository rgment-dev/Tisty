use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use tisty_core::api::mcp::hook_meter::Period;
use tisty_core::api::syncing::agents::{Kind, doc_of};

use super::super::agents_readers::readers_said;
use super::super::agents_sync::round_here;
use super::super::agents_sync::tests::{HERE, made_in_the_window, put, room};
use super::super::agents_takeable::{memory_waiting, takeable};
use super::super::papers::written_by_hand;
use super::super::tisty_skills::{shipped_apart, summed_apart};
use super::{looked_apart, round_apart};
use crate::Session;
use crate::session::{Aside, looks_in};
use crate::wiring::agents::Homes;

/// Counts how often the documents are read, and fails at one read with the session taken.
pub(crate) fn read_with_it_free(session: &Arc<Mutex<Session>>) -> Rc<Cell<usize>> {
    // The look outlives the test on its thread: holding the session, it would keep the store open.
    let (count, session) = (Rc::new(Cell::new(0)), Arc::downgrade(session));
    let read = count.clone();
    looks_in(move || {
        assert!(
            session.upgrade().is_some_and(|one| one.try_lock().is_ok()),
            "the documents are read with the session taken: whoever presses a switch waits for all of them"
        );
        read.set(read.get() + 1);
    });
    count
}

struct Set {
    session: Arc<Mutex<Session>>,
    homes: Homes,
    home: std::path::PathBuf,
    _tmp: tempfile::TempDir,
}

/// Two rules brought and synced, with nothing left to write.
fn settled() -> Set {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md", ".claude/rules/tone.md"]);
    round_here(&mut room.session, &room.homes, HERE).unwrap();
    Set {
        session: Arc::new(Mutex::new(room.session)),
        homes: room.homes,
        home: room.home,
        _tmp: room._tmp,
    }
}

#[test]
fn what_only_looks_at_the_agents_reads_them_with_the_session_free() {
    let set = settled();
    let read = read_with_it_free(&set.session);
    let each = |name: &str, look: &dyn Fn()| {
        read.set(0);
        look();
        assert!(read.get() > 0, "{name} read nothing, so it proves nothing");
    };

    each("agents_look", &|| {
        looked_apart(&set.session, &set.homes, HERE).unwrap();
    });
    each("agents_tisty_skills", &|| {
        summed_apart(&set.session, &set.homes, HERE);
    });
    each("agents_takeable", &|| {
        let seen = Aside::of(&crate::held(&set.session));
        takeable(&seen, &set.homes, HERE).unwrap();
    });
    each("agents_memory_waiting", &|| {
        let seen = Aside::of(&crate::held(&set.session));
        memory_waiting(&seen, &set.homes, HERE);
    });
    each("agent_skill_meters", &|| {
        super::super::skill_meter::skill_meters(&set.session, &set.homes, HERE);
    });
    each("agent_hook_meters", &|| {
        super::super::user_hooks::hook_meters(&set.session, Period::Change, None);
    });
    each("agent_doc", &|| {
        let seen = Aside::of(&crate::held(&set.session));
        let file = super::super::agents_sync::bodies(&seen)[0].0.clone();
        super::super::agent_docs::card_of(&seen, Some(&set.homes), HERE, &file).unwrap();
    });
    each("agents_skill_readers", &|| {
        let seen = Aside::of(&crate::held(&set.session));
        readers_said(&seen, &set.homes, HERE);
    });
}

#[test]
fn a_round_with_nothing_to_write_reads_the_agents_with_the_session_free() {
    let set = settled();
    let read = read_with_it_free(&set.session);

    let round = round_apart(&set.session, &set.homes, HERE).unwrap();

    assert!(read.get() > 0);
    assert_eq!(round.told.len(), 2);
    assert!(round.told.iter().all(|one| one.standing == "upToDate"));
}

#[test]
fn a_round_with_something_to_write_still_writes_it() {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md"]);
    round_here(&mut room.session, &room.homes, HERE).unwrap();
    let file = made_in_the_window(&mut room);
    let body = doc_of("claude", Kind::Rule, "rules/style.md", b"Spanish.\n").unwrap();
    written_by_hand(&mut room.session, file, body, None, None).unwrap();
    let session = Mutex::new(room.session);

    round_apart(&session, &room.homes, HERE).unwrap();

    let written = std::fs::read_to_string(room.home.join(".claude/rules/style.md")).unwrap();
    assert_eq!(written, "Spanish.\n");
}

#[test]
fn a_file_changed_outside_is_said_by_a_round_that_writes_nothing() {
    let set = settled();
    put(&set.home.join(".claude/rules/tone.md"), "Long answers.\n");
    let read = read_with_it_free(&set.session);

    let round = round_apart(&set.session, &set.homes, HERE).unwrap();

    assert!(read.get() > 0);
    assert!(round.told.iter().any(|one| one.standing == "outside"));
    let kept = std::fs::read_to_string(set.home.join(".claude/rules/tone.md")).unwrap();
    assert_eq!(kept, "Long answers.\n");
}

#[test]
fn opening_the_app_reads_the_agents_with_the_session_free_once_tistys_skills_are_in_place() {
    let set = settled();
    let read = read_with_it_free(&set.session);

    let said = shipped_apart(&set.session, &set.homes, HERE);

    assert!(read.get() > 0);
    assert!(!said.on);
}
