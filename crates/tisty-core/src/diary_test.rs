use super::*;
use crate::event::Event;

fn day(said: &str) -> Date {
    said.parse().unwrap()
}

fn ev(ms: i64, device: &str, op: Op) -> Event {
    Event::new(
        DeviceId(device.into()),
        jiff::Timestamp::from_millisecond(ms).unwrap(),
        op,
    )
}

fn here() -> DeviceId {
    DeviceId("dev_here".into())
}

fn opened_into(root: &Path, state: &mut State, date: Date, words: &Words) -> Opening {
    let device = here();
    let maker = Maker {
        root,
        device: &device,
        by: None,
        writer: &crate::history::Writer::now(root, None),
    };
    let Opened::Ready(opening) = opened(&maker, state, date, words).unwrap() else {
        panic!("the diary was locked");
    };
    for (n, op) in opening.ops.iter().enumerate() {
        state.apply(&ev(1_000 + n as i64, "dev_here", op.clone()));
    }
    opening
}

#[test]
fn a_book_says_diary_on_and_its_year_and_each_page_and_day_are_said_in_the_app_s_language() {
    let book = book(2026, &SPANISH);
    assert!(tisty_markdown::front::diary(&book));
    assert_eq!(crate::docs::titled(&book), "Diario 2026");
    assert_eq!(
        crate::docs::titled(&super::book(2026, &ENGLISH)),
        "Diary 2026"
    );
    assert_eq!(page(11, &SPANISH), "# Noviembre\n");
    assert_eq!(page(11, &ENGLISH), "# November\n");
    assert_eq!(day_title(day("2026-11-15"), &SPANISH), "Domingo 15");
    assert_eq!(day_title(day("2026-11-16"), &ENGLISH), "Monday 16");
    assert_eq!(day_title(day("2026-11-18"), &SPANISH), "Miércoles 18");
    assert!(std::ptr::eq(words_for("es-CL"), *SPANISH));
    assert!(std::ptr::eq(words_for("en-US"), *ENGLISH));
    assert!(std::ptr::eq(words_for("pt-BR"), *ENGLISH));
}

#[test]
fn a_month_is_read_in_any_language_tisty_speaks_and_a_day_by_the_number_in_its_heading() {
    assert_eq!(month_named("Noviembre"), Some(11));
    assert_eq!(month_named("november"), Some(11));
    assert_eq!(month_named("Mayo 2026"), Some(5));
    assert_eq!(month_named("Notas"), None);
    assert_eq!(year_named("Diario 2026"), Some(2026));
    assert_eq!(year_named("Mi diario"), None);
    assert_eq!(day_named("Domingo 15"), Some(15));
    assert_eq!(day_named("Sunday 3"), Some(3));
    assert_eq!(day_named("15 de noviembre de 2026"), Some(15));
    assert_eq!(day_named("Ideas 2027"), None);
    assert_eq!(day_named("Lunes 32"), None);
    assert_eq!(day_named("Notas"), None);
}

#[test]
fn the_first_words_of_a_day_open_its_section_under_the_month() {
    let now = written_on(
        "# Noviembre\n",
        day("2026-11-15"),
        &SPANISH,
        "Paseo con Rina.\n",
    );
    assert_eq!(now, "# Noviembre\n\n## Domingo 15\n\nPaseo con Rina.\n");
}

#[test]
fn more_words_the_same_day_go_at_the_end_of_its_section_and_nothing_else_moves() {
    let was = "# Noviembre\n\n## Domingo 15\n\nPaseo con Rina.\n\n### Tarde\n\nLlamé a Jaime.\n\n\n## Sábado 14\n\nNada.\n";
    let now = written_on(was, day("2026-11-15"), &SPANISH, "Cena con Marisol.");
    assert_eq!(
        now,
        "# Noviembre\n\n## Domingo 15\n\nPaseo con Rina.\n\n### Tarde\n\nLlamé a Jaime.\n\nCena con Marisol.\n\n## Sábado 14\n\nNada.\n"
    );
}

#[test]
fn a_new_day_goes_on_top_above_the_older_ones() {
    let was = "# Noviembre\n\nLo que fue el mes.\n\n## Sábado 14\n\nNada.\n";
    let now = written_on(was, day("2026-11-15"), &SPANISH, "Paseo.");
    assert_eq!(
        now,
        "# Noviembre\n\nLo que fue el mes.\n\n## Domingo 15\n\nPaseo.\n\n## Sábado 14\n\nNada.\n"
    );
}

#[test]
fn a_switch_of_language_writes_in_the_same_day_and_names_a_new_one_in_the_new_language() {
    let was = "# Noviembre\n\n## Domingo 15\n\nPaseo.\n";
    let same = written_on(was, day("2026-11-15"), &ENGLISH, "Dinner.");
    assert_eq!(same, "# Noviembre\n\n## Domingo 15\n\nPaseo.\n\nDinner.\n");
    let next = written_on(was, day("2026-11-16"), &ENGLISH, "Work.");
    assert_eq!(
        next,
        "# Noviembre\n\n## Monday 16\n\nWork.\n\n## Domingo 15\n\nPaseo.\n"
    );
}

#[test]
fn a_heading_written_in_the_day_sits_under_it_and_a_windows_page_keeps_its_line_ends() {
    let now = written_on(
        "# Noviembre\r\n",
        day("2026-11-15"),
        &SPANISH,
        "# Ideas\nuna\n```\n# code\n```",
    );
    assert_eq!(
        now,
        "# Noviembre\r\n\r\n## Domingo 15\r\n\r\n### Ideas\r\nuna\r\n```\r\n# code\r\n```\r\n"
    );
}

#[test]
fn the_first_words_of_a_year_make_its_book_and_its_month_and_the_book_names_the_month() {
    let room = tempfile::tempdir().unwrap();
    let mut state = State::default();
    let opening = opened_into(room.path(), &mut state, day("2026-11-15"), &SPANISH);
    assert!(opening.page_made);
    assert_eq!(opening.ops.len(), 2, "the book and its month");
    let book = state
        .docs
        .values()
        .find(|one| one.file == opening.book)
        .unwrap();
    let page = state
        .docs
        .values()
        .find(|one| one.file == opening.page)
        .unwrap();
    assert!(book.diary);
    assert_eq!(book.title.as_deref(), Some("Diario 2026"));
    assert_eq!(page.page_of, Some(book.id));
    assert_eq!(page.title.as_deref(), Some("Noviembre"));
    let held = books(room.path(), &state);
    assert!(within(&held, page) && within(&held, book));
    assert_eq!(month_of(&state, page), Some((2026, 11)));

    let whole = named(
        room.path(),
        &crate::history::Writer::now(room.path(), None),
        &opening,
    )
    .unwrap()
    .unwrap();
    assert!(
        whole.contains(&format!("tisty:doc/{}", opening.page)),
        "{whole}"
    );

    let again = opened_into(room.path(), &mut state, day("2026-11-30"), &ENGLISH);
    assert!(!again.page_made && again.ops.is_empty());
    assert_eq!((again.book, again.page), (opening.book, opening.page));
}

#[test]
fn the_last_day_of_a_year_and_the_first_of_the_next_write_in_their_own_books() {
    let room = tempfile::tempdir().unwrap();
    let mut state = State::default();
    let december = opened_into(room.path(), &mut state, day("2026-12-31"), &SPANISH);
    let january = opened_into(room.path(), &mut state, day("2027-01-01"), &SPANISH);
    assert!(january.page_made);
    assert_eq!(january.ops.len(), 2, "a new book and its month");
    assert_ne!(december.book, january.book);
    let book = state
        .docs
        .values()
        .find(|one| one.file == january.book)
        .unwrap();
    assert_eq!(book.title.as_deref(), Some("Diario 2027"));
    let found = book_of(room.path(), &state, 2026).unwrap();
    assert_eq!(found.file, december.book);
}

#[test]
fn of_two_books_for_one_year_the_oldest_is_the_diary_and_one_that_stopped_saying_so_is_not() {
    let room = tempfile::tempdir().unwrap();
    let mut state = State::default();
    let first = opened_into(room.path(), &mut state, day("2026-11-15"), &SPANISH);
    let second = crate::docs::create(room.path(), &here(), &super::book(2026, &ENGLISH)).unwrap();
    state.apply(&ev(
        5_000,
        "dev_there",
        Op::DocAdd {
            id: ulid::Ulid::generate(),
            d: DocAdd {
                file: second.id.clone(),
                order: "z".into(),
                said: Some(Said::of(&super::book(2026, &ENGLISH))),
                ..DocAdd::default()
            },
        },
    ));
    assert_eq!(book_of(room.path(), &state, 2026).unwrap().file, first.book);

    let first_id = state
        .docs
        .values()
        .find(|one| one.file == first.book)
        .unwrap()
        .id;
    assert!(books(room.path(), &state).contains(&first_id));

    crate::docs::write(room.path(), &first.book, "# Diario 2026\n").unwrap();
    assert_eq!(book_of(room.path(), &state, 2026).unwrap().file, second.id);
    let held = books(room.path(), &state);
    assert!(!held.contains(&first_id), "it stopped saying it is a diary");
    let mut seen = state.clone();
    out_of_sight(room.path(), &mut seen);
    assert!(seen.docs.contains_key(&first_id));
    assert!(!seen.docs.values().any(|one| one.file == second.id));
}

#[test]
fn a_book_whose_file_is_not_there_keeps_the_diary_shut() {
    let room = tempfile::tempdir().unwrap();
    let mut state = State::default();
    let opening = opened_into(room.path(), &mut state, day("2026-11-15"), &SPANISH);
    state.apply(&ev(i64::from(u32::MAX), "dev_here", SHUTS));
    let at = crate::docs::resolve(room.path(), &opening.book).unwrap();
    std::fs::remove_file(at).unwrap();
    let page = state
        .docs
        .values()
        .find(|one| one.file == opening.page)
        .unwrap()
        .clone();

    let mut seen = state.clone();
    out_of_sight(room.path(), &mut seen);

    assert!(holds(room.path(), &state, &page));
    assert!(seen.docs.is_empty(), "the month stays out of sight");
}

#[test]
fn only_the_person_opens_the_diary_to_agents() {
    let mut state = State::default();
    state.apply(&ev(
        1,
        "dev_agent",
        Op::DeviceJoin {
            d: DeviceId("dev_agent".into()),
            k: Some(crate::event::DeviceKind::Agent),
            p: None,
        },
    ));
    assert!(state.assistants.contains(&DeviceId("dev_agent".into())));
    state.apply(&ev(2, "dev_agent", Op::DiaryAgents { open: true }));
    assert!(!state.diary_open, "an agent cannot open it for itself");
    state.apply(&ev(3, "dev_here", Op::DiaryAgents { open: true }));
    assert!(state.diary_open);
    state.apply(&ev(4, "dev_here", Op::DiaryAgents { open: false }));
    assert!(!state.diary_open);
}

#[test]
fn a_locked_book_still_opens_its_month_but_makes_no_new_one() {
    let room = tempfile::tempdir().unwrap();
    let mut state = State::default();
    let november = opened_into(room.path(), &mut state, day("2026-11-15"), &SPANISH);
    let id = state
        .docs
        .values()
        .find(|one| one.file == november.book)
        .unwrap()
        .id;
    state.apply(&ev(9_000, "dev_here", Op::DocLock { id }));
    let device = here();
    let maker = Maker {
        root: room.path(),
        device: &device,
        by: None,
        writer: &crate::history::Writer::now(room.path(), None),
    };

    let later = opened(&maker, &state, day("2026-11-20"), &SPANISH).unwrap();
    let december = opened(&maker, &state, day("2026-12-01"), &SPANISH).unwrap();

    assert!(
        matches!(&later, Opened::Ready(one) if one.ops.is_empty() && one.page == november.page),
        "a month that is there opens, locked or not: {later:?}"
    );
    assert!(
        matches!(&december, Opened::Locked { book } if *book == november.book),
        "{december:?}"
    );
    assert_eq!(state.docs.len(), 2);
    assert_eq!(
        crate::docs::all(room.path()).len(),
        2,
        "no page was written on disk"
    );
}

fn joined(state: &mut State, device: &str, kind: crate::event::DeviceKind) {
    state.apply(&ev(
        10,
        device,
        Op::DeviceJoin {
            d: DeviceId(device.into()),
            k: Some(kind),
            p: None,
        },
    ));
}

fn runs(state: &mut State, device: &str, release: &str) {
    state.apply(&ev(20, device, Op::DeviceRelease { r: release.into() }));
}

fn with_machines_behind() -> State {
    use crate::event::DeviceKind::{Agent, Machine};
    let mut state = State::default();
    for (device, kind) in [
        ("dev_here", Machine),
        ("dev_laptop", Machine),
        ("dev_desk", Machine),
        ("dev_old", Machine),
        ("dev_bot", Agent),
    ] {
        joined(&mut state, device, kind);
    }
    runs(&mut state, "dev_here", "1.47.1");
    runs(&mut state, "dev_laptop", "1.47.1");
    runs(&mut state, "dev_desk", SINCE);
    state
}

#[test]
fn a_diary_never_begins_while_another_machine_runs_a_tisty_that_would_hand_it_to_its_agents() {
    let room = tempfile::tempdir().unwrap();
    let state = with_machines_behind();
    let device = here();
    let maker = Maker {
        root: room.path(),
        device: &device,
        by: None,
        writer: &crate::history::Writer::now(room.path(), None),
    };

    let waiting = opened(&maker, &state, day("2026-11-16"), &SPANISH).unwrap();

    assert!(
        matches!(&waiting, Opened::Waiting { behind } if *behind == [DeviceId("dev_laptop".into()), DeviceId("dev_old".into())]),
        "only the other machines behind, the silent one among them, hold it: {waiting:?}"
    );
    assert!(!begun(&state));
    assert!(
        crate::docs::all(room.path()).is_empty(),
        "a book was written while the diary waited"
    );
}

#[test]
fn once_the_diary_has_begun_a_machine_behind_holds_no_new_month_or_year() {
    let room = tempfile::tempdir().unwrap();
    let mut state = State::default();
    let november = opened_into(room.path(), &mut state, day("2026-11-15"), &SPANISH);
    joined(&mut state, "dev_laptop", crate::event::DeviceKind::Machine);
    runs(&mut state, "dev_laptop", "1.47.1");
    let device = here();
    let maker = Maker {
        root: room.path(),
        device: &device,
        by: None,
        writer: &crate::history::Writer::now(room.path(), None),
    };

    let december = opened(&maker, &state, day("2026-12-01"), &SPANISH).unwrap();
    let next_year = opened(&maker, &state, day("2027-01-01"), &SPANISH).unwrap();

    assert!(
        matches!(&december, Opened::Ready(one) if one.book == november.book && one.page_made),
        "{december:?}"
    );
    assert!(
        matches!(&next_year, Opened::Ready(one) if one.book != november.book),
        "{next_year:?}"
    );
}

#[test]
fn a_store_has_begun_its_diary_once_a_book_was_made_even_put_away_or_no_longer_saying_so() {
    let room = tempfile::tempdir().unwrap();
    let mut state = State::default();
    assert!(!begun(&state));

    let opening = opened_into(room.path(), &mut state, day("2026-11-15"), &SPANISH);
    assert!(begun(&state));

    let book = state
        .docs
        .values()
        .find(|one| one.file == opening.book)
        .unwrap()
        .id;
    state.apply(&ev(
        5_000,
        "dev_here",
        Op::DocSaid {
            id: book,
            d: Said::of("# Diario 2026\n"),
        },
    ));
    state.apply(&ev(6_000, "dev_here", Op::DocArchive { id: book }));
    assert!(
        begun(&state),
        "a diary put away or stripped of its mark still asks every machine for this release"
    );
}

#[test]
fn new_words_go_at_the_end_of_today_past_a_heading_that_names_no_day() {
    let body = "# Noviembre\n\n## Domingo 15\n\nMañana.\n\n## Para recordar\n\nLa llave.\n\n## Sábado 14\n\nFeria.\n";
    let date: Date = "2026-11-15".parse().unwrap();

    let after = written_on(body, date, &SPANISH, "Cena.");

    assert_eq!(
        after,
        "# Noviembre\n\n## Domingo 15\n\nMañana.\n\n## Para recordar\n\nLa llave.\n\nCena.\n\n## Sábado 14\n\nFeria.\n"
    );
}

#[test]
fn the_diary_and_ideas_marks_stay_once_said_whoever_writes_a_body_without_them() {
    let mut state = State::default();
    state.apply(&ev(
        1,
        "dev_agent",
        Op::DeviceJoin {
            d: DeviceId("dev_agent".into()),
            k: Some(crate::event::DeviceKind::Agent),
            p: None,
        },
    ));
    let marked = |body: &str, id: DocId| Op::DocAdd {
        id,
        d: DocAdd {
            file: id.to_string(),
            order: "a".into(),
            said: Some(Said::of(body)),
            ..DocAdd::default()
        },
    };
    let book = ulid::Ulid::generate();
    let sheet = ulid::Ulid::generate();
    state.apply(&ev(
        2,
        "dev_here",
        marked("---\ndiary: on\n---\n\n# Diario 2026\n", book),
    ));
    state.apply(&ev(
        3,
        "dev_here",
        marked("---\nbrainstorm: on\n---\n\n# Ideas\n", sheet),
    ));
    assert!(state.docs[&book].diary && state.docs[&sheet].brainstorm);

    for (n, device) in ["dev_here", "dev_agent"].into_iter().enumerate() {
        for id in [book, sheet] {
            state.apply(&ev(
                10 + n as i64,
                device,
                Op::DocSaid {
                    id,
                    d: Said::of("# Ya no\n"),
                },
            ));
        }
        assert!(
            state.docs[&book].diary,
            "a body without the mark, written by {device}, leaves the diary a diary"
        );
        assert!(
            state.docs[&sheet].brainstorm,
            "a body without the mark, written by {device}, leaves Ideas a sheet"
        );
    }
}

#[test]
fn the_diarys_own_name_is_reserved_in_every_language_whatever_its_case_or_accents() {
    for words in SPOKEN.values() {
        for said in [
            words.diary.to_string(),
            words.diary.to_uppercase(),
            words.diary.to_lowercase(),
            format!("  {}  ", words.diary),
        ] {
            assert!(reserved(&said), "{said:?}");
        }
    }
    assert!(reserved("Diário") && reserved("JOURNAL"));
    for said in ["Diario 2026", "Mi diario", "Diaries", ""] {
        assert!(!reserved(said), "{said:?}");
    }
}

#[test]
fn a_day_s_heading_names_its_date_only_with_the_right_weekday() {
    let wednesday = day("2026-11-18");
    for words in SPOKEN.values() {
        let title = day_title(wednesday, words);
        assert_eq!(day_headed(&title, 2026, 11), Some(wednesday), "{title}");
        assert_eq!(
            day_headed(&format!("## {}", title.to_uppercase()), 2026, 11),
            Some(wednesday)
        );
    }
    assert_eq!(day_headed("miercoles 18", 2026, 11), Some(wednesday));
    for (said, month) in [
        ("Jueves 18", 11),
        ("Miércoles 18", 12),
        ("18", 11),
        ("Miércoles 18 por la tarde", 11),
        ("Martes 31", 11),
        ("Notas", 11),
        ("", 11),
    ] {
        assert_eq!(day_headed(said, 2026, month), None, "{said:?}");
    }
}

fn told_of_a_book(state: &mut State, n: u128, file: &str, title: &str) -> DocId {
    let id = DocId::from(n);
    let body = format!("---\ndiary: on\n---\n\n# {title}\n");
    state.apply(&ev(
        1_000 + n as i64,
        "dev_here",
        Op::DocAdd {
            id,
            d: DocAdd {
                file: file.into(),
                order: "a0".into(),
                said: Some(Said::of(&body)),
                ..DocAdd::default()
            },
        },
    ));
    id
}

fn meant(state: &State) -> Option<&str> {
    book_meant(Path::new("nowhere"), state, 2026).map(|one| one.file.as_str())
}

#[test]
fn a_book_that_no_longer_says_so_is_not_the_one_meant() {
    let room = tempfile::tempdir().unwrap();
    let mut state = State::default();
    let opening = opened_into(room.path(), &mut state, day("2026-11-15"), &SPANISH);
    let means = |state: &State| book_meant(room.path(), state, 2026).map(|one| one.file.clone());
    assert_eq!(means(&state), Some(opening.book.clone()));

    let at = crate::docs::resolve(room.path(), &opening.book).unwrap();
    std::fs::write(at, "# Diario 2026\n\nYa no.\n").unwrap();
    assert_eq!(means(&state), None);
}

#[test]
fn a_book_put_away_is_told_until_another_takes_its_year() {
    let room = tempfile::tempdir().unwrap();
    let mut state = State::default();
    let opening = opened_into(room.path(), &mut state, day("2026-11-15"), &SPANISH);
    let away = |state: &State, year| book_put_away(room.path(), state, year).map(|one| one.id);
    let id = state
        .docs
        .values()
        .find(|one| one.file == opening.book)
        .unwrap()
        .id;
    assert_eq!(away(&state, 2026), None);

    state.apply(&ev(8_000, "dev_here", Op::DocArchive { id }));
    assert_eq!(away(&state, 2026), Some(id));
    assert_eq!(away(&state, 2027), None);

    let other = crate::docs::create(room.path(), &here(), &super::book(2026, &ENGLISH)).unwrap();
    told_of_a_book(&mut state, u128::MAX >> 1, &other.id, "Diary 2026");
    assert_eq!(away(&state, 2026), None);
}

#[test]
fn the_book_meant_is_this_years_though_put_away_and_the_last_one_only_without_it() {
    let mut state = State::default();
    assert_eq!(meant(&state), None);
    told_of_a_book(&mut state, 1, "older", "Diario 2024");
    let last = told_of_a_book(&mut state, 2, "last", "Diario 2025");
    assert_eq!(meant(&state), Some("last"));

    let this = told_of_a_book(&mut state, 3, "this", "Diario 2026");
    told_of_a_book(&mut state, 4, "twin", "Diary 2026");
    assert_eq!(meant(&state), Some("this"));

    state.apply(&ev(8_000, "dev_here", Op::DocArchive { id: this }));
    assert_eq!(meant(&state), Some("twin"));
    state.apply(&ev(
        8_001,
        "dev_here",
        Op::DocArchive { id: DocId::from(4) },
    ));
    assert_eq!(meant(&state), Some("this"));
    for id in [DocId::from(1), last] {
        state.apply(&ev(8_002, "dev_here", Op::DocArchive { id }));
    }
    assert_eq!(meant(&state), Some("this"));
}

#[test]
fn a_book_is_on_its_way_only_while_the_year_s_text_is_missing_here() {
    let room = tempfile::tempdir().unwrap();
    let mut state = State::default();
    assert!(!book_on_its_way(room.path(), &state, 2026));
    let opening = opened_into(room.path(), &mut state, day("2026-11-15"), &SPANISH);
    assert!(!book_on_its_way(room.path(), &state, 2026));

    let at = crate::docs::resolve(room.path(), &opening.book).unwrap();
    std::fs::remove_file(at).unwrap();
    assert!(book_on_its_way(room.path(), &state, 2026));
    assert!(!book_on_its_way(room.path(), &state, 2027));

    let other = crate::docs::create(room.path(), &here(), &super::book(2026, &ENGLISH)).unwrap();
    told_of_a_book(&mut state, u128::MAX >> 1, &other.id, "Diary 2026");
    assert!(!book_on_its_way(room.path(), &state, 2026));
}

fn a_book(id: u128, year: i16, born_open: bool) -> Op {
    Op::DocAdd {
        id: DocId::from(id),
        d: DocAdd {
            file: format!("book-{id}"),
            order: "a0".into(),
            said: Some(Said::of(&book(year, &SPANISH))),
            born_open,
            ..DocAdd::default()
        },
    }
}

fn told(ops: &[(i64, Op)]) -> State {
    let mut state = State::default();
    for (at, op) in ops {
        state.apply(&ev(*at, "dev_here", op.clone()));
    }
    state
}

const OPENS: Op = Op::DiaryAgents { open: true };
const SHUTS: Op = Op::DiaryAgents { open: false };

#[test]
fn a_diary_is_open_unchosen_only_while_every_book_of_it_was_born_so() {
    for (books, open) in [
        (vec![], false),
        (vec![(1, true)], true),
        (vec![(1, true), (2, true)], true),
        (vec![(1, false)], false),
        (vec![(1, true), (2, false)], false),
        (vec![(1, false), (2, true)], false),
    ] {
        let ops: Vec<_> = books
            .iter()
            .map(|(id, born)| (*id as i64, a_book(*id, 2025 + *id as i16, *born)))
            .collect();
        assert_eq!(told(&ops).diary_open, open, "{books:?}");
    }
}

#[test]
fn a_book_begun_shut_counts_though_it_is_thrown_away_put_away_or_gone() {
    let id = DocId::from(1);
    for op in [
        Op::DocTrash { id, with: None },
        Op::DocArchive { id },
        Op::DocDelete { id },
    ] {
        let state = told(&[
            (1, a_book(1, 2026, false)),
            (2, op),
            (3, a_book(2, 2026, true)),
        ]);
        assert!(!state.diary_open);
        assert!(!born_open(&state));
    }
    let late = told(&[
        (1, Op::DocDelete { id }),
        (2, a_book(1, 2026, false)),
        (3, a_book(2, 2026, true)),
    ]);
    assert!(!late.diary_open);
}

#[test]
fn a_document_told_to_be_a_diary_later_was_not_born_open() {
    let plain = Op::DocAdd {
        id: DocId::from(2),
        d: DocAdd {
            file: "plain".into(),
            said: Some(Said::of("# Mio\n")),
            born_open: true,
            ..DocAdd::default()
        },
    };
    let says_so = Op::DocSaid {
        id: DocId::from(2),
        d: Said::of("---\ndiary: on\n---\n\n# Mio\n"),
    };
    let says_again = Op::DocSaid {
        id: DocId::from(1),
        d: Said::of(&book(2026, &SPANISH)),
    };
    let mut ops = vec![(1, a_book(1, 2026, true)), (2, plain), (3, says_again)];
    assert!(told(&ops).diary_open);

    ops.push((4, says_so));
    assert!(!told(&ops).diary_open);
}

#[test]
fn what_the_person_chose_rules_over_how_the_books_were_born() {
    let books = [(1, a_book(1, 2026, true)), (2, a_book(2, 2027, false))];
    let with = |more: &[(i64, Op)]| told(&[&books[..], more].concat()).diary_open;
    assert!(!with(&[]));
    assert!(with(&[(3, OPENS)]));
    assert!(with(&[(0, OPENS)]));
    assert!(!with(&[(3, OPENS), (4, SHUTS)]));
    assert!(!told(&[(0, SHUTS), (1, a_book(1, 2026, true))]).diary_open);
}

#[test]
fn a_new_year_s_book_inherits_a_door_nobody_chose_and_never_a_chosen_one() {
    let room = tempfile::tempdir().unwrap();
    let born = |state: &mut State, on: &str| {
        let opening = opened_into(room.path(), state, day(on), &SPANISH);
        opening
            .ops
            .iter()
            .any(|op| matches!(op, Op::DocAdd { d, .. } if d.born_open))
    };
    let mut state = State::default();
    assert_eq!(door(&state), crate::policy::Agents::Open);
    assert!(
        !state.diary_open,
        "with no diary there is nothing to tell an agent"
    );
    assert!(born(&mut state, "2026-11-15"));
    assert!(state.diary_open);
    assert!(
        !born(&mut state, "2026-12-01"),
        "a page says nothing of the door"
    );
    assert!(born(&mut state, "2027-01-01"));

    state.apply(&ev(i64::from(u32::MAX), "dev_here", SHUTS));
    assert!(!born(&mut state, "2028-01-01"));
    assert!(!state.diary_open);
}

#[test]
fn the_mark_is_written_only_when_it_says_something() {
    let said = |born| serde_json::to_string(&a_book(1, 2026, born)).unwrap();
    assert!(said(true).contains("\"born_open\":true"));
    assert!(!said(false).contains("born_open"));
}

#[test]
fn a_document_told_to_be_a_diary_where_it_is_already_gone_still_counts() {
    let id = DocId::from(2);
    let plain = Op::DocAdd {
        id,
        d: DocAdd {
            file: "plain".into(),
            said: Some(Said::of("# Mio\n")),
            ..DocAdd::default()
        },
    };
    let says_so = Op::DocSaid {
        id,
        d: Said::of("---\ndiary: on\n---\n\n# Mio\n"),
    };
    let gone = Op::DocDelete { id };
    let book = a_book(1, 2026, true);
    assert!(
        !told(&[
            (1, plain.clone()),
            (2, gone),
            (3, says_so.clone()),
            (4, book.clone())
        ])
        .diary_open
    );
    assert!(!told(&[(1, says_so), (2, plain), (3, book)]).diary_open);
}

#[test]
fn an_agent_no_longer_let_in_is_turned_away_again_over_an_older_copy() {
    use crate::policy::asks::{Answer, Asking, Reach, Step, let_in};
    let past = |n: i64| crate::policy::POLICY_FROM.as_second() * 1_000 + n;
    let agent = DeviceId("dev_agent".into());
    let id = ulid::Ulid::from(7);
    let answers = |yes| {
        Op::DocAsk(Asking {
            id,
            d: Step::Answer(Answer {
                yes,
                reach: Reach::Always,
            }),
        })
    };
    let mut copy = told(&[(1, a_book(1, 2026, true))]);
    let joins = Op::DeviceJoin {
        d: agent.clone(),
        k: Some(crate::event::DeviceKind::Agent),
        p: None,
    };
    copy.apply(&ev(past(1), "dev_agent", joins));
    let asks = Op::DocAsk(Asking {
        id,
        d: Step::Ask {
            doc: DocId::from(1),
        },
    });
    copy.apply(&ev(past(2), "dev_agent", asks));
    copy.apply(&ev(past(3), "dev_here", answers(true)));
    assert!(let_in(&copy, &agent, DocId::from(1)).is_some());
    let mut before = copy.clone();
    assert!(said_over_a_copy(&before, &copy).is_empty());
    before.apply(&ev(past(4), "dev_here", answers(false)));

    for (n, op) in said_over_a_copy(&before, &copy).into_iter().enumerate() {
        copy.apply(&ev(past(5 + n as i64), "dev_here", op));
    }

    assert!(let_in(&copy, &agent, DocId::from(1)).is_none());
}
