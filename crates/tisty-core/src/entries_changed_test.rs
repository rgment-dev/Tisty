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
