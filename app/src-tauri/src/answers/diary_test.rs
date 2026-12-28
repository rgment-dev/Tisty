use super::*;
use tisty_core::Op;

fn session(locale: &str) -> (tempfile::TempDir, Session) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = tisty_core::Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    std::fs::create_dir_all(paths.docs()).unwrap();
    let mut session = Session::at(paths).unwrap();
    session.locale = Some(locale.to_string());
    (tmp, session)
}

fn day(said: &str) -> Date {
    said.parse().unwrap()
}

fn body(session: &Session, file: &str) -> String {
    tisty_core::docs::read(&session.paths.docs(), file).unwrap()
}

fn opening_here(session: &mut Session, today: Date) -> Answer<Today> {
    let root = session.paths.docs();
    opening(session, &root, today)
}

fn hold_of(session: &Session) -> tisty_core::docs::Alone {
    tisty_core::docs::hold(&session.paths.docs()).unwrap()
}

fn writing_held(session: &mut Session, text: &str, today: Date) -> Answer<Today> {
    let alone = hold_of(session);
    writing(session, alone, text, today)
}

fn sticking_held(session: &mut Session, note: &str, at: DateTime, roll: u32) -> Answer<Today> {
    let alone = hold_of(session);
    sticking(session, alone, note, at, roll)
}

fn filing_held(session: &mut Session, idea: &str, heading: &str, today: Date) -> Answer<Today> {
    let alone = hold_of(session);
    filing(session, alone, idea, heading, today)
}

#[test]
fn opening_the_diary_makes_the_year_and_the_month_but_no_empty_day() {
    let (_tmp, mut session) = session("es-CL");

    let today = opening_here(&mut session, day("2026-11-15")).unwrap();

    assert_eq!(body(&session, &today.page), "# Noviembre\n");
    let book = body(&session, &today.book);
    assert!(
        book.starts_with("---\ndiary: on\n---\n\n# Diario 2026\n"),
        "{book}"
    );
    assert!(
        book.contains(&format!("tisty:doc/{}", today.page)),
        "{book}"
    );
    assert_eq!(
        opening_here(&mut session, day("2026-11-20")).unwrap(),
        today
    );
    assert_eq!(session.state.docs.len(), 2);
}

#[test]
fn what_is_written_lands_in_today_on_top_in_the_app_s_language() {
    let (_tmp, mut session) = session("en-US");

    writing_held(&mut session, "Walked Rina.", day("2026-11-14")).unwrap();
    let today = writing_held(&mut session, "Called Jaime.", day("2026-11-15")).unwrap();
    writing_held(&mut session, "Dinner with Marisol.", day("2026-11-15")).unwrap();

    assert_eq!(
        body(&session, &today.page),
        "# November\n\n## Sunday 15\n\nCalled Jaime.\n\nDinner with Marisol.\n\n## Saturday 14\n\nWalked Rina.\n"
    );
    let refused = writing_held(&mut session, "  \n", day("2026-11-15")).unwrap_err();
    assert_eq!(refused.code, "untitled");
}

#[test]
fn a_note_is_stuck_in_today_with_its_hour_and_a_long_one_writes_nothing() {
    let (_tmp, mut session) = session("es");
    let at = day("2026-11-15").at(14, 30, 0, 0);

    let today = sticking_held(&mut session, "Comprar pan", at, 0).unwrap();

    let written = body(&session, &today.page);
    assert!(
        written.starts_with("# Noviembre\n\n## Domingo 15\n\n> [!IDEA] 2026-11-15 14:30 · "),
        "{written}"
    );
    assert!(written.contains(" · right\n> Comprar pan\n"), "{written}");
    let long = "a".repeat(tisty_core::brainstorm::IDEA_AT_MOST + 1);
    let refused = sticking_held(&mut session, &long, at, 0).unwrap_err();
    assert_eq!(refused.code, "ideaTooLong");
    assert_eq!(body(&session, &today.page), written);
}

#[test]
fn a_locked_book_is_not_written_by_the_diary() {
    let (_tmp, mut session) = session("es");
    let today = opening_here(&mut session, day("2026-11-15")).unwrap();
    let id = session
        .state
        .docs
        .values()
        .find(|one| one.file == today.book)
        .unwrap()
        .id;
    session.commit(Op::DocLock { id }).unwrap();

    let refused = writing_held(&mut session, "Algo", day("2026-11-15")).unwrap_err();
    let reopened = opening_here(&mut session, day("2026-11-20")).unwrap();
    let december = opening_here(&mut session, day("2026-12-01")).unwrap_err();

    assert_eq!(refused.code, "documentLocked");
    assert_eq!(reopened, today, "a locked diary still opens to read");
    assert_eq!(december.code, "documentLocked");
    assert_eq!(body(&session, &today.page), "# Noviembre\n");
}

#[test]
fn the_diary_waits_for_a_computer_on_an_older_tisty_and_names_it() {
    let (_tmp, mut session) = session("es-CL");
    let here = session.config.device_id.clone();
    let laptop = tisty_core::DeviceId("dev_zz".into());
    for device in [here, laptop.clone()] {
        session
            .commit(Op::DeviceJoin {
                d: device,
                k: Some(tisty_core::DeviceKind::Machine),
                p: None,
            })
            .unwrap();
    }

    let opened = opening_here(&mut session, day("2026-11-16")).unwrap_err();
    let written = writing_held(&mut session, "Algo", day("2026-11-16")).unwrap_err();

    let named = format!("«{}»", tisty_core::config::nicknamed(&laptop.0));
    assert_eq!(opened.code, "diaryBehind");
    assert_eq!(opened.name.as_deref(), Some(named.as_str()));
    assert_eq!(written.code, "diaryBehind");
    assert!(
        session.state.docs.is_empty(),
        "a book was made while a computer could still hand it to its agents"
    );
}

#[test]
fn today_is_named_in_the_language_tisty_speaks_whatever_the_computer_does() {
    for (locale, named) in [
        ("es-CL", "Domingo 15"),
        ("en-US", "Sunday 15"),
        ("xx-XX", "Sunday 15"),
    ] {
        let (_tmp, mut session) = session(locale);

        let today = writing_held(&mut session, "Rain.", day("2026-11-15")).unwrap();

        let now = body(&session, &today.page);
        assert!(now.contains(&format!("## {named}\n")), "{locale}: {now}");
    }
}

#[test]
fn an_idea_filed_in_today_keeps_its_minute_and_colour_beside_the_words() {
    let (_tmp, mut session) = session("es");
    writing_held(&mut session, "Paseo.", day("2026-11-15")).unwrap();

    let today = filing_held(
        &mut session,
        "Probar pan con masa madre",
        "2026-11-12 09:40 · yellow",
        day("2026-11-15"),
    )
    .unwrap();

    assert_eq!(
        body(&session, &today.page),
        "# Noviembre\n\n## Domingo 15\n\nPaseo.\n\n> [!IDEA] 2026-11-12 09:40 · yellow · right\n> Probar pan con masa madre\n"
    );
}

#[test]
fn a_busy_store_leaves_no_loose_book_or_page_however_many_times_it_is_asked() {
    let (_tmp, mut session) = session("en");
    writing_held(&mut session, "before", day("2025-12-31")).unwrap();
    let known: Vec<String> = session
        .state
        .docs
        .values()
        .map(|one| one.file.clone())
        .collect();
    let dir = session.paths.store().join(&session.config.device_id.0);
    let theirs = std::fs::OpenOptions::new()
        .write(true)
        .open(dir.join(".lock"))
        .unwrap();
    theirs.lock().unwrap();
    for _ in 0..2 {
        let refused = writing_held(&mut session, "first", day("2026-01-01")).unwrap_err();
        assert_eq!(refused.code, "storeBusy");
    }
    assert!(tisty_core::docs::strayed(&session.paths.docs(), &known).is_empty());

    theirs.unlock().unwrap();
    let kept = writing_held(&mut session, "first", day("2026-01-01")).unwrap();
    assert!(body(&session, &kept.page).contains("first"));
}

fn doors_told(session: &Session) -> usize {
    tisty_core::store::read_all(session.paths.store())
        .unwrap()
        .iter()
        .filter(|one| matches!(one.op, Op::DiaryAgents { .. }))
        .count()
}

#[test]
fn the_first_diary_comes_open_and_goes_on_so_with_no_word_of_the_person() {
    let (_tmp, mut session) = session("es-CL");
    for on in ["2026-11-15", "2026-12-01", "2027-01-01"] {
        opening_here(&mut session, day(on)).unwrap();
        assert!(session.state.diary_open, "{on}");
    }
    assert_eq!(doors_told(&session), 0);

    let id = session
        .state
        .docs
        .values()
        .find(|one| one.diary)
        .unwrap()
        .id;
    session.copy_doc(&id.to_string()).unwrap();
    assert!(
        session.state.diary_open,
        "a copy of its book is the same diary"
    );
}

#[test]
fn a_diary_brought_from_a_file_shuts_a_door_nobody_chose() {
    let (_tmp, mut session) = session("es-CL");
    opening_here(&mut session, day("2026-11-15")).unwrap();
    crate::answers::carrying::imported(
        &mut session,
        "---\ndiary: on\n---\n\n# Diario 2019\n",
        None,
    )
    .unwrap();

    assert!(!session.state.diary_open);
    session.reload().unwrap();
    assert!(!session.state.diary_open);
    assert_eq!(doors_told(&session), 0);
}
