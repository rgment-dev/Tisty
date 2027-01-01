use std::path::Path;

use super::*;

const PLUGIN: &str = "app.example.notes";
const BASE: &str = "one\n\ntwo\n\nthree\n";

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + second).unwrap()
}

fn doc() -> To {
    To::Doc { doc: "d1".into() }
}

fn new() -> To {
    To::New {
        kind: "entry".into(),
        title: Some("My days".into()),
        note: true,
        fields: BTreeMap::from([("day".into(), "2026-12-29".into())]),
    }
}

fn block(nth: usize) -> To {
    To::Block {
        doc: "d1".into(),
        language: "board".into(),
        nth,
    }
}

fn base(text: &str) -> Base {
    Base {
        text: text.into(),
        print: crate::docs::print_of_text(text),
        twin: None,
    }
}

fn says<'a>(
    draft: Option<&'a str>,
    to: &'a To,
    text: &'a str,
    base: Option<&'a Base>,
) -> Holding<'a> {
    Holding {
        draft,
        to,
        text,
        print: base.map(|base| base.print.as_str()),
        base,
        closed: WhenClosed::Save,
        whole: false,
        by: By::default(),
    }
}

fn sent(text: &str, to: To) -> Sent {
    Sent {
        text: text.into(),
        doc: "d1".into(),
        print: crate::docs::print_of_text(text),
        to,
        had: 0,
        at: None,
        over: None,
    }
}

/// Another run: only what reached the disk is there.
fn again(room: &Path) -> HeldDrafts {
    HeldDrafts::of(room.to_owned())
}

/// What a page that asks for the drafts is given.
fn listed(drafts: &HeldDrafts, page: &str) -> Vec<Draft> {
    let all = drafts.all(PLUGIN).unwrap().into_iter();
    all.map(|one| drafts.given(PLUGIN, page, &one.id).unwrap())
        .collect()
}

fn texts(room: &Path) -> Vec<String> {
    let mut all: Vec<_> = again(room)
        .all(PLUGIN)
        .unwrap()
        .into_iter()
        .map(|one| one.text)
        .collect();
    all.sort();
    all
}

#[test]
fn every_place_keeps_its_words_for_the_next_run() {
    let room = tempfile::tempdir().unwrap();
    let entry = To::Entry {
        doc: "d1".into(),
        entry: "e234567890".into(),
    };
    for to in [doc(), entry, block(0), new()] {
        let room = room.path().join(format!("{to:?}").len().to_string());
        let drafts = again(&room);
        let was = base("before");
        let was = (!to.is_new()).then_some(&was);
        let first = drafts
            .hold(PLUGIN, "page", says(None, &to, "a word", was), at(1))
            .unwrap();
        let id = first.draft.id.as_str();
        let next = drafts
            .hold(
                PLUGIN,
                "page",
                says(Some(id), &to, "a word more", was),
                at(2),
            )
            .unwrap();
        assert!(first.kept && next.kept);
        assert_eq!(next.draft.id, first.draft.id);
        assert_eq!(again(&room).one(PLUGIN, id).unwrap(), next.draft);
    }
}

#[test]
fn a_plugin_sees_only_its_own() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let held = drafts
        .hold(PLUGIN, "page", says(None, &new(), "mine", None), at(1))
        .unwrap();
    assert!(drafts.all("app.example.other").unwrap().is_empty());
    assert!(matches!(
        drafts.one("app.example.other", &held.draft.id),
        Err(Refused::Missing)
    ));
    for name in ["", ".", "..", ".left", "a/b", "../app.example.notes"] {
        assert!(matches!(drafts.all(name), Err(Refused::Invalid)), "{name}");
    }
    assert!(matches!(drafts.one(PLUGIN, "../x"), Err(Refused::Invalid)));
}

#[test]
fn the_same_name_in_another_plugin_is_another_draft() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let mine = drafts
        .hold(PLUGIN, "page", says(None, &new(), "mine", None), at(1))
        .unwrap();
    let id = mine.draft.id.as_str();
    let theirs = drafts
        .hold(
            "app.example.other",
            "else",
            says(Some(id), &new(), "theirs", None),
            at(2),
        )
        .unwrap();
    assert_ne!(theirs.draft.id, id);
    assert_eq!(texts(room.path()), ["mine"]);
}

#[test]
fn undoing_back_to_what_the_place_says_leaves_nothing_and_typing_again_goes_on() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let (to, was) = (doc(), base(BASE));
    let opened = drafts
        .hold(PLUGIN, "page", says(None, &to, BASE, Some(&was)), at(1))
        .unwrap();
    assert!(!opened.kept);
    let id = opened.draft.id.as_str();
    let typed = drafts
        .hold(
            PLUGIN,
            "page",
            says(Some(id), &to, "one more\n", None),
            at(2),
        )
        .unwrap();
    assert!(typed.kept);
    assert_eq!(
        (typed.draft.id.as_str(), typed.draft.base.as_ref()),
        (id, Some(&was))
    );
    let undone = drafts
        .hold(PLUGIN, "page", says(Some(id), &to, BASE, None), at(3))
        .unwrap();
    assert!(!undone.kept);
    assert!(texts(room.path()).is_empty());
    let back = drafts
        .hold(PLUGIN, "page", says(Some(id), &to, "again\n", None), at(4))
        .unwrap();
    assert_eq!(back.draft.base, Some(was));
    assert_eq!(texts(room.path()), ["again\n"]);
}

#[test]
fn two_pages_in_one_place_share_the_words_that_fit() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let (to, was) = (doc(), base(BASE));
    let left = "one, left\n\ntwo\n\nthree\n";
    let right = "one\n\ntwo\n\nthree, right\n";
    let first = drafts
        .hold(PLUGIN, "left", says(None, &to, left, Some(&was)), at(1))
        .unwrap();
    let both = drafts
        .hold(PLUGIN, "right", says(None, &to, right, Some(&was)), at(2))
        .unwrap();
    assert_eq!(both.draft.id, first.draft.id);
    assert_eq!(both.draft.text, "one, left\n\ntwo\n\nthree, right\n");
    let id = first.draft.id.as_str();
    let on = drafts
        .hold(
            PLUGIN,
            "left",
            says(Some(id), &to, "one, left on\n\ntwo\n\nthree\n", Some(&was)),
            at(3),
        )
        .unwrap();
    assert_eq!(on.draft.text, "one, left on\n\ntwo\n\nthree, right\n");
    assert_eq!(texts(room.path()), [on.draft.text]);
}

#[test]
fn words_that_do_not_fit_are_two_drafts_and_each_page_goes_on_with_its_own() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let (to, was) = (doc(), base(BASE));
    let first = drafts
        .hold(
            PLUGIN,
            "left",
            says(None, &to, "left\n\ntwo\n\nthree\n", Some(&was)),
            at(1),
        )
        .unwrap();
    let id = first.draft.id.as_str();
    let other = drafts
        .hold(
            PLUGIN,
            "right",
            says(Some(id), &to, "right\n\ntwo\n\nthree\n", Some(&was)),
            at(2),
        )
        .unwrap();
    assert_ne!(other.draft.id, id);
    let on = drafts
        .hold(
            PLUGIN,
            "right",
            says(Some(id), &to, "right on\n\ntwo\n\nthree\n", Some(&was)),
            at(3),
        )
        .unwrap();
    assert_eq!(on.draft.id, other.draft.id);
    drafts
        .hold(
            PLUGIN,
            "left",
            says(Some(id), &to, "left on\n\ntwo\n\nthree\n", Some(&was)),
            at(4),
        )
        .unwrap();
    assert_eq!(
        texts(room.path()),
        ["left on\n\ntwo\n\nthree\n", "right on\n\ntwo\n\nthree\n"]
    );
}

#[test]
fn joining_leaves_alone_what_nobody_touched() {
    let said =
        |first: &str, last: &str| format!("{first}\n\n<pre>\na\n\n\n\nb\n</pre>\n\n{last}\n");
    let draft = |text: String| Draft {
        id: Ulid::generate().to_string(),
        plugin: PLUGIN.into(),
        to: doc(),
        text,
        base: Some(base(&said("intro", "tail"))),
        at: at(0),
        closed: WhenClosed::Save,
        whole: false,
        sent: None,
        by: By::default(),
    };
    let mine = draft(said("mine", "tail"));
    let theirs = said("intro", "theirs");
    let whole = said("mine", "theirs");
    assert_eq!(landing(&mine, Some(&theirs)), Landing::Takes(whole.clone()));
    let ends = |text: &str| text.replace('\n', "\r\n");
    assert_eq!(
        landing(&mine, Some(&ends(&theirs))),
        Landing::Takes(ends(&whole))
    );
    let was = ends(&said("intro", "tail"));
    assert_eq!(stands(&mine, Some(&was)), Stands::Same);
    assert_eq!(
        landing(&mine, Some(&was)),
        Landing::Takes(ends(&said("mine", "tail")))
    );
    let same = draft(said("intro", "tail"));
    assert_eq!(landing(&same, Some(&was)), Landing::There);
}

#[test]
fn what_is_said_to_be_kept_can_be_read_again() {
    let room = tempfile::tempdir().unwrap();
    let mut deep = Value::Null;
    for _ in 0..130 {
        deep = Value::Array(vec![deep]);
    }
    let to = To::New {
        kind: "entry".into(),
        title: None,
        note: true,
        fields: BTreeMap::from([("deep".into(), deep)]),
    };
    let held = again(room.path()).hold(PLUGIN, "page", says(None, &to, "x", None), at(1));
    let kept = held.is_ok_and(|one| one.kept);
    let read = again(room.path()).all(PLUGIN).unwrap().len();
    assert_eq!(read, usize::from(kept));
}

#[test]
fn an_entry_with_no_id_takes_no_words() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let nowhere = To::Entry {
        doc: "d1".into(),
        entry: String::new(),
    };
    let (block, kind) = (
        To::Block {
            doc: String::new(),
            language: "board".into(),
            nth: 0,
        },
        To::New {
            kind: " ".into(),
            title: None,
            note: false,
            fields: BTreeMap::new(),
        },
    );
    for to in [nowhere, To::Doc { doc: " ".into() }, block, kind] {
        let held = drafts.hold(PLUGIN, "page", says(None, &to, "words", None), at(1));
        assert!(matches!(held, Err(Refused::Invalid)), "{to:?}");
    }
    assert!(texts(room.path()).is_empty());
}

#[test]
fn a_page_that_names_a_draft_it_was_given_goes_on_from_its_words() {
    let room = tempfile::tempdir().unwrap();
    let was = base(BASE);
    again(room.path())
        .hold(
            PLUGIN,
            "before",
            says(None, &doc(), "one, left\n", Some(&was)),
            at(1),
        )
        .unwrap();
    let drafts = again(room.path());
    let left = listed(&drafts, "after").remove(0);
    let held = drafts
        .hold(
            PLUGIN,
            "after",
            says(Some(&left.id), &doc(), "one, left and more\n", None),
            at(2),
        )
        .unwrap();
    assert_eq!(held.draft.id, left.id);
    assert_eq!(texts(room.path()), ["one, left and more\n"]);
}

fn by(hand: &str) -> By {
    By {
        hand: (!hand.is_empty()).then(|| hand.to_owned()),
        shown: None,
        talks: false,
    }
}

#[test]
fn one_hold_without_the_hand_of_the_person_makes_the_words_the_plugins_for_good() {
    let room = tempfile::tempdir().unwrap();
    let (drafts, to, was) = (again(room.path()), doc(), base(BASE));
    let mut nth = 0;
    let mut hold = |text: &str, by: By| {
        nth += 1;
        let said = Holding {
            by,
            ..says(None, &to, text, Some(&was))
        };
        let held = drafts.hold(PLUGIN, "page", said, at(nth)).unwrap();
        let kept = again(room.path()).one(PLUGIN, &held.draft.id);
        assert_eq!(kept.is_ok(), held.kept);
        kept.map_or(held.draft.by, |kept| kept.by)
    };
    assert_eq!(hold("one a\n", by("diary")), by("diary"));
    assert_eq!(hold("one a b\n", by("diary")), by("diary"));
    assert_eq!(
        hold("one a b\n", by("")),
        by("diary"),
        "it brought no words"
    );
    assert_eq!(hold("one a b c\n", by("")), by(""));
    assert_eq!(hold("one a b c d\n", by("diary")), by(""));
    assert_eq!(hold(BASE, by("diary")), by(""));
    assert_eq!(hold("anew\n", by("diary")), by("diary"));
    assert_eq!(hold("anew here\n", by("ideas")), by(""), "another sheet");
}

#[test]
fn words_an_agent_may_have_told_say_so_from_then_on() {
    let room = tempfile::tempdir().unwrap();
    let (to, was) = (doc(), base(BASE));
    let talks = By {
        hand: Some("diary".into()),
        shown: None,
        talks: true,
    };
    for (nth, (text, said)) in [
        ("one a\n", talks.clone()),
        ("one a b\n", by("diary")),
        ("one a b\n", by("diary")),
    ]
    .into_iter()
    .enumerate()
    {
        let said = Holding {
            by: said,
            ..says(None, &to, text, Some(&was))
        };
        let held = again(room.path())
            .hold(PLUGIN, "page", said, at(nth as i64))
            .unwrap();
        assert_eq!(held.draft.by, talks);
    }
}

#[test]
fn a_whole_draft_is_never_woven_with_its_place_nor_with_another_page() {
    let room = tempfile::tempdir().unwrap();
    let (to, was) = (doc(), base(BASE));
    let (left, right) = (
        "one, left\n\ntwo\n\nthree\n",
        "one\n\ntwo\n\nthree, right\n",
    );
    let hold = |writer: &str, id: Option<&str>, text: &str, whole| {
        let said = Holding {
            whole,
            ..says(id, &to, text, Some(&was))
        };
        let drafts = again(room.path());
        drafts.hold(PLUGIN, writer, said, at(1)).unwrap().draft
    };
    for (first, second) in [(true, false), (false, true)] {
        let one = hold("left", None, left, first);
        let other = hold("right", None, right, second);
        assert_ne!(one.id, other.id);
        for (id, text) in [(&one.id, left), (&other.id, right)] {
            let now = again(room.path()).one(PLUGIN, id).unwrap();
            assert_eq!(now.text, text);
            again(room.path()).drop(PLUGIN, id).unwrap();
        }
    }

    let one = hold("left", None, left, false);
    assert_eq!(
        landing(&one, Some(right)),
        Landing::Takes(
            BASE.replace("one", "one, left")
                .replace("three", "three, right")
        )
    );
    hold("left", Some(&one.id), left, true);
    let kept = hold("left", Some(&one.id), left, false);
    assert!(kept.whole);
    let kept = again(room.path()).one(PLUGIN, &one.id).unwrap();
    assert_eq!(landing(&kept, Some(right)), Landing::Waits);
    assert_eq!(landing(&kept, Some(BASE)), Landing::Takes(left.into()));
    assert_eq!(landing(&kept, Some(left)), Landing::There);
}

#[test]
fn a_block_is_never_woven() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let (to, was) = (block(0), base(BASE));
    drafts
        .hold(
            PLUGIN,
            "left",
            says(None, &to, "one, left\n\ntwo\n\nthree\n", Some(&was)),
            at(1),
        )
        .unwrap();
    drafts
        .hold(
            PLUGIN,
            "right",
            says(None, &to, "one\n\ntwo\n\nthree, right\n", Some(&was)),
            at(2),
        )
        .unwrap();
    assert_eq!(
        texts(room.path()),
        [
            "one\n\ntwo\n\nthree, right\n",
            "one, left\n\ntwo\n\nthree\n"
        ]
    );
}

#[test]
fn a_block_moved_by_one_above_goes_on_in_the_same_draft() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let was = base("a\n");
    let first = drafts
        .hold(
            PLUGIN,
            "page",
            says(None, &block(0), "a b\n", Some(&was)),
            at(1),
        )
        .unwrap();
    let id = first.draft.id.as_str();
    let moved = drafts
        .hold(
            PLUGIN,
            "page",
            says(Some(id), &block(1), "a b c\n", Some(&was)),
            at(2),
        )
        .unwrap();
    assert_eq!((moved.draft.id.as_str(), &moved.draft.to), (id, &block(1)));
    assert_eq!(texts(room.path()), ["a b c\n"]);
}

#[test]
fn another_block_that_took_the_place_does_not_get_these_words() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    drafts
        .hold(
            PLUGIN,
            "page",
            says(None, &block(0), "a b\n", Some(&base("a\n"))),
            at(1),
        )
        .unwrap();
    let other = drafts
        .hold(
            PLUGIN,
            "else",
            says(None, &block(0), "z y\n", Some(&base("z\n"))),
            at(2),
        )
        .unwrap();
    assert_eq!(other.draft.base, Some(base("z\n")));
    assert_eq!(texts(room.path()), ["a b\n", "z y\n"]);
}

#[test]
fn a_name_said_for_another_place_keeps_both_words() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let there = To::Doc { doc: "d2".into() };
    let first = drafts
        .hold(
            PLUGIN,
            "page",
            says(None, &doc(), "here", Some(&base("x"))),
            at(1),
        )
        .unwrap();
    let id = first.draft.id.as_str();
    let other = drafts
        .hold(
            PLUGIN,
            "page",
            says(Some(id), &there, "there", Some(&base("y"))),
            at(2),
        )
        .unwrap();
    assert_eq!(
        (&other.draft.to, other.draft.base),
        (&there, Some(base("y")))
    );
    assert_eq!(texts(room.path()), ["here", "there"]);
}

#[test]
fn a_page_nobody_told_the_words_does_not_write_over_them() {
    let room = tempfile::tempdir().unwrap();
    let first = again(room.path())
        .hold(PLUGIN, "page", says(None, &new(), "first", None), at(1))
        .unwrap();
    let id = first.draft.id.as_str();
    let drafts = again(room.path());
    drafts
        .hold(
            PLUGIN,
            "stranger",
            says(Some(id), &new(), "second", None),
            at(2),
        )
        .unwrap();
    assert_eq!(texts(room.path()), ["first", "second"]);
    let print = drafts.one(PLUGIN, id).unwrap().print();
    let to = new();
    let said = Holding {
        print: Some(&print),
        ..says(Some(id), &to, "first on", None)
    };
    drafts.hold(PLUGIN, "reader", said, at(3)).unwrap();
    assert_eq!(texts(room.path()), ["first on", "second"]);
}

#[test]
fn landed_words_go_and_those_typed_meanwhile_stay() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let held = drafts
        .hold(PLUGIN, "page", says(None, &new(), "first", None), at(1))
        .unwrap();
    let id = held.draft.id.as_str();
    drafts.sending(PLUGIN, id, sent("first", doc())).unwrap();
    drafts
        .hold(
            PLUGIN,
            "page",
            says(Some(id), &new(), "first on", None),
            at(2),
        )
        .unwrap();
    let left = drafts.landed(PLUGIN, id, None).unwrap().unwrap();
    assert_eq!(
        (&left.to, left.base.as_ref()),
        (&doc(), Some(&base("first")))
    );
    assert_eq!(
        landing(&left, Some("first")),
        Landing::Takes("first on".into())
    );
    drafts.sending(PLUGIN, id, sent("first on", doc())).unwrap();
    assert_eq!(drafts.landed(PLUGIN, id, None).unwrap(), None);
    assert!(texts(room.path()).is_empty());
    let more = drafts
        .hold(
            PLUGIN,
            "page",
            says(Some(id), &new(), "first on and on", None),
            at(3),
        )
        .unwrap();
    assert_eq!((more.draft.id.as_str(), &more.draft.to), (id, &doc()));
    assert_eq!(more.draft.base, Some(base("first on")));
}

#[test]
fn words_typed_between_deciding_and_sending_are_not_taken_for_sent() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let was = base("x");
    let held = drafts
        .hold(
            PLUGIN,
            "page",
            says(None, &doc(), "decided", Some(&was)),
            at(1),
        )
        .unwrap();
    let id = held.draft.id.as_str();
    drafts
        .hold(
            PLUGIN,
            "page",
            says(Some(id), &doc(), "decided, and more", None),
            at(2),
        )
        .unwrap();
    drafts.sending(PLUGIN, id, sent("decided", doc())).unwrap();
    assert_eq!(
        again(room.path()).one(PLUGIN, id).unwrap().sent,
        Some(sent("decided", doc()))
    );
    let left = again(room.path()).settled(PLUGIN, |_| true).unwrap();
    assert_eq!(left[0].text, "decided, and more");
    assert_eq!(left[0].base, Some(base("decided")));
}

#[test]
fn dropped_words_are_gone_and_a_page_still_typing_loses_none() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let held = drafts
        .hold(PLUGIN, "page", says(None, &new(), "one", None), at(1))
        .unwrap();
    let id = held.draft.id.as_str();
    drafts.drop(PLUGIN, id).unwrap();
    assert!(matches!(drafts.drop(PLUGIN, id), Err(Refused::Missing)));
    assert!(texts(room.path()).is_empty());
    for (second, text) in [(2, "two"), (3, "two on")] {
        drafts
            .hold(
                PLUGIN,
                "page",
                says(Some(id), &new(), text, None),
                at(second),
            )
            .unwrap();
    }
    assert_eq!(texts(room.path()), ["two on"]);
}

#[test]
fn a_removed_plugin_leaves_the_words_to_the_person() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let held = drafts
        .hold(PLUGIN, "page", says(None, &new(), "mine", None), at(1))
        .unwrap();
    std::fs::write(room.path().join(PLUGIN).join("x.1.0.tmp"), "half").unwrap();
    assert_eq!(drafts.left_behind(PLUGIN).unwrap(), 1);
    assert!(!room.path().join(PLUGIN).exists());
    assert!(again(room.path()).all(PLUGIN).unwrap().is_empty());
    let left = again(room.path()).left().unwrap();
    assert_eq!(left, [held.draft]);
    drafts.left_let_go(&left[0].id).unwrap();
    assert!(drafts.left().unwrap().is_empty());
}

#[test]
fn saving_takes_what_fits_and_waits_for_the_person_otherwise() {
    let of = |to: To, text: &str, base: Option<Base>| Draft {
        id: Ulid::generate().to_string(),
        plugin: PLUGIN.into(),
        to,
        text: text.into(),
        base,
        at: at(0),
        closed: WhenClosed::Save,
        whole: false,
        sent: None,
        by: By::default(),
    };
    let mine = "one, mine\n\ntwo\n\nthree\n";
    let draft = of(doc(), mine, Some(base(BASE)));
    assert_eq!(landing(&draft, Some(BASE)), Landing::Takes(mine.into()));
    assert_eq!(landing(&draft, Some(mine)), Landing::There);
    assert_eq!(landing(&draft, None), Landing::Lost);
    assert_eq!(
        landing(&draft, Some("one\n\ntwo\n\nthree, theirs\n")),
        Landing::Takes("one, mine\n\ntwo\n\nthree, theirs\n".into())
    );
    assert_eq!(
        landing(&draft, Some("one, theirs\n\ntwo\n\nthree\n")),
        Landing::Waits
    );
    assert_eq!(stands(&draft, Some(BASE)), Stands::Same);
    assert_eq!(stands(&draft, Some(mine)), Stands::Changed);
    assert_eq!(stands(&draft, None), Stands::Lost);

    for closed in [WhenClosed::Keep, WhenClosed::Ask] {
        let waits = Draft {
            closed,
            ..draft.clone()
        };
        assert_eq!(on_closing(&waits, Some(BASE)), Landing::Waits);
        assert_eq!(landing(&waits, Some(BASE)), Landing::Takes(mine.into()));
    }
    assert_eq!(on_closing(&draft, Some(BASE)), Landing::Takes(mine.into()));

    let drawn = of(block(0), mine, Some(base(BASE)));
    assert_eq!(landing(&drawn, Some(BASE)), Landing::Takes(mine.into()));
    assert_eq!(
        landing(&drawn, Some("one\n\ntwo\n\nthree, theirs\n")),
        Landing::Waits
    );
    assert_eq!(landing(&of(doc(), mine, None), Some(BASE)), Landing::Waits);
    let unborn = of(new(), mine, None);
    assert_eq!(landing(&unborn, None), Landing::Takes(mine.into()));
    assert_eq!(stands(&unborn, None), Stands::Same);
}

#[test]
fn a_block_is_found_by_what_it_said_before_its_place_in_the_count() {
    let body = "```board\nnew\n```\n\n```board\nmine\n```\n";
    let of = |nth, said: &str| Draft {
        id: Ulid::generate().to_string(),
        plugin: PLUGIN.into(),
        to: block(nth),
        text: "mine on".into(),
        base: Some(base(said)),
        at: at(0),
        closed: WhenClosed::Save,
        whole: false,
        sent: None,
        by: By::default(),
    };
    let said = block_now(&of(1, "mine"), body).unwrap();
    assert_eq!(said.trim_end(), "mine");
    assert_eq!(block_now(&of(0, &said), body), Some(said.clone()));
    assert_eq!(block_now(&of(0, "gone"), body).unwrap().trim_end(), "new");
    assert_eq!(block_now(&of(7, "gone"), body), None);
    assert_eq!(
        block_now(
            &Draft {
                to: doc(),
                ..of(0, "mine")
            },
            body
        ),
        None
    );
}

#[test]
fn whatever_changes_a_change_makes_the_new_text_out_of_the_old() {
    let all = [
        "",
        "a",
        "aa",
        "aba",
        "é",
        "e\u{301}",
        "👩‍👩‍👧",
        "👩‍👧",
        "🙂🙃",
        "🙃",
        "a\r\nb",
        "a\nb",
        "ñandú ñ",
        "ñandú",
    ];
    for was in all {
        for now in all {
            let (from, to, put) = landing::change(was, now);
            let mut made = was.to_owned();
            made.replace_range(from..to, put);
            assert_eq!(made, now, "{was:?}");
        }
    }
}

#[test]
fn a_page_that_lacks_the_words_of_another_does_not_take_them_out_once_both_landed() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let (to, was) = (doc(), base(BASE));
    let left = "one, left\n\ntwo\n\nthree\n";
    let right = "one\n\ntwo\n\nthree, right\n";
    let both = "one, left\n\ntwo\n\nthree, right\n";
    let mut id = String::new();
    for (writer, text) in [("left", left), ("right", right)] {
        let said = says(None, &to, text, Some(&was));
        id = drafts.hold(PLUGIN, writer, said, at(1)).unwrap().draft.id;
    }
    drafts.sending(PLUGIN, &id, sent(both, doc())).unwrap();
    assert_eq!(drafts.landed(PLUGIN, &id, None).unwrap(), None);
    let more = "one\n\ntwo\n\nthree, right on\n";
    let said = says(Some(&id), &to, more, Some(&was));
    let held = drafts.hold(PLUGIN, "right", said, at(2)).unwrap().draft;
    assert_eq!(
        landing(&held, Some(both)),
        Landing::Takes("one, left\n\ntwo\n\nthree, right on\n".into())
    );
}

#[test]
fn two_edits_at_once_do_not_bring_back_what_another_page_took_out() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let long = format!("one\n\n{}\n\ntwo\n\nthree\n", "middle ".repeat(40));
    let (to, was) = (doc(), base(&long));
    let first = drafts
        .hold(PLUGIN, "left", says(None, &to, BASE, Some(&was)), at(1))
        .unwrap();
    let id = first.draft.id.as_str();
    let mine = long.replace("two", "two mine");
    drafts
        .hold(PLUGIN, "right", says(None, &to, &mine, Some(&was)), at(2))
        .unwrap();
    let ends = mine.replace("one", "one!").replace("three", "three!");
    let held = drafts
        .hold(
            PLUGIN,
            "right",
            says(Some(id), &to, &ends, Some(&was)),
            at(3),
        )
        .unwrap();
    assert_eq!(held.draft.text, "one!\n\ntwo mine\n\nthree!\n");
}

#[test]
fn opening_a_place_writes_nothing_even_beside_words_that_do_not_fit() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    drafts
        .hold(
            PLUGIN,
            "page",
            says(None, &doc(), "mine", Some(&base("x"))),
            at(1),
        )
        .unwrap();
    let opened = drafts
        .hold(
            PLUGIN,
            "else",
            says(None, &doc(), "theirs", Some(&base("theirs"))),
            at(2),
        )
        .unwrap();
    assert_eq!(opened.draft.text, "mine");
    assert_eq!(texts(room.path()), ["mine"]);
    let id = opened.draft.id.as_str();
    drafts
        .hold(
            PLUGIN,
            "else",
            says(Some(id), &doc(), "theirs on", None),
            at(3),
        )
        .unwrap();
    assert_eq!(texts(room.path()), ["mine", "theirs on"]);
}

#[test]
fn a_document_deleted_for_good_takes_its_words_and_those_a_removed_plugin_left() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    drafts.purged("d1").unwrap();
    let was = base("x");
    let other = To::Doc { doc: "d2".into() };
    let gone = "app.example.gone";
    for (plugin, to) in [
        (gone, doc()),
        (gone, block(0)),
        (gone, other.clone()),
        (gone, new()),
        (PLUGIN, block(0)),
        (PLUGIN, new()),
    ] {
        drafts
            .hold(plugin, "page", says(None, &to, "words", Some(&was)), at(1))
            .unwrap();
    }
    drafts.left_behind(gone).unwrap();
    let garbled = format!("{}.draft", Ulid::generate());
    let garbled = room.path().join(LEFT).join(garbled);
    std::fs::write(&garbled, "nobody reads this").unwrap();

    drafts.purged("d1").unwrap();

    let apart = again(room.path()).left().unwrap();
    let apart: Vec<To> = apart.into_iter().map(|one| one.to).collect();
    assert_eq!(apart.len(), 2);
    assert!(apart.contains(&other) && apart.contains(&new()));
    assert_eq!(std::fs::read(&garbled).unwrap(), b"nobody reads this");
    let left = again(room.path()).all(PLUGIN).unwrap();
    assert_eq!(left.len(), 1);
    assert!(left[0].to.is_new());
}

#[test]
fn what_a_removed_plugin_left_and_will_not_go_keeps_no_other_words_of_a_deleted_document() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    drafts
        .hold(PLUGIN, "page", says(None, &doc(), "words", None), at(1))
        .unwrap();
    let stuck = format!("{}.draft", Ulid::generate());
    let stuck = room.path().join(LEFT).join(stuck);
    std::fs::create_dir_all(&stuck).unwrap();

    assert!(drafts.purged("d1").is_err());

    assert!(stuck.exists());
    assert!(texts(room.path()).is_empty());
}

#[test]
fn the_same_page_opening_the_block_put_above_keeps_the_words_of_the_one_below() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    for (text, was) in [("a b\n", "a\n"), ("z y\n", "z\n")] {
        drafts
            .hold(
                PLUGIN,
                "page",
                says(None, &block(0), text, Some(&base(was))),
                at(1),
            )
            .unwrap();
    }
    assert_eq!(texts(room.path()), ["a b\n", "z y\n"]);
}

#[test]
fn a_draft_set_apart_after_a_save_leaves_the_saved_words_of_the_other_page() {
    for opened_before in [true, false] {
        let room = tempfile::tempdir().unwrap();
        let drafts = again(room.path());
        let (to, was) = (doc(), base(BASE));
        let left = "one, left\n\ntwo\n\nthree\n";
        let right = "one\n\ntwo\n\nthree, right\n";
        let hold = |writer: &str, id: Option<&str>, text: &str| {
            let said = says(id, &to, text, Some(&was));
            drafts.hold(PLUGIN, writer, said, at(1)).unwrap().draft
        };
        let id = hold("left", None, left).id;
        let landed = match opened_before {
            true => hold("right", None, right).text,
            false => left.to_owned(),
        };
        let out = sent(&landed, doc());
        drafts.sending(PLUGIN, &id, out).unwrap();
        if !opened_before {
            hold("right", None, right);
        }
        let joined = drafts.one(PLUGIN, &id).unwrap();
        let text = joined.text.replace("three", "three, more");
        let said = Holding {
            print: Some(&joined.print()),
            ..says(Some(&id), &to, &text, None)
        };
        drafts.hold(PLUGIN, "left", said, at(1)).unwrap();
        drafts.landed(PLUGIN, &id, None).unwrap().unwrap();
        let own = hold("right", Some(&id), &right.replace("right", "right on"));
        assert_ne!(own.id, id);
        assert_eq!(
            landing(&own, Some(&landed)),
            Landing::Takes("one, left\n\ntwo\n\nthree, right on\n".into()),
            "{opened_before}"
        );
    }
}

#[test]
fn what_to_do_when_the_page_closes_is_there_in_the_next_run_and_can_change() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let mut id = None;
    for closed in [WhenClosed::Keep, WhenClosed::Ask, WhenClosed::Save] {
        let to = new();
        let said = Holding {
            closed,
            ..says(id.as_deref(), &to, "words", None)
        };
        let held = drafts.hold(PLUGIN, "page", said, at(1)).unwrap().draft;
        let read = again(room.path()).one(PLUGIN, &held.id).unwrap();
        assert_eq!((read.closed, &read.to), (closed, &to));
        id = Some(held.id);
    }
    assert_eq!(texts(room.path()), ["words"]);
}

#[test]
fn a_page_that_only_listed_the_drafts_does_not_write_over_them() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let to = doc();
    let was = base(BASE);
    let hold = |writer: &str, text: &str| {
        let said = says(None, &to, text, Some(&was));
        drafts.hold(PLUGIN, writer, said, at(1)).unwrap().draft
    };
    hold("gone", "one, kept\n\ntwo\n\nthree\n");
    drafts.closed(|who| who == "gone");
    listed(&drafts, "page");
    let both = hold("page", "one\n\ntwo\n\nthree, new\n");
    assert_eq!(both.text, "one, kept\n\ntwo\n\nthree, new\n");
}

#[test]
fn held_words_come_up_to_a_newer_place_before_a_page_that_read_it_joins_them() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let to = doc();
    let newer = base("one\n\ntwo\n\nthree\n\nfour, somebody else\n");
    let hold = |writer: &str, text: &str, was: &Base| {
        let said = says(None, &to, text, Some(was));
        drafts.hold(PLUGIN, writer, said, at(1)).unwrap().draft
    };
    hold("before", "one, mine\n\ntwo\n\nthree\n", &base(BASE));
    let text = newer.text.replace("two", "two, later");
    let both = hold("after", &text, &newer);
    let whole = "one, mine\n\ntwo, later\n\nthree\n\nfour, somebody else\n";
    assert_eq!(
        landing(&both, Some(&newer.text)),
        Landing::Takes(whole.into())
    );
}

#[test]
fn one_page_does_not_have_saved_what_another_asked_to_keep() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let to = doc();
    let was = base(BASE);
    let hold = |writer: &str, text: &str, closed: WhenClosed| {
        let said = Holding {
            closed,
            ..says(None, &to, text, Some(&was))
        };
        drafts.hold(PLUGIN, writer, said, at(1)).unwrap().draft
    };
    let kept = "one, kept\n\ntwo\n\nthree\n";
    let other = "one\n\ntwo\n\nthree, other\n";
    hold("keeps", kept, WhenClosed::Keep);
    let both = hold("saves", other, WhenClosed::Save);
    assert_eq!(on_closing(&both, Some(BASE)), Landing::Waits);
    drafts.closed(|who| who == "keeps");
    let alone = hold(
        "saves",
        &other.replace("other", "other on"),
        WhenClosed::Save,
    );
    assert_eq!(alone.closed, WhenClosed::Save);
}

#[test]
fn words_typed_since_a_save_was_decided_are_not_taken_for_landed_when_set_apart() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let (to, was) = (doc(), base("one\n"));
    let hold = |writer: &str, id: Option<&str>, text: &str| {
        let said = says(id, &to, text, Some(&was));
        drafts.hold(PLUGIN, writer, said, at(1)).unwrap().draft
    };
    let first = hold("page", None, "one a\n");
    let id = Some(first.id.as_str());
    hold("page", id, "one a b\n");
    drafts
        .sending(PLUGIN, &first.id, sent("one a\n", doc()))
        .unwrap();
    let shared = drafts.landed(PLUGIN, &first.id, None).unwrap().unwrap();
    let said = Holding {
        print: Some(&shared.print()),
        ..says(id, &to, "one a b other\n", None)
    };
    drafts.hold(PLUGIN, "other", said, at(2)).unwrap();
    let own = hold("page", id, "one a b c\n");
    assert_ne!(own.id, first.id);
    assert_ne!(own.base, Some(base("one a b\n")));
    assert_eq!(landing(&own, Some("one a\n")), Landing::Waits);
}

/// A page that read the place before somebody else wrote there, and types once a save of newer words is going out.
fn saved_as_an_older_page_types(
    drafts: &HeldDrafts,
    hers_first: bool,
    landed: impl Fn(&str) -> Draft,
) {
    let (to, old) = (doc(), base(BASE));
    let now = base(&BASE.replace("one", "one\n\ntheirs"));
    let hold = |page: &str, text: &str, over: &Base| {
        let said = says(None, &to, text, Some(over));
        drafts.hold(PLUGIN, page, said, at(1)).unwrap().draft
    };
    let mine = now.text.replace("two", "two, mine");
    let out = hold("page", &mine, &now);
    let Landing::Takes(whole) = landing(&out, Some(&now.text)) else {
        panic!("it fits");
    };
    let goes = Sent {
        print: crate::docs::print_of_text(&whole),
        over: out.base.clone(),
        ..sent(&out.text, doc())
    };
    let hers = || {
        let held = hold("older", &BASE.replace("three", "three, hers"), &old);
        assert_eq!(held.id, out.id);
    };
    if hers_first {
        hers();
        drafts.sending(PLUGIN, &out.id, goes).unwrap();
    } else {
        drafts.sending(PLUGIN, &out.id, goes).unwrap();
        hers();
    }
    let left = landed(&out.id);
    let all = whole.replace("three", "three, hers");
    assert_eq!(landing(&left, Some(&whole)), Landing::Takes(all));
}

#[test]
fn what_somebody_else_wrote_stays_when_an_older_page_types_during_a_save() {
    for hers_first in [true, false] {
        let room = tempfile::tempdir().unwrap();
        let drafts = again(room.path());
        saved_as_an_older_page_types(&drafts, hers_first, |id| {
            drafts.landed(PLUGIN, id, None).unwrap().unwrap()
        });
        let room = tempfile::tempdir().unwrap();
        saved_as_an_older_page_types(&again(room.path()), hers_first, |_| {
            let left = again(room.path()).settled(PLUGIN, |_| true);
            left.unwrap().remove(0)
        });
    }
}

#[test]
fn what_somebody_else_wrote_stays_in_a_draft_set_apart_after_that_save() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let (to, old) = (doc(), base("one\n\ntwo\n\nthree\n\nfour\n\nfive\n"));
    let now = base(&old.text.replace("one", "one\n\ntheirs"));
    let hold = |page: &str, text: &str, print: &str, over: Option<&Base>| {
        let said = Holding {
            print: Some(print),
            ..says(None, &to, text, over)
        };
        drafts.hold(PLUGIN, page, said, at(1)).unwrap().draft
    };
    let mine = now.text.replace("three", "three, mine");
    let out = hold("page", &mine, &now.print, Some(&now));
    let goes = Sent {
        over: out.base.clone(),
        ..sent(&mine, doc())
    };
    drafts.sending(PLUGIN, &out.id, goes).unwrap();
    let hers = old.text.replace("five", "five, hers");
    let held = hold("older", &hers, &old.print, Some(&old));
    drafts.landed(PLUGIN, &out.id, None).unwrap();

    let more = held.text.replace("hers", "hers by now");
    hold("page", &more, &held.print(), None);
    let other = held.text.replace("hers", "hers at last");
    let apart = hold("older", &other, &held.print(), None);
    assert_ne!(apart.id, out.id);
    let all = mine.replace("five", "five, hers at last");
    assert_eq!(landing(&apart, Some(&mine)), Landing::Takes(all));
}

#[test]
fn a_page_given_a_draft_and_then_its_place_takes_out_nothing_of_the_draft() {
    for given_first in [true, false] {
        let room = tempfile::tempdir().unwrap();
        let drafts = again(room.path());
        let (to, was) = (doc(), base(BASE));
        let hold = |page: &str, text: &str, over: &Base| {
            let said = says(None, &to, text, Some(over));
            drafts.hold(PLUGIN, page, said, at(1)).unwrap().draft
        };
        let saved = base(&BASE.replace("one", "one, saved"));
        let out = hold("page", &saved.text, &was);
        let more = saved.text.replace("two", "two, more");
        hold("page", &more, &was);
        if given_first {
            listed(&drafts, "reader");
        }
        drafts
            .sending(PLUGIN, &out.id, sent(&saved.text, doc()))
            .unwrap();
        if !given_first {
            listed(&drafts, "reader");
        }
        drafts.landed(PLUGIN, &out.id, None).unwrap();

        let held = hold("reader", &saved.text.replace("three", "three, new"), &saved);
        assert_eq!(held.text, more.replace("three", "three, new"));
    }
}

fn held_over(drafts: &HeldDrafts, text: &str) -> String {
    let (to, was) = (doc(), base(BASE));
    let said = says(None, &to, text, Some(&was));
    drafts.hold(PLUGIN, "page", said, at(1)).unwrap().draft.id
}

#[test]
fn whoever_looks_whether_a_save_landed_may_wait_for_one_that_is_going_out() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let held = held_over(&drafts, "Slept well");
    let out = Sent {
        had: 2,
        at: None,
        ..sent("Slept well", doc())
    };
    drafts.sending(PLUGIN, &held, out.clone()).unwrap();

    let next = again(room.path());
    let left = next.settled(PLUGIN, |said| {
        assert_eq!(*said, out);
        next.one(PLUGIN, &held).is_err()
    });

    assert_eq!(left.unwrap().len(), 1);
}

#[test]
fn a_draft_with_nothing_left_to_save_is_still_known_by_its_name() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let held = held_over(&drafts, "Slept well");
    drafts
        .sending(PLUGIN, &held, sent("Slept well", doc()))
        .unwrap();
    assert!(drafts.at_rest(PLUGIN, &held).is_none());
    drafts.landed(PLUGIN, &held, None).unwrap();

    assert_eq!(drafts.at_rest(PLUGIN, &held).unwrap().text, "Slept well");
    assert!(drafts.at_rest("other", &held).is_none());
    assert!(again(room.path()).at_rest(PLUGIN, &held).is_none());
}

#[test]
fn only_what_no_other_page_has_open_is_left_when_one_closes() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let (to, was) = (doc(), base(BASE));
    let hold = |page: &str, draft: Option<&str>, text: &str| {
        let said = says(draft, &to, text, Some(&was));
        drafts.hold(PLUGIN, page, said, at(1)).unwrap().draft.id
    };
    let one = hold("main/a", None, "Slept well");
    assert_eq!(hold("main/b", Some(&one), "Slept well"), one);

    assert!(drafts.closed(|who| who == "main/a").is_empty());
    assert!(drafts.closed(|who| who == "main/c").is_empty());
    assert_eq!(
        drafts.closed(|who| who == "main/b"),
        [(PLUGIN.to_owned(), one)]
    );
}

#[path = "held_drafts/attack_test.rs"]
mod attack;

#[path = "held_drafts/room_test.rs"]
mod room;

#[test]
fn words_for_a_document_that_took_none_yet_stay_once_it_is_deleted() {
    let room = tempfile::tempdir().unwrap();
    let to = To::Into { doc: "d1".into() };
    for (nth, to) in [(1, doc()), (2, to.clone()), (3, new())] {
        let held = again(room.path()).hold(PLUGIN, "page", says(None, &to, "words", None), at(nth));
        held.unwrap();
    }
    let before = r#"{"in":"new","kind":"entry"}"#;
    assert!(serde_json::from_str::<To>(before).is_ok_and(|one| one.is_new()));

    again(room.path()).purged("d1").unwrap();

    let left = again(room.path()).all(PLUGIN).unwrap();
    let left: Vec<To> = left.into_iter().map(|one| one.to).collect();
    assert_eq!(left.len(), 2);
    assert!(left.contains(&to) && left.contains(&new()));
}

#[test]
fn words_for_one_document_never_go_on_in_another() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let into = |doc: &str| To::Into { doc: doc.into() };
    let holds = |draft: Option<&str>, to: &To, text: &str, second: i64| {
        let held = drafts.hold(PLUGIN, "page", says(draft, to, text, None), at(second));
        held.unwrap().draft
    };
    let first = holds(None, &into("d1"), "Rye", 1);
    let named = holds(Some(&first.id), &new(), "Rye bread", 2);
    assert_eq!((&named.id, &named.to), (&first.id, &into("d1")));

    let went = sent("Rye bread", into("d1"));
    drafts.sending(PLUGIN, &first.id, went).unwrap();
    drafts.landed(PLUGIN, &first.id, None).unwrap();
    let other = holds(Some(&first.id), &into("d2"), "Rye toast", 3);
    assert_ne!(other.id, first.id);
    assert_eq!(other.to, into("d2"));
    assert!(!other.is_half_in());

    let whole = holds(None, &doc(), "All of it", 4);
    let apart = holds(Some(&whole.id), &into("d2"), "Oats", 5);
    assert_ne!(apart.id, whole.id);
    assert_eq!(texts(room.path()), ["All of it", "Oats", "Rye toast"]);
}
