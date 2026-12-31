use serde_json::json;

use super::*;

fn row(on: On, output: Answer) -> Row {
    Row {
        on,
        output,
        errors: Answer::Nothing,
        code: Some(0),
        repeat: None,
        stops: false,
    }
}

fn text(text: &str) -> Answer {
    Answer::Text {
        text: text.to_string(),
        silent: "no \"reason\"".to_string(),
        trim: false,
    }
}

fn asked<'a>(cache: &'a Path, fields: Value) -> Asked<'a> {
    Asked {
        line: "caller:s.sh",
        fields,
        var: &|name| name == "SET",
        cache,
    }
}

fn out(reply: Option<Reply>) -> String {
    String::from_utf8(reply.unwrap().output).unwrap()
}

#[test]
fn a_named_code_goes_before_any_other_and_an_end_with_no_row_is_left_alone() {
    let cache = tempfile::tempdir().unwrap();
    let asked = asked(cache.path(), json!({}));
    let rows = [
        row(On::AnyOther, text("other")),
        row(On::Code(2), text("two")),
        row(On::Late, text("late")),
    ];

    let said = |on| asked.reply(&rows, on, b"", b"");
    assert_eq!(out(said(On::Code(2))), "two");
    assert_eq!(out(said(On::Code(7))), "other");
    assert_eq!(out(said(On::AnyOther)), "other");
    assert_eq!(out(said(On::Late)), "late");
    assert_eq!(said(On::NotRun), None);
}

#[test]
fn what_it_wrote_passes_is_dropped_or_keeps_its_code() {
    let cache = tempfile::tempdir().unwrap();
    let asked = asked(cache.path(), json!({}));
    let mut own = row(On::AnyOther, Answer::AsIs);
    own.code = None;
    let reply = asked.reply(&[own], On::Code(9), b"a\xff", b"why").unwrap();
    assert_eq!(reply.output, b"a\xff");
    assert!(reply.errors.is_empty());
    assert_eq!(reply.code, Some(9));
}

#[test]
fn the_scripts_errors_fit_whole_in_a_json_string_and_cannot_open_another_hole() {
    let cache = tempfile::tempdir().unwrap();
    let asked = asked(cache.path(), json!({}));
    let rows = [row(
        On::Code(2),
        text(r#"{"deny":"{{errors:json}}","raw":1}"#),
    )];
    for said in ["a \"b\"\n\\ ñ", "{{errors}} {{errors:json}}"] {
        let reply = asked.reply(&rows, On::Code(2), b"", said.as_bytes());
        let read: Value = serde_json::from_str(&out(reply)).unwrap();
        assert_eq!(read["deny"], said);
    }
    let silent = asked.reply(&rows, On::Code(2), b"", b" \n");
    let read: Value = serde_json::from_str(&out(silent)).unwrap();
    assert_eq!(read["deny"], "no \"reason\"");

    let long = "é".repeat(SAID_CHARS + 50);
    let raw = [row(On::Code(2), text("<{{errors}}>"))];
    let said = out(asked.reply(&raw, On::Code(2), b"", long.as_bytes()));
    assert_eq!(said.chars().count(), SAID_CHARS + 2);
}

#[test]
fn one_cut_short_never_ends_well_unless_its_row_says_so() {
    let cache = tempfile::tempdir().unwrap();
    let asked = asked(cache.path(), json!({}));
    let ends = |code: Option<u8>, on: On| {
        let mut one = row(on, Answer::AsIs);
        one.code = code;
        asked.reply(&[one], on, b"", b"").unwrap().code
    };
    assert_eq!(ends(None, On::AnyOther), Some(1));
    assert_eq!(ends(Some(0), On::AnyOther), Some(0));
    assert_eq!(
        (ends(None, On::Late), ends(None, On::NotRun)),
        (Some(0), Some(0))
    );
}

#[test]
fn a_row_that_stops_the_caller_says_so_but_not_while_it_is_held_back() {
    let cache = tempfile::tempdir().unwrap();
    let asked = asked(cache.path(), json!({ "round": 1 }));
    let mut stops = row(On::Code(2), text("no"));
    stops.stops = true;
    stops.repeat = Some(Repeat {
        times: Times::Once,
        by: vec!["round".to_string()],
        told: None,
    });
    let rows = [stops, row(On::AnyOther, text("other"))];
    let said = |on| asked.reply(&rows, on, b"", b"").unwrap().stops;
    assert!(said(On::Code(2)));
    assert!(!said(On::Code(2)) && !said(On::Code(5)));
}

#[test]
fn the_edges_of_the_scripts_errors_go_only_when_the_row_says_so() {
    let cache = tempfile::tempdir().unwrap();
    let asked = asked(cache.path(), json!({}));
    for (trim, left) in [(true, "two\r\nlines"), (false, "\n  two\r\nlines \r\n")] {
        let says = Answer::Text {
            text: r#"{"deny":"{{errors:json}}"}"#.to_string(),
            silent: String::new(),
            trim,
        };
        let rows = [row(On::Code(2), says)];
        let reply = asked.reply(&rows, On::Code(2), b"", b"\n  two\r\nlines \r\n");
        let read: Value = serde_json::from_str(&out(reply)).unwrap();
        assert_eq!(read["deny"], left);
    }
}

#[test]
fn the_first_table_whose_conditions_all_hold_answers_and_one_may_be_not_to_run() {
    let cache = tempfile::tempdir().unwrap();
    let when = |of, there| When { of, there };
    let field = |name: &str| Of::Field(name.to_string());
    let var = |name: &str| Of::Var(name.to_string());
    let tables = [
        Table {
            when: vec![when(field("host_version"), true)],
            rows: None,
        },
        Table {
            when: vec![when(var("SET"), true), when(field("path"), false)],
            rows: Some(vec![row(On::Late, text("second"))]),
        },
        Table {
            when: Vec::new(),
            rows: Some(Vec::new()),
        },
    ];
    let chosen = |fields| {
        let asked = asked(cache.path(), fields);
        let table = asked.table(&tables).unwrap();
        tables.iter().position(|one| one == table).unwrap()
    };

    assert_eq!(chosen(json!({ "host_version": "1" })), 0);
    assert_eq!(chosen(json!({ "host_version": null })), 1);
    assert_eq!(chosen(json!({ "path": "/x" })), 2);
    assert_eq!(chosen(json!("not an object")), 1);
}

fn repeating(times: Times, told: Option<&str>) -> Vec<Row> {
    let mut said = row(On::Code(2), text("again"));
    said.repeat = Some(Repeat {
        times,
        by: vec!["round".to_string(), "part".to_string()],
        told: told.map(str::to_string),
    });
    vec![said, row(On::Code(0), Answer::Nothing)]
}

#[test]
fn an_answer_given_once_is_not_given_again_in_the_same_round() {
    let cache = tempfile::tempdir().unwrap();
    let rows = repeating(Times::Once, None);
    let said = |fields| out(asked(cache.path(), fields).reply(&rows, On::Code(2), b"", b""));

    assert_eq!(said(json!({ "round": "a" })), "again");
    assert_eq!(said(json!({ "round": "a" })), "");
    assert_eq!(said(json!({ "round": "a", "part": "x" })), "again");
    assert_eq!(said(json!({ "round": "b" })), "again");
    for _ in 0..2 {
        assert_eq!(said(json!({})), "again");
    }
}

#[test]
fn an_answer_never_comes_twice_in_a_row_and_comes_back_once_another_end_came_between() {
    let cache = tempfile::tempdir().unwrap();
    let rows = repeating(Times::NotTwice, Some("active"));
    let round = |on, fields| out(asked(cache.path(), fields).reply(&rows, on, b"", b""));
    let same = || json!({ "round": "a" });

    for _ in 0..2 {
        assert_eq!(round(On::Code(2), same()), "again");
        assert_eq!(round(On::Code(2), same()), "");
    }
    assert_eq!(round(On::Code(2), same()), "again");
    assert_eq!(round(On::Code(0), same()), "");
    assert_eq!(round(On::Code(2), same()), "again");

    let told = |active: bool| json!({ "round": "a", "active": active });
    assert_eq!(round(On::Code(2), told(false)), "again");
    assert_eq!(round(On::Code(2), told(true)), "");
    assert_eq!(round(On::Code(2), json!({})), "", "with no way to know");
}

#[test]
fn an_end_no_row_speaks_of_comes_between_too_and_old_marks_go() {
    let cache = tempfile::tempdir().unwrap();
    let rows = repeating(Times::NotTwice, None);
    let asked = asked(cache.path(), json!({ "round": "a" }));
    assert_eq!(out(asked.reply(&rows, On::Code(2), b"", b"")), "again");
    assert_eq!(asked.reply(&rows, On::Late, b"", b""), None);
    assert_eq!(out(asked.reply(&rows, On::Code(2), b"", b"")), "again");

    swept(cache.path(), SystemTime::now());
    assert_eq!(out(asked.reply(&rows, On::Code(2), b"", b"")), "");
    assert_eq!(out(asked.reply(&rows, On::Code(2), b"", b"")), "again");
    swept(cache.path(), SystemTime::now() + 2 * MARK_LASTS);
    assert_eq!(out(asked.reply(&rows, On::Code(2), b"", b"")), "again");
}

#[test]
fn a_table_is_read_back_as_it_was_kept_and_one_with_more_in_it_is_not_read() {
    let mut rows = repeating(Times::NotTwice, Some("active"));
    rows.push(row(On::NotRun, Answer::AsIs));
    let table = Table {
        when: vec![When {
            of: Of::Var("SET".to_string()),
            there: false,
        }],
        rows: Some(rows),
    };

    let kept = serde_json::to_value(&table).unwrap();
    assert_eq!(
        serde_json::from_value::<Table>(kept.clone()).unwrap(),
        table
    );

    let mut newer = kept;
    newer["when"][0]["newer"] = json!(1);
    assert!(serde_json::from_value::<Table>(newer).is_err());
}
