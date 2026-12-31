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
fn a_choice_is_as_strict_only_where_nothing_it_lets_pass_would_be_asked() {
    let [each, back, first, free] = [
        asks(true, true, false),
        asks(false, true, false),
        asks(false, false, true),
        asks(false, false, false),
    ];
    let all = [&each, &back, &first, &free];
    let strict = |one: Asking| all.map(|union| one.as_strict_as(union));
    assert_eq!(strict(Asking::Each), [true; 4]);
    assert_eq!(strict(Asking::First), [false, false, true, true]);
    assert_eq!(strict(Asking::Free), [false, false, false, true]);
    let mut comes = asks(false, false, false);
    comes.ways.out = false;
    assert!(!Asking::First.as_strict_as(&comes), "nothing goes out");
}
