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

fn marked_page(session: &Session, file: &str) -> bool {
    session
        .state
        .docs
        .values()
        .any(|one| one.file == file && one.talked)
}

#[test]
fn the_page_of_a_task_whose_words_an_agent_told_is_marked_and_of_any_other_is_not() {
    for told in [true, false] {
        let (_tmp, mut session) = session();
        let task = ulid::Ulid::generate();
        let talking = Whence::default().talking(told);
        session.words_from(talking, |now| {
            now.commit(Op::TaskAdd {
                id: task,
                d: TaskAdd::new("Mudanza", "a0"),
            })
            .unwrap()
        });
        assert_eq!(session.state.tasks[&task].talked.contains(&task), told);
        let session = Mutex::new(session);

        let file = making(&session, task.to_string(), None).unwrap().file;

        assert_eq!(marked_page(&held(&session), &file), told);
    }
}

#[test]
fn a_box_in_a_page_brought_back_from_a_file_keeps_the_mark_of_that_page() {
    for told in [true, false] {
        let (tmp, mut session) = session();
        let task = task_without_page(&mut session);
        let talking = tisty_core::event::Whence::default().talking(told);
        session
            .words_from(talking, |now| {
                now.commit(Op::TaskDescribe {
                    id: task,
                    d: tisty_core::event::Body {
                        body: Some("Boxes first.".into()),
                    },
                })
            })
            .unwrap();
        let session = Mutex::new(session);
        let file = making(&session, task.to_string(), None).unwrap().file;
        let whole = {
            let now = held(&session);
            assert_eq!(now.state.talked_in(&file), told);
            let body = tisty_core::docs::read(&now.paths.docs(), &file).unwrap();
            let kept = &now.state.tasks[&task];
            tisty_core::task_front::dressed(&body, kept, None)
        };
        let copy = tmp.path().join("copy.md");
        std::fs::write(
            &copy,
            format!("{}\n\n- [ ] Call the van\n", whole.trim_end()),
        )
        .unwrap();

        page_back(&session, &copy, true).unwrap().unwrap();

        let now = held(&session);
        let kept = &now.state.tasks[&task];
        let step = kept.steps.iter().find(|one| one.text == "Call the van");
        assert_eq!(kept.talked.contains(&step.unwrap().id), told);
    }
}
