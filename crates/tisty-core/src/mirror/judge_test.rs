use super::*;
use crate::mirror::Finish;

const BOTH: Ways = Ways {
    out: true,
    back: true,
};
const OUT: Ways = Ways {
    out: true,
    back: false,
};
const BACK: Ways = Ways {
    out: false,
    back: true,
};

const LEFT: &str = "as Tisty left it";

// What the file says goes with how it drifted.
fn decide(drift: &Drift, here: &str, case: &Case<'_>) -> Act {
    let now = match drift {
        Drift::New | Drift::Gone => None,
        Drift::Doc => Some(LEFT.to_owned()),
        Drift::Same | Drift::Agreed => Some(here.to_owned()),
        Drift::File { now }
        | Drift::Both { now }
        | Drift::Stranger { now }
        | Drift::Older { now } => Some(printed(now)),
    };
    let seen = now.as_deref();
    super::decide(drift, here, &Case { seen, ..*case })
}

fn row(said: &str, file: &str, before: Option<&str>) -> Row {
    Row {
        from: String::new(),
        at: "a.md".into(),
        doc: "d".into(),
        said: printed(said.as_bytes()),
        file: printed(file.as_bytes()),
        before: before.iter().map(|one| printed(one.as_bytes())).collect(),
        words: String::new(),
        finish: Finish::default(),
        came: false,
        hid: 0,
        dropped: false,
        apart: false,
        shaped: false,
        part: None,
    }
}

fn seen(base: Option<&Row>, here: &str, now: Option<&str>) -> Drift {
    weigh(
        base,
        &printed(here.as_bytes()),
        now.map(|one| one.as_bytes().to_vec()),
    )
}

fn told(ways: Ways, drift: &Drift, here: &str) -> Act {
    let case = Case {
        ways,
        asks: Ways::default(),
        runs: false,
        others: false,
        elsewhere: false,
        first: false,
        blank: false,
        seen: None,
        answer: None,
    };
    decide(drift, &printed(here.as_bytes()), &case)
}

fn has(now: &str) -> Vec<u8> {
    now.as_bytes().to_vec()
}

#[test]
fn it_tells_which_side_moved() {
    let base = row("a", "a", Some("z"));
    let base = Some(&base);
    assert_eq!(seen(base, "a", Some("a")), Drift::Same);
    assert_eq!(seen(base, "b", Some("a")), Drift::Doc);
    assert_eq!(seen(base, "a", Some("b")), Drift::File { now: has("b") });
    assert_eq!(seen(base, "b", Some("b")), Drift::Agreed);
    assert_eq!(seen(base, "b", Some("c")), Drift::Both { now: has("c") });
    assert_eq!(seen(base, "a", None), Drift::Gone);
    assert_eq!(seen(base, "a", Some("z")), Drift::Older { now: has("z") });
    assert_eq!(seen(None, "a", None), Drift::New);
    assert_eq!(seen(None, "a", Some("a")), Drift::Agreed);
    assert_eq!(
        seen(None, "a", Some("b")),
        Drift::Stranger { now: has("b") }
    );
}

#[test]
fn a_file_with_other_bytes_for_the_same_words_is_no_change() {
    let base = row("words", "other bytes", None);
    assert_eq!(seen(Some(&base), "words", Some("other bytes")), Drift::Same);
}

#[test]
fn each_way_stands_alone() {
    let (doc, file) = (Drift::Doc, Drift::File { now: has("f") });
    let both = Drift::Both { now: has("f") };
    assert_eq!(
        [told(OUT, &doc, "h"), told(BACK, &doc, "h")],
        [Act::Write, Act::Wait(Why::OnlyBack)]
    );
    assert_eq!(
        [told(OUT, &file, "h"), told(BACK, &file, "h")],
        [Act::Wait(Why::OnlyOut), Act::Bring]
    );
    assert_eq!(told(BOTH, &both, "h"), Act::Weave);
    for one in [OUT, BACK] {
        assert_eq!(told(one, &both, "h"), Act::Wait(Why::Both));
    }
}

#[test]
fn nothing_is_written_or_brought_over_what_nobody_answered_for() {
    for ways in [OUT, BACK, BOTH] {
        let stranger = Drift::Stranger { now: has("f") };
        assert_eq!(told(ways, &stranger, "h"), Act::Wait(Why::Stranger));
        assert_eq!(told(ways, &Drift::Gone, "h"), Act::Wait(Why::Gone));
        assert_eq!(
            told(ways, &Drift::Older { now: has("z") }, "h"),
            Act::Wait(Why::Older)
        );
    }
}

#[test]
fn words_of_others_and_what_asks_each_time_wait_for_a_yes_to_these_very_words() {
    let here = printed(b"h");
    for (others, asks, why) in [
        (true, Ways::default(), Why::Others),
        (false, OUT, Why::Asks),
    ] {
        let case = |answer| Case {
            ways: BOTH,
            asks,
            runs: false,
            others,
            elsewhere: false,
            first: false,
            blank: false,
            seen: None,
            answer,
        };
        let yes = Answer {
            keep: Side::Doc,
            here: here.clone(),
            there: Some(LEFT.into()),
            anew: false,
        };
        assert_eq!(decide(&Drift::Doc, &here, &case(None)), Act::Wait(why));
        assert_eq!(decide(&Drift::Doc, &here, &case(Some(&yes))), Act::Write);
        assert_eq!(
            decide(&Drift::Doc, &printed(b"i"), &case(Some(&yes))),
            Act::Wait(why)
        );
        let both = Drift::Both { now: has("f") };
        assert_eq!(decide(&both, &here, &case(None)), Act::Wait(Why::Both));
        assert_eq!(
            decide(&both, &here, &case(Some(&yes))),
            Act::Wait(Why::Both),
            "it never saw that file"
        );
    }
}

#[test]
fn an_answer_opens_no_way_that_is_off() {
    let here = printed(b"h");
    let drift = Drift::Both { now: has("f") };
    let answer = |keep| Answer {
        keep,
        here: here.clone(),
        there: Some(printed(b"f")),
        anew: false,
    };
    let act = |ways, keep| {
        let answer = answer(keep);
        decide(
            &drift,
            &here,
            &Case {
                ways,
                asks: Ways::default(),
                runs: false,
                others: false,
                elsewhere: false,
                first: false,
                blank: false,
                seen: None,
                answer: Some(&answer),
            },
        )
    };
    assert_eq!(
        [act(OUT, Side::Doc), act(BACK, Side::Doc)],
        [Act::Write, Act::Wait(Why::Both)]
    );
    assert_eq!(
        [act(OUT, Side::File), act(BACK, Side::File)],
        [Act::Wait(Why::Both), Act::Bring]
    );
}

#[test]
fn each_way_asks_on_its_own() {
    let here = printed(b"h");
    let case = |asks| Case {
        ways: BOTH,
        asks,
        runs: false,
        others: false,
        elsewhere: false,
        first: false,
        blank: false,
        seen: None,
        answer: None,
    };
    let file = Drift::File { now: has("f") };
    let both = Drift::Both { now: has("f") };
    let act = |drift, asks| decide(drift, &here, &case(asks));
    let asks = Act::Wait(Why::Asks);
    assert_eq!(
        [act(&Drift::Doc, BACK), act(&file, BACK)],
        [Act::Write, asks]
    );
    assert_eq!([act(&Drift::Doc, OUT), act(&file, OUT)], [asks, Act::Bring]);
    for one in [OUT, BACK, BOTH] {
        assert_eq!(act(&both, one), Act::Wait(Why::Both), "joining writes both");
    }
    assert_eq!(act(&both, Ways::default()), Act::Weave);
}

#[test]
fn a_document_left_blank_or_said_elsewhere_waits_until_the_person_says() {
    let here = printed(b"h");
    let yes = |there: Option<&str>| Answer {
        keep: Side::Doc,
        here: here.clone(),
        there: there.map(str::to_owned),
        anew: false,
    };
    for (elsewhere, blank, why) in [(true, false, Why::Elsewhere), (false, true, Why::Blank)] {
        let yes = [yes(None), yes(Some(LEFT))];
        let case = |answer| Case {
            ways: BOTH,
            asks: Ways::default(),
            runs: false,
            others: false,
            elsewhere,
            first: false,
            blank,
            seen: None,
            answer,
        };
        for (drift, yes) in [Drift::New, Drift::Doc].iter().zip(&yes) {
            assert_eq!(decide(drift, &here, &case(None)), Act::Wait(why));
            assert_eq!(decide(drift, &here, &case(Some(yes))), Act::Write);
        }
        let both = Drift::Both { now: has("f") };
        assert_eq!(decide(&both, &here, &case(None)), Act::Wait(Why::Both));
    }
}

#[test]
fn the_first_time_waits_though_both_sides_already_say_the_same() {
    let here = printed(b"h");
    let yes = |there: Option<&str>| Answer {
        keep: Side::Doc,
        here: here.clone(),
        there: there.map(str::to_owned),
        anew: false,
    };
    fn case(ways: Ways, answer: Option<&Answer>) -> Case<'_> {
        Case {
            ways,
            asks: Ways::default(),
            runs: false,
            others: false,
            elsewhere: false,
            first: true,
            blank: false,
            seen: None,
            answer,
        }
    }
    for (drift, there, act) in [
        (Drift::New, None, Act::Write),
        (Drift::Doc, Some(LEFT), Act::Write),
        (Drift::Agreed, Some(here.as_str()), Act::Note),
        (Drift::Same, Some(here.as_str()), Act::Rest),
    ] {
        let first = Act::Wait(Why::First);
        assert_eq!(decide(&drift, &here, &case(BOTH, None)), first);
        let yes = yes(there);
        assert_eq!(decide(&drift, &here, &case(OUT, Some(&yes))), act);
    }
    let back = decide(&Drift::Agreed, &here, &case(BACK, None));
    assert_eq!(back, Act::Note, "nothing goes out");
    assert_eq!(decide(&Drift::Same, &here, &case(BACK, None)), Act::Rest);
    let both = Drift::Both { now: has("f") };
    assert_eq!(
        decide(&both, &here, &case(BOTH, None)),
        Act::Wait(Why::Both)
    );
}

#[test]
fn a_yes_over_a_file_says_nothing_of_one_that_is_gone_or_is_as_tisty_left_it() {
    let here = printed(b"h");
    let yes = Answer {
        keep: Side::Doc,
        here: here.clone(),
        there: Some(printed(b"f")),
        anew: false,
    };
    let case = Case {
        ways: BOTH,
        asks: OUT,
        runs: false,
        others: false,
        elsewhere: false,
        first: false,
        blank: false,
        seen: None,
        answer: Some(&yes),
    };
    let both = Drift::Both { now: has("f") };
    assert_eq!(decide(&both, &here, &case), Act::Write);
    assert_eq!(decide(&Drift::Gone, &here, &case), Act::Wait(Why::Gone));
    assert_eq!(decide(&Drift::Doc, &here, &case), Act::Wait(Why::Asks));
}
