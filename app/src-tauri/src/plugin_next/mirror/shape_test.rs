use std::cell::Cell;
use std::sync::Mutex;

use serde_json::json;
use tisty_plugin::calls::read;
use tisty_plugin::family::testing::early;

use super::*;

const SOON: Duration = Duration::from_secs(5);
const SHORT: Duration = Duration::from_millis(60);
const PLUGIN: &str = "logs";

fn piece(text: &str, into: &str) -> MirrorShape {
    let of = json!({ "place": "inbox", "file": "log.jsonl" });
    read(&json!({ "mirror": "notes", "of": of, "text": text, "into": into })).unwrap()
}

fn one(key: Value, text: &str, fields: Value) -> Value {
    json!({ "key": key, "text": text, "fields": fields })
}

fn said(items: impl IntoIterator<Item = Value>) -> Value {
    json!({ "items": items.into_iter().collect::<Vec<_>>() })
}

fn markdown(said: Value) -> Result<Shaped, Unshaped> {
    checked(said, ShapeInto::Markdown)
}

fn file(said: Value) -> Result<Shaped, Unshaped> {
    checked(said, ShapeInto::File)
}

fn asked(
    shapes: &Shapes,
    within: Duration,
    hand: impl FnOnce(ToShape) -> bool,
) -> Result<Shaped, Unshaped> {
    shapes.deliver(|| true, PLUGIN, &piece("{}", "markdown"), within, hand)
}

fn ending(ended: Ended) -> Result<Shaped, Unshaped> {
    let shapes = Shapes::default();
    let answer = asked(&shapes, SOON, |to| {
        shapes.0.answered(Some(PLUGIN), &to.ticket, ended);
        true
    });
    assert!(shapes.0.none());
    answer
}

fn hello() -> Ended {
    Ended::Shaped(said([one(Value::Null, "Hello", json!({}))]))
}

fn texts(shaped: &Shaped) -> Vec<&str> {
    shaped.items.iter().map(|one| one.text.as_str()).collect()
}

fn record(print: &str, granted: &[&str]) -> Installed {
    let held: Vec<Value> = granted
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = json!({
        "id": PLUGIN, "name": "Logs", "version": "1.0.0", "api": "1.1.0",
        "print": print, "provenance": "reviewed", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

#[test]
fn a_piece_goes_to_one_plugin_with_nothing_but_what_the_call_takes() {
    let shapes = Shapes::default();
    let seen = Cell::new(None);
    let answer = asked(&shapes, SOON, |to| {
        shapes.0.answered(Some(PLUGIN), &to.ticket, hello());
        seen.set(Some(to));
        true
    });
    assert_eq!(texts(&answer.unwrap()), ["Hello"]);
    let to = seen.take().unwrap();
    assert_eq!((to.plugin.as_str(), to.within), (PLUGIN, SHAPED_WITHIN_MS));
    let of = json!({ "place": "inbox", "file": "log.jsonl" });
    assert_eq!(
        to.piece,
        json!({ "mirror": "notes", "of": of, "text": "{}", "into": "markdown" })
    );
}

#[test]
fn each_way_it_may_end_with_no_shape_says_which_it_was() {
    let refused = |why: &str| ending(Ended::Refused(why.to_owned())).unwrap_err();
    assert_eq!(refused("Not a log"), Unshaped::Refused("Not a log".into()));
    assert_eq!(refused("two\nlines"), Unshaped::Failed);
    for (ended, why) in [
        (Ended::Off, Unshaped::Shut),
        (Ended::Slow, Unshaped::Late),
        (Ended::Failed, Unshaped::Failed),
        (Ended::TooLong, Unshaped::TooLong),
        (Ended::Shaped(Value::Null), Unshaped::Wrong("shape")),
        (Ended::Shaped(json!("Hello")), Unshaped::Wrong("shape")),
    ] {
        assert_eq!(ending(ended), Err(why));
    }
    let nobody = asked(&Shapes::default(), SOON, |_| false);
    assert_eq!(nobody, Err(Unshaped::Shut));
}

#[test]
fn a_late_answer_changes_nothing_and_one_turn_takes_one_answer() {
    let shapes = Shapes::default();
    let late = Cell::new(String::new());
    let answer = asked(&shapes, SHORT, |to| {
        late.set(to.ticket);
        true
    });
    assert_eq!(answer, Err(Unshaped::Late));
    shapes.0.answered(Some(PLUGIN), &late.take(), hello());
    assert!(shapes.0.none());

    let twice = asked(&shapes, SOON, |to| {
        shapes.0.answered(Some(PLUGIN), &to.ticket, hello());
        shapes.0.answered(Some(PLUGIN), &to.ticket, Ended::Failed);
        true
    });
    assert_eq!(texts(&twice.unwrap()), ["Hello"]);
}

#[test]
fn no_plugin_answers_for_another_nor_for_a_turn_that_is_not_its_own() {
    let shapes = Shapes::default();
    let answer = asked(&shapes, SOON, |to| {
        shapes.0.answered(Some("other"), &to.ticket, Ended::Failed);
        shapes.0.answered(Some(PLUGIN), "made up", Ended::Failed);
        shapes.0.answered(Some(PLUGIN), &to.ticket, hello());
        true
    });
    assert_eq!(texts(&answer.unwrap()), ["Hello"]);
}

#[test]
fn a_page_may_need_the_session_to_answer_and_other_pieces_go_on_meanwhile() {
    let (shapes, session) = (Shapes::default(), Mutex::new(0));
    std::thread::scope(|scope| {
        let answer = asked(&shapes, SOON, |to| {
            let (shapes, session) = (&shapes, &session);
            scope.spawn(move || {
                *session.lock().unwrap() += 1;
                let other = asked(shapes, SOON, |to| {
                    shapes.0.answered(Some(PLUGIN), &to.ticket, hello());
                    true
                });
                assert!(other.is_ok());
                shapes.0.answered(Some(PLUGIN), &to.ticket, hello());
            });
            true
        });
        assert!(answer.is_ok());
    });
}

#[test]
fn it_is_judged_before_it_is_asked_and_again_once_it_answers() {
    let shapes = Shapes::default();
    let handed = Cell::new(false);
    let shut = shapes.deliver(
        || false,
        PLUGIN,
        &piece("{}", "markdown"),
        SOON,
        |_| {
            handed.set(true);
            true
        },
    );
    assert_eq!(shut, Err(Unshaped::Shut));
    assert!(!handed.get());

    let _early = early();
    let approved = Approved::default();
    let before = record("abc", &["mirror.in"]);
    assert!(approved.open(before.clone()));
    let taken_back = shapes.deliver(
        || stands(&approved, &before, ShapeInto::Markdown),
        PLUGIN,
        &piece("{}", "markdown"),
        SOON,
        |to| {
            handed.set(true);
            approved.close(PLUGIN);
            shapes.0.answered(Some(PLUGIN), &to.ticket, hello());
            true
        },
    );
    assert!(handed.get());
    assert_eq!(taken_back, Err(Unshaped::Shut));
}

#[test]
fn it_stands_while_it_is_open_as_it_was_and_may_go_that_very_way() {
    let _early = early();
    let before = record("abc", &["mirror.in", "mirror.out"]);
    let now = |print: &str, granted: &[&str]| {
        let approved = Approved::default();
        assert!(approved.open(record(print, granted)));
        [ShapeInto::Markdown, ShapeInto::File].map(|into| stands(&approved, &before, into))
    };
    assert_eq!(now("abc", &["mirror.in", "mirror.out"]), [true, true]);
    assert_eq!(now("abc", &["mirror.in"]), [true, false]);
    assert_eq!(now("abc", &["mirror.out"]), [false, true]);
    assert_eq!(now("abc", &["mirror.obeyed", "docs.read"]), [false, false]);
    assert_eq!(now("another", &["mirror.in", "mirror.out"]), [false, false]);
    assert!(!stands(&Approved::default(), &before, ShapeInto::Markdown));
}

#[test]
fn a_piece_past_the_most_is_never_handed_over() {
    let shapes = Shapes::default();
    let long = piece(&"é".repeat(LONGEST_SHAPED + 1), "markdown");
    let answer = shapes.deliver(|| true, PLUGIN, &long, SOON, |_| unreachable!());
    assert_eq!(answer, Err(Unshaped::TooLong));
}

#[test]
fn only_the_exact_shape_is_taken() {
    let whole = one(
        json!("a"),
        "Hello",
        json!({ "who": "Ana", "n": 2, "on": true, "of": ["b"] }),
    );
    let shaped = markdown(said([whole.clone()])).unwrap();
    assert_eq!(
        serde_json::to_value(&shaped).unwrap()["items"][0]["key"],
        "a"
    );
    assert_eq!(shaped.items[0].fields.0.len(), 4);
    for left_out in ["key", "text", "fields"] {
        let mut less = whole.clone();
        less.as_object_mut().unwrap().remove(left_out);
        assert_eq!(
            markdown(said([less])),
            Err(Unshaped::Wrong("shape")),
            "{left_out}"
        );
    }
    let mut more = whole.clone();
    more["path"] = json!("x");
    let mut beside = said([whole]);
    beside["more"] = json!(true);
    for odd in [
        said([more]),
        beside,
        json!([]),
        json!({}),
        json!({ "items": null }),
    ] {
        assert_eq!(
            markdown(odd.clone()),
            Err(Unshaped::Wrong("shape")),
            "{odd}"
        );
    }
}

#[test]
fn nothing_said_is_told_apart_from_something_wrong() {
    let blank = || one(Value::Null, " \n", json!({}));
    for nothing in [said([]), said([blank()]), said([blank(), blank()])] {
        assert_eq!(markdown(nothing), Err(Unshaped::Empty));
    }
    assert_eq!(file(said([blank()])), Err(Unshaped::Empty));
    let only_fields = one(Value::Null, "", json!({ "who": "Ana" }));
    assert!(markdown(said([only_fields])).is_ok());
}

#[test]
fn what_an_agent_is_told_by_is_no_field_of_a_plugin() {
    let named = |text: &str| markdown(said([one(Value::Null, text, json!({ "name": "Ana" }))]));
    assert!(named("# Trip\n").is_ok());
    let for_agents = "---\nagent: skill\n---\n# Trip\n";
    assert_eq!(named(for_agents), Err(Unshaped::Wrong("fields")));
}

#[test]
fn what_comes_back_is_held_to_the_most_all_together() {
    let half = "é".repeat(LONGEST_SHAPED / 2);
    let two = |more: &str| {
        said([
            one(Value::Null, &half, json!({})),
            one(Value::Null, &format!("{half}{more}"), json!({})),
        ])
    };
    assert!(markdown(two("")).is_ok());
    assert_eq!(markdown(two("a")), Err(Unshaped::TooLong));
    let in_fields = json!({ "who": "a" });
    let whole = "a".repeat(LONGEST_SHAPED);
    let over = said([one(Value::Null, &whole, in_fields)]);
    assert_eq!(markdown(over), Err(Unshaped::TooLong));

    let many = |most| said((0..most).map(|at| one(json!(format!("k{at}")), "a", json!({}))));
    assert!(markdown(many(MOST_SHAPED)).is_ok());
    assert_eq!(
        markdown(many(MOST_SHAPED + 1)),
        Err(Unshaped::Wrong("items"))
    );
}

#[test]
fn a_key_that_would_not_tell_one_document_from_another_is_refused() {
    let keyed = |key: &str| markdown(said([one(json!(key), "a", json!({}))]));
    assert!(keyed(&"é".repeat(LONGEST_SHAPED_KEY)).is_ok());
    let long = "a".repeat(LONGEST_SHAPED_KEY + 1);
    for key in ["", " ", " a", "a ", "a\nb", "a\u{7}", long.as_str()] {
        assert_eq!(keyed(key), Err(Unshaped::Wrong("key")), "{key:?}");
    }
    let both = |keys: [Value; 2]| markdown(said(keys.map(|key| one(key, "a", json!({})))));
    assert!(both([json!("a"), json!("a")]).is_ok());
    assert!(both([Value::Null, Value::Null]).is_ok());
    assert_eq!(both([json!("a"), Value::Null]), Err(Unshaped::Wrong("key")));
}

#[test]
fn a_text_with_control_characters_is_refused_either_way() {
    let text = |text: &str| said([one(Value::Null, text, json!({}))]);
    assert!(markdown(text("a\n\tb")).is_ok() && file(text("a\n\tb\n")).is_ok());
    let ended = text("a\r\nb\r\n");
    assert_eq!(texts(&markdown(ended.clone()).unwrap()), ["a\nb\n"]);
    assert_eq!(texts(&file(ended).unwrap()), ["a\r\nb\r\n"]);
    for odd in ["a\0b", "a\u{1b}[0m", "a\rb", "a\u{85}b"] {
        assert_eq!(markdown(text(odd)), Err(Unshaped::Wrong("text")), "{odd:?}");
        assert_eq!(file(text(odd)), Err(Unshaped::Wrong("text")), "{odd:?}");
    }
}

#[test]
fn a_file_takes_one_text_alone() {
    let alone = || one(Value::Null, "{}\n", json!({}));
    assert_eq!(texts(&file(said([alone()])).unwrap()), ["{}\n"]);
    assert_eq!(
        file(said([alone(), alone()])),
        Err(Unshaped::Wrong("items"))
    );
    let keyed = one(json!("a"), "{}", json!({}));
    assert_eq!(file(said([keyed])), Err(Unshaped::Wrong("key")));
    let fielded = one(Value::Null, "{}", json!({ "who": "Ana" }));
    assert_eq!(file(said([fielded])), Err(Unshaped::Wrong("fields")));
}

#[test]
fn its_fields_are_held_to_the_rules_of_a_document() {
    let fielded = |text: &str, fields: Value| markdown(said([one(Value::Null, text, fields)]));
    assert!(fielded("---\nwho: Eva\n---\nHello", json!({ "who": "Ana" })).is_ok());
    for name in ["kind", "Agent", "diary", "tags"] {
        let why = fielded("Hello", json!({ name: "x" }));
        assert_eq!(why, Err(Unshaped::Wrong("fields")), "{name}");
    }
    let long = "a".repeat(1_001);
    for odd in [
        json!({ "a:b": 1 }),
        json!({ "": 1 }),
        json!({ "a": null }),
        json!({ "a": long }),
    ] {
        assert_eq!(fielded("Hello", odd), Err(Unshaped::Wrong("shape")));
    }
}

#[test]
fn the_window_says_how_it_ended_in_these_words() {
    let read = |said: Value| serde_json::from_value::<Ended>(said).ok();
    let shaped = json!({ "how": "shaped", "said": null });
    assert_eq!(read(shaped), Some(Ended::Shaped(Value::Null)));
    let refused = json!({ "how": "refused", "said": "No" });
    assert_eq!(read(refused), Some(Ended::Refused("No".into())));
    for (how, ended) in [
        ("tooLong", Ended::TooLong),
        ("off", Ended::Off),
        ("slow", Ended::Slow),
        ("failed", Ended::Failed),
    ] {
        assert_eq!(read(json!({ "how": how })), Some(ended));
    }
    assert_eq!(read(json!({ "how": "kept" })), None);
}

#[test]
fn the_page_has_time_to_answer_before_it_is_given_up_on() {
    assert!(WITHIN > Duration::from_millis(SHAPED_WITHIN_MS) * 2);
}
