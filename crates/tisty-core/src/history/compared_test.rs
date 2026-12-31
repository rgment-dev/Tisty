use std::path::{Path, PathBuf};

use proptest::prelude::*;

use super::{Compared, LINES_AT_MOST, LeftOut, Lines, Side, by_lines, compared};
use crate::history::Writer;

const DOC: &str = "mac0-0001";
const UNO: &str = "# Acta\n\nuno\n";
const DOS: &str = "# Acta\n\ndos\n";
const TRES: &str = "# Acta\n\ntres\n";

fn person(data: &Path, minutes: i64) -> Writer<'_> {
    let at = jiff::Timestamp::from_second(1_800_000_000 + minutes * 60).unwrap();
    Writer::at(data, None, at)
}

fn print(body: &str) -> String {
    crate::docs::print_of_text(body)
}

fn desk(bodies: &[&str]) -> (tempfile::TempDir, PathBuf) {
    let room = tempfile::tempdir().unwrap();
    let docs = room.path().join("docs");
    std::fs::create_dir_all(&docs).unwrap();
    for (turn, body) in bodies.iter().enumerate() {
        let by = person(room.path(), 40 * turn as i64);
        match turn {
            0 => {
                crate::docs::create_named_by(&docs, &by, DOC, body).unwrap();
            }
            _ => {
                crate::docs::write_by(&docs, &by, DOC, body).unwrap();
            }
        }
    }
    (room, docs)
}

fn told(data: &Path, was: &str, now: Option<&str>) -> tisty_markdown::Compared {
    match compared(data, DOC, &print(was), now.map(print).as_deref()).unwrap() {
        Compared::Told(said) => said,
        other => panic!("a short document is told, and this said {other:?}"),
    }
}

#[test]
fn a_version_is_compared_with_what_the_document_says_today() {
    let (room, _) = desk(&[UNO, DOS, TRES]);

    let said = told(room.path(), UNO, None);

    assert_eq!((said.gone, said.came), (1, 1));
    assert!(
        said.html.contains("data-change=\"gone\">uno</p>"),
        "{}",
        said.html
    );
    assert!(
        said.html.contains("data-change=\"came\">tres</p>"),
        "{}",
        said.html
    );
}

#[test]
fn two_versions_are_compared_with_each_other() {
    let (room, _) = desk(&[UNO, DOS, TRES]);

    let said = told(room.path(), UNO, Some(DOS));

    assert!(
        said.html.contains("data-change=\"gone\">uno</p>"),
        "{}",
        said.html
    );
    assert!(
        said.html.contains("data-change=\"came\">dos</p>"),
        "{}",
        said.html
    );
    assert!(!said.html.contains("tres"), "{}", said.html);
}

#[test]
fn a_version_compared_with_itself_shows_the_page_unmarked() {
    let (room, _) = desk(&[UNO, DOS, TRES]);

    let said = told(room.path(), DOS, Some(DOS));

    assert_eq!((said.gone, said.came), (0, 0));
    assert!(!said.html.contains("data-change"), "{}", said.html);
}

#[test]
fn a_version_this_machine_does_not_keep_is_said_not_kept() {
    let (room, _) = desk(&[UNO, DOS, TRES]);
    let data = room.path();
    let elsewhere = print("# Acta\n\ncuatro\n");

    assert_eq!(
        compared(data, DOC, &elsewhere, None).unwrap(),
        Compared::NotKept
    );
    assert_eq!(
        compared(data, DOC, &print(UNO), Some(&elsewhere)).unwrap(),
        Compared::NotKept
    );
    assert_eq!(
        compared(data, DOC, "../state", None).unwrap(),
        Compared::NotKept
    );
}

#[test]
fn two_versions_too_long_to_tell_apart_say_so() {
    let long = |said: &str| {
        (0..4_100)
            .map(|at| format!("{said} {at}.\n\n"))
            .collect::<String>()
    };
    let (before, after) = (long("antes"), long("ahora"));
    let (room, _) = desk(&[&before, &after]);

    assert_eq!(
        compared(room.path(), DOC, &print(&before), None).unwrap(),
        Compared::TooLong
    );
}

#[test]
fn a_document_that_is_gone_is_an_error_and_not_a_comparison() {
    let (room, docs) = desk(&[UNO, DOS, TRES]);
    std::fs::remove_file(crate::docs::resolve(&docs, DOC).unwrap()).unwrap();

    assert!(compared(room.path(), DOC, &print(UNO), None).is_err());
}

#[test]
fn a_name_that_is_no_document_s_is_an_error_before_any_version_is_read() {
    let (room, _) = desk(&[UNO, DOS, TRES]);

    assert!(compared(room.path(), "../docs/mac0-0001", &print(UNO), None).is_err());
}

fn numbered(count: usize, said: &str) -> String {
    (0..count).map(|at| format!("{said} {at}\n")).collect()
}

fn side(told: &Lines, leaving_out: Side) -> Vec<&str> {
    told.lines
        .iter()
        .filter(|line| line.side != leaving_out)
        .map(|line| line.text.as_str())
        .collect()
}

#[test]
fn a_small_change_in_a_long_body_is_told_whole() {
    let was = numbered(5_000, "line");
    let now = was.replace("line 2500\n", "changed\n");

    let told = by_lines(was.as_bytes(), now.as_bytes());

    assert!(!told.cut && !told.untold);
    assert_eq!((told.gone, told.came), (1, 1));
    assert_eq!(told.lines.len(), 5_001);
    assert_eq!(side(&told, Side::Came), was.lines().collect::<Vec<_>>());
    assert_eq!(side(&told, Side::Gone), now.lines().collect::<Vec<_>>());
}

#[test]
fn a_change_longer_than_the_lines_told_says_it_was_cut() {
    let whole = by_lines(b"", numbered(LINES_AT_MOST, "came").as_bytes());
    let over = by_lines(b"", numbered(LINES_AT_MOST + 1, "came").as_bytes());
    let taken = by_lines(numbered(LINES_AT_MOST + 1, "gone").as_bytes(), b"");

    assert!(!whole.cut);
    assert_eq!(whole.came, LINES_AT_MOST);
    assert!(over.cut && taken.cut);
    assert_eq!((over.came, taken.gone), (LINES_AT_MOST, LINES_AT_MOST));
}

#[test]
fn bytes_that_differ_where_no_line_shows_it_are_said_untold() {
    let pairs: [(&[u8], &[u8]); 2] = [
        (b"uno\r\ndos\r\n", b"uno\ndos\n"),
        (b"uno\xff\n", b"uno\xfe\n"),
    ];
    for (was, now) in pairs {
        let told = by_lines(was, now);
        assert!(told.untold, "{was:?}");
        assert_eq!((told.gone, told.came), (0, 0));
        assert!(told.lines.iter().all(|line| line.side == Side::Same));
    }

    assert!(!by_lines(UNO.as_bytes(), UNO.as_bytes()).untold);

    let beside = by_lines(b"uno\r\ndos\r\n", b"uno\ntres\n");
    assert!(
        beside.untold,
        "one line changed and the endings of the rest did too"
    );
    assert_eq!((beside.gone, beside.came), (1, 1));
    assert!(
        by_lines(b"uno\r\n", b"dos\n").untold,
        "on the line that changed itself"
    );
    assert!(!by_lines(b"uno\n", b"uno\ndos\n").untold);
}

proptest! {
    #[test]
    fn the_lines_told_rebuild_both_sides_and_what_went_comes_before_what_came(
        a in proptest::collection::vec("[abc]{0,2}", 0..14),
        b in proptest::collection::vec("[abc]{0,2}", 0..14),
    ) {
        let body = |lines: &[String]| lines.iter().map(|line| format!("{line}\n")).collect::<String>();

        let told = by_lines(body(&a).as_bytes(), body(&b).as_bytes());

        prop_assert!(!told.cut);
        prop_assert_eq!(side(&told, Side::Came), a.iter().map(String::as_str).collect::<Vec<_>>());
        prop_assert_eq!(side(&told, Side::Gone), b.iter().map(String::as_str).collect::<Vec<_>>());
        let many = |side| told.lines.iter().filter(|line| line.side == side).count();
        prop_assert_eq!((told.gone, told.came), (many(Side::Gone), many(Side::Came)));
        prop_assert!(!told
            .lines
            .windows(2)
            .any(|two| two[0].side == Side::Came && two[1].side == Side::Gone));
    }
}

#[test]
fn what_is_left_out_of_a_long_change_says_where_and_how_much_of_each_side() {
    let ends = |said: &str, count| format!("head\n{}tail\n", numbered(count, said));
    let told = by_lines(
        ends("gone", 5_000).as_bytes(),
        ends("came", 3_000).as_bytes(),
    );

    let left = LeftOut {
        after: 1 + 2 * LINES_AT_MOST,
        gone: 5_000 - LINES_AT_MOST,
        came: 3_000 - LINES_AT_MOST,
    };
    assert_eq!(told.left_out, Some(left));
    assert_eq!(told.lines.len(), left.after + 1);
    assert_eq!(by_lines(UNO.as_bytes(), DOS.as_bytes()).left_out, None);
}

#[test]
fn a_version_only_a_name_keeps_is_compared() {
    let (room, docs) = desk(&[UNO, TRES]);
    let data = room.path();
    crate::docs::write(&docs, DOC, DOS).unwrap();
    let ask = crate::history::named::Asked {
        by: "plugin",
        name: Some("signed"),
        version: None,
        at: jiff::Timestamp::from_second(1_800_000_000).unwrap(),
        room: u64::MAX,
        blind: false,
    };
    crate::history::named::keep(&docs, data, DOC, &ask).unwrap();
    crate::docs::write(&docs, DOC, TRES).unwrap();
    assert!(crate::history::read(data, DOC, &print(DOS)).is_none());

    let today = told(data, DOS, None);
    let before = told(data, UNO, Some(DOS));

    assert_eq!((today.gone, today.came), (1, 1));
    assert_eq!((before.gone, before.came), (1, 1));
}
