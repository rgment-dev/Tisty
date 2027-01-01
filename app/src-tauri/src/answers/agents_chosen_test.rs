use tisty_core::api::syncing::mirror::Finish;

use super::*;
use crate::answers::agents_sync::tests::{HERE, Room, room};
use crate::answers::agents_sync::{kept_side, round_now};

const AT: &str = ".codex/AGENTS.md";

fn changed_outside(over: bool) -> Room {
    let mut room = room();
    room.bring(&[AT]);
    let data = room.session.paths.data().to_path_buf();
    let mut ledger = Ledger::open(&data, HERE);
    round_now(&room.session, &room.homes, &mut ledger);
    if over {
        ledger.go_over();
        ledger.keep(&data).unwrap();
    }
    std::fs::write(room.at(AT), "Theirs.\n").unwrap();
    room
}

fn keeps_tisty(room: &mut Room) -> Result<(), String> {
    let at = room.at(AT);
    let told = kept_side(&mut room.session, &room.homes, HERE, &at, true);
    told.map(drop).map_err(|why| why.code.to_string())
}

#[test]
fn before_going_over_the_document_is_written_at_once() {
    let mut room = changed_outside(false);

    keeps_tisty(&mut room).unwrap();

    assert_eq!(room.read(AT), "Codex rules.\n");
}

#[test]
fn with_no_mirror_to_tell_it_says_so_and_leaves_the_file_as_it_was() {
    let mut room = changed_outside(true);

    assert_eq!(keeps_tisty(&mut room), Err("agentHeld".to_owned()));

    assert_eq!(room.read(AT), "Theirs.\n");
    let gone = made_again(&room.session, &[Path::new(&room.at(AT))]).unwrap();
    assert!(gone.is_empty());
}

#[test]
fn the_file_chosen_after_going_over_goes_into_the_document() {
    let mut room = changed_outside(true);
    let at = room.at(AT);

    kept_side(&mut room.session, &room.homes, HERE, &at, false).unwrap();

    let docs = room.session.paths.docs();
    let says = |file: &str| tisty_core::docs::read(&docs, file).unwrap();
    let mut all = room.session.state.docs.values();
    assert!(all.any(|one| says(&one.file).ends_with("Theirs.\n")));
    assert_eq!(room.read(AT), "Theirs.\n");
}

#[test]
fn a_file_is_known_by_where_it_is_though_its_folder_was_taken_away_too() {
    let home = tempfile::tempdir().unwrap();
    let real = std::fs::canonicalize(home.path()).unwrap();

    let at = as_led(&home.path().join("skills/foo/SKILL.md"));

    assert_eq!(at, real.join("skills/foo/SKILL.md"));
}

const TONE: &str = ".claude/rules/tone.md";

/// A file whose document left Tisty once Agents went over.
fn left_behind() -> Room {
    let mut room = room();
    room.bring(&[TONE]);
    let data = room.session.paths.data().to_path_buf();
    let mut ledger = Ledger::open(&data, HERE);
    ledger.go_over();
    ledger.keep(&data).unwrap();
    let all = room.session.state.docs.values();
    let ids: Vec<String> = all.map(|one| one.id.to_string()).collect();
    for id in ids {
        room.session.drop_doc(&id).unwrap();
    }
    assert_eq!(room.look().loose.len(), 1);
    room
}

fn takes_away(room: &Room) -> Result<(), String> {
    let at = room.at(TONE);
    let told = agents_sync::loosened(&room.session, &room.homes, HERE, &at, true);
    told.map(drop).map_err(|why| why.code.to_string())
}

#[test]
fn a_file_no_mirror_keeps_still_goes_with_a_copy_once_the_rest_went_over() {
    let room = left_behind();

    takes_away(&room).unwrap();

    assert!(!Path::new(&room.at(TONE)).exists());
    assert_eq!(room.kept(TONE), 1);
}

/// As a mirror of Agents left it, and changed since.
fn kept_by_a_mirror(room: &Room) -> PathBuf {
    let at = PathBuf::from(room.at(TONE));
    let real = at.canonicalize().unwrap();
    let machine = tisty_core::machine::here().unwrap();
    let doc = tisty_core::model::DocId::generate().to_string();
    let from = "agents/claude-rules/claude";
    Book::change(&room.session.paths.mirrors(), &machine, |book| {
        book.known(&real, &doc, from, "abc", Finish::default());
    })
    .unwrap();
    at
}

#[test]
fn a_file_a_mirror_keeps_is_not_the_older_books_to_take_away() {
    let room = left_behind();
    let at = kept_by_a_mirror(&room);

    assert_eq!(takes_away(&room), Err("agentHeld".to_owned()));

    assert!(at.exists());
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_file_its_mirror_cannot_take_away_now_stays_and_is_not_said_to_have_changed() {
    let room = left_behind();
    let at = kept_by_a_mirror(&room);
    let was = std::fs::read(&at).unwrap();
    let Room {
        homes,
        session,
        home: _home,
        _tmp,
    } = room;

    let told = loosened(
        &Mutex::new(session),
        &homes,
        HERE,
        &at.to_string_lossy(),
        true,
    );

    assert_eq!(told.unwrap_err().code, "agentFileNotDeleted");
    assert_eq!(std::fs::read(&at).unwrap(), was);
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_file_is_said_to_have_changed_only_when_somebody_changed_it() {
    use crate::answers::agents_drop::mirrored::why_stays;
    use tisty_core::api::syncing::mirror::{Act, Why};

    let says = |act| why_stays(act).code;
    assert_eq!(says(Some(Act::Wait(Why::Behind))), "agentFileStays");
    for act in [
        None,
        Some(Act::Wait(Why::Failed)),
        Some(Act::Wait(Why::Moving)),
        Some(Act::Wait(Why::Unagreed)),
    ] {
        assert_eq!(says(act), "agentFileNotDeleted", "{act:?}");
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn only_the_document_whose_choice_changed_is_told_to_the_mirrors() {
    use crate::answers::agents_drop::mirrored::{Choice, Mirrored};
    let mut room = changed_outside(true);
    room.bring(&[TONE]);
    let data = room.session.paths.data();
    let one = room.session.state.docs.values().next().unwrap();
    for (here, told) in [(false, [1, 0]), (true, [0, 1])] {
        let was = Ledger::open(data, HERE);
        let mut now = was.clone();
        now.take(&one.file, here);
        now.keep(data).unwrap();

        // Said again, it is told again: the mirrors may have failed the first time.
        for was in [was, now] {
            let at = (HERE, &was);
            let all = Choice::between(&room.session, Some(&room.homes), at, (&one.file, here));

            let of = |side: Option<Mirrored>| side.map(|one| one.still_in(&room.session));
            let all = [of(all.out), of(all.back)].map(Option::unwrap_or_default);
            assert_eq!(all.each_ref().map(|one| one.len()), told);
            assert!(all.iter().flatten().all(|id| *id == one.id));
        }
    }
}
