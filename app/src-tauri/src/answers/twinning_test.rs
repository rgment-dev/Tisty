use super::*;
use tisty_core::event::{Body, TaskAdd};

const STAYS: &str = "revision-diseno-a42d4603.mp4";
const GOES: &str = "ttkjw8qofb-a42d4603-a42d4603.mp4";

fn with_twins() -> (tempfile::TempDir, Session, String, ulid::Ulid) {
    let kept = tempfile::tempdir().unwrap();
    let paths = tisty_core::paths::Paths::new(kept.path().join("data"), kept.path().join("config"));
    let mut session = Session::at(paths.clone()).unwrap();
    let shed = paths.data().join("attachments");
    std::fs::create_dir_all(&shed).unwrap();
    std::fs::write(shed.join(STAYS), b"the same video").unwrap();
    std::fs::write(shed.join(GOES), b"the same video").unwrap();
    let device = tisty_core::DeviceId("dev_a".into());
    let doc = tisty_core::docs::create(&paths.docs(), &device, "# Demo").unwrap();
    tisty_core::docs::write(
        &paths.docs(),
        &doc.id,
        &format!("# Demo\n\n![video]({GOES})\n"),
    )
    .unwrap();
    let task = ulid::Ulid::generate();
    session
        .commit(Op::TaskAdd {
            id: task,
            d: TaskAdd::new("ver la demo".to_string(), "a0"),
        })
        .unwrap();
    session
        .commit(Op::TaskDescribe {
            id: task,
            d: Body {
                body: Some(format!("![video](attachments/b7/{GOES})")),
            },
        })
        .unwrap();
    (kept, session, doc.id, task)
}

#[test]
fn the_copy_with_a_readable_name_and_no_old_shelf_is_proposed_to_stay() {
    let (_kept, session, doc, task) = with_twins();

    let (docs, unread) = read_all(&session.paths.docs());
    let pairs = seen(
        &session,
        tisty_core::attach::twins(session.paths.data()),
        &docs,
        unread,
        &tisty_core::attach::arrivals(
            &tisty_core::store::read_all(session.paths.store()).unwrap_or_default(),
        ),
    );

    assert_eq!(pairs.len(), 1);
    assert_eq!(pairs[0].unread, None);
    assert_eq!(pairs[0].stays, format!("attachments/{STAYS}"));
    let goes = pairs[0]
        .copies
        .iter()
        .find(|one| one.at.ends_with(GOES))
        .unwrap();
    let named: Vec<&str> = goes.links.iter().map(|one| one.id.as_str()).collect();
    assert!(named.contains(&doc.as_str()), "{named:?}");
    assert!(named.contains(&task.to_string().as_str()), "{named:?}");
}

#[test]
fn joining_points_every_link_at_the_copy_that_stays_and_bins_the_other() {
    let (_kept, mut session, doc, task) = with_twins();

    let (keep, go, same) = alike(
        session.paths.data(),
        &format!("attachments/{STAYS}"),
        &[format!("attachments/{GOES}")],
    )
    .unwrap();
    let done = joined(&mut session, keep, go, same).unwrap();

    assert_eq!(
        done.relinked, 2,
        "one link in the document and one in the task"
    );
    assert_eq!(done.freed, b"the same video".len() as u64);
    let body = tisty_core::docs::read(&session.paths.docs(), &doc).unwrap();
    assert!(body.contains(STAYS) && !body.contains(GOES), "{body}");
    let said = session.state.tasks[&task].description.clone().unwrap();
    assert_eq!(said, format!("![video](attachments/{STAYS})"));
    assert!(!session.paths.data().join("attachments").join(GOES).exists());
    assert!(
        session
            .paths
            .data()
            .join("attachments")
            .join(STAYS)
            .exists()
    );
}

#[test]
fn copies_that_are_not_the_same_bytes_are_never_joined() {
    let (_kept, session, _doc, _task) = with_twins();
    std::fs::write(
        session.paths.data().join("attachments").join(GOES),
        b"another video!",
    )
    .unwrap();

    let refused = alike(
        session.paths.data(),
        &format!("attachments/{STAYS}"),
        &[format!("attachments/{GOES}")],
    )
    .unwrap_err();

    assert_eq!(refused.code, "twinsGone");
}

fn refers_to_the_copy(session: &mut Session, task: ulid::Ulid) -> references::Reference {
    let by = session.config.device_id.clone();
    let asked = references::Asked {
        target: Some(format!("attachments/{GOES}")),
        title: Some("The video".into()),
        ..references::Asked::default()
    };
    let references::Placed::Put { ops, .. } =
        references::put(&session.state, task, asked, &by).unwrap()
    else {
        panic!("nothing keeps that file as a record");
    };
    session.commit_all(ops).unwrap();
    session.state.tasks[&task].referred[0].clone()
}

#[test]
fn a_reference_to_the_copy_that_goes_points_at_the_one_that_stays_with_its_hand_and_hour() {
    let (_kept, mut session, _doc, task) = with_twins();
    let was = refers_to_the_copy(&mut session, task);
    let (keep, go, same) = alike(
        session.paths.data(),
        &format!("attachments/{STAYS}"),
        &[format!("attachments/{GOES}")],
    )
    .unwrap();

    let done = joined(&mut session, keep, go, same).unwrap();

    assert_eq!(done.relinked, 3, "the document, the task and its reference");
    assert!(done.left.is_empty());
    let task = &session.state.tasks[&task];
    let [now] = task.referred.as_slice() else {
        panic!("{:?}", task.referred);
    };
    assert_eq!(now.target, Some(format!("attachments/{STAYS}")));
    assert_eq!((now.at, &now.by, &now.title), (was.at, &was.by, &was.title));
    assert!(
        task.log.iter().all(|entry| !entry.body.contains(GOES)),
        "{:?}",
        task.log
    );
    assert_eq!(task.journal().count(), 0);
}

#[test]
fn a_task_that_only_refers_to_a_copy_is_told_among_what_links_it() {
    let (_kept, mut session, _doc, task) = with_twins();
    refers_to_the_copy(&mut session, task);
    let bare = tisty_core::event::Body { body: None };
    session
        .commit(Op::TaskDescribe { id: task, d: bare })
        .unwrap();

    let named = namings(&session, &[]);

    let held = &named[&format!("attachments/{GOES}")];
    assert_eq!(held.links.len(), 1);
    assert_eq!(held.links[0].id, task.to_string());
    assert!(
        session
            .tasks_point_at()
            .contains(&format!("attachments/{GOES}"))
    );
}
