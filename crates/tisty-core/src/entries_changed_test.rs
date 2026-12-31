use super::*;

const MONTH: &str = "# December\n\n## Day 31\n\nMine.\n\n> [!IDEA] 2026-12-31 10:11 · pink\n> Buy stamps\n\n**2026-12-31 11:30** · Helper\n\nDone.\n\n## Day 30\n\nLast.\n";

fn at(said: &str) -> At {
    At::read(said).unwrap()
}

fn fixed(body: &str, by: By, id: &str, said: &str) -> String {
    corrected(body, by, at(id), said).unwrap()
}

#[test]
fn a_place_is_read_only_as_it_is_named() {
    assert_eq!(
        At::read("3").map(|one| (one.entry, one.piece)),
        Some((3, None))
    );
    assert_eq!(At::read("3.1").map(|one| one.piece), Some(Some(1)));
    for wrong in ["", "03", "+3", "3.", ".1", "3.01", "3.1.2", " 3", "x"] {
        assert_eq!(At::read(wrong), None, "{wrong}");
    }
}

#[test]
fn a_day_corrected_changes_its_words_and_keeps_its_notes_and_the_rest() {
    assert_eq!(
        fixed(MONTH, By::Days, "0", "Other words.\n"),
        "# December\n\n## Day 31\n\nOther words.\n\n> [!IDEA] 2026-12-31 10:11 · pink\n> Buy stamps\n\n## Day 30\n\nLast.\n"
    );
}

#[test]
fn one_piece_changes_alone() {
    let said = fixed(MONTH, By::Days, "0.0", "Hers.");
    assert_eq!(said, MONTH.replace("Mine.", "Hers."));
    let said = fixed(MONTH, By::Days, "0.1", "Buy\n\nmilk");
    assert_eq!(said, MONTH.replace("> Buy stamps", "> Buy\n>\n> milk"));
    let said = fixed(
        MONTH,
        By::Days,
        "0.2",
        "**2026-12-31 11:30** · Helper\n\nUndone.",
    );
    assert_eq!(said, MONTH.replace("Done.", "Undone."));
}

#[test]
fn a_note_keeps_its_head_and_one_without_it_keeps_its_mark() {
    let sheet = "> [!IDEA] pink · left\n> One\n\n> [!IDEA] Two\n> more\n";
    assert_eq!(
        fixed(sheet, By::Notes, "0", "New"),
        "> [!IDEA] pink · left\n> New\n\n> [!IDEA] Two\n> more\n"
    );
    assert_eq!(
        fixed(sheet, By::Notes, "1", "New"),
        "> [!IDEA] pink · left\n> One\n\n> [!IDEA]\n> New\n"
    );
    let colons = "# Day\n\n:::idea\n\nOne\n\n:::\n\nAfter\n";
    assert_eq!(
        fixed(colons, By::Headings, "0.0", "Two"),
        colons.replace("One", "Two")
    );
}

#[test]
fn a_section_corrected_keeps_its_heading() {
    let doc =
        "---\ntags: a\n---\n\n# Trip\n\nBefore.\n\nBus\n---\n\nAt nine.\n\n### Then\n\nHome.\n";
    assert_eq!(
        fixed(doc, By::Headings, "0", "First."),
        doc.replace("Before.", "First.")
    );
    assert_eq!(
        fixed(doc, By::Headings, "1", "At ten."),
        doc.replace("At nine.", "At ten.")
    );
    let empty = "# T\n\n## A\n\n## B\n\nb\n";
    assert_eq!(
        fixed(empty, By::Headings, "0", "a"),
        "# T\n\n## A\n\na\n\n## B\n\nb\n"
    );
}

#[test]
fn lines_keep_the_ending_they_had() {
    let body = MONTH.replace('\n', "\r\n");
    let said = fixed(&body, By::Days, "0", "a\nb");
    assert_eq!(said.matches('\n').count(), said.matches("\r\n").count());
}

#[test]
fn words_that_would_swallow_the_next_entry_are_refused() {
    for said in [
        "```\nnever closed",
        "~~~",
        "<!-- never closed",
        "<pre>",
        "<script>",
    ] {
        assert_eq!(
            corrected(MONTH, By::Days, at("0"), said),
            Err(Unchanged::Breaks),
            "{said}"
        );
    }
    assert!(corrected(MONTH, By::Days, at("1"), "```\nlast one").is_ok());
}

#[test]
fn words_that_would_swallow_the_notes_of_the_last_entry_are_refused() {
    let noted = format!("{MONTH}\n> [!IDEA] blue\n> One\n\n> [!IDEA]\n> Two -->\n");
    for said in ["```\nnever closed", "<!-- never closed"] {
        assert_eq!(
            corrected(&noted, By::Days, at("1"), said),
            Err(Unchanged::Breaks),
            "{said}"
        );
    }
    for said in ["Other.", "```\nclosed\n```", "- a", "> [!IDEA]\n> Three"] {
        let made = fixed(&noted, By::Days, "1", said);
        assert!(made.ends_with("> [!IDEA]\n> Two -->\n"), "{made}");
    }
}

#[test]
fn a_piece_goes_alone_and_a_day_with_its_last() {
    assert_eq!(
        without(MONTH, By::Days, at("0.1")).unwrap(),
        MONTH.replace("> [!IDEA] 2026-12-31 10:11 · pink\n> Buy stamps\n\n", "")
    );
    assert_eq!(
        without(MONTH, By::Days, at("1.0")).unwrap(),
        MONTH.replace("\n## Day 30\n\nLast.\n", "")
    );
}

#[test]
fn a_whole_entry_goes_with_its_heading() {
    let doc = "# T\n\nIntro\n\n## A\n\na\n\n## B\n\nb\n";
    assert_eq!(
        without(doc, By::Headings, at("1")).unwrap(),
        "# T\n\nIntro\n\n## B\n\nb\n"
    );
    assert_eq!(
        without(doc, By::Headings, at("1.0")).unwrap(),
        "# T\n\nIntro\n\n## A\n\n## B\n\nb\n"
    );
    assert_eq!(
        without(doc, By::Headings, at("0")).unwrap(),
        "# T\n\n## A\n\na\n\n## B\n\nb\n"
    );
}

#[test]
fn what_goes_is_shown_as_it_is_written() {
    assert_eq!(
        shown(MONTH, By::Days, at("1")).unwrap(),
        "## Day 30\n\nLast."
    );
    assert_eq!(
        shown(MONTH, By::Days, at("0.1")).unwrap(),
        "> [!IDEA] 2026-12-31 10:11 · pink\n> Buy stamps"
    );
    assert_eq!(
        shown(MONTH, By::Days, at("1.0")).unwrap(),
        "## Day 30\n\nLast."
    );
    assert_eq!(
        shown("# T\n\n## A\n\na\n", By::Headings, at("0.0")).unwrap(),
        "a"
    );
}

#[test]
fn a_place_the_document_has_not_is_gone() {
    for one in ["2", "0.3"] {
        assert_eq!(
            corrected(MONTH, By::Days, at(one), "x"),
            Err(Unchanged::Gone)
        );
        assert_eq!(without(MONTH, By::Days, at(one)), Err(Unchanged::Gone));
        assert_eq!(shown(MONTH, By::Days, at(one)), Err(Unchanged::Gone));
    }
}

#[test]
fn words_that_only_look_open_are_written() {
    for said in [
        "$$\nx",
        ":::idea\nx",
        "<details>",
        "<div>",
        "- a",
        "| a |\n| - |",
    ] {
        assert!(corrected(MONTH, By::Days, at("0"), said).is_ok(), "{said}");
    }
}

#[test]
fn words_after_some_already_left_open_are_still_corrected() {
    let open = MONTH.replace("Mine.", "<!-- mine");
    assert_eq!(
        fixed(&open, By::Days, "0.0", "Mine."),
        "# December\n\n## Day 31\n\nMine.\n\n## Day 30\n\nLast.\n"
    );
}

#[test]
fn a_title_or_a_day_written_inside_a_day_goes_under_it() {
    let said = "Walk.\n## Day 3\nCinema.\n# Night\n## Evening\n```\n## Day 2\n```";
    let kept = "Walk.\n### Day 3\nCinema.\n### Night\n## Evening\n```\n## Day 2\n```";
    let left = fixed(MONTH, By::Days, "1", said);
    assert_eq!(left, MONTH.replace("Last.", kept));
    assert_eq!(entries(&left, By::Days).len(), 2);
}

#[test]
fn a_heading_that_names_no_day_is_corrected_with_the_day_it_is_in() {
    let body = "## Day 15\n\nMorning.\n\n## To remember\n\nThe key.\n\n## Day 14\n\nFair.\n";
    assert_eq!(
        fixed(body, By::Days, "0", "All in one."),
        "## Day 15\n\nAll in one.\n\n## Day 14\n\nFair.\n"
    );
}

#[test]
fn of_two_days_with_one_number_only_the_one_named_changes() {
    let body = "# May\n\n## Day 16\n\nFirst.\n\n## Day 16\n\nSecond.\n";
    assert_eq!(
        fixed(body, By::Days, "1", "Other."),
        body.replace("Second.", "Other.")
    );
    assert_eq!(
        without(body, By::Days, at("0")).unwrap(),
        "# May\n\n## Day 16\n\nSecond.\n"
    );
}

#[test]
fn a_note_inside_a_list_or_a_fence_goes_with_the_words_it_is_in() {
    let body =
        "## Day 16\n\n- Fair\n\n  > [!IDEA] pink\n  > inside\n\n```\n> [!IDEA] blue\n> code\n```\n";
    assert_eq!(
        fixed(body, By::Days, "0.0", "Gone."),
        "## Day 16\n\nGone.\n"
    );
}

#[test]
fn a_signed_piece_ends_at_the_next_note_or_signature() {
    let body = MONTH.replace(
        "Done.",
        "Done.\n\nMine, but after it.\n\n> [!IDEA] blue\n> Two\n\n**2026-12-31 12:00** · Other\n\nMore.",
    );
    assert_eq!(
        without(&body, By::Days, at("0.2")).unwrap(),
        body.replace(
            "**2026-12-31 11:30** · Helper\n\nDone.\n\nMine, but after it.\n\n",
            ""
        )
    );
    assert_eq!(
        without(&body, By::Days, at("0.4")).unwrap(),
        body.replace("\n\n**2026-12-31 12:00** · Other\n\nMore.", "")
    );
}

#[test]
fn the_words_of_a_day_go_and_its_heading_its_notes_and_the_rest_stay() {
    let said = without_words(MONTH, By::Days, 0).unwrap();
    assert_eq!(
        said,
        "# December\n\n## Day 31\n\n> [!IDEA] 2026-12-31 10:11 · pink\n> Buy stamps\n\n## Day 30\n\nLast.\n"
    );
}

#[test]
fn what_is_shown_of_the_words_is_exactly_what_goes_from_the_document() {
    let shown = shown_words(MONTH, By::Days, 0).unwrap();
    assert_eq!(shown, "Mine.\n\n**2026-12-31 11:30** · Helper\n\nDone.");
    let kept = without_words(MONTH, By::Days, 0).unwrap();
    let mut left: Vec<&str> = kept.lines().filter(|one| !one.is_empty()).collect();
    left.extend(shown.lines().filter(|one| !one.is_empty()));
    left.sort_unstable();
    let mut all: Vec<&str> = MONTH.lines().filter(|one| !one.is_empty()).collect();
    all.sort_unstable();
    assert_eq!(left, all);
}

#[test]
fn the_words_go_from_a_day_written_with_windows_endings() {
    let body = MONTH.replace('\n', "\r\n");
    let said = without_words(&body, By::Days, 0).unwrap();
    let lf = without_words(MONTH, By::Days, 0).unwrap();
    assert_eq!(said, lf.replace('\n', "\r\n"));
}

#[test]
fn a_day_with_no_notes_or_with_only_notes_has_no_words_to_take_alone() {
    let only = "# December\n\n## Day 31\n\n> [!IDEA] blue\n> One\n";
    for (body, entry) in [(MONTH, 1), (only, 0)] {
        assert_eq!(
            without_words(body, By::Days, entry),
            Err(Unchanged::Whole),
            "{body}"
        );
        assert_eq!(
            shown_words(body, By::Days, entry),
            Err(Unchanged::Whole),
            "{body}"
        );
    }
}

#[test]
fn the_words_of_a_day_the_document_has_not_are_gone() {
    assert_eq!(without_words(MONTH, By::Days, 2), Err(Unchanged::Gone));
    assert_eq!(shown_words(MONTH, By::Days, 2), Err(Unchanged::Gone));
}

fn sheets() -> Vec<(&'static str, Vec<&'static str>, &'static str, &'static str)> {
    let bread = "> [!IDEA] 2026-12-20 09:30 · teal\n> Bread";
    let trip = "> [!IDEA] 2026-12-21 10:15 · coral\n> July   \n>\n> and a map";
    let milk = "> [!IDEA] 2026-12-22 08:00 · lime · right\n> Milk, ñandú y 🚀";
    let windows = "> [!IDEA] 2026-12-21 10:15 · coral\r\n> July   \r\n>\r\n> and a map";
    vec![
        ("# Ideas", vec![bread, trip, milk], "\n\n", "\n"),
        ("# Ideas", vec![windows, windows], "\r\n\r\n", "\r\n"),
        ("# Ideas", vec![bread, milk, bread, bread], "\n\n", "\n"),
        (
            "---\nview: notes\n---\n\n# Ideas\n\nLoose,   with spaces.\n\n```\n> [!IDEA] pink\n> code\n```",
            vec![bread, "> [!IDEA] pink\n> ~~~\n> left open", milk],
            "\n\n",
            "\n",
        ),
        (
            "# Ideas",
            vec![
                "> [!idea] 2026-12-20 09:30 · teal\n>no space",
                "  > [!Idea] 2026-12-21 10:15 · coral\n  > indented",
                "> [!IDEA]\n> no heading",
                "> [!IDEA] Groceries\n> a lazy line\ngoes on",
                "> [!IDEA] 2026-12-21 · pink",
                "> [!IDEA] blue\n> One\n\nLoose after it.",
            ],
            "\n\n",
            "\n",
        ),
        ("# Ideas", vec![bread, windows, milk], "\n\n", "\n"),
        ("# Ideas", vec![bread, trip, milk], "\n\n\n", "\n"),
        ("\u{feff}# Ideas", vec![bread, trip, milk], "\n\n", ""),
        ("# Ideas", vec![bread, trip, milk], "\n\n", "\n\n\n"),
    ]
}

fn whole(head: &str, ideas: &[&str], between: &str, end: &str) -> String {
    let each: Vec<&str> = std::iter::once(head).chain(ideas.iter().copied()).collect();
    format!("{}{end}", each.join(between))
}

// The first entry of a sheet is what it says before its notes, when it says something.
fn first_note(body: &str) -> usize {
    let all = entries(body, By::Notes);
    all.iter().position(|one| one.heading.is_some()).unwrap()
}

#[test]
fn not_a_byte_changes_around_the_note_that_does() {
    for (head, ideas, between, end) in sheets() {
        let body = whole(head, &ideas, between, end);
        let from = first_note(&body);
        for nth in 0..ideas.len() {
            let mut left = ideas.clone();
            left.remove(nth);
            let place = At {
                entry: from + nth,
                piece: None,
            };
            assert_eq!(
                without(&body, By::Notes, place).unwrap(),
                whole(head, &left, between, end)
            );
            for to in [
                Changed::default(),
                Changed {
                    text: Some("Other\n\nwords"),
                    titled: true,
                    ..Changed::default()
                },
                Changed {
                    text: Some(""),
                    ..Changed::default()
                },
                Changed {
                    hue: Some(Some("blue")),
                    ..Changed::default()
                },
            ] {
                let made = changed(&body, By::Notes, place, &to).unwrap();
                let start = whole(head, &ideas[..nth], between, between);
                let rest = whole("", &ideas[nth + 1..], between, end);
                assert!(made.starts_with(&start) && made.ends_with(&rest), "{made}");
                let its = &made[start.len()..made.len() - rest.len()];
                match to == Changed::default() {
                    true => assert_eq!(its, ideas[nth]),
                    false => assert!(
                        its != ideas[nth] || to.text == Some("") || its.contains("blue"),
                        "{its}"
                    ),
                }
            }
        }
    }
}

#[test]
fn not_a_byte_changes_around_the_day_or_the_section_that_does() {
    let day = "# May\r\n\r\n\r\n## Day 3\nGlued.\n> [!IDEA] pink\n> note\n\n\n## Day 2\r\n\r\nTwo.  \r\n\r\n## Day 1\n\nOne.\n\n\n";
    for by in [By::Days, By::Headings] {
        for (id, was) in [
            ("0.0", "Glued."),
            ("1", "Two.  "),
            ("1.0", "Two.  "),
            ("2", "One."),
        ] {
            assert_eq!(fixed(day, by, id, "Else"), day.replace(was, "Else"), "{id}");
        }
        assert_eq!(
            without(day, by, at("1")).unwrap(),
            day.replace("## Day 2\r\n\r\nTwo.  \r\n\r\n", "")
        );
        assert_eq!(
            without(day, by, at("2")).unwrap(),
            day.replace("\r\n\r\n## Day 1\n\nOne.", "")
        );
        assert_eq!(
            without_words(day, by, 0).unwrap(),
            day.replace("Glued.\n", "\n")
        );
    }
}

#[test]
fn words_put_under_a_heading_with_none_take_nothing_from_what_follows() {
    let bare = "# T\n\n## A\n## B\n\n\n\n## C\n";
    assert_eq!(
        fixed(bare, By::Headings, "0", "a"),
        "# T\n\n## A\n\na\n\n## B\n\n\n\n## C\n"
    );
    assert_eq!(
        fixed(bare, By::Headings, "1", "b"),
        "# T\n\n## A\n## B\n\nb\n\n\n\n## C\n"
    );
    assert_eq!(
        fixed(bare, By::Headings, "2", "c"),
        "# T\n\n## A\n## B\n\n\n\n## C\n\nc\n"
    );
}

#[test]
fn what_was_apart_from_what_goes_is_not_joined_when_it_does() {
    let glued = "# T\n\nOne\n> [!IDEA] pink\n> note\n\nTwo\n";
    assert_eq!(
        without(glued, By::Headings, at("0.1")).unwrap(),
        "# T\n\nOne\n\nTwo\n"
    );
}

#[test]
fn a_colour_changes_alone_and_the_title_of_a_note_is_never_lost() {
    let hue = |sheet: &str, hue: Option<&str>, text: Option<&str>| {
        let to = Changed {
            text,
            hue: Some(hue),
            titled: true,
        };
        changed(sheet, By::Notes, at("0"), &to).unwrap()
    };
    let dated = "> [!IDEA] 2026-12-20 09:30 · Teal · left\n>no space\n";
    assert_eq!(
        hue(dated, Some("blue"), None),
        dated.replace("Teal", "blue")
    );
    assert_eq!(hue(dated, None, None), dated.replace("Teal · ", ""));
    let plain = "> [!IDEA] 2026-12-20\n> a\n";
    assert_eq!(
        hue(plain, Some("blue"), Some("b")),
        "> [!IDEA] 2026-12-20 · blue\n> b\n"
    );
    let titled = "> [!IDEA] Groceries\n> milk\n";
    assert_eq!(hue(titled, None, None), titled);
    assert_eq!(
        hue(titled, Some("blue"), None),
        "> [!IDEA] blue\n> Groceries\n> milk\n"
    );
    assert_eq!(
        hue(titled, Some("blue"), Some("bread")),
        "> [!IDEA] blue\n> Groceries\n> bread\n"
    );
    let words = |text: &str| {
        let to = Changed {
            text: Some(text),
            titled: true,
            ..Changed::default()
        };
        changed(titled, By::Notes, at("0"), &to).unwrap()
    };
    assert_eq!(words("bread"), "> [!IDEA] Groceries\n> bread\n");
    assert_eq!(words(""), "> [!IDEA] Groceries\n");
    for (body, id) in [(MONTH, "0"), (MONTH, "0.0"), (":::idea\na\n:::\n", "0.0")] {
        let to = Changed {
            hue: Some(Some("blue")),
            ..Changed::default()
        };
        assert_eq!(
            changed(body, By::Days, at(id), &to),
            Err(Unchanged::NotANote),
            "{body}"
        );
    }
}

#[test]
fn the_title_of_a_note_is_told_apart_from_its_words() {
    let sheet = "> [!IDEA] Groceries\n> milk\n\n> [!IDEA] Alone\n\n> [!IDEA] teal\n> One\n";
    let all = entries(sheet, By::Notes);
    let said: Vec<_> = all.iter().map(|one| one.pieces[0].apart()).collect();
    assert_eq!(
        said,
        [
            (Some("Groceries"), "milk"),
            (Some("Alone"), ""),
            (None, "One")
        ]
    );
    assert_eq!(all[2].pieces[0].hue(), Some("teal"));
}

#[test]
fn the_id_of_a_note_outlives_every_change_made_to_it() {
    use crate::entry_names::{Led, named, telling};
    let text = |said| Changed {
        text: Some(said),
        titled: true,
        ..Changed::default()
    };
    let hue = |hue| Changed {
        hue: Some(hue),
        ..Changed::default()
    };
    let changes = [
        text("Other words"),
        text("Other words again"),
        hue(Some("violet")),
        hue(None),
        text(""),
        text("Back"),
    ];
    let mut lost = Vec::new();
    for (sheet, (head, ideas, between, end)) in sheets().into_iter().enumerate() {
        let first = whole(head, &ideas, between, end);
        let from = first_note(&first);
        for nth in 0..ideas.len() {
            let place = At {
                entry: from + nth,
                piece: None,
            };
            let mut body = first.clone();
            let mut led = Led::default();
            let mut read = named(&body, By::Notes, &led, None, None);
            let ids: Vec<String> = read.named.iter().map(|one| one.id.clone()).collect();
            let id = read.of(place).unwrap().id.clone();
            for (step, to) in changes.iter().enumerate() {
                body = changed(&body, By::Notes, place, to)
                    .unwrap_or_else(|why| panic!("{why:?} {to:?} {body}"));
                let seen = read.seen.clone();
                read = telling(&body, By::Notes, &led, seen.as_ref());
                if let Some(news) = &read.news {
                    led.told(news);
                }
                let led_to = read.found(&id).map(|one| one.at);
                if led_to != Some(place) {
                    lost.push((sheet, nth, step, led_to));
                }
                for (at, other) in ids.iter().enumerate().filter(|(_, one)| **one != id) {
                    let led_to = read.found(other).map(|one| one.at);
                    assert_eq!(led_to, read.named.get(at).map(|one| one.at), "{body}");
                }
            }
        }
    }
    assert!(lost.is_empty(), "{lost:?}");
}

#[test]
fn the_words_of_an_entry_put_back_in_it_change_nothing() {
    let days =
        "# December\n\n## 3\n\nmorning\n\n\nnoon\n\n### At night\n\nmore\n\n## 4\n\n- a\n- b\n";
    let notes = "# Ideas\n\nLoose.\n\n> [!IDEA] Groceries\n> milk\n>\n> eggs\n\n> [!IDEA] 2026-12-22 08:00 · lime\n> bread\n";
    let pages = "# Book\n\nbefore\n\n## One\n\nfirst\n\n\n\nsecond\n\n## Two\n\nlast";
    for (body, by) in [
        (days, By::Days),
        (notes, By::Notes),
        (pages, By::Headings),
        (&pages.replace('\n', "\r\n"), By::Headings),
    ] {
        for (entry, one) in entries(body, by).iter().enumerate() {
            let pieces = (0..one.pieces.len()).map(Some);
            for piece in pieces.chain([None]) {
                let at = At { entry, piece };
                let said = words(body, by, at).unwrap();
                assert_eq!(put(by, &said), said);
                let to = Changed {
                    text: Some(&said),
                    titled: true,
                    ..Changed::default()
                };
                let now = changed(body, by, at, &to);
                assert_eq!(now.as_deref(), Ok(body), "{at:?} {said:?}");
            }
        }
    }
}

#[test]
fn words_woven_in_an_entry_change_only_the_lines_that_changed() {
    let among = "# B\r\n\r\n## One\r\n\r\n    code\r\n\r\nfirst  \r\nnext\nlast\n\n\n\n> [!IDEA] n\n>note\n\nsecond  \n\n\n## Two\n\nt";
    let day = "# December\n\n## 3\n\nMine.\n\n> [!IDEA] 2026-12-26 10:11 · pink\n> Buy\n\n**2026-12-26 11:30** · Helper\n\nDone.\n\n## 4\n\nb\n";
    let notes = "# Ideas\n\nLoose.\n\n> [!IDEA] Groceries\n>milk\n>\n>  eggs\n\n> [!IDEA] o\n>o\n";
    let cases = [
        (among, By::Headings, "0", "next", "next, mine"),
        (among, By::Headings, "0", "second", "second, mine"),
        (among, By::Headings, "0", "last", "last\nand\nmore"),
        (among, By::Headings, "0", "next\n", ""),
        (day, By::Days, "0", "Mine.", "Mine, more."),
        (day, By::Days, "0", "Done.", "Done.\n\nAnd more."),
        (notes, By::Notes, "1", "milk", "oat milk"),
        (notes, By::Notes, "1", "eggs", "eggs\nbread"),
    ];
    for (body, by, id, from, to) in cases {
        let was = words(body, by, at(id)).unwrap();
        assert!(was.contains(from), "{was:?}");
        let now = woven(body, by, at(id), &was.replacen(from, to, 1));
        let now = now.unwrap_or_else(|why| panic!("{why:?} {from:?} {was:?}"));
        let lines =
            |text: &str| -> Vec<String> { text.split_inclusive('\n').map(str::to_owned).collect() };
        let (before, after) = (lines(body), lines(&now));
        let kept = crate::merge::shared(&before, &after).len();
        let touched = from.trim_end().lines().count();
        assert!(
            kept + touched >= before.len(),
            "{from:?}\n{body:?}\n{now:?}"
        );
        assert_eq!(words(&now, by, at(id)).unwrap(), was.replacen(from, to, 1));
        // The blanks that end an entry are not in the words of a page.
        let back = woven(&now, by, at(id), &was).unwrap();
        let back = back.replace("second\n", "second  \n");
        assert_eq!(back, body);
    }
}

#[test]
fn words_that_would_not_all_be_in_their_entry_are_refused() {
    let body = "# B\n\n## One\n\nfirst\n\n## Two\n\nt\n";
    for said in [
        "first\n\n## Sub\n\nx",
        "```\nnever closed",
        "Top\n===\n\nfirst",
    ] {
        let now = woven(body, By::Headings, at("0"), said);
        assert_eq!(now, Err(Unchanged::Breaks), "{said:?}");
    }
    assert_eq!(
        woven(body, By::Headings, at("0"), " "),
        Err(Unchanged::NotANote)
    );
    let with = woven(
        "# B\n\n## One\n\n## Two\n\nt\n",
        By::Headings,
        at("0"),
        "in",
    );
    assert_eq!(with.as_deref(), Ok("# B\n\n## One\n\nin\n\n## Two\n\nt\n"));
}
