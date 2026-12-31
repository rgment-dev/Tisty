use proptest::prelude::*;

use super::*;
use crate::history::{Writer, back, empty, forget, keep_aside, pruned, versions};

const DOC: &str = "mac0-0001";
const OTHER: &str = "mac0-0002";
const PLUGIN: &str = "plugin";
const ANOTHER: &str = "another";
const UNO: &str = "# Acta\n\nuno\n";
const DOS: &str = "# Acta\n\ndos\n";
const TRES: &str = "# Acta\n\ntres\n";
const CUATRO: &str = "# Acta\n\ncuatro\n";
const A_DAY: i64 = 24 * 60;

fn at(minutes: i64) -> jiff::Timestamp {
    at_second(minutes * 60)
}

fn at_second(seconds: i64) -> jiff::Timestamp {
    jiff::Timestamp::from_second(1_800_000_000 + seconds).unwrap()
}

fn desk() -> (tempfile::TempDir, PathBuf) {
    let room = tempfile::tempdir().unwrap();
    let docs = room.path().join("docs");
    std::fs::create_dir_all(&docs).unwrap();
    (room, docs)
}

fn person(data: &Path, minutes: i64) -> Writer<'_> {
    Writer::at(data, None, at(minutes))
}

fn assistant(data: &Path, minutes: i64) -> Writer<'_> {
    Writer::at(data, Some("Claude Code".into()), at(minutes))
}

fn print(body: &str) -> String {
    crate::docs::print_of_text(body)
}

fn sorted(mut all: Vec<String>) -> Vec<String> {
    all.sort();
    all
}

fn the_persons(data: &Path, id: &str) -> Vec<String> {
    sorted(
        versions(data, id)
            .into_iter()
            .map(|one| one.print)
            .collect(),
    )
}

fn asked_for(data: &Path) -> Vec<String> {
    let held = all(data, DOC).unwrap().into_iter();
    sorted(
        held.filter(|one| !one.keeps.is_empty())
            .map(|one| one.print)
            .collect(),
    )
}

fn prints(bodies: &[&str]) -> Vec<String> {
    sorted(bodies.iter().map(|body| print(body)).collect())
}

fn three_saves(data: &Path, docs: &Path, id: &str) {
    crate::docs::create_named_by(docs, &person(data, 0), id, UNO).unwrap();
    crate::docs::write_by(docs, &person(data, 60), id, DOS).unwrap();
    crate::docs::write_by(docs, &person(data, 120), id, TRES).unwrap();
}

fn asking<'a>(by: &'a str, name: Option<&'a str>, minutes: i64) -> Asked<'a> {
    Asked {
        by,
        name,
        version: None,
        at: at(minutes),
        room: u64::MAX,
        blind: false,
    }
}

fn ask(data: &Path, docs: &Path, asked: &Asked<'_>) -> crate::Result<Kept> {
    keep(docs, data, DOC, asked)
}

fn ask_of(data: &Path, docs: &Path, version: &str, by: &str, name: Option<&str>, minutes: i64) {
    let print = print(version);
    let asked = Asked {
        version: Some(&print),
        ..asking(by, name, minutes)
    };
    assert_eq!(ask(data, docs, &asked).unwrap(), Kept::As(print.clone()));
}

fn keeps_of(data: &Path, body: &str) -> Vec<Keep> {
    let listed = all(data, DOC).unwrap().into_iter();
    let mut found = listed.filter(|one| one.print == print(body));
    found.next().map(|one| one.keeps).unwrap_or_default()
}

fn asked_folder(data: &Path, id: &str) -> PathBuf {
    data.join("history").join(id).join("asked")
}

fn keeps_file(data: &Path, id: &str) -> PathBuf {
    asked_folder(data, id).join("keeps.json")
}

#[test]
fn a_named_version_outlives_the_limit_and_an_unnamed_one_does_not() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    ask(data, &docs, &asking(PLUGIN, Some("signed"), 1)).unwrap();
    crate::docs::write(&docs, DOC, DOS).unwrap();
    ask(data, &docs, &asking(PLUGIN, None, 2)).unwrap();

    assert_eq!(pruned(data, 30, at(29 * A_DAY)), 0);
    assert_eq!(pruned(data, 30, at(400 * A_DAY)), 1);

    assert_eq!(asked_for(data), prints(&[UNO]));
    assert_eq!(keeps_of(data, UNO)[0].name.as_deref(), Some("signed"));
    assert_eq!(
        read(data, DOC, &print(UNO)).as_deref(),
        Some(UNO.as_bytes())
    );
    assert!(read(data, DOC, &print(DOS)).is_none());
}

#[test]
fn what_the_document_says_now_is_listed_once_kept_though_nothing_replaced_it() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    assert!(all(data, DOC).unwrap().is_empty());

    let kept = ask(data, &docs, &asking(PLUGIN, Some("first"), 1)).unwrap();

    assert_eq!(kept, Kept::As(print(UNO)));
    let listed = all(data, DOC).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!((listed[0].at, listed[0].bytes), (at(1), UNO.len() as u64));
    assert!(
        the_persons(data, DOC).is_empty(),
        "the person's list is as it was"
    );
}

#[test]
fn a_version_the_cut_kept_and_somebody_named_is_listed_once_and_stays_when_let_go() {
    let (room, docs) = desk();
    let data = room.path();
    three_saves(data, &docs, DOC);
    ask_of(data, &docs, UNO, PLUGIN, Some("signed"), 121);
    let listed = all(data, DOC).unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[1].keeps[0].name.as_deref(), Some("signed"));

    let_go(&docs, data, DOC, &print(UNO), PLUGIN).unwrap();

    assert_eq!(the_persons(data, DOC), prints(&[UNO, DOS]));
    assert!(asked_for(data).is_empty());
}

#[test]
fn a_step_back_somebody_named_stays_when_the_step_moves_on() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &assistant(data, 0), DOC, UNO).unwrap();
    crate::docs::rewrite(&docs, &assistant(data, 1), DOC, DOS, &print(UNO)).unwrap();
    ask_of(data, &docs, UNO, PLUGIN, Some("before"), 2);

    crate::docs::rewrite(&docs, &assistant(data, 3), DOC, TRES, &print(DOS)).unwrap();

    assert_eq!(back(data, DOC).map(|one| one.body).as_deref(), Some(DOS));
    assert_eq!(the_persons(data, DOC), prints(&[DOS]));
    assert_eq!(
        read(data, DOC, &print(UNO)).as_deref(),
        Some(UNO.as_bytes())
    );
}

#[test]
fn keeping_each_change_keeps_one_a_minute_at_most() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    keep_each(&docs, data, DOC, PLUGIN, true).unwrap();

    for turn in 1..=60 {
        let by = Writer::at(data, None, at_second(turn * 5));
        crate::docs::write_by(&docs, &by, DOC, &format!("# Acta\n\n{turn:05}\n")).unwrap();
    }

    let mut when: Vec<jiff::Timestamp> = all(data, DOC).unwrap().iter().map(|one| one.at).collect();
    when.sort();
    assert_eq!(when.len(), 5, "{when:?}");
    for pair in when.windows(2) {
        assert!(pair[1].duration_since(pair[0]) >= EACH_APART, "{when:?}");
    }

    keep_each(&docs, data, DOC, PLUGIN, false).unwrap();
    crate::docs::write_by(&docs, &person(data, 9), DOC, DOS).unwrap();
    assert_eq!(all(data, DOC).unwrap().len(), 5);
}

#[test]
fn past_the_count_the_oldest_go_and_neither_a_name_nor_the_latest_does() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    ask(data, &docs, &asking(PLUGIN, Some("signed"), 0)).unwrap();
    let body = |turn: usize| format!("# Acta\n\n{turn:05}\n");
    for turn in 0..EACH_AT_MOST {
        crate::docs::write(&docs, DOC, &body(turn)).unwrap();
        ask(data, &docs, &asking(PLUGIN, None, 30 + turn as i64)).unwrap();
    }

    crate::docs::write(&docs, DOC, DOS).unwrap();
    let set_back = ask(data, &docs, &asking(PLUGIN, None, 1)).unwrap();

    assert_eq!(set_back, Kept::As(print(DOS)));
    let left = asked_for(data);
    assert!(left.contains(&print(UNO)) && left.contains(&print(DOS)));
    assert_eq!(left.len(), EACH_AT_MOST + 1);
    assert!(!left.contains(&print(&body(0))) && left.contains(&print(&body(1))));
}

#[test]
fn past_the_weight_the_oldest_go_and_the_named_one_does_not() {
    let (room, docs) = desk();
    let data = room.path();
    let size = crate::docs::BODY_AT_MOST as usize;
    let body = |turn: usize| format!("{turn:05}\n{}\n", "a".repeat(size - 7));
    let fits = EACH_WEIGHS_AT_MOST as usize / size;
    crate::docs::write(&docs, DOC, &body(0)).unwrap();
    ask(data, &docs, &asking(PLUGIN, Some("signed"), 0)).unwrap();

    for turn in 1..=fits + 2 {
        crate::docs::write(&docs, DOC, &body(turn)).unwrap();
        ask(data, &docs, &asking(PLUGIN, None, turn as i64)).unwrap();
    }

    let left = asked_for(data);
    assert_eq!(left.len(), fits + 1);
    assert!(left.contains(&print(&body(0))), "it has a name");
    assert!(!left.contains(&print(&body(1))) && !left.contains(&print(&body(2))));
}

#[test]
fn nobody_lets_go_of_what_another_asked_for_even_once_that_one_is_gone() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    ask(data, &docs, &asking(PLUGIN, Some("mine"), 1)).unwrap();
    let_go(&docs, data, DOC, &print(UNO), ANOTHER).unwrap();
    ask(data, &docs, &asking(ANOTHER, Some("theirs"), 2)).unwrap();
    disowned(&docs, data, PLUGIN).unwrap();

    let_go(&docs, data, DOC, &print(UNO), ANOTHER).unwrap();

    assert_eq!(asked_for(data), prints(&[UNO]));
    assert_eq!(keeps_of(data, UNO)[0].name.as_deref(), Some("mine"));
}

#[test]
fn what_does_not_fit_the_room_is_full_and_nothing_is_written() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    let tight = Asked {
        room: UNO.len() as u64 - 1,
        ..asking(PLUGIN, None, 1)
    };
    assert_eq!(ask(data, &docs, &tight).unwrap(), Kept::Full);
    assert!(!asked_folder(data, DOC).exists());

    ask(data, &docs, &asking(PLUGIN, None, 1)).unwrap();
    assert_eq!(ask(data, &docs, &tight).unwrap(), Kept::As(print(UNO)));
    let naming = Asked {
        name: Some("signed"),
        ..tight
    };
    assert_eq!(
        ask(data, &docs, &naming).unwrap(),
        Kept::Full,
        "a name leaves the rotation"
    );
    ask(data, &docs, &asking(PLUGIN, Some("signed"), 2)).unwrap();
    assert_eq!(ask(data, &docs, &naming).unwrap(), Kept::As(print(UNO)));
}

#[test]
fn who_may_not_read_it_is_answered_the_same_whether_its_words_were_kept_or_not() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    let blind = |name, room| Asked {
        room,
        blind: true,
        ..asking(PLUGIN, name, 1)
    };
    let most = crate::docs::BODY_AT_MOST;
    let both =
        || [None, Some("mine")].map(|name| ask(data, &docs, &blind(name, most - 1)).unwrap());
    assert_eq!(both(), [Kept::Full, Kept::Full]);
    ask(data, &docs, &blind(Some("mine"), most)).unwrap();
    assert_eq!(both(), [Kept::Full, Kept::Full]);
}

#[test]
fn names_past_the_most_are_full_and_renaming_one_is_not() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    ask(data, &docs, &asking(PLUGIN, Some("real"), 1)).unwrap();
    let asked = asked_folder(data, DOC);
    let mut keeps = Keeps::read(&asked).unwrap();
    for turn in 1..NAMED_AT_MOST {
        keeps.asks(
            &print(&turn.to_string()),
            &asking(PLUGIN, Some("x"), 1),
            None,
        );
    }
    keeps.save(&asked).unwrap();
    crate::docs::write(&docs, DOC, DOS).unwrap();

    let more = ask(data, &docs, &asking(PLUGIN, Some("one more"), 2)).unwrap();

    assert_eq!(more, Kept::Full);
    ask_of(data, &docs, UNO, PLUGIN, Some("renamed"), 3);
    assert_eq!(keeps_of(data, UNO)[0].name.as_deref(), Some("renamed"));
    let other = ask(data, &docs, &asking(ANOTHER, Some("mine"), 4)).unwrap();
    assert_eq!(other, Kept::As(print(DOS)));
}

#[test]
fn keeps_nobody_can_read_lose_nothing_stop_no_save_and_go_once_emptied() {
    let (room, docs) = desk();
    let data = room.path();
    three_saves(data, &docs, DOC);
    ask_of(data, &docs, UNO, PLUGIN, None, 121);
    let garbage = b"{\"held\": not json";
    std::fs::write(keeps_file(data, DOC), garbage).unwrap();

    assert_eq!(
        pruned(data, 30, at(400 * A_DAY)),
        1,
        "the person's own goes as ever"
    );
    assert!(read(data, DOC, &print(UNO)).is_some());
    assert!(ask(data, &docs, &asking(PLUGIN, Some("x"), 200)).is_err());
    assert!(keep_each(&docs, data, DOC, PLUGIN, true).is_err());
    crate::docs::write_by(&docs, &person(data, 125), DOC, CUATRO).unwrap();
    assert_eq!(crate::docs::read(&docs, DOC).unwrap(), CUATRO);
    assert_eq!(std::fs::read(keeps_file(data, DOC)).unwrap(), garbage);

    empty(&docs, data, DOC).unwrap();

    assert!(!asked_folder(data, DOC).exists());
}

#[test]
fn emptying_counts_each_version_once_and_each_change_is_still_kept() {
    let (room, docs) = desk();
    let data = room.path();
    three_saves(data, &docs, DOC);
    keep_each(&docs, data, DOC, PLUGIN, true).unwrap();
    ask_of(data, &docs, UNO, PLUGIN, Some("signed"), 121);
    ask(data, &docs, &asking(PLUGIN, Some("now"), 122)).unwrap();

    assert_eq!(empty(&docs, data, DOC).unwrap(), 3);

    assert!(all(data, DOC).unwrap().is_empty());
    crate::docs::write_by(&docs, &person(data, 123), DOC, CUATRO).unwrap();
    assert_eq!(asked_for(data), prints(&[TRES]));

    forget(data, DOC);
    assert!(!data.join("history").join(DOC).exists());
}

#[test]
fn a_caller_that_is_gone_keeps_its_names_and_nothing_else() {
    let (room, docs) = desk();
    let data = room.path();
    for id in [DOC, OTHER, "mac0-0003"] {
        crate::docs::create_named_by(&docs, &person(data, 0), id, UNO).unwrap();
        keep_each(&docs, data, id, PLUGIN, true).unwrap();
    }
    ask(data, &docs, &asking(PLUGIN, Some("signed"), 1)).unwrap();
    crate::docs::write(&docs, DOC, DOS).unwrap();
    ask(data, &docs, &asking(PLUGIN, None, 2)).unwrap();
    std::fs::write(keeps_file(data, OTHER), "torn").unwrap();

    assert!(
        disowned(&docs, data, PLUGIN).is_err(),
        "one could not be settled"
    );

    assert_eq!(asked_for(data), prints(&[UNO]));
    for id in [DOC, "mac0-0003"] {
        let keeps = Keeps::read(&asked_folder(data, id)).unwrap();
        assert!(keeps.each.is_empty(), "{id}");
    }
}

#[test]
fn what_one_keeps_is_told_of_every_document() {
    let (room, docs) = desk();
    let data = room.path();
    for id in [DOC, OTHER] {
        crate::docs::create_named_by(&docs, &person(data, 0), id, UNO).unwrap();
        keep(&docs, data, id, &asking(PLUGIN, Some("signed"), 1)).unwrap();
    }
    ask(data, &docs, &asking(ANOTHER, None, 2)).unwrap();

    let mut told = kept_for(data, PLUGIN);
    told.sort_by(|a, b| a.id.cmp(&b.id));

    assert_eq!(
        told.iter().map(|one| one.id.as_str()).collect::<Vec<_>>(),
        [DOC, OTHER]
    );
    assert!(
        told.iter()
            .all(|one| one.bytes == UNO.len() as u64 && one.keep.by == PLUGIN)
    );
    assert_eq!(kept_for(data, ANOTHER).len(), 1);
}

#[test]
fn each_change_asked_for_on_another_computer_is_not_kept_here() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    std::fs::create_dir_all(asked_folder(data, DOC)).unwrap();
    let elsewhere = format!(r#"{{"each":{{"{PLUGIN}":"another computer"}}}}"#);
    std::fs::write(keeps_file(data, DOC), elsewhere).unwrap();

    crate::docs::write_by(&docs, &person(data, 2), DOC, DOS).unwrap();
    assert!(asked_for(data).is_empty());

    keep_each(&docs, data, DOC, PLUGIN, true).unwrap();
    crate::docs::write_by(&docs, &person(data, 4), DOC, TRES).unwrap();
    assert_eq!(asked_for(data), prints(&[DOS]));
}

#[test]
fn a_body_left_with_nobody_asking_for_it_goes_at_the_next_walk() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    ask(data, &docs, &asking(PLUGIN, Some("signed"), 1)).unwrap();
    let left = asked_folder(data, DOC).join(format!("{}.md", print(DOS)));
    std::fs::write(&left, DOS).unwrap();
    assert_eq!(all(data, DOC).unwrap().len(), 1);

    assert_eq!(pruned(data, 30, at(2)), 1);

    assert!(!left.exists());
    assert_eq!(asked_for(data), prints(&[UNO]));
}

#[test]
fn nothing_is_asked_of_a_print_not_kept_nor_of_a_name_outside_the_store() {
    let (room, docs) = desk();
    let data = room.path();
    three_saves(data, &docs, DOC);
    for version in [print(CUATRO), "../state".to_string()] {
        let asked = Asked {
            version: Some(&version),
            ..asking(PLUGIN, Some("x"), 121)
        };
        assert_eq!(ask(data, &docs, &asked).unwrap(), Kept::NotHere);
    }
    for id in ["../escaped", "..\\escaped", "/etc/passwd", "CON"] {
        assert!(keep(&docs, data, id, &asking(PLUGIN, None, 1)).is_err());
        assert!(keep_each(&docs, data, id, PLUGIN, true).is_err());
        assert!(let_go(&docs, data, id, &print(UNO), PLUGIN).is_err());
        assert!(
            all(data, id).is_err() && read(data, id, &print(UNO)).is_none(),
            "{id}"
        );
    }
    assert!(!asked_folder(data, DOC).exists());
}

#[derive(Debug, Clone)]
enum Turn {
    Saves(usize, bool),
    Rewrites(usize),
    Aside(usize),
    Asks(usize, bool, Option<usize>),
    Each(usize, bool),
    LetsGo(usize, usize),
    Gone(usize),
    Prunes,
}

fn turn() -> impl Strategy<Value = Turn> {
    prop_oneof![
        4 => (0..5usize, any::<bool>()).prop_map(|(body, person)| Turn::Saves(body, person)),
        3 => (0..5usize).prop_map(Turn::Rewrites),
        1 => (0..5usize).prop_map(Turn::Aside),
        4 => (0..2usize, any::<bool>(), proptest::option::of(0..5usize))
            .prop_map(|(by, name, version)| Turn::Asks(by, name, version)),
        1 => (0..2usize, any::<bool>()).prop_map(|(by, on)| Turn::Each(by, on)),
        2 => (0..2usize, 0..5usize).prop_map(|(by, body)| Turn::LetsGo(by, body)),
        1 => (0..2usize).prop_map(Turn::Gone),
        1 => Just(Turn::Prunes),
    ]
}

const BODIES: [&str; 5] = [UNO, DOS, TRES, CUATRO, "# Acta\n\ncinco\n"];
const CALLERS: [&str; 2] = [PLUGIN, ANOTHER];

fn the_persons_turn(data: &Path, docs: &Path, turn: &Turn, minutes: i64) {
    match turn {
        Turn::Saves(body, theirs) => {
            let by = match theirs {
                true => person(data, minutes),
                false => assistant(data, minutes),
            };
            crate::docs::write_by(docs, &by, DOC, BODIES[*body]).unwrap();
        }
        Turn::Rewrites(body) => {
            let now = print(&crate::docs::read(docs, DOC).unwrap());
            let by = assistant(data, minutes);
            crate::docs::rewrite(docs, &by, DOC, BODIES[*body], &now).unwrap();
        }
        Turn::Aside(body) => keep_aside(data, DOC, BODIES[*body].as_bytes()).unwrap(),
        Turn::Prunes => {
            pruned(data, 5, at(minutes));
        }
        _ => {}
    }
}

fn a_callers_turn(data: &Path, docs: &Path, turn: &Turn, minutes: i64) {
    match turn {
        Turn::Asks(by, name, version) => {
            let version = version.map(|body| print(BODIES[body]));
            let asked = Asked {
                version: version.as_deref(),
                ..asking(CALLERS[*by], name.then_some("named"), minutes)
            };
            ask(data, docs, &asked).unwrap();
        }
        Turn::Each(by, on) => keep_each(docs, data, DOC, CALLERS[*by], *on).unwrap(),
        Turn::LetsGo(by, body) => {
            let_go(docs, data, DOC, &print(BODIES[*body]), CALLERS[*by]).unwrap();
        }
        Turn::Gone(by) => disowned(docs, data, CALLERS[*by]).unwrap(),
        _ => {}
    }
}

fn the_persons_history(data: &Path) -> (Vec<(String, bool)>, Option<String>) {
    let mut all: Vec<_> = versions(data, DOC)
        .into_iter()
        .map(|one| (one.print, one.spare))
        .collect();
    all.sort();
    (all, back(data, DOC).map(|one| one.body))
}

fn named_now(data: &Path) -> BTreeSet<(String, String)> {
    let mut named = BTreeSet::new();
    for one in all(data, DOC).unwrap() {
        assert!(read(data, DOC, &one.print).is_some(), "listed and not here");
        for keep in one.keeps.into_iter().filter(|keep| keep.name.is_some()) {
            named.insert((one.print.clone(), keep.by));
        }
    }
    named
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn no_caller_moves_the_persons_history_nor_loses_a_name_it_did_not_let_go(
        turns in proptest::collection::vec((turn(), 1..4_000i64), 1..24),
    ) {
        let (with_room, with_docs) = desk();
        let (plain_room, plain_docs) = desk();
        let (with, plain) = (with_room.path(), plain_room.path());
        for (data, docs) in [(with, &with_docs), (plain, &plain_docs)] {
            crate::docs::create_named_by(docs, &person(data, 0), DOC, UNO).unwrap();
        }
        let mut minutes = 0;
        for (turn, later) in &turns {
            minutes += later;
            let before = named_now(with);
            the_persons_turn(with, &with_docs, turn, minutes);
            the_persons_turn(plain, &plain_docs, turn, minutes);
            a_callers_turn(with, &with_docs, turn, minutes);

            prop_assert_eq!(the_persons_history(with), the_persons_history(plain));
            let after = named_now(with);
            for (print, by) in before.difference(&after) {
                let let_go = matches!(turn, Turn::LetsGo(who, body)
                    if CALLERS[*who] == by && self::print(BODIES[*body]) == *print);
                prop_assert!(let_go, "{:?} took a name from {}", turn, by);
            }
        }
    }
}

fn read_only(at: &Path, on: bool) {
    let mut may = std::fs::metadata(at).unwrap().permissions();
    may.set_readonly(on);
    std::fs::set_permissions(at, may).unwrap();
}

#[test]
fn a_list_that_cannot_be_saved_loses_no_body_and_leaves_none_behind() {
    use tisty_platform::{Current, Facts};
    if !Current::LOCKS_OPEN_FILES {
        return;
    }
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    keep_each(&docs, data, DOC, PLUGIN, true).unwrap();
    ask(data, &docs, &asking(PLUGIN, Some("signed"), 1)).unwrap();
    crate::docs::write(&docs, DOC, DOS).unwrap();
    ask(data, &docs, &asking(PLUGIN, None, 2)).unwrap();
    let bodies = || listed(&asked_folder(data, DOC), &Told::default()).len();
    read_only(&keeps_file(data, DOC), true);

    assert!(let_go(&docs, data, DOC, &print(UNO), PLUGIN).is_err());
    assert_eq!(pruned(data, 30, at(400 * A_DAY)), 0);
    crate::docs::write(&docs, DOC, TRES).unwrap();
    assert!(ask(data, &docs, &asking(PLUGIN, None, 3)).is_err());
    assert_eq!(asked_for(data), prints(&[UNO, DOS]));
    assert_eq!(bodies(), 2);

    read_only(&keeps_file(data, DOC), false);
    assert_eq!(pruned(data, 30, at(400 * A_DAY)), 1);
    assert_eq!(asked_for(data), prints(&[UNO]));
}

#[test]
fn an_ask_past_the_limit_goes_from_the_list_though_its_body_already_went() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    ask(data, &docs, &asking(PLUGIN, None, 1)).unwrap();
    std::fs::remove_file(leaf(&asked_folder(data, DOC), &print(UNO)).unwrap()).unwrap();

    pruned(data, 30, at(400 * A_DAY));

    assert_eq!(
        Keeps::read(&asked_folder(data, DOC)).unwrap(),
        Keeps::default()
    );
}

#[test]
fn the_person_empties_their_own_whatever_stands_in_place_of_what_was_asked_for() {
    let (room, docs) = desk();
    let data = room.path();
    three_saves(data, &docs, DOC);
    std::fs::write(asked_folder(data, DOC), "a file").unwrap();

    let _ = empty(&docs, data, DOC);

    assert!(the_persons(data, DOC).is_empty());
}

#[test]
fn a_name_keeps_its_day_when_the_same_words_come_back() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    keep_each(&docs, data, DOC, PLUGIN, true).unwrap();
    ask(data, &docs, &asking(PLUGIN, Some("signed"), 1)).unwrap();

    crate::docs::write_by(&docs, &person(data, 5), DOC, DOS).unwrap();
    ask_of(data, &docs, UNO, PLUGIN, None, 6);

    assert_eq!(keeps_of(data, UNO)[0].at, at(1));
    assert_eq!(keeps_of(data, UNO)[0].name.as_deref(), Some("signed"));
}

#[test]
fn a_walk_takes_out_nothing_where_the_list_is_missing() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    ask(data, &docs, &asking(PLUGIN, Some("signed"), 1)).unwrap();
    std::fs::remove_file(keeps_file(data, DOC)).unwrap();

    assert_eq!(pruned(data, 30, at(400 * A_DAY)), 0);

    assert_eq!(
        read(data, DOC, &print(UNO)).as_deref(),
        Some(UNO.as_bytes())
    );
}

#[test]
fn an_ask_that_fails_leaves_the_body_another_still_asks_for() {
    use tisty_platform::{Current, Facts};
    if !Current::LOCKS_OPEN_FILES {
        return;
    }
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    ask(data, &docs, &asking(ANOTHER, Some("theirs"), 1)).unwrap();
    let body = leaf(&asked_folder(data, DOC), &print(UNO)).unwrap();
    std::fs::remove_file(&body).unwrap();
    read_only(&keeps_file(data, DOC), true);

    assert!(ask(data, &docs, &asking(PLUGIN, None, 2)).is_err());

    assert!(
        body.is_file(),
        "it went back to its place and stays for the other"
    );
    read_only(&keeps_file(data, DOC), false);
}

#[test]
fn stopping_each_change_spares_the_documents_still_named_and_what_was_kept() {
    let (room, docs) = desk();
    let data = room.path();
    for id in [DOC, OTHER] {
        crate::docs::create_named_by(&docs, &person(data, 0), id, UNO).unwrap();
        keep_each(&docs, data, id, PLUGIN, true).unwrap();
        keep_each(&docs, data, id, ANOTHER, true).unwrap();
    }
    ask(data, &docs, &asking(PLUGIN, Some("signed"), 1)).unwrap();
    crate::docs::write(&docs, DOC, DOS).unwrap();
    ask(data, &docs, &asking(PLUGIN, None, 2)).unwrap();

    stopped(&docs, data, PLUGIN, |id| id == OTHER).unwrap();

    assert_eq!(asked_for(data), prints(&[UNO, DOS]));
    assert_eq!(kept_for(data, PLUGIN).len(), 2);
    let asking = |id| {
        let keeps = Keeps::read(&asked_folder(data, id)).unwrap();
        keeps.each.into_keys().collect::<Vec<_>>()
    };
    assert_eq!(asking(DOC), [ANOTHER]);
    assert_eq!(asking(OTHER), [ANOTHER, PLUGIN]);
}

#[test]
fn what_cannot_be_settled_is_told_and_the_rest_still_stops() {
    let (room, docs) = desk();
    let data = room.path();
    for id in [DOC, OTHER] {
        crate::docs::create_named_by(&docs, &person(data, 0), id, UNO).unwrap();
        keep_each(&docs, data, id, PLUGIN, true).unwrap();
    }
    std::fs::write(keeps_file(data, OTHER), "torn").unwrap();

    assert!(stopped(&docs, data, PLUGIN, |_| false).is_err());

    let keeps = Keeps::read(&asked_folder(data, DOC)).unwrap();
    assert!(keeps.each.is_empty());
}

fn files_under(at: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for one in std::fs::read_dir(at).unwrap().flatten() {
        match one.path().is_dir() {
            true => all.extend(files_under(&one.path())),
            false => all.push(one.path()),
        }
    }
    all.sort();
    all
}

#[test]
fn letting_go_of_one_that_asked_for_nothing_leaves_no_file_behind() {
    let (room, docs) = desk();
    let data = room.path();
    let nothing = files_under(data);
    disowned(&docs, data, PLUGIN).unwrap();
    stopped(&docs, data, PLUGIN, |_| false).unwrap();
    assert_eq!(files_under(data), nothing);

    let asked = data.join(FOLDER).join(DOC).join(ASKED);
    let mut keeps = Keeps::default();
    keeps.each.insert(ANOTHER.into(), here());
    keeps.save(&asked).unwrap();
    let of_another = files_under(data);
    disowned(&docs, data, PLUGIN).unwrap();
    stopped(&docs, data, PLUGIN, |_| false).unwrap();
    assert_eq!(files_under(data), of_another);
    assert_eq!(asked_each(data, ANOTHER), [DOC]);
}

fn asked_by_two(data: &Path, docs: &Path) {
    for id in [DOC, OTHER] {
        crate::docs::create_named_by(docs, &person(data, 0), id, UNO).unwrap();
        keep_each(docs, data, id, PLUGIN, true).unwrap();
        keep(docs, data, id, &asking(PLUGIN, Some("signed"), 1)).unwrap();
        crate::docs::write(docs, id, DOS).unwrap();
        keep(docs, data, id, &asking(PLUGIN, None, 2)).unwrap();
        keep(docs, data, id, &asking(ANOTHER, None, 3)).unwrap();
    }
}

fn body_at(data: &Path, id: &str, body: &str) -> PathBuf {
    asked_folder(data, id).join(format!("{}.md", print(body)))
}

fn left_of(data: &Path, id: &str, by: &str) -> Vec<String> {
    let all = kept_for(data, by).into_iter();
    sorted(
        all.filter(|one| one.id == id)
            .map(|one| one.print)
            .collect(),
    )
}

fn let_go_of_plugin(data: &Path, id: &str) {
    assert!(left_of(data, id, PLUGIN).is_empty(), "{id}");
    assert_eq!(left_of(data, id, ANOTHER), prints(&[DOS]), "{id}");
    assert!(!body_at(data, id, UNO).exists(), "{id}");
    assert!(body_at(data, id, DOS).is_file(), "{id}");
}

fn still_heard(data: &Path, docs: &Path, id: &str) {
    let keeps = Keeps::read(&asked_folder(data, id)).unwrap();
    assert!(keeps.each.contains_key(PLUGIN), "{id}");
    for turn in 1..=60 {
        let by = Writer::at(data, None, at_second(3600 + turn * 5));
        crate::docs::write_by(docs, &by, id, &format!("# Acta\n\n{turn:05}\n")).unwrap();
    }
    assert!(!left_of(data, id, PLUGIN).is_empty(), "{id}");
}

#[test]
fn dropping_one_document_takes_named_and_unnamed_and_leaves_the_rest() {
    let (room, docs) = desk();
    let data = room.path();
    asked_by_two(data, &docs);
    let theirs = the_persons(data, DOC);

    dropped(&docs, data, PLUGIN, Some(DOC)).unwrap();

    let_go_of_plugin(data, DOC);
    assert_eq!(left_of(data, OTHER, PLUGIN), prints(&[UNO, DOS]));
    assert!(body_at(data, OTHER, UNO).is_file());
    assert_eq!(the_persons(data, DOC), theirs);
    still_heard(data, &docs, DOC);
}

#[test]
fn dropping_all_takes_every_document_and_neither_another_nor_the_persons() {
    let (room, docs) = desk();
    let data = room.path();
    asked_by_two(data, &docs);
    let theirs = [the_persons(data, DOC), the_persons(data, OTHER)];

    dropped(&docs, data, PLUGIN, None).unwrap();

    assert!(kept_for(data, PLUGIN).is_empty());
    assert_eq!(weighs(data, PLUGIN), 0);
    for (id, theirs) in [DOC, OTHER].into_iter().zip(theirs) {
        let_go_of_plugin(data, id);
        assert_eq!(the_persons(data, id), theirs);
        still_heard(data, &docs, id);
    }
}

#[test]
fn dropping_keeps_the_persons_own_version_of_the_words_it_had_named() {
    let (room, docs) = desk();
    let data = room.path();
    three_saves(data, &docs, DOC);
    let theirs = the_persons(data, DOC);
    assert!(theirs.contains(&print(UNO)));
    ask_of(data, &docs, UNO, PLUGIN, Some("signed"), 180);

    dropped(&docs, data, PLUGIN, None).unwrap();

    assert!(kept_for(data, PLUGIN).is_empty());
    assert_eq!(the_persons(data, DOC), theirs);
    assert_eq!(read(data, DOC, &print(UNO)).unwrap(), UNO.as_bytes());
}

#[test]
fn taking_the_name_off_takes_every_name_and_the_body_nobody_else_asks_for() {
    let (room, docs) = desk();
    let data = room.path();
    three_saves(data, &docs, DOC);
    let theirs = the_persons(data, DOC);
    for (body, by) in [(CUATRO, PLUGIN), (CUATRO, ANOTHER)] {
        crate::docs::write(&docs, DOC, body).unwrap();
        ask(data, &docs, &asking(by, Some("signed"), 180)).unwrap();
    }
    ask_of(data, &docs, UNO, PLUGIN, Some("first"), 181);
    let other = "# Acta\n\ncinco\n";
    crate::docs::write(&docs, DOC, other).unwrap();
    ask(data, &docs, &asking(PLUGIN, Some("stays"), 182)).unwrap();

    unnamed(&docs, data, DOC, &print(CUATRO)).unwrap();

    assert!(keeps_of(data, CUATRO).is_empty());
    assert!(!body_at(data, DOC, CUATRO).exists());
    assert_eq!(keeps_of(data, UNO).len(), 1);
    assert_eq!(keeps_of(data, other).len(), 1);

    unnamed(&docs, data, DOC, &print(UNO)).unwrap();

    assert!(keeps_of(data, UNO).is_empty());
    assert_eq!(the_persons(data, DOC), theirs);
    assert_eq!(read(data, DOC, &print(UNO)).unwrap(), UNO.as_bytes());
    assert_eq!(keeps_of(data, other).len(), 1);
}

#[test]
fn taking_the_name_off_leaves_who_asked_without_one() {
    let (room, docs) = desk();
    let data = room.path();
    crate::docs::create_named_by(&docs, &person(data, 0), DOC, UNO).unwrap();
    ask(data, &docs, &asking(PLUGIN, Some("signed"), 1)).unwrap();
    ask(data, &docs, &asking(ANOTHER, None, 2)).unwrap();

    unnamed(&docs, data, DOC, &print(UNO)).unwrap();

    let left = keeps_of(data, UNO);
    assert_eq!(left.len(), 1);
    assert_eq!((left[0].by.as_str(), &left[0].name), (ANOTHER, &None));
    assert!(body_at(data, DOC, UNO).is_file());
}

#[test]
fn an_old_version_somebody_names_keeps_its_place_once_the_cut_lets_it_go() {
    let (room, docs) = desk();
    let data = room.path();
    three_saves(data, &docs, DOC);
    let place = |body: &str| {
        let mut listed = all(data, DOC).unwrap().into_iter();
        listed
            .find(|one| one.print == print(body))
            .map(|one| one.at)
    };
    let was = place(UNO).unwrap();
    ask_of(data, &docs, UNO, PLUGIN, Some("first"), 500);
    pruned(data, 30, at(400 * A_DAY));
    assert!(!the_persons(data, DOC).contains(&print(UNO)));
    assert_eq!(place(UNO), Some(was));

    ask_of(data, &docs, UNO, ANOTHER, Some("theirs"), 900);
    let_go(&docs, data, DOC, &print(UNO), PLUGIN).unwrap();
    assert_eq!(place(UNO), Some(was));
}

#[test]
fn dropping_one_document_does_not_wait_for_a_broken_list_of_another() {
    let (room, docs) = desk();
    let data = room.path();
    asked_by_two(data, &docs);
    std::fs::write(keeps_file(data, OTHER), "broken").unwrap();

    dropped(&docs, data, PLUGIN, Some(DOC)).unwrap();

    let_go_of_plugin(data, DOC);
    assert!(dropped(&docs, data, PLUGIN, None).is_err());
}
