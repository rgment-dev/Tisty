use super::*;
use tisty_core::event::{DeviceId, StepAdd, TaskAdd};
use tisty_core::model::StepId;

fn session() -> (tempfile::TempDir, Session) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = tisty_core::Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    std::fs::create_dir_all(paths.docs()).unwrap();
    let session = Session::at(paths).unwrap();
    (tmp, session)
}

fn step_on(session: &mut Session, task: TaskId, text: &str, order: &str) -> StepId {
    let step = StepId::generate();
    session
        .commit(Op::StepAdd {
            id: task,
            d: StepAdd {
                step,
                text: text.into(),
                order: order.into(),
            },
        })
        .unwrap();
    step
}

fn task_with_a_step() -> (tempfile::TempDir, Mutex<Session>, TaskId, StepId) {
    let (tmp, mut session) = session();
    let task = ulid::Ulid::generate();
    session
        .commit(Op::TaskAdd {
            id: task,
            d: TaskAdd::new("Mudanza", "a0"),
        })
        .unwrap();
    let step = step_on(&mut session, task, "Pedir cajas", "a");
    (tmp, Mutex::new(session), task, step)
}

const TITLED: &str = "# Pedir cajas\n";

fn made(session: &Mutex<Session>, task: TaskId, step: StepId, body: Option<&str>) -> Answer<Made> {
    let mut session = held(session);
    session.reload().unwrap();
    step_making(&mut session, task, step, body.map(str::to_string))
}

fn asked(session: &Mutex<Session>, task: TaskId, step: StepId) -> Answer<String> {
    made(session, task, step, None).map(|one| one.file)
}

fn looked_at(session: &Mutex<Session>, task: TaskId, step: StepId) -> Answer<Option<Opened>> {
    opening(session, task.to_string(), None, Some(step.to_string()))
}

fn begun_elsewhere(session: &Mutex<Session>, task: TaskId, step: StepId, body: &str) -> String {
    let paths = held(session).paths.clone();
    let mut other = tisty_core::Store::open(paths.store(), DeviceId("dev_other".into())).unwrap();
    step_pages::step_page_begun(&paths, &mut other, task, step, body)
        .unwrap()
        .unwrap()
        .file
}

fn woven(session: &Mutex<Session>, task: TaskId, step: StepId, base: &str, mine: &str) -> bool {
    let by = By {
        step: Some(step),
        ..By::default()
    };
    merging(
        session,
        task.to_string(),
        base.into(),
        mine.into(),
        false,
        by,
    )
    .unwrap()
}

fn on_disk(session: &Mutex<Session>, file: &str) -> String {
    tisty_core::docs::read(&held(session).paths.docs(), file).unwrap()
}

fn agent_writes(session: &Mutex<Session>, file: &str, body: &str) {
    tisty_core::docs::write(&held(session).paths.docs(), file, body).unwrap();
}

fn files(session: &Mutex<Session>) -> usize {
    std::fs::read_dir(held(session).paths.docs())
        .unwrap()
        .count()
}

fn refused(session: &Mutex<Session>, task: TaskId, step: StepId) -> &'static str {
    asked(session, task, step).err().unwrap().code
}

fn events(session: &Mutex<Session>) -> usize {
    held(session).store.read_all().unwrap().len()
}

fn pages_of(session: &Mutex<Session>, step: StepId) -> usize {
    held(session)
        .state
        .docs
        .values()
        .filter(|one| one.step_of == Some(step))
        .count()
}

fn words_of(session: &Mutex<Session>, task: TaskId) -> tisty_core::model::DocId {
    making(session, task.to_string(), None).unwrap();
    task_docs::of(&held(session).state, task).unwrap().id
}

#[test]
fn a_step_s_page_made_from_the_window_is_on_disk_and_already_known_to_the_session() {
    let (_tmp, session, task, step) = task_with_a_step();

    let file = asked(&session, task, step).unwrap();

    let session = held(&session);
    assert_eq!(session.state.step_page(task, step).unwrap().file, file);
    assert_eq!(
        tisty_core::docs::read(&session.paths.docs(), &file).unwrap(),
        "# Pedir cajas\n"
    );
}

#[test]
fn asking_for_a_step_s_page_again_names_the_same_one_and_writes_nothing() {
    let (_tmp, session, task, step) = task_with_a_step();
    let file = asked(&session, task, step).unwrap();
    let before = events(&session);

    assert_eq!(asked(&session, task, step).unwrap(), file);

    assert_eq!(events(&session), before);
    assert_eq!(pages_of(&session, step), 1);
}

#[test]
fn a_step_s_page_another_process_made_is_handed_back_without_a_second_one() {
    let (_tmp, session, task, step) = task_with_a_step();
    let theirs = begun_elsewhere(&session, task, step, TITLED);
    assert!(held(&session).state.step_page(task, step).is_none());

    assert_eq!(asked(&session, task, step).unwrap(), theirs);

    assert_eq!(pages_of(&session, step), 1);
}

#[test]
fn a_step_that_is_not_in_the_task_takes_no_page() {
    let (_tmp, session, task, _) = task_with_a_step();
    let before = events(&session);

    assert_eq!(refused(&session, task, StepId::generate()), "stepGone");
    assert_eq!(step_id("not a step").err().unwrap().code, "stepGone");
    assert_eq!(events(&session), before);
}

#[test]
fn a_step_of_a_closed_task_takes_no_page() {
    let (_tmp, session, task, step) = task_with_a_step();
    held(&session)
        .commit(Op::TaskDone {
            id: task,
            filled: false,
        })
        .unwrap();
    let before = events(&session);

    assert_eq!(refused(&session, task, step), "taskClosed");
    assert_eq!(events(&session), before);
}

#[test]
fn a_step_of_a_task_whose_words_are_locked_takes_no_page() {
    let (_tmp, session, task, step) = task_with_a_step();
    let words = words_of(&session, task);
    held(&session).commit(Op::DocLock { id: words }).unwrap();

    assert_eq!(refused(&session, task, step), "pageOfLocked");
    assert_eq!(pages_of(&session, step), 0);
}

#[test]
fn a_step_of_a_task_whose_words_are_put_away_takes_no_page() {
    let (_tmp, session, task, step) = task_with_a_step();
    let words = words_of(&session, task);
    held(&session).commit(Op::DocArchive { id: words }).unwrap();

    assert_eq!(refused(&session, task, step), "pageOfAway");
    assert_eq!(pages_of(&session, step), 0);
}

#[test]
fn a_step_of_a_hidden_task_takes_no_page() {
    let (_tmp, session, task, step) = task_with_a_step();
    held(&session).commit(Op::TaskHide { id: task }).unwrap();

    assert_eq!(refused(&session, task, step), "pageOfAway");
    assert_eq!(pages_of(&session, step), 0);
}

#[test]
fn taking_a_step_s_box_off_the_task_s_page_after_its_details_were_made_keeps_the_step() {
    let (_tmp, session, task, step) = task_with_a_step();
    let bare = step_on(&mut held(&session), task, "Llamar al casero", "b");
    asked(&session, task, step).unwrap();
    let before = {
        let session = held(&session);
        let file = file_of(&session, task).unwrap();
        tisty_core::docs::read(&session.paths.docs(), &file).unwrap()
    };
    assert!(before.contains("Pedir cajas") && before.contains("Llamar al casero"));
    let now: String = before
        .lines()
        .filter(|line| !line.contains("Pedir cajas") && !line.contains("Llamar al casero"))
        .map(|line| format!("{line}\n"))
        .collect();

    settling(&session, task.to_string(), Some(before), now, None).unwrap();

    let session = held(&session);
    let held = &session.state.tasks[&task];
    assert!(held.step(step).is_some());
    assert!(held.step(bare).is_none());
}

#[test]
fn looking_at_a_step_without_a_page_writes_nothing_and_reads_as_its_title() {
    let (_tmp, session, task, step) = task_with_a_step();
    let (events_before, files_before) = (events(&session), files(&session));

    let page = looked_at(&session, task, step).unwrap().unwrap();

    assert_eq!(
        (page.file.as_str(), page.body.as_str(), page.print.as_str()),
        ("", TITLED, "")
    );
    assert!(!page.held);
    assert_eq!(events(&session), events_before);
    assert_eq!(files(&session), files_before);
}

#[test]
fn looking_at_a_step_that_is_gone_is_refused_as_such() {
    let (_tmp, session, task, _) = task_with_a_step();

    let refused = looked_at(&session, task, StepId::generate());

    assert_eq!(refused.err().unwrap().code, "stepGone");
}

#[test]
fn the_first_words_on_a_step_are_its_page_and_every_print_of_it_is_the_same() {
    let (_tmp, session, task, step) = task_with_a_step();
    let words = "# Pedir cajas\n\nDiez grandes.\n";

    let first = made(&session, task, step, Some(words)).unwrap();

    assert_eq!(on_disk(&session, &first.file), words);
    let page = looked_at(&session, task, step).unwrap().unwrap();
    assert_eq!(
        (page.file.as_str(), page.body.as_str()),
        (first.file.as_str(), words)
    );
    assert_eq!(page.print, first.print);
    let layers = crate::answers::layers::layers_of(&held(&session).state, task).unwrap();
    let told = layers.steps[0].page.as_ref().unwrap();
    assert_eq!(told.print.as_deref(), Some(first.print.as_str()));
}

#[test]
fn first_words_for_a_page_another_process_made_are_refused_as_moved_and_lose_nothing() {
    let (_tmp, session, task, step) = task_with_a_step();
    let theirs = "# Pedir cajas\n\nDel agente.\n";
    let file = begun_elsewhere(&session, task, step, theirs);

    let refused = made(&session, task, step, Some("# Pedir cajas\n\nMias.\n"));

    assert_eq!(refused.err().unwrap().code, "documentMoved");
    assert_eq!(on_disk(&session, &file), theirs);
    assert_eq!(pages_of(&session, step), 1);
}

#[test]
fn a_step_page_woven_keeps_both_sides_and_leaves_the_task_s_steps_alone() {
    let (_tmp, session, task, step) = task_with_a_step();
    let base = "# Pedir cajas\n\n- [ ] cinta\n\nmedio\n\notro\n\nfinal\n";
    let file = made(&session, task, step, Some(base)).unwrap().file;
    let steps = held(&session).state.tasks[&task].steps.clone();
    agent_writes(&session, &file, &base.replace("final", "final del agente"));
    let mine = base
        .replace("- [ ] cinta", "- [x] cinta ancha")
        .replace("otro", "otro mio");

    assert!(woven(&session, task, step, base, &mine));

    assert_eq!(
        on_disk(&session, &file),
        mine.replace("final", "final del agente")
    );
    assert_eq!(held(&session).state.tasks[&task].steps, steps);
}

#[test]
fn a_step_page_changed_on_one_line_by_both_sides_is_not_woven_and_stays_as_the_agent_left_it() {
    let (_tmp, session, task, step) = task_with_a_step();
    let base = "# Pedir cajas\n\nDiez cajas.\n";
    let file = made(&session, task, step, Some(base)).unwrap().file;
    let theirs = "# Pedir cajas\n\nDoce cajas.\n";
    agent_writes(&session, &file, theirs);

    assert!(!woven(
        &session,
        task,
        step,
        base,
        "# Pedir cajas\n\nOcho cajas.\n"
    ));

    assert_eq!(on_disk(&session, &file), theirs);
}

#[test]
fn first_words_written_at_once_by_both_sides_all_stay_the_agent_s_first() {
    let (_tmp, session, task, step) = task_with_a_step();
    let file = begun_elsewhere(&session, task, step, "# Pedir cajas\nDel agente.\n");
    let mine = "# Pedir cajas\nMias.\n";
    assert_eq!(
        made(&session, task, step, Some(mine)).err().unwrap().code,
        "documentMoved"
    );

    assert!(woven(&session, task, step, TITLED, mine));

    assert_eq!(
        on_disk(&session, &file),
        "# Pedir cajas\nDel agente.\n\nMias.\n"
    );
}

#[test]
fn first_words_whose_answer_never_came_are_not_written_twice() {
    let (_tmp, session, task, step) = task_with_a_step();
    let file = made(&session, task, step, Some("# Pedir cajas\nDiez\n"))
        .unwrap()
        .file;

    let mine = "# Pedir cajas\nDiez de 60 cm\n";
    assert!(woven(&session, task, step, TITLED, mine));

    assert_eq!(on_disk(&session, &file), mine);
}

#[test]
fn first_words_are_not_laid_under_a_page_whose_title_the_other_side_changed() {
    let (_tmp, session, task, step) = task_with_a_step();
    let theirs = "# Pedir cajas nuevas\nDel agente.\n";
    let file = begun_elsewhere(&session, task, step, theirs);

    assert!(!woven(
        &session,
        task,
        step,
        TITLED,
        "# Pedir cajas\nMias.\n"
    ));

    assert_eq!(on_disk(&session, &file), theirs);
}

#[test]
fn a_step_of_a_locked_page_is_shown_held_and_refuses_words_without_writing() {
    let (_tmp, session, task, step) = task_with_a_step();
    let words = words_of(&session, task);
    held(&session).commit(Op::DocLock { id: words }).unwrap();
    let before = events(&session);

    let page = looked_at(&session, task, step).unwrap().unwrap();

    assert!(page.held);
    assert_eq!(
        made(&session, task, step, Some("x\n")).err().unwrap().code,
        "pageOfLocked"
    );
    assert_eq!(events(&session), before);
}

#[test]
fn a_steps_page_the_person_makes_holds_nobody_else() {
    let (_tmp, session, task, step) = task_with_a_step();
    made(&session, task, step, Some("Mine.\n")).unwrap();

    let now = held(&session);
    assert_eq!(now.state.docs.len(), 2);
    assert!(now.state.docs.values().all(|one| one.hands.is_empty()));
}

#[test]
fn the_page_of_a_step_an_agent_told_is_marked_and_the_page_of_one_beside_it_is_not() {
    let (_tmp, session, task, mine) = task_with_a_step();
    let talking = tisty_core::event::Whence::default().talking(true);
    let theirs = held(&session).words_from(talking, |now| step_on(now, task, "Llamar", "b"));
    assert_eq!(held(&session).state.tasks[&task].talked, [theirs].into());

    let pages = [theirs, mine].map(|step| asked(&session, task, step).unwrap());

    let now = held(&session);
    let marked = pages.map(|file| {
        now.state
            .docs
            .values()
            .any(|one| one.file == file && one.talked)
    });
    assert_eq!(marked, [true, false]);
}

#[test]
fn a_box_written_on_a_marked_page_is_a_marked_step_and_a_tick_marks_nothing() {
    for told in [true, false] {
        let (_tmp, session, task, step) = task_with_a_step();
        let file = making(&session, task.to_string(), None).unwrap().file;
        let before = on_disk(&session, &file);
        if told {
            let body = format!("{before}\nAside.\n");
            agent_writes(&session, &file, &body);
            let talking = tisty_core::event::Whence::default().talking(true);
            held(&session).words_from(talking, |now| now.retell(&file, &body, None));
        }
        let before = on_disk(&session, &file);
        held(&session).mind_body(&file, &docs::settled(&before));
        assert!(before.contains("- [ ] Pedir cajas"), "{before}");
        let ticked = before.replace("- [ ] Pedir cajas", "- [x] Pedir cajas");
        agent_writes(&session, &file, &ticked);
        held(&session).mind_body(&file, &docs::settled(&ticked));

        settling(
            &session,
            task.to_string(),
            Some(before),
            ticked.clone(),
            None,
        )
        .unwrap();

        let held_now = held(&session).state.tasks[&task].clone();
        assert!(held_now.step(step).unwrap().done, "{held_now:?}");
        assert!(held_now.talked.is_empty(), "{told}: {:?}", held_now.talked);

        let added = ticked.replace(
            "- [x] Pedir cajas",
            "- [x] Pedir cajas\n- [ ] Llamar al casero",
        );
        agent_writes(&session, &file, &added);
        held(&session).mind_body(&file, &docs::settled(&added));

        settling(&session, task.to_string(), Some(ticked), added, None).unwrap();

        let held_now = held(&session).state.tasks[&task].clone();
        let new = held_now
            .steps
            .iter()
            .find(|one| one.text == "Llamar al casero")
            .unwrap()
            .id;
        let expected: Vec<StepId> = if told { vec![new] } else { Vec::new() };
        assert_eq!(
            held_now.talked.iter().copied().collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn a_page_rewritten_whole_marks_the_step_it_adds_only_when_the_page_is_marked() {
    for told in [true, false] {
        let (_tmp, session, task, step) = task_with_a_step();
        let file = making(&session, task.to_string(), None).unwrap().file;
        let before = on_disk(&session, &file);
        if told {
            let body = format!("{before}\nAside.\n");
            agent_writes(&session, &file, &body);
            let talking = tisty_core::event::Whence::default().talking(true);
            held(&session).words_from(talking, |now| now.retell(&file, &body, None));
        }
        let before = on_disk(&session, &file);
        let ticked = before.replace("- [ ] Pedir cajas", "- [x] Pedir cajas");
        assert_ne!(ticked, before);
        let after = format!("{ticked}\n- [ ] Llamar al casero\n");
        let mut now = held(&session);
        let as_it_was = now.state.tasks[&task].clone();

        reconciled_into(&mut now, &as_it_was, &before, &after, &[]).unwrap();

        let held_now = &now.state.tasks[&task];
        assert!(held_now.step(step).unwrap().done);
        let new = held_now
            .steps
            .iter()
            .find(|one| one.text == "Llamar al casero")
            .unwrap()
            .id;
        assert_eq!(held_now.talked.contains(&new), told);
        assert_eq!(held_now.talked.len(), usize::from(told));
    }
}
