use proptest::prelude::*;

use super::*;

fn hands(pieces: &[Piece<'_>]) -> Vec<Hand> {
    pieces.iter().map(|one| one.hand).collect()
}

fn joined(base: &str, mine: &str, theirs: &str) -> Option<String> {
    woven(&pieces(base, mine, theirs), &[])
}

fn torn_in(pieces: &[Piece<'_>]) -> usize {
    pieces.iter().filter(|one| one.hand == Hand::Torn).count()
}

#[test]
fn what_nobody_touched_keeps_its_exact_bytes() {
    let kept = concat!(
        "\u{feff}---\r\nstate:  draft \r\n---\r\n\r\n",
        "\r\n\r\n\r\n",
        "    indented = code\r\n\r\n\r\n    more\r\n\r\n",
        "\u{a0}\r\n\r\n",
        "<pre>\n\n\n  two   \n</pre>\n\n",
    );
    let base = format!("{kept}first\n\nmiddle\n\nlast\n");
    let mine = format!("{kept}FIRST\n\nmiddle\n\nlast\n");
    let theirs = format!("{kept}first\n\nmiddle\n\nLAST\n");

    assert_eq!(
        joined(&base, &mine, &theirs),
        Some(format!("{kept}FIRST\n\nmiddle\n\nLAST\n"))
    );
}

#[test]
fn a_side_that_only_changed_how_lines_end_changed_nothing() {
    let found = pieces("a\nb\n", "a\r\nb\r\n", "a\nb\n");

    assert_eq!(hands(&found), vec![Hand::Nobody]);
    assert_eq!(woven(&found, &[]).as_deref(), Some("a\r\nb\r\n"));
}

#[test]
fn changes_in_neighbouring_lists_join() {
    let base = "- a\n- b\n\n1. c\n2. d\n";
    let mine = "- A\n- b\n\n1. c\n2. d\n";
    let theirs = "- a\n- b\n\n1. c\n2. D\n";

    assert_eq!(
        joined(base, mine, theirs).as_deref(),
        Some("- A\n- b\n\n1. c\n2. D\n")
    );
}

#[test]
fn changes_that_touch_are_torn() {
    for (mine, theirs) in [
        ("A\nb\nc\n", "a\nB\nc\n"),
        ("a\nnew\nb\nc\n", "a\nother\nb\nc\n"),
        ("a\nB\nc\n", "a\nc\n"),
        ("a\nnew\nb\nc\n", "a\nB\nc\n"),
    ] {
        let found = pieces("a\nb\nc\n", mine, theirs);

        assert_eq!(torn_in(&found), 1, "{mine:?} {theirs:?}");
        assert_eq!(woven(&found, &[Pick::Mine]).as_deref(), Some(mine));
        assert_eq!(woven(&found, &[Pick::Theirs]).as_deref(), Some(theirs));
    }
}

#[test]
fn the_same_change_on_both_sides_is_alike() {
    let found = pieces("a\nb\nc\n", "a\nB\nc\n", "a\r\nB\r\nc\r\n");

    assert_eq!(hands(&found), vec![Hand::Nobody, Hand::Alike, Hand::Nobody]);
    assert_eq!(woven(&found, &[]).as_deref(), Some("a\nB\nc\n"));
}

#[test]
fn a_line_ending_in_a_lone_return_is_alike_the_same_line_ending_in_a_newline() {
    for (mine, theirs) in [("a\nb\r", "a\nb\n"), ("a\nb\n", "a\nb\r")] {
        let found = pieces("a\n", mine, theirs);

        assert_eq!(hands(&found), vec![Hand::Nobody, Hand::Alike]);
        assert_eq!(woven(&found, &[]).as_deref(), Some(mine));
    }
}

#[test]
fn a_line_said_more_often_than_either_side_or_less_than_both_is_uneven() {
    assert!(uneven("a\na\n", "a\n", "a\n"));
    assert!(uneven("x\n", "x\nA\n", "A\nx\n"));
    assert!(!uneven("a\n", "a\na\n", "a\n"));
    assert!(!uneven("a\nb\n", "a\n", "b\n"));
}

#[test]
fn blank_lines_never_make_it_uneven() {
    let (tight, loose) = ("a\nb\n", "a\n\n \n\u{a0}\n\nb\n");

    assert!(!uneven(loose, tight, tight));
    assert!(!uneven(tight, loose, loose));
}

#[test]
fn a_deletion_shows_what_was_there() {
    let found = pieces("a\nb\nc\n", "a\nb\nc\n", "a\nc\n");

    assert_eq!(
        found[1],
        Piece {
            hand: Hand::Theirs,
            was: "b\n",
            mine: "b\n",
            theirs: "",
        }
    );
}

#[test]
fn a_last_line_without_a_newline_never_glues_to_what_follows() {
    assert_eq!(
        joined("a\nb", "a\nb", "a\nb\nc").as_deref(),
        Some("a\nb\nc")
    );
    assert_eq!(
        joined("a\nb\nc", "A\nb\nc", "a\nb\nc\n\nd").as_deref(),
        Some("A\nb\nc\n\nd")
    );
    let found = pieces("a\n", "a\nmine", "a\ntheirs");
    assert_eq!(
        woven(&found, &[Pick::Both]).as_deref(),
        Some("a\nmine\ntheirs")
    );
}

#[test]
fn picks_that_are_not_one_for_each_torn_piece_give_nothing() {
    let found = pieces("a\nb\nc\n", "A\nb\nC\n", "1\nb\n3\n");
    assert_eq!(torn_in(&found), 2);

    for picks in [vec![], vec![Pick::Mine], vec![Pick::Mine; 3]] {
        assert_eq!(woven(&found, &picks), None, "{picks:?}");
    }
    assert_eq!(
        woven(&found, &[Pick::Theirs, Pick::Mine]).as_deref(),
        Some("1\nb\nC\n")
    );
    assert_eq!(woven(&pieces("a\n", "a\n", "b\n"), &[Pick::Mine]), None);
}

#[test]
fn texts_too_large_to_weigh_are_still_told_whole() {
    let lines = |mark: &str| {
        (0..2_100)
            .map(|n| format!("{mark}{n}\n"))
            .collect::<String>()
    };
    let (base, mine, theirs) = (lines("b"), lines("m"), lines("t"));

    let found = pieces(&base, &mine, &theirs);

    assert_eq!(hands(&found), vec![Hand::Torn]);
    assert_eq!(woven(&found, &[Pick::Theirs]), Some(theirs.clone()));
}

fn text() -> impl Strategy<Value = String> {
    let line = proptest::sample::select(vec!["a", "b", "c", "", "    a", "\u{a0}"]);
    let end = proptest::sample::select(vec!["\n", "\n", "\r\n"]);
    (proptest::collection::vec((line, end), 0..9), any::<bool>()).prop_map(|(lines, open)| {
        let mut said: String = lines
            .into_iter()
            .flat_map(|(line, end)| [line, end])
            .collect();
        if open {
            said.truncate(said.trim_end_matches(['\n', '\r']).len());
        }
        said
    })
}

fn words(said: &str) -> Vec<&str> {
    said.lines().collect()
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 6_000,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn the_pieces_give_back_each_text_byte_for_byte(
        base in text(), mine in text(), theirs in text()
    ) {
        let found = pieces(&base, &mine, &theirs);

        prop_assert_eq!(found.iter().map(|one| one.was).collect::<String>(), &*base);
        prop_assert_eq!(found.iter().map(|one| one.mine).collect::<String>(), &*mine);
        prop_assert_eq!(found.iter().map(|one| one.theirs).collect::<String>(), &*theirs);
    }

    #[test]
    fn a_piece_nobody_touched_says_the_same_words_three_times(
        base in text(), mine in text(), theirs in text()
    ) {
        for one in pieces(&base, &mine, &theirs) {
            if one.hand == Hand::Nobody {
                prop_assert_eq!(words(one.was), words(one.mine));
                prop_assert_eq!(words(one.was), words(one.theirs));
            }
        }
    }

    #[test]
    fn when_theirs_changed_nothing_the_result_is_mine_exactly(base in text(), mine in text()) {
        let found = pieces(&base, &mine, &base);
        let all_mine = vec![Pick::Mine; torn_in(&found)];

        prop_assert_eq!(woven(&found, &all_mine), Some(mine));
    }

    #[test]
    fn when_one_side_changed_nothing_the_result_has_the_lines_of_the_other(
        base in text(), other in text()
    ) {
        for (mine, theirs) in [(&base, &other), (&other, &base)] {
            let whole = joined(&base, mine, theirs);

            prop_assert_eq!(whole.as_deref().map(words), Some(words(&other)));
        }
    }

    #[test]
    fn every_torn_piece_can_be_woven_with_every_kind_of_pick(
        base in text(),
        mine in text(),
        theirs in text(),
        picks in proptest::collection::vec(
            proptest::sample::select(vec![Pick::Mine, Pick::Theirs, Pick::Both]),
            20,
        ),
    ) {
        let found = pieces(&base, &mine, &theirs);
        let torn = torn_in(&found);

        for kind in [Pick::Mine, Pick::Theirs, Pick::Both] {
            prop_assert!(woven(&found, &vec![kind; torn]).is_some());
        }
        prop_assert!(woven(&found, &picks[..torn]).is_some());
        prop_assert!(woven(&found, &picks[..torn + 1]).is_none());
    }
}
