use tisty_core::event::DeviceKind;
use tisty_core::model::{DocId, FolderId};
use tisty_core::{Config, DeviceId, Event, Paths, State, Store};

use super::*;

const AGENT: &str = "dev_agent";

fn cut_passed() -> Timestamp {
    policy::POLICY_FROM + jiff::SignedDuration::from_hours(1)
}

fn before_the_cut() -> Timestamp {
    policy::POLICY_FROM - jiff::SignedDuration::from_hours(24 * 30)
}

fn paths(tmp: &tempfile::TempDir) -> Paths {
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    std::fs::create_dir_all(paths.docs()).unwrap();
    paths
}

fn written(paths: &Paths, by: &str, at: Timestamp, op: Op) {
    Store::open(paths.store(), DeviceId(by.into()))
        .unwrap()
        .append_event(&Event::new(DeviceId(by.into()), at, op))
        .unwrap();
}

fn mine(paths: &Paths) -> String {
    Config::load_or_init(paths).unwrap().device_id.0
}

fn session_at(paths: Paths) -> Session {
    Session::at(paths).unwrap()
}

// The log runs past the cut, so what the session writes next is dated past it too.
fn past_the_cut() -> (tempfile::TempDir, Session) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = paths(&tmp);
    let me = mine(&paths);
    written(&paths, &me, cut_passed(), Op::DiaryAgents { open: false });
    (tmp, session_at(paths))
}

fn replayed(session: &Session) -> State {
    let paths = &session.paths;
    State::replay(
        &Store::open(paths.store(), session.config.device_id.clone())
            .unwrap()
            .read_all()
            .unwrap(),
    )
}

#[test]
fn before_the_cut_ask_is_refused_says_when_and_writes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let mut session = session_at(paths(&tmp));
    let was = replayed(&session).asks;

    let refused = set(&mut session, "ask", before_the_cut()).unwrap_err();
    assert_eq!(refused.code, "policyNotYet");
    let told = read(&session, before_the_cut());
    assert_eq!(told.agents, "open");
    assert_eq!(told.asks_from, Some(policy::POLICY_FROM.to_string()));
    assert_eq!(replayed(&session).policies, State::default().policies);
    assert_eq!(replayed(&session).asks, was);
    assert_eq!(read(&session, cut_passed()).asks_from, None);
}

#[test]
fn open_and_closed_write_the_diary_door_as_today_before_the_cut() {
    let tmp = tempfile::tempdir().unwrap();
    let mut session = session_at(paths(&tmp));
    set(&mut session, "open", before_the_cut()).unwrap();
    assert!(session.state.diary_open);
    assert_eq!(read(&session, before_the_cut()).agents, "open");
    set(&mut session, "closed", before_the_cut()).unwrap();
    assert!(!replayed(&session).diary_open);
    assert!(set(&mut session, "wide", before_the_cut()).is_err());
}

#[test]
fn ask_shuts_the_old_door_then_writes_the_policy_in_one_batch() {
    let (_tmp, mut session) = past_the_cut();
    set(&mut session, "open", cut_passed()).unwrap();
    set(&mut session, "ask", cut_passed()).unwrap();

    assert_eq!(read(&session, cut_passed()).agents, "ask");
    let whole = replayed(&session);
    assert!(
        !whole.diary_open,
        "a build that reads only the old door sees it shut"
    );
    assert_eq!(policy::of(&whole, policy::DIARY).agents, Agents::Ask);
    let told = Store::open(session.paths.store(), session.config.device_id.clone())
        .unwrap()
        .read_all()
        .unwrap();
    let last: Vec<&Op> = told.iter().rev().take(2).map(|one| &one.op).collect();
    assert!(matches!(last[0], Op::DocPolicy(_)), "{last:?}");
    assert!(
        matches!(last[1], Op::DiaryAgents { open: false }),
        "{last:?}"
    );
    assert_eq!(told[told.len() - 1].batch, told[told.len() - 2].batch);
    assert!(told[told.len() - 1].batch.is_some());

    session.commit(Op::DiaryAgents { open: false }).unwrap();
    assert_eq!(
        read(&session, cut_passed()).agents,
        "closed",
        "the diary's own lock shuts an asking diary"
    );
}

#[test]
fn a_computer_still_behind_is_named_and_no_policy_is_written() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = paths(&tmp);
    let me = mine(&paths);
    written(&paths, &me, cut_passed(), Op::DiaryAgents { open: false });
    written(
        &paths,
        "dev_laptop",
        cut_passed(),
        Op::DeviceJoin {
            d: DeviceId("dev_laptop".into()),
            k: Some(DeviceKind::Machine),
            p: None,
        },
    );
    let mut session = session_at(paths);
    assert_eq!(read(&session, cut_passed()).behind.len(), 1);
    let refused = set(&mut session, "ask", cut_passed()).unwrap_err();
    assert_eq!(refused.code, "policyBehind");
    assert_eq!(
        policy::of(&replayed(&session), policy::DIARY).agents,
        Agents::Closed
    );
}

fn asked_by_an_agent(paths: &Paths, doc: ulid::Ulid) -> ulid::Ulid {
    let id = ulid::Ulid::generate();
    let at = cut_passed() + jiff::SignedDuration::from_mins(1);
    written(
        paths,
        AGENT,
        at,
        Op::DeviceJoin {
            d: DeviceId(AGENT.into()),
            k: Some(DeviceKind::Agent),
            p: None,
        },
    );
    written(
        paths,
        AGENT,
        at + jiff::SignedDuration::from_secs(1),
        Op::DocAsk(Asking {
            id,
            d: Step::Ask { doc },
        }),
    );
    id
}

#[test]
fn the_person_answers_an_ask_and_may_take_a_yes_back() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = paths(&tmp);
    let me = mine(&paths);
    written(&paths, &me, cut_passed(), Op::DiaryAgents { open: false });
    let id = asked_by_an_agent(&paths, ulid::Ulid::generate());
    let mut session = session_at(paths);

    let waiting = read(&session, cut_passed()).asks;
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].id, id.to_string());
    assert_eq!(waiting[0].answer, None);

    answer(&mut session, &id.to_string(), "always").unwrap();
    assert_eq!(read(&session, cut_passed()).asks[0].answer, Some("always"));
    answer(&mut session, &id.to_string(), "no").unwrap();
    assert!(
        read(&session, cut_passed()).asks.is_empty(),
        "a no leaves nothing to answer"
    );
    let whole = replayed(&session);
    assert_eq!(
        asks::let_in(&whole, &DeviceId(AGENT.into()), whole.asks.asked[&id].doc),
        None
    );

    assert_eq!(
        answer(&mut session, "not-an-id", "no").unwrap_err().code,
        "invalid"
    );
    assert_eq!(
        answer(&mut session, &ulid::Ulid::generate().to_string(), "no")
            .unwrap_err()
            .code,
        "askGone"
    );
    assert_eq!(
        answer(&mut session, &id.to_string(), "maybe")
            .unwrap_err()
            .code,
        "invalid"
    );
}

#[test]
fn a_yes_for_once_on_a_spent_ask_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = paths(&tmp);
    let me = mine(&paths);
    written(&paths, &me, cut_passed(), Op::DiaryAgents { open: false });
    let id = asked_by_an_agent(&paths, ulid::Ulid::generate());
    let mut session = session_at(paths.clone());
    answer(&mut session, &id.to_string(), "once").unwrap();
    written(
        &paths,
        AGENT,
        cut_passed() + jiff::SignedDuration::from_mins(5),
        Op::DocAsk(Asking { id, d: Step::Spend }),
    );
    let mut session = session_at(paths);
    assert!(read(&session, cut_passed()).asks.is_empty());
    assert_eq!(
        answer(&mut session, &id.to_string(), "once")
            .unwrap_err()
            .code,
        "askGone"
    );
}

// What an agent of that computer is left with, as its door reads the log.
fn agent_finds(session: &Session, doc: ulid::Ulid) -> bool {
    let mut state = replayed(session);
    policy::out_of_sight_for(
        &session.paths.docs(),
        &mut state,
        Some(&DeviceId(AGENT.into())),
        &std::collections::BTreeSet::new(),
    );
    state.docs.contains_key(&doc)
}

#[test]
fn closing_an_asking_diary_takes_back_a_standing_yes_and_opening_it_needs_none() {
    for wanted in ["closed", "open"] {
        let tmp = tempfile::tempdir().unwrap();
        let paths = paths(&tmp);
        let me = mine(&paths);
        written(&paths, &me, cut_passed(), Op::DiaryAgents { open: false });
        let body = "---\ndiary: on\n---\n# Diario 2027\n";
        let made = tisty_core::docs::create(&paths.docs(), &DeviceId(me.clone()), body).unwrap();
        let book = ulid::Ulid::generate();
        written(
            &paths,
            &me,
            cut_passed() + jiff::SignedDuration::from_secs(1),
            Op::DocAdd {
                id: book,
                d: tisty_core::event::DocAdd {
                    file: made.id,
                    order: "a0".into(),
                    said: Some(tisty_core::event::Said::of(body)),
                    ..Default::default()
                },
            },
        );
        let id = asked_by_an_agent(&paths, book);
        let mut session = session_at(paths);

        set(&mut session, "ask", cut_passed()).unwrap();
        assert!(!agent_finds(&session, book), "asked and not answered");
        answer(&mut session, &id.to_string(), "always").unwrap();
        assert!(agent_finds(&session, book), "let in for good");

        set(&mut session, wanted, cut_passed()).unwrap();
        assert_eq!(read(&session, cut_passed()).agents, wanted);
        assert_eq!(
            policy::of(&replayed(&session), policy::DIARY).agents,
            if wanted == "open" {
                Agents::Open
            } else {
                Agents::Closed
            }
        );
        assert_eq!(agent_finds(&session, book), wanted == "open");
        if wanted == "open" {
            answer(&mut session, &id.to_string(), "no").unwrap();
            assert!(agent_finds(&session, book), "open asks nobody");
        }
    }
}

// As a round does that read the store before the person turned the door, and lands after.
fn a_round_lands_late(session: &mut Session, turned: &str) {
    let earlier = tisty_session::ledger::projected(&session.paths, session.moves()).unwrap();
    set(session, turned, before_the_cut()).unwrap();
    session.adopt(earlier);
}

#[test]
fn a_round_that_lands_late_never_shows_the_door_as_it_was() {
    let tmp = tempfile::tempdir().unwrap();
    let mut session = session_at(paths(&tmp));
    set(&mut session, "open", before_the_cut()).unwrap();

    a_round_lands_late(&mut session, "closed");

    assert_eq!(read(&session, before_the_cut()).agents, "closed");
}

#[test]
fn choosing_open_opens_the_door_though_a_late_round_still_showed_it_open() {
    let tmp = tempfile::tempdir().unwrap();
    let mut session = session_at(paths(&tmp));
    set(&mut session, "open", before_the_cut()).unwrap();

    a_round_lands_late(&mut session, "closed");
    set(&mut session, "open", before_the_cut()).unwrap();

    assert!(replayed(&session).diary_open);
}

#[test]
fn choosing_open_opens_the_door_another_computer_closed_a_moment_ago() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = paths(&tmp);
    let mut session = session_at(paths.clone());
    set(&mut session, "open", before_the_cut()).unwrap();
    let elsewhere = tisty_core::config::new_device_id();
    written(
        &paths,
        &elsewhere,
        Timestamp::now(),
        Op::DiaryAgents { open: false },
    );
    assert!(!replayed(&session).diary_open);
    let session = Mutex::new(session);

    chosen(&session, |session| set(session, "open", before_the_cut())).unwrap();

    assert!(replayed(&held(&session)).diary_open);
}

#[test]
fn the_door_is_shown_as_another_hand_left_it_the_first_time_it_is_asked_for() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = paths(&tmp);
    let session = Mutex::new(session_at(paths.clone()));
    assert_eq!(seen(&session, before_the_cut()).unwrap().agents, "open");

    let elsewhere = tisty_core::config::new_device_id();
    written(
        &paths,
        &elsewhere,
        Timestamp::now(),
        Op::DiaryAgents { open: false },
    );

    assert_eq!(seen(&session, before_the_cut()).unwrap().agents, "closed");
}

#[test]
fn closed_chosen_before_any_diary_is_written_and_the_first_one_begins_closed() {
    let tmp = tempfile::tempdir().unwrap();
    let mut session = session_at(paths(&tmp));
    assert_eq!(read(&session, before_the_cut()).agents, "open");

    set(&mut session, "closed", before_the_cut()).unwrap();
    assert_eq!(read(&session, before_the_cut()).agents, "closed");
    let root = session.paths.docs();
    crate::answers::diary::opening(&mut session, &root, "2026-11-15".parse().unwrap()).unwrap();

    assert!(!replayed(&session).diary_open);
}

#[test]
fn open_chosen_on_a_diary_that_came_open_holds_whatever_appears_later() {
    let tmp = tempfile::tempdir().unwrap();
    let mut session = session_at(paths(&tmp));
    let root = session.paths.docs();
    crate::answers::diary::opening(&mut session, &root, "2026-11-15".parse().unwrap()).unwrap();
    set(&mut session, "open", before_the_cut()).unwrap();

    crate::answers::carrying::imported(
        &mut session,
        "---\ndiary: on\n---\n\n# Diario 2019\n",
        None,
    )
    .unwrap();

    assert!(replayed(&session).diary_open);
}

fn brought_in(session: &mut Session) {
    let body = "---\ndiary: on\n---\n\n# Diario 2019\n";
    crate::answers::carrying::imported(session, body, None).unwrap();
}

#[test]
fn a_door_closed_after_a_clock_ahead_opened_it_is_still_closed_when_the_app_opens_again() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = paths(&tmp);
    let ahead = Timestamp::now() + jiff::SignedDuration::from_mins(60);
    written(&paths, "dev_laptop", ahead, Op::DiaryAgents { open: true });
    let mut session = session_at(paths.clone());

    set(&mut session, "closed", before_the_cut()).unwrap();

    drop(session);
    assert_eq!(read(&session_at(paths), before_the_cut()).agents, "closed");
}

#[test]
fn keeping_both_versions_of_a_book_leaves_the_door_as_it_was() {
    let tmp = tempfile::tempdir().unwrap();
    let mut session = session_at(paths(&tmp));
    let root = session.paths.docs();
    let today =
        crate::answers::diary::opening(&mut session, &root, "2026-11-15".parse().unwrap()).unwrap();
    let mine = tisty_core::docs::read(&root, &today.book).unwrap();
    crate::answers::papers::other_version_kept(
        &mut session,
        &today.book,
        format!("{mine}\nother\n"),
        Some("copy"),
        crate::answers::papers::Arrived::Here,
    )
    .unwrap();

    assert!(replayed(&session).diary_open);
}

// The copy is made after `copied`, and put back over it once `since` was said too.
fn put_back(copied: &[&str], since: &[&str], another: Option<Op>) -> &'static str {
    let tmp = tempfile::tempdir().unwrap();
    let paths = paths(&tmp);
    let mut session = session_at(paths.clone());
    let root = session.paths.docs();
    crate::answers::diary::opening(&mut session, &root, "2026-11-15".parse().unwrap()).unwrap();
    let mut says = |words: &[&str]| {
        for word in words {
            match *word {
                "brings" => brought_in(&mut session),
                word => set(&mut session, word, before_the_cut()).unwrap(),
            }
        }
    };
    says(copied);
    let zip = tmp.path().join("copy.zip");
    tisty_core::backup::write(paths.data(), &zip, paths.cache(), None).unwrap();
    let opened_elsewhere = Timestamp::now();
    std::thread::sleep(std::time::Duration::from_millis(5));
    says(since);
    drop(session);

    tisty_core::backup::read(&paths, &zip).unwrap();

    // Nothing else is written: the door already stands as it did once the copy is in its place.
    if let Some(op) = another {
        written(&paths, "dev_laptop", opened_elsewhere, op);
    }
    read(&session_at(paths), before_the_cut()).agents
}

#[test]
fn a_copy_put_back_never_leaves_the_diary_more_open_than_it_stood() {
    assert_eq!(put_back(&[], &["closed"], None), "closed");
    assert_eq!(put_back(&["open"], &["closed"], None), "closed");
    assert_eq!(put_back(&["closed"], &["open"], None), "closed");
    assert_eq!(put_back(&[], &["brings"], None), "closed");
    assert_eq!(put_back(&["open"], &["open"], None), "open");
    assert_eq!(put_back(&[], &[], None), "open");
}

#[test]
fn a_closing_outlives_a_copy_that_was_closed_too_and_an_older_opening_from_elsewhere() {
    let opens = || Some(Op::DiaryAgents { open: true });
    assert_eq!(
        put_back(&["closed"], &["open", "closed"], opens()),
        "closed"
    );
    assert_eq!(put_back(&["brings"], &["closed"], opens()), "closed");
}

#[test]
fn a_closing_outlives_a_copy_and_an_opening_from_a_clock_ahead_the_copy_never_heard() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = paths(&tmp);
    let mut session = session_at(paths.clone());
    let root = session.paths.docs();
    crate::answers::diary::opening(&mut session, &root, "2026-11-15".parse().unwrap()).unwrap();
    let zip = tmp.path().join("copy.zip");
    tisty_core::backup::write(paths.data(), &zip, paths.cache(), None).unwrap();
    let ahead = Timestamp::now() + jiff::SignedDuration::from_mins(60);
    let opens = || written(&paths, "dev_laptop", ahead, Op::DiaryAgents { open: true });
    opens();
    session.reload().unwrap();
    set(&mut session, "closed", before_the_cut()).unwrap();
    drop(session);

    tisty_core::backup::read(&paths, &zip).unwrap();
    opens();

    assert_eq!(read(&session_at(paths), before_the_cut()).agents, "closed");
}

#[test]
fn a_copy_with_no_diary_put_back_over_a_store_nobody_can_read_begins_none_open() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = paths(&tmp);
    let mut session = session_at(paths.clone());
    session
        .commit(Op::Signed {
            d: Default::default(),
        })
        .unwrap();
    let zip = tmp.path().join("copy.zip");
    tisty_core::backup::write(paths.data(), &zip, paths.cache(), None).unwrap();
    set(&mut session, "closed", before_the_cut()).unwrap();
    let mine = paths.store().join(&session.config.device_id.0);
    drop(session);
    let torn = "{\"op\":\"diary.agents\"}\n";
    let live = mine.join("active.tisty");
    let was = std::fs::read_to_string(&live).unwrap();
    std::fs::write(&live, format!("{torn}{was}")).unwrap();
    assert!(tisty_core::store::read_all(paths.store()).is_err());

    tisty_core::backup::read(&paths, &zip).unwrap();

    assert_eq!(read(&session_at(paths), before_the_cut()).agents, "closed");
}

fn a_shut_diary_then(
    moved: impl Fn(&mut Session, DocId, DocId),
) -> (tempfile::TempDir, Session, DocId, DocId, String) {
    let tmp = tempfile::tempdir().unwrap();
    let mut session = session_at(paths(&tmp));
    let root = session.paths.docs();
    let today =
        crate::answers::diary::opening(&mut session, &root, "2026-11-15".parse().unwrap()).unwrap();
    set(&mut session, "closed", before_the_cut()).unwrap();
    let id = |file: &str| {
        let docs = &session.state.docs;
        docs.values().find(|one| one.file == file).unwrap().id
    };
    let (book, page) = (id(&today.book), id(&today.page));
    moved(&mut session, book, page);
    (tmp, session, book, page, today.page)
}

fn taken_off(session: &mut Session, page: DocId) {
    let d = tisty_core::event::Filed {
        folder: None,
        page_of: Some(None),
        order: None,
    };
    session.commit(Op::DocMove { id: page, d }).unwrap();
}

fn filed_in_a_folder(session: &mut Session, page: DocId) -> FolderId {
    let folder = ulid::Ulid::generate();
    session
        .commit(Op::FolderAdd {
            id: folder,
            d: tisty_core::event::FolderAdd {
                name: "Paseos".into(),
                order: "a0".into(),
                parent: None,
                icon: None,
                color: None,
                computer: None,
            },
        })
        .unwrap();
    let d = tisty_core::event::Filed {
        folder: Some(Some(folder)),
        page_of: None,
        order: None,
    };
    session.commit(Op::DocMove { id: page, d }).unwrap();
    folder
}

fn stands_loose(session: &Session, file: &str, book: DocId, folder: Option<FolderId>) {
    let state = replayed(session);
    let row = state.docs.values().find(|one| one.file == file).unwrap();
    assert_eq!(row.page_of, None);
    assert_eq!(row.folder, folder);
    assert!(!row.archived);
    assert!(row.hung_from.contains(&book));
    let id = row.id;
    let mut view = state.clone();
    policy::out_of_sight(&session.paths.docs(), &mut view);
    assert!(!view.docs.contains_key(&id));
}

fn another_version_of(session: &mut Session, file: &str) -> String {
    let body = tisty_core::docs::read(&session.paths.docs(), file).unwrap();
    crate::answers::papers::other_version_kept(
        session,
        file,
        format!("{body}\nother\n"),
        Some("copy"),
        crate::answers::papers::Arrived::Here,
    )
    .unwrap()
    .expect("the other version is kept")
}

#[test]
fn another_version_of_a_loose_page_of_the_diary_keeps_its_place() {
    let (_tmp, mut session, book, _, file) =
        a_shut_diary_then(|session, _, page| taken_off(session, page));

    let twin = another_version_of(&mut session, &file);

    stands_loose(&session, &twin, book, None);
}

#[test]
fn another_version_of_a_page_thrown_away_with_its_book_keeps_its_place() {
    let (_tmp, mut session, book, page, file) = a_shut_diary_then(|session, book, _| {
        session
            .commit(Op::DocTrash {
                id: book,
                with: None,
            })
            .unwrap()
    });
    assert!(session.state.trash.contains_key(&page));

    let twin = another_version_of(&mut session, &file);

    stands_loose(&session, &twin, book, None);
}

#[test]
fn a_copy_of_a_loose_page_of_the_diary_keeps_its_place() {
    let (_tmp, mut session, book, page, _) =
        a_shut_diary_then(|session, _, page| taken_off(session, page));
    let folder = session.state.docs[&page].folder;

    let copy = session.copy_doc(&page.to_string()).unwrap();

    stands_loose(&session, &copy.id, book, folder);
}

#[test]
fn a_copy_of_a_loose_page_keeps_its_place_with_its_book_back_or_put_away() {
    for put_away in [false, true] {
        let (_tmp, mut session, book, page, file) = a_shut_diary_then(|session, book, page| {
            taken_off(session, page);
            session
                .commit(Op::DocTrash {
                    id: book,
                    with: None,
                })
                .unwrap();
            session.commit(Op::DocRestore { id: book }).unwrap();
            if put_away {
                session.commit(Op::DocArchive { id: book }).unwrap();
            }
        });
        assert!(session.state.docs.contains_key(&book));
        let folder = Some(filed_in_a_folder(&mut session, page));
        assert_eq!(session.state.docs[&page].page_of, None);

        let twin = another_version_of(&mut session, &file);
        let copy = session.copy_doc(&page.to_string()).unwrap();

        stands_loose(&session, &twin, book, folder);
        stands_loose(&session, &copy.id, book, folder);
    }
}

#[test]
fn a_page_of_the_diary_hung_from_a_plain_document_keeps_its_place_in_its_copies() {
    for thrown in [false, true] {
        let (_tmp, mut session, book, page, file) = a_shut_diary_then(|_, _, _| {});
        let (_, plain) =
            crate::answers::carrying::imported(&mut session, "# Paseos\n", None).unwrap();
        let d = tisty_core::event::Filed {
            folder: None,
            page_of: Some(Some(plain)),
            order: None,
        };
        session.commit(Op::DocMove { id: page, d }).unwrap();
        if thrown {
            let with = None;
            session.commit(Op::DocTrash { id: book, with }).unwrap();
        }

        let twin = another_version_of(&mut session, &file);
        let copy = session.copy_doc(&page.to_string()).unwrap().id;
        let whole = session.copy_doc(&plain.to_string()).unwrap().id;

        let state = replayed(&session);
        let named = |file: &str| state.docs.values().find(|one| one.file == file).unwrap();
        let mut view = state.clone();
        policy::out_of_sight(&session.paths.docs(), &mut view);
        for file in [&twin, &copy] {
            assert_eq!(named(file).page_of, Some(plain));
            assert!(!view.docs.contains_key(&named(file).id));
        }
        let whole = named(&whole).id;
        assert_eq!(state.pages_of(whole).len(), 3);
        assert!(view.docs.contains_key(&whole));
        assert!(view.pages_of(whole).is_empty());
    }
}

#[test]
fn a_copy_stands_loose_when_the_document_it_hung_from_was_thrown_away_elsewhere() {
    let (_tmp, mut session, book, page, _) = a_shut_diary_then(|_, _, _| {});
    let (_, plain) = crate::answers::carrying::imported(&mut session, "# Paseos\n", None).unwrap();
    let d = tisty_core::event::Filed {
        folder: None,
        page_of: Some(Some(plain)),
        order: None,
    };
    session.commit(Op::DocMove { id: page, d }).unwrap();
    let elsewhere = Timestamp::now();
    std::thread::sleep(std::time::Duration::from_millis(5));

    let copy = session.copy_doc(&page.to_string()).unwrap().id;
    let thrown = Op::DocTrash {
        id: plain,
        with: None,
    };
    written(&session.paths, "dev_other", elsewhere, thrown);

    assert!(replayed(&session).docs.contains_key(&book));
    stands_loose(&session, &copy, book, None);
}
