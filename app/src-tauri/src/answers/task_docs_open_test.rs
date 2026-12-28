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
    opening(session, id.into(), Some(turn)).unwrap().unwrap()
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

    assert!(merging(&session, id, page.body, mine.into(), false).unwrap());

    assert!(on_disk(&session, &file).contains("cajas grandes"));
}

#[test]
fn words_by_a_box_the_disk_shows_open_are_woven_with_what_was_written_below() {
    let (_tmp, session, id, file) = session();
    let page = opened(&session, &id, "a");
    let theirs = "- [ ] cajas\n\nleche y pan\n";
    docs::write(&held(&session).paths.docs(), &file, theirs).unwrap();
    let mine = "- [x] cajas grandes\n\nleche\n";

    assert!(merging(&session, id, page.body, mine.into(), false).unwrap());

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

        assert!(merging(&session, id.clone(), page.body, mine.into(), false).unwrap());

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

        assert!(merging(&session, id.clone(), page.body, RAW.into(), false).unwrap());

        assert_eq!(steps(&session, &id), [("cajas".to_string(), false)]);
        assert!(on_disk(&session, &file).starts_with("- [ ] cajas\n"));
    }
}

#[test]
fn a_box_ticked_elsewhere_and_left_alone_on_the_page_stays_ticked_when_woven() {
    let (_tmp, session, id, file) = session();
    let mine = "- [ ] cajas\n\nleche y pan\n";

    assert!(merging(&session, id.clone(), RAW.into(), mine.into(), false).unwrap());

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
    assert!(merging(&session, id.clone(), page.body.clone(), mine.into(), false).unwrap());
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
    assert!(merging(&session, id.clone(), page.body, mine.into(), false).unwrap());

    assert_eq!(steps(&session, &id), [("cajas".to_string(), true)]);
}
