use serde_json::{Value, from_value, json, to_value};

use super::*;
use crate::calls::{Fault, Refused, read};

const ID: &str = "01JH2Z8Q4W3N7RV5KX0M9TCDEF";

#[test]
fn every_thing_is_told_as_it_was_given() {
    for one in [
        json!({ "doc": "d1" }),
        json!({ "doc": "d1", "entry": "e-3" }),
        json!({ "doc": "d1", "entry": "e-3", "version": "v2" }),
        json!({ "task": ID }),
        json!({ "folder": ID }),
        json!({ "place": "inbox" }),
        json!({ "place": "inbox", "file": "a/b.md", "version": "v2" }),
        json!({ "attached": "files/a.png" }),
        json!({ "own": "board", "version": "v2" }),
        json!({ "talk": ID }),
        json!({ "text": "Loose" }),
        json!({ "review": "r-1" }),
        json!({ "script": "tidy.ps1" }),
        json!({ "mirror": "m-1", "of": { "doc": "d1" }, "to": { "place": "inbox", "file": "a.md" } }),
    ] {
        let read: Thing = from_value(one.clone()).unwrap_or_else(|why| panic!("{one}: {why}"));
        assert_eq!(to_value(&read).unwrap(), one);
    }
}

#[test]
fn a_thing_that_is_two_at_once_none_or_half_of_one_is_refused() {
    for one in [
        json!({}),
        json!("d1"),
        json!({ "doc": "d1", "task": ID }),
        json!({ "doc": "d1", "path": "C:/secret" }),
        json!({ "doc": "" }),
        json!({ "doc": "d1", "entry": null }),
        json!({ "doc": "d1", "version": null }),
        json!({ "file": "a/b.md" }),
        json!({ "entry": "e-3" }),
        json!({ "task": "not-an-id" }),
        json!({ "task": ID, "version": "v2" }),
        json!({ "review": "r-1", "version": "v2" }),
        json!({ "script": "../tidy.ps1" }),
        json!({ "mirror": "m-1" }),
        json!({ "mirror": "m-1", "of": { "text": "Loose" }, "to": { "place": "inbox", "file": "a" } }),
        json!({ "mirror": "m-1", "of": { "mirror": "m-1", "of": { "doc": "d1" }, "to": { "place": "inbox", "file": "a" } }, "to": { "place": "inbox", "file": "a" } }),
        json!({ "mirror": "m-1", "of": { "doc": "d1" }, "to": { "place": "inbox", "file": "../a" } }),
    ] {
        assert!(from_value::<Thing>(one.clone()).is_err(), "{one}");
    }
}

#[test]
fn a_field_holds_words_a_number_yes_or_no_or_several_words_and_nothing_deeper() {
    for one in [json!("ready"), json!(3.5), json!(true), json!(["a", "b"])] {
        let read: FieldValue = from_value(one.clone()).unwrap();
        assert_eq!(to_value(read).unwrap(), one);
    }
    for one in [json!(null), json!({ "a": 1 }), json!([["a"]]), json!([1])] {
        assert!(from_value::<FieldValue>(one.clone()).is_err(), "{one}");
    }
}

#[test]
fn a_path_goes_neither_up_nor_elsewhere() {
    for one in [
        "a.md",
        "2026/trip.ics",
        "a..b/.hidden",
        "{status}/{title}.md",
    ] {
        assert!(from_value::<Inside>(json!(one)).is_ok(), "{one}");
        assert!(from_value::<Thing>(json!({ "place": "inbox", "file": one })).is_ok());
    }
    for one in [
        "",
        "..",
        "../a",
        "a/../b",
        "a/..",
        "./a",
        "/etc/passwd",
        "a//b",
        "a/",
        "C:/secret",
        "c:secret",
        "a/C:/x",
        "\\\\server\\a",
        "a\\..\\b",
        "a\nb",
    ] {
        assert!(from_value::<Inside>(json!(one)).is_err(), "{one}");
        assert!(
            from_value::<Thing>(json!({ "place": "inbox", "file": one })).is_err(),
            "{one}"
        );
        assert!(
            from_value::<Thing>(json!({ "attached": one })).is_err(),
            "{one}"
        );
    }
}

#[test]
fn a_filter_takes_one_pattern_or_several_for_each_field() {
    let asked = json!({
        "kinds": ["ideas", "acme/card"], "computers": ["this", "everyone"], "tags": ["trip"],
        "marked": { "field": "place", "as": "on-{computer}" }, "madeHere": true,
        "fields": { "agent": "{who}/skill/{name...}", "status": ["ready", "done"] },
        "beside": { "agent": ["bom", "on-{computer}"], "status": [] },
    });
    let filter: Filter = from_value(asked).unwrap();
    let fields = filter.fields.0.unwrap().0;
    assert!(matches!(fields["agent"], FieldWanted::One(_)));
    assert!(matches!(fields["status"], FieldWanted::Any(_)));
    let many: BTreeMap<String, &str> = (0..=MOST_WANTED)
        .map(|at| (format!("f{at}"), "x"))
        .collect();
    for one in [
        json!({ "fields": many }),
        json!({ "head": many }),
        json!({ "fields": { "status": "x".repeat(LONGEST_WANTED + 1) } }),
        json!({ "computers": ["other"] }),
        json!({ "marked": { "field": "place" } }),
        json!({ "marked": { "field": "place", "as": "on-{computer}", "whose": "this" } }),
        json!({ "madeHere": "yes" }),
        json!({ "fields": { "status": 3 } }),
        json!({ "fields": { "status": vec!["x"; MOST_WAYS + 1] } }),
        json!({ "beside": { "status": "done" } }),
        json!({ "beside": { "status": vec!["x"; MOST_WAYS + 1] } }),
        json!({ "from": "2026-12-21" }),
    ] {
        assert!(from_value::<Filter>(one.clone()).is_err(), "{one}");
    }
}

#[test]
fn a_file_is_named_with_no_folder() {
    for one in ["list.txt", ".env", "a b.md"] {
        assert!(from_value::<FileName>(json!(one)).is_ok(), "{one}");
    }
    for one in ["../x", "a/b", "..", "C:x", "a\\b", ""] {
        assert!(from_value::<FileName>(json!(one)).is_err(), "{one}");
    }
}

#[test]
fn the_fields_have_a_most_of_names_of_values_and_of_letters_in_a_name() {
    let many =
        |most: usize| -> Value { (0..most).map(|at| (format!("f{at}"), json!("x"))).collect() };
    assert!(from_value::<Fields>(many(MOST_FIELDS)).is_ok());
    assert!(from_value::<Fields>(many(MOST_FIELDS + 1)).is_err());
    let named = |letters: usize| json!({ "n".repeat(letters): true });
    assert!(from_value::<Fields>(named(LONGEST_FIELD)).is_ok());
    assert!(from_value::<Fields>(named(LONGEST_FIELD + 1)).is_err());
    assert!(from_value::<Fields>(named(0)).is_err());
    for name in ["a\nlocked: true", "a\tb", " a", "locked: true", "a #"] {
        assert!(
            from_value::<Fields>(json!({ name: "x" })).is_err(),
            "{name}"
        );
    }
    assert!(from_value::<FieldValue>(json!("ready\nlocked: true")).is_err());
    let several = |most: usize| json!(vec!["x"; most]);
    assert!(from_value::<FieldValue>(several(MOST_FIELD_VALUES)).is_ok());
    assert!(from_value::<FieldValue>(several(MOST_FIELD_VALUES + 1)).is_err());
}

#[test]
fn a_call_that_takes_a_thing_names_the_argument_that_is_wrong() {
    let wrong = read::<crate::calls::history::HistoryGet>(&json!({ "of": { "file": "a" } }));
    assert_eq!(
        wrong.unwrap_err(),
        Fault::with(Refused::Invalid, json!({ "field": "of" }))
    );
}

#[test]
fn what_is_left_out_of_a_change_stays_and_null_takes_it_out() {
    use crate::calls::Change;
    use crate::calls::filing::DocsSetFields;
    use crate::calls::tending::TasksUpdate;

    let task: TasksUpdate = read(&json!({ "id": ID, "day": null })).unwrap();
    assert_eq!((task.list, task.day), (Change::Keep, Change::Clear));
    let fields = json!({ "items": [{ "id": "d1", "fields": { "due": null, "status": "ready" } }] });
    let doc: DocsSetFields = read(&fields).unwrap();
    let one = doc.items.into_iter().next().unwrap();
    let fields = one.fields.0.unwrap().0;
    assert_eq!(fields["due"], None);
    assert!(fields["status"].is_some());
}

#[test]
fn an_answer_says_nothing_it_was_not_given() {
    let waiting = Settled {
        answer: Outcome::Waiting,
        things: Vec::new(),
        print: None,
        review: Some("r-1".to_owned()),
    };
    assert_eq!(
        to_value(waiting).unwrap(),
        json!({ "answer": "waiting", "things": [], "print": Value::Null, "review": "r-1" })
    );
}
