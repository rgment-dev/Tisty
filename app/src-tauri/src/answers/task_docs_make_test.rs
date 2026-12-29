use super::*;
use crate::answers::papers::saved;
use tisty_core::event::TaskAdd;

fn session() -> (tempfile::TempDir, Session) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = tisty_core::Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    std::fs::create_dir_all(paths.docs()).unwrap();
    let session = Session::at(paths).unwrap();
    (tmp, session)
}

fn task_without_page(session: &mut Session) -> TaskId {
    let id = ulid::Ulid::generate();
    session
        .commit(Op::TaskAdd {
            id,
            d: TaskAdd::new("Mudanza", "a0"),
        })
        .unwrap();
    id
}

#[test]
fn a_page_made_by_the_first_words_is_not_written_over_what_an_agent_wrote_in_it_next() {
    let (_tmp, mut session) = session();
    let task = task_without_page(&mut session);
    let session = Mutex::new(session);

    let file = making(&session, task.to_string(), Some("Mine.\n".into()))
        .unwrap()
        .file;
    let theirs = "Mine.\n\nNote from the agent.\n";
    tisty_core::docs::write(&held(&session).paths.docs(), &file, theirs).unwrap();

    let refused = saved(
        &session,
        file.clone(),
        "Mine, more.\n".into(),
        None,
        None,
        None,
    );

    assert_eq!(refused.err().unwrap().code, "documentMoved");
    assert_eq!(
        tisty_core::docs::read(&held(&session).paths.docs(), &file).unwrap(),
        theirs
    );
}

#[test]
fn a_page_made_by_the_first_words_takes_the_next_write_when_nobody_touched_it() {
    let (_tmp, mut session) = session();
    let task = task_without_page(&mut session);
    let session = Mutex::new(session);

    let file = making(&session, task.to_string(), Some("Mine.\n".into()))
        .unwrap()
        .file;

    saved(
        &session,
        file.clone(),
        "Mine, more.\n".into(),
        None,
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        tisty_core::docs::read(&held(&session).paths.docs(), &file).unwrap(),
        "Mine, more.\n"
    );
}

#[test]
fn a_page_made_by_the_first_words_says_what_the_next_ones_go_over_though_it_was_read_since() {
    let (_tmp, mut session) = session();
    let task = task_without_page(&mut session);
    let session = Mutex::new(session);

    let made = making(&session, task.to_string(), Some("Mine.\n".into())).unwrap();
    let theirs = "Mine.\n\nNote from the agent.\n";
    tisty_core::docs::write(&held(&session).paths.docs(), &made.file, theirs).unwrap();
    opening(&session, task.to_string(), None, None).unwrap();

    let refused = saved(
        &session,
        made.file.clone(),
        "Mine, more.\n".into(),
        None,
        Some(made.print),
        None,
    );

    assert_eq!(refused.err().unwrap().code, "documentMoved");
    assert_eq!(
        tisty_core::docs::read(&held(&session).paths.docs(), &made.file).unwrap(),
        theirs
    );
}

#[test]
fn a_page_the_person_makes_is_theirs_and_one_found_on_the_disk_is_nobodys() {
    use tisty_core::model::Hand;

    let (_tmp, mut session) = session();
    let (mine, found) = (
        task_without_page(&mut session),
        task_without_page(&mut session),
    );
    let left = tisty_core::task_docs::file_at(found, 1);
    let root = session.paths.docs();
    tisty_core::docs::create_named(&root, &left, "Left there.\n").unwrap();
    let session = Mutex::new(session);

    for (task, hands) in [(mine, vec![]), (found, vec![Hand::Unknown])] {
        making(&session, task.to_string(), None).unwrap();
        let now = held(&session);
        let page = now
            .state
            .docs
            .values()
            .find(|one| one.task_of == Some(task));
        assert_eq!(Vec::from_iter(page.unwrap().hands.clone()), hands);
    }
}
