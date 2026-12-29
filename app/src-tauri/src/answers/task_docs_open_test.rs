use super::*;
use crate::answers::papers::saved;
use crate::answers::turns::Turn;
use tisty_core::event::{StepAdd, StepRef, TaskAdd};

const RAW: &str = "- [ ] cajas\n\nleche\n";
const SHOWN: &str = "- [x] cajas\n\nleche\n";

fn session() -> (tempfile::TempDir, Mutex<Session>, String, String) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = tisty_core::Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    std::fs::create_dir_all(paths.docs()).unwrap();
    let mut session = Session::at(paths).unwrap();
    let id = ulid::Ulid::generate();
    let step = ulid::Ulid::generate();
    session
        .commit_all(vec![
            Op::TaskAdd {
                id,
                d: TaskAdd::new("Mudanza", "a0"),
            },
            Op::StepAdd {
                id,
                d: StepAdd {
                    step,
                    text: "cajas".into(),
                    order: "a0".into(),
                },
            },
        ])
        .unwrap();
    let session = Mutex::new(session);
    let file = making(&session, id.to_string(), Some(RAW.into()))
        .unwrap()
        .file;
    held(&session)
        .commit(Op::StepDone {
            id,
            d: StepRef { step },
        })
        .unwrap();
    (tmp, session, id.to_string(), file)
}

fn opened(session: &Mutex<Session>, id: &str, hand: &str) -> Opened {
    let turn = Turn {
        hand: hand.into(),
        n: 0,
    };
    opening(session, id.into(), Some(turn), None)
        .unwrap()
        .unwrap()
}

fn written(
    session: &Mutex<Session>,
    file: &str,
    body: &str,
    since: &str,
    hand: &str,
    n: u64,
) -> Result<String, String> {
    let turn = Turn {
        hand: hand.into(),
        n,
    };
    saved(
        session,
        file.into(),
        body.into(),
        None,
        Some(since.into()),
        Some(turn),
    )
    .map(|kept| kept.print)
    .map_err(|e| e.code.to_string())
}

fn on_disk(session: &Mutex<Session>, file: &str) -> String {
    docs::read(&held(session).paths.docs(), file).unwrap()
}

#[test]
fn a_page_shown_with_the_ticks_of_its_task_is_saved_over_the_body_the_disk_holds() {
    let (_tmp, session, id, file) = session();
    let page = opened(&session, &id, "a");
    assert_eq!(page.body, SHOWN);
    assert_eq!(on_disk(&session, &file), RAW);

    let next = format!("{SHOWN}\npan\n");
    let print = written(&session, &file, &next, &page.print, "a", 1).unwrap();
    let last = format!("{next}\nsal\n");
    written(&session, &file, &last, &print, "a", 2).unwrap();

    assert_eq!(on_disk(&session, &file), last);
}

#[test]
fn a_save_over_a_body_read_before_another_save_of_this_window_is_refused() {
    let (_tmp, session, id, file) = session();
    let page = opened(&session, &id, "a");
    let newer = format!("{SHOWN}\npan\n");
    written(&session, &file, &newer, &page.print, "a", 1).unwrap();

    let refused = written(&session, &file, SHOWN, &page.print, "a", 2);

    assert_eq!(refused.unwrap_err(), "documentMoved");
    assert_eq!(on_disk(&session, &file), newer);
}

#[test]
fn a_window_that_opens_the_page_can_save_it_whoever_wrote_it_before() {
    let (_tmp, session, id, file) = session();
    let first = opened(&session, &id, "a");
    let newer = format!("{SHOWN}\npan\n");
    let print = written(&session, &file, &newer, &first.print, "a", 7).unwrap();

    let last = format!("{newer}\nsal\n");
    assert_eq!(
        written(&session, &file, &last, &print, "b", 1).unwrap_err(),
        "saveLate"
    );
    let page = opened(&session, &id, "b");
    written(&session, &file, &last, &page.print, "b", 1).unwrap();

    assert_eq!(on_disk(&session, &file), last);
}

#[test]
fn a_page_read_again_keeps_the_turn_its_window_had() {
    let (_tmp, session, id, file) = session();
    let page = opened(&session, &id, "a");
    let print = written(&session, &file, SHOWN, &page.print, "a", 5).unwrap();
    opened(&session, &id, "a");

    let older = written(&session, &file, "leche\n", &print, "a", 4);
    assert_eq!(older.unwrap_err(), "saveLate");
    written(&session, &file, "leche\n", &print, "a", 6).unwrap();

    assert_eq!(on_disk(&session, &file), "leche\n");
}

#[test]
fn a_task_without_a_page_has_no_print_to_save_over() {
    let (_tmp, session, _, _) = session();
    let id = ulid::Ulid::generate();
    held(&session)
        .commit(Op::TaskAdd {
            id,
            d: TaskAdd::new("Compras", "a1"),
        })
        .unwrap();

    let page = opened(&session, &id.to_string(), "a");

    assert_eq!((page.file.as_str(), page.print.as_str()), ("", ""));
}

#[test]
fn words_by_a_box_ticked_elsewhere_clash_with_nobody_when_nobody_wrote() {
    let (_tmp, session, id, file) = session();
    let page = opened(&session, &id, "a");
    let mine = "- [x] cajas grandes\n\nleche\n";
    assert_eq!(on_disk(&session, &file), RAW);

    assert!(merging(&session, id, page.body, mine.into(), false, By::default()).unwrap());

    assert!(on_disk(&session, &file).contains("cajas grandes"));
}

#[test]
fn words_by_a_box_the_disk_shows_open_are_woven_with_what_was_written_below() {
    let (_tmp, session, id, file) = session();
    let page = opened(&session, &id, "a");
    let theirs = "- [ ] cajas\n\nleche y pan\n";
    docs::write(&held(&session).paths.docs(), &file, theirs).unwrap();
    let mine = "- [x] cajas grandes\n\nleche\n";

    assert!(merging(&session, id, page.body, mine.into(), false, By::default()).unwrap());

    let now = on_disk(&session, &file);
    assert!(
        now.contains("cajas grandes") && now.contains("leche y pan"),
        "{now:?}"
    );
}

fn steps(session: &Mutex<Session>, id: &str) -> Vec<(String, bool)> {
    let session = held(session);
    let task = &session.state.tasks[&task_id(id).unwrap()];
    task.steps
        .iter()
        .map(|one| (one.text.clone(), one.done))
        .collect()
}

fn someone_writes_below(session: &Mutex<Session>, file: &str) {
    let theirs = "- [ ] cajas\n\nleche y pan\n";
    docs::write(&held(session).paths.docs(), file, theirs).unwrap();
}

#[test]
fn a_box_reworded_and_woven_is_the_same_step_said_once() {
    for below in [false, true] {
        let (_tmp, session, id, file) = session();
        let page = opened(&session, &id, "a");
        if below {
            someone_writes_below(&session, &file);
        }
        let mine = "- [x] cajas grandes\n\nleche\n";

        assert!(
            merging(
                &session,
                id.clone(),
                page.body,
                mine.into(),
                false,
                By::default()
            )
            .unwrap()
        );

        assert_eq!(steps(&session, &id), [("cajas grandes".to_string(), true)]);
        assert_eq!(on_disk(&session, &file).matches("cajas").count(), 1);
    }
}

#[test]
fn a_box_marked_by_hand_and_woven_stays_as_it_was_left() {
    for below in [false, true] {
        let (_tmp, session, id, file) = session();
        let page = opened(&session, &id, "a");
        if below {
            someone_writes_below(&session, &file);
        }

        assert!(
            merging(
                &session,
                id.clone(),
                page.body,
                RAW.into(),
                false,
                By::default()
            )
            .unwrap()
        );

        assert_eq!(steps(&session, &id), [("cajas".to_string(), false)]);
        assert!(on_disk(&session, &file).starts_with("- [ ] cajas\n"));
    }
}

#[test]
fn a_box_ticked_elsewhere_and_left_alone_on_the_page_stays_ticked_when_woven() {
    let (_tmp, session, id, file) = session();
    let mine = "- [ ] cajas\n\nleche y pan\n";

    assert!(
        merging(
            &session,
            id.clone(),
            RAW.into(),
            mine.into(),
            false,
            By::default()
        )
        .unwrap()
    );

    assert_eq!(steps(&session, &id), [("cajas".to_string(), true)]);
    assert_eq!(on_disk(&session, &file), "- [x] cajas\n\nleche y pan\n");
}

#[test]
fn a_page_woven_and_then_settled_from_what_it_said_before_counts_each_box_once() {
    let (_tmp, session, id, file) = session();
    let page = opened(&session, &id, "a");
    someone_writes_below(&session, &file);
    let mine = "- [x] cajas grandes\n- [ ] luz\n\nleche\n";
    let step = held(&session).state.tasks[&task_id(&id).unwrap()].steps[0].id;
    assert!(
        merging(
            &session,
            id.clone(),
            page.body.clone(),
            mine.into(),
            false,
            By::default()
        )
        .unwrap()
    );
    let woven = opened(&session, &id, "a").body;

    settling(&session, id.clone(), Some(page.body), woven, None).unwrap();
    let first = held(&session).state.tasks[&task_id(&id).unwrap()].steps[0].id;
    assert_eq!(first, step);

    assert_eq!(
        steps(&session, &id),
        [
            ("cajas grandes".to_string(), true),
            ("luz".to_string(), false)
        ]
    );
}

#[test]
fn a_box_emptied_to_be_written_anew_keeps_its_step_when_woven() {
    let (_tmp, session, id, _file) = session();
    let page = opened(&session, &id, "a");

    let mine = "- [x] \n\nleche\n";
    assert!(
        merging(
            &session,
            id.clone(),
            page.body,
            mine.into(),
            false,
            By::default()
        )
        .unwrap()
    );

    assert_eq!(steps(&session, &id), [("cajas".to_string(), true)]);
}

fn by(hand: &str, n: u64, unheard: &[u64]) -> By {
    By {
        turn: Some(Turn {
            hand: hand.into(),
            n,
        }),
        unheard: unheard.to_vec(),
        step: None,
    }
}

const SEEN: &str = "- [x] cajas\n\nleche\n\npan\n";
const FIRST: &str = "- [x] cajas\n\nleche\n\npan y sal\n";

fn page_seen(session: &Mutex<Session>, id: &str) -> Opened {
    let page = opened(session, id, "a");
    assert!(
        merging(
            session,
            id.into(),
            page.body,
            SEEN.into(),
            false,
            by("a", 1, &[])
        )
        .unwrap()
    );
    opened(session, id, "a")
}

#[test]
fn a_weave_the_window_gave_up_on_lands_nowhere_after_a_newer_save() {
    let (_tmp, session, id, file) = session();
    let page = page_seen(&session, &id);
    let newer = SEEN.replace("leche", "leche fría");
    written(&session, &file, &newer, &page.print, "a", 3).unwrap();

    for mine_stands in [false, true] {
        let late = merging(
            &session,
            id.clone(),
            page.body.clone(),
            FIRST.into(),
            mine_stands,
            by("a", 2, &[]),
        );
        assert_eq!(late.unwrap_err().code, "saveLate");
    }

    assert_eq!(on_disk(&session, &file), newer);
}

#[test]
fn a_weave_that_landed_unheard_is_what_the_next_one_goes_over() {
    let (_tmp, session, id, file) = session();
    let page = page_seen(&session, &id);
    assert!(
        merging(
            &session,
            id.clone(),
            page.body.clone(),
            FIRST.into(),
            false,
            by("a", 2, &[])
        )
        .unwrap()
    );
    let undone = SEEN.replace("leche", "leche fría");

    let told = merging(
        &session,
        id.clone(),
        page.body,
        undone.clone(),
        false,
        by("a", 3, &[2]),
    )
    .unwrap_err();
    assert_eq!((told.code, told.landed), ("documentMoved", Some(2)));
    assert!(
        merging(
            &session,
            id.clone(),
            FIRST.into(),
            undone.clone(),
            false,
            by("a", 4, &[])
        )
        .unwrap()
    );

    assert_eq!(on_disk(&session, &file), undone);
}

#[test]
fn what_a_window_sent_is_remembered_while_another_has_its_page() {
    let (_tmp, session, id, file) = session();
    let page = page_seen(&session, &id);
    assert!(
        merging(
            &session,
            id.clone(),
            page.body.clone(),
            FIRST.into(),
            false,
            by("a", 5, &[])
        )
        .unwrap()
    );
    let there = opened(&session, &id, "b");
    let theirs = FIRST.replace("leche", "leche fría");
    written(&session, &file, &theirs, &there.print, "b", 1).unwrap();

    let late = merging(
        &session,
        id.clone(),
        page.body.clone(),
        SEEN.into(),
        false,
        by("a", 4, &[]),
    );
    assert_eq!(late.unwrap_err().code, "saveLate");
    let told = merging(
        &session,
        id.clone(),
        page.body,
        SEEN.into(),
        false,
        by("a", 6, &[5]),
    );
    assert_eq!(told.unwrap_err().landed, Some(5));

    assert_eq!(on_disk(&session, &file), theirs);
}

#[test]
fn two_windows_writing_one_page_in_turns_lose_nothing_of_either() {
    let (_tmp, session, id, file) = session();
    let lines = |one: usize, other: usize| {
        let said =
            |who: &str, many: usize| (0..many).map(|n| format!("{who}{n} ")).collect::<String>();
        format!(
            "- [x] cajas\n\nuna: {}\n\nmedio\n\notra: {}\n",
            said("a", one),
            said("b", other)
        )
    };
    let first = opened(&session, &id, "a");
    assert!(
        merging(
            &session,
            id.clone(),
            first.body,
            lines(0, 0),
            false,
            by("a", 1, &[])
        )
        .unwrap()
    );
    let mut known = [opened(&session, &id, "a"), opened(&session, &id, "b")];
    let mut said = [[0, 0], [0, 0]];
    let mut n = 1;

    for round in 1..=6 {
        for (at, hand) in ["a", "b"].into_iter().enumerate() {
            said[at][at] = round;
            let typed = lines(said[at][0], said[at][1]);
            n += 1;
            let refused = written(&session, &file, &typed, &known[at].print, hand, n).is_err();
            if refused {
                n += 1;
                let base = known[at].body.clone();
                assert!(
                    merging(&session, id.clone(), base, typed, false, by(hand, n, &[])).unwrap()
                );
            }
            known[at] = opened(&session, &id, hand);
            said[at][1 - at] = said[1 - at][1 - at];
            assert_eq!(known[at].body, lines(said[at][0], said[at][1]));
        }
    }

    assert_eq!(on_disk(&session, &file), lines(6, 6));
}

#[test]
fn a_weave_whose_steps_a_busy_store_refused_says_its_words_are_there() {
    let (_tmp, session, id, file) = session();
    let page = page_seen(&session, &id);
    let dir = {
        let session = held(&session);
        session.paths.store().join(&session.config.device_id.0)
    };
    let theirs = std::fs::OpenOptions::new()
        .write(true)
        .open(dir.join(".lock"))
        .unwrap();
    theirs.lock().unwrap();
    let mine = SEEN.replace("leche", "leche\n\n- [ ] luz");

    let refused = merging(
        &session,
        id,
        page.body,
        mine.clone(),
        false,
        by("a", 2, &[]),
    )
    .unwrap_err();

    assert_eq!((refused.code, refused.landed), ("storeBusy", Some(2)));
    assert_eq!(on_disk(&session, &file), mine);
}
