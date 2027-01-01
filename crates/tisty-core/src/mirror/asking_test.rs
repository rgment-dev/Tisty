use serde_json::json;

use super::*;

fn asks(out: bool, back: bool, first: bool) -> Union {
    let said = json!({
        "of": { "tags": ["work"] },
        "to": [{ "place": "out", "at": "{title}.md" }],
        "ways": { "out": true, "back": true },
        "asks": { "out": out, "back": back },
        "first": first,
    });
    serde_json::from_value(said).unwrap()
}

#[test]
fn what_a_union_asks_for_is_told_unless_it_asks_one_way_alone() {
    assert_eq!(Asking::of(&asks(true, true, false)), Some(Asking::Each));
    assert_eq!(Asking::of(&asks(false, false, true)), Some(Asking::First));
    assert_eq!(Asking::of(&asks(false, false, false)), Some(Asking::Free));
    assert_eq!(Asking::of(&asks(true, false, false)), None);
    let mut out = asks(true, false, false);
    out.ways.back = false;
    assert_eq!(Asking::of(&out), Some(Asking::Each), "it has no other way");
}

#[test]
fn a_choice_over_another_union_lets_nothing_pass_that_it_would_ask_about() {
    let all = [
        asks(true, true, false),
        asks(false, true, false),
        asks(false, true, true),
        asks(false, false, true),
        asks(false, false, false),
    ];
    let left = |one: Asking| all.each_ref().map(|union| one.over(union));
    let [each, first, free] = [Asking::Each, Asking::First, Asking::Free].map(Some);
    assert_eq!(left(Asking::Each), [each; 5]);
    assert_eq!(left(Asking::First), [None, each, None, first, first]);
    assert_eq!(left(Asking::Free), [None, None, None, None, free]);
    let tells = Some(Asking::Tells);
    assert_eq!(left(Asking::Tells), [None, None, None, None, tells]);
    let mut comes = asks(false, false, false);
    comes.ways.out = false;
    assert_eq!(Asking::First.over(&comes), None, "nothing goes out");
}
