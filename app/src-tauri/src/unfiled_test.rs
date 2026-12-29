use tisty_core::event::TaskAdd;

use super::*;

fn opened(room: &Path) -> Session {
    let paths = tisty_core::Paths::new(room.join("data"), room.join("config"));
    Session::at(paths).unwrap()
}

fn adding(title: &str) -> (tisty_core::TaskId, Vec<Op>) {
    let id = ulid::Ulid::generate();
    let d = TaskAdd {
        date: Some(tisty_core::DateSpec::all_day(
            jiff::civil::date(2026, 12, 28),
            "America/Santiago",
        )),
        ..TaskAdd::new(title, "a0")
    };
    (id, vec![Op::TaskAdd { id, d }])
}

fn saying(private: &Path, text: &str) -> (PathBuf, Unfiled) {
    kept(private)
        .into_iter()
        .find(|(_, one)| one.text == text)
        .unwrap()
}

#[test]
fn a_capture_kept_on_the_way_out_is_filed_at_the_next_start_as_it_was_read() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let private = session.paths.private();
    let (first, ops) = adding("pagar la luz");
    keep(&private, "quick", "pagar la luz", ops);
    let (second, ops) = adding("llamar a Ana");
    keep(&private, "main", "llamar a Ana", ops);
    drop(session);

    session = opened(room.path());
    filed(&mut session);

    let task = &session.state.tasks[&first];
    assert_eq!(task.title, "pagar la luz");
    assert_eq!(
        task.date.as_ref().unwrap().at.date(),
        jiff::civil::date(2026, 12, 28),
        "the day it was read as, not one worked out again",
    );
    assert_eq!(session.state.tasks[&second].title, "llamar a Ana");
    assert!(kept(&private).is_empty());
}

#[test]
fn one_already_there_is_not_filed_twice() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let (_, ops) = adding("pagar la luz");
    keep(
        &session.paths.private(),
        "quick",
        "pagar la luz",
        ops.clone(),
    );
    session.commit_all(ops).unwrap();
    let written = session.log().unwrap().len();

    filed(&mut session);

    assert_eq!(session.log().unwrap().len(), written);
    assert!(kept(&session.paths.private()).is_empty());
}

#[test]
fn two_that_open_at_once_file_it_once_and_never_over_what_was_done_since() {
    let room = tempfile::tempdir().unwrap();
    let (mut one, mut other) = (opened(room.path()), opened(room.path()));
    let (id, ops) = adding("pagar la luz");
    let private = one.paths.private();
    keep(&private, "quick", "pagar la luz", ops.clone());
    filed(&mut one);
    one.commit(Op::TaskDone { id, filled: false }).unwrap();
    keep(&private, "quick", "pagar la luz", ops);

    filed(&mut other);

    let added = |one: &Event| matches!(one.op, Op::TaskAdd { .. });
    assert_eq!(
        other.log().unwrap().iter().filter(|one| added(one)).count(),
        1
    );
    assert_eq!(other.state.tasks[&id].status, tisty_core::Status::Done);
}

#[test]
fn a_store_that_is_only_busy_keeps_it_for_the_next_start_without_a_word() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let private = session.paths.private();
    let (id, ops) = adding("pagar la luz");
    keep(&private, "quick", "pagar la luz", ops);
    let lock = session
        .paths
        .store()
        .join(&session.config.device_id.0)
        .join(".lock");
    let held = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock)
        .unwrap();
    held.lock().unwrap();

    filed(&mut session);
    assert_eq!(asked(&private), None);
    assert_eq!(kept(&private).len(), 1);

    held.unlock().unwrap();
    filed(&mut session);
    assert!(session.state.tasks.contains_key(&id));
}

#[test]
fn one_refused_for_good_is_put_to_the_person_and_goes_once_they_send_it() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    keep(private, "quick", " pagar la luz ", adding("pagar la luz").1);
    keep(private, "quick", "llamar a Ana", adding("llamar a Ana").1);
    assert_eq!(asked(private), None);
    let (at, mut one) = saying(private, "pagar la luz");
    one.refused = true;
    write(&at, &one);

    assert_eq!(asked(private).as_deref(), Some("pagar la luz"));
    let_go(private, "llamar a Ana");
    assert_eq!(
        kept(private).len(),
        2,
        "only one put to the person is let go"
    );
    let_go(private, "pagar la luz");
    assert_eq!(asked(private), None);
    assert_eq!(kept(private).len(), 1);
}

#[test]
fn what_a_field_still_has_is_not_filed_for_the_person_who_stayed() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let private = session.paths.private();
    keep(&private, "main", "en su campo", adding("en su campo").1);
    let (quick, ops) = adding("de la captura rápida");
    keep(&private, "quick", "de la captura rápida", ops);
    let (before, ops) = adding("de otra vez");
    keep(&private, "main", "de otra vez", ops);
    let (at, mut one) = saying(&private, "de otra vez");
    one.run = ulid::Ulid::generate();
    write(&at, &one);

    back_in_their_fields(&private);
    let mut said = filed(&mut session);
    said.sort();

    let mut there: Vec<_> = session.state.tasks.keys().copied().collect();
    there.sort();
    let mut expected = vec![quick, before];
    expected.sort();
    assert_eq!(there, expected);
    assert_eq!(said, ["de la captura rápida", "de otra vez"]);
}

#[test]
fn sending_the_same_words_again_leaves_one_and_filing_them_leaves_none() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    keep(private, "quick", "pagar la luz", adding("pagar la luz").1);
    keep(private, "quick", "pagar la luz", adding("pagar la luz").1);
    keep(private, "main", "pagar la luz", adding("pagar la luz").1);
    assert_eq!(kept(private).len(), 2);

    sent(private, "quick", "pagar la luz ");

    let left = kept(private);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].1.window, "main");
}

#[test]
fn one_that_cannot_be_read_stays_where_it_is_and_stops_no_other() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let private = session.paths.private();
    let (id, ops) = adding("pagar la luz");
    keep(&private, "quick", "pagar la luz", ops);
    let odd = private.join(KEPT).join("00000000000000000000000000.json");
    std::fs::write(&odd, "not one of ours").unwrap();

    filed(&mut session);

    assert!(session.state.tasks.contains_key(&id));
    assert!(odd.exists());
    assert!(kept(&private).is_empty());
}

#[test]
fn a_capture_kept_from_a_document_an_agent_told_is_marked_when_filed_and_from_any_other_is_not() {
    for told in [true, false] {
        let room = tempfile::tempdir().unwrap();
        let mut session = opened(room.path());
        let file = crate::answers::papers::made_with(&mut session, None, None, "# Trip\n")
            .unwrap()
            .id;
        if told {
            let body = "# Trip\n\nAside.\n";
            tisty_core::docs::write(&session.paths.docs(), &file, body).unwrap();
            let talking = tisty_core::event::Whence::default().talking(true);
            session.words_from(talking, |now| now.retell(&file, body, None));
        }
        assert_eq!(session.state.talked_in(&file), told);
        let private = session.paths.private();
        let (id, mut ops) = adding("book the train");
        let Op::TaskAdd { d, .. } = &mut ops[0] else {
            panic!("a task is added");
        };
        d.source = Some(format!("{file}#trip"));
        keep(&private, "quick", "book the train", ops);
        drop(session);

        let mut session = opened(room.path());
        filed(&mut session);

        assert_eq!(session.state.tasks[&id].talked.contains(&id), told);
        assert_eq!(session.state.tasks[&id].talked.len(), usize::from(told));
    }
}
