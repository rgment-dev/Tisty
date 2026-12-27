use super::*;
use crate::diary_day::{self, DayAt};

const MONTH: &str = "# December\n\nWhat this month was.\n\n## Saturday 26\n\nWords of mine.\n\n> [!IDEA] 2026-12-26 10:11 · pink · right\n> Buy stamps\n> and paper\n\nMore of mine.\n\n**2026-12-26 11:30** · Helper\n\nWhat it did.\n\nAnd went on.\n\n## Shopping\n\nBread.\n\n## Friday 25\n\n```md\n## Thursday 24\n```\n\n## Friday 25\n";

type Told = (Option<String>, Vec<(PieceKind, String)>);

fn told(body: &str, by: By) -> Vec<Told> {
    entries(body, by)
        .into_iter()
        .map(|one| {
            let pieces = one.pieces.into_iter().map(|one| (one.kind, one.text));
            (one.heading, pieces.collect())
        })
        .collect()
}

fn named(said: &str) -> Option<String> {
    Some(said.to_owned())
}

fn words(said: &str) -> (PieceKind, String) {
    (PieceKind::Words, said.to_owned())
}

#[test]
fn a_month_is_cut_by_its_days_and_each_day_by_who_wrote_it() {
    assert_eq!(
        told(MONTH, By::Days),
        [
            (None, vec![words("What this month was.")]),
            (
                named("Saturday 26"),
                vec![
                    words("Words of mine."),
                    (PieceKind::Note, "Buy stamps\nand paper".to_owned()),
                    words("More of mine."),
                    (
                        PieceKind::Signed,
                        "**2026-12-26 11:30** · Helper\n\nWhat it did.\n\nAnd went on.\n\n## Shopping\n\nBread.".to_owned()
                    ),
                ]
            ),
            (named("Friday 25"), vec![words("```md\n## Thursday 24\n```")]),
            (named("Friday 25"), vec![]),
        ]
    );
}

#[test]
fn a_day_says_which_it_is_and_a_piece_who_wrote_it_and_when() {
    let all = entries(MONTH, By::Days);
    let days: Vec<_> = all.iter().map(|one| one.day).collect();
    assert_eq!(days, [None, Some(26), Some(25), Some(25)]);
    let said: Vec<_> = all[1]
        .pieces
        .iter()
        .map(|one| (one.via.as_deref(), one.at.as_deref()))
        .collect();
    assert_eq!(
        said,
        [
            (None, None),
            (None, Some("2026-12-26 10:11")),
            (None, None),
            (Some("Helper"), Some("2026-12-26 11:30")),
        ]
    );
}

#[test]
fn a_day_is_read_as_it_is_corrected_and_struck() {
    for body in [MONTH.to_owned(), MONTH.replace('\n', "\r\n")] {
        let days = entries(&body, By::Days);
        let days: Vec<_> = days.iter().filter(|one| one.day.is_some()).collect();
        let places = diary_day::places(days.iter().filter_map(|one| one.day));
        for (day, at) in days.iter().zip(places) {
            let of = |kind| day.pieces.iter().filter(move |one| one.kind == kind);
            let mine: Vec<_> = day
                .pieces
                .iter()
                .filter(|one| one.kind != PieceKind::Note)
                .map(|one| one.text.as_str())
                .collect();
            assert_eq!(diary_day::words(&body, at), Some(mine.join("\n\n")));
            for (nth, one) in of(PieceKind::Signed).enumerate() {
                let left = diary_day::struck(&body, at, &body, nth).unwrap();
                assert!(body.replace("\r\n", "\n").contains(&one.text));
                assert!(!left.replace("\r\n", "\n").contains(&one.text));
            }
            assert_eq!(
                diary_day::struck(&body, at, &body, of(PieceKind::Signed).count()),
                None
            );
            assert_eq!(
                diary_day::unstuck(&body, at, &body, of(PieceKind::Note).count()),
                None
            );
        }
        assert_eq!(days.len(), diary_day::cuts(&body).len());
    }
    let first = DayAt { day: 26, nth: 0 };
    assert!(diary_day::unstuck(MONTH, first, MONTH, 0).is_some());
}

#[test]
fn a_sheet_of_ideas_is_cut_by_its_notes_as_they_are_moved() {
    let body = "---\nview: notes\nbrainstorm: on\n---\n\n# Brainstorm\n\n> [!IDEA] 2026-12-26 10:11 · pink\n> One\n\n> [!IDEA] 2026-12-25 09:00 · blue\n> ```\n> > [!IDEA] not one\n> ```\n\nLoose words.\n";
    let all = entries(body, By::Notes);
    let ideas = brainstorm::ideas_on(body);
    assert_eq!(all.len(), 2);
    for (one, idea) in all.iter().zip(&ideas) {
        assert_eq!(one.heading.as_ref(), Some(&idea.heading));
        assert_eq!(one.pieces.len(), 1);
        assert_eq!(one.pieces[0].kind, PieceKind::Note);
        assert_eq!(one.pieces[0].text, idea.text);
    }
    assert_eq!(all[0].pieces[0].at.as_deref(), Some("2026-12-26 10:11"));
    assert_eq!(all[1].lines, 10..body.lines().count());
}

#[test]
fn any_other_document_is_cut_at_every_heading_but_its_title() {
    let body = "---\ntags: [a]\n---\n\n# Trip\n\nBefore.\n\n## The *bus*\n\n**2026-12-26 11:30** · Helper\n\n### Seats\n\n> [!IDEA]\n> Window\n\nUnder it\n--------\n\n#### Deep\n\n> # Quoted\n";
    assert_eq!(
        told(body, By::Headings),
        [
            (None, vec![words("Before.")]),
            (
                named("The bus"),
                vec![words("**2026-12-26 11:30** · Helper")]
            ),
            (named("Seats"), vec![(PieceKind::Note, "Window".to_owned())]),
            (named("Under it"), vec![]),
            (named("Deep"), vec![words("> # Quoted")]),
        ]
    );
}

#[test]
fn a_first_heading_that_is_no_title_is_an_entry_and_an_empty_document_has_none() {
    assert_eq!(
        told("## One\n\nWords.\n", By::Headings),
        [(named("One"), vec![words("Words.")])]
    );
    assert_eq!(
        told("Words.\n\n# One\n", By::Headings),
        [(None, vec![words("Words.")]), (named("One"), vec![])]
    );
    for empty in ["", "\n\n", "# Only a title\n", "---\ntags: [a]\n---\n"] {
        for by in [By::Days, By::Notes, By::Headings] {
            assert_eq!(entries(empty, by), [], "{empty:?} {by:?}");
        }
    }
}

#[test]
fn every_line_with_words_is_in_one_piece() {
    let sheet = "# Notes\n\nAbove.\n\n> [!IDEA] x\n> One\n\nBetween.\n\n> [!IDEA] y\n> Two\n";
    let plain = "# T\n\na\n\n***\n\n- b\n\n## C\n\n[d]: https://e.example\n\n> [!IDEA]\n> f\n\ng\n";
    for (body, by, apart) in [
        (MONTH, By::Days, 4),
        (sheet, By::Notes, 1),
        (plain, By::Headings, 2),
    ] {
        let all = entries(body, by);
        let mut seen = vec![0; body.lines().count()];
        for at in all.iter().flat_map(|one| &one.pieces) {
            seen[at.lines.clone()].iter_mut().for_each(|one| *one += 1);
        }
        let out: Vec<_> = body
            .lines()
            .zip(&seen)
            .filter(|(line, times)| !line.trim().is_empty() && **times == 0)
            .collect();
        assert_eq!(out.len(), apart, "{out:?}");
        assert!(seen.iter().all(|times| *times < 2));
    }
}

#[test]
fn what_an_entry_is_comes_from_the_type_and_then_from_how_it_is_seen() {
    use crate::policy::{DIARY, DOC, IDEAS};
    assert_eq!(By::of(DIARY, MONTH), By::Days);
    assert_eq!(By::of(IDEAS, "# Ideas\n"), By::Notes);
    assert_eq!(By::of(DOC, "---\nview: notes\n---\n"), By::Notes);
    assert_eq!(By::of(DOC, "# Trip\n"), By::Headings);
}

#[test]
fn a_note_says_all_its_words_however_it_is_written() {
    let said = |note: &str| {
        let body = format!("# December\n\n## Day 26\n\n{note}\n\nAfter.\n");
        let all = entries(&body, By::Days);
        assert_eq!(all[0].pieces.len(), 2, "{all:?}");
        assert_eq!(all[0].pieces[1].text, "After.");
        let one = &all[0].pieces[0];
        assert_eq!(one.kind, PieceKind::Note);
        (one.text.clone(), one.at.clone())
    };
    let words = |said: &str| (said.to_owned(), None);
    assert_eq!(said("> [!IDEA] Buy stamps"), words("Buy stamps"));
    assert_eq!(said("> [!idea] Buy\n> stamps"), words("Buy\nstamps"));
    assert_eq!(said("> [!IDEA] pink\n> Buy stamps"), words("Buy stamps"));
    assert_eq!(
        said(":::idea\n\nBuy stamps\n\n> quoted\n\n:::"),
        words("Buy stamps\n\n> quoted")
    );
}

#[test]
fn a_document_of_nothing_but_headings_is_read_in_one_go() {
    let body = "## a\n".repeat(100_000);
    let from = std::time::Instant::now();
    assert_eq!(entries(&body, By::Headings).len(), 100_000);
    assert!(from.elapsed().as_secs() < 20, "{:?}", from.elapsed());
}

#[test]
fn an_entry_says_how_deep_its_heading_is() {
    let levels = |body: &str, by| {
        let all = entries(body, by).into_iter();
        all.map(|one| one.level).collect::<Vec<_>>()
    };
    let deep =
        "# T\n\nw\n\n# One\n\n## Two\n\nThree\n---\n\n### 3\n\n#### 4\n\n##### 5\n\n###### 6\n";
    let said = [1, 2, 2, 3, 4, 5, 6].map(Some);
    assert_eq!(levels(deep, By::Headings), [&[None], &said[..]].concat());
    assert_eq!(levels(MONTH, By::Days), [None, Some(2), Some(2), Some(2)]);
    assert_eq!(levels("> [!IDEA] pink\n> n\n", By::Notes), [None]);
}

#[test]
fn a_mark_inside_code_a_quote_or_a_widget_opens_no_entry() {
    let body = "## One\n\n````md\n```\n## In code\n```\n````\n\n> ## Quoted\n\n```widget\n## In a widget\n```\n\n    ## Indented\n\n## Two\n";
    let all = entries(body, By::Headings);
    let said: Vec<_> = all.iter().map(|one| one.heading.as_deref()).collect();
    assert_eq!(said, [Some("One"), Some("Two")]);
}

#[test]
fn a_heading_inside_a_day_or_a_note_stays_in_it() {
    let day = "# December\n\n## Day 26\n\n### Morning\n\nw\n\n## Shopping\n\nb\n";
    assert_eq!(
        told(day, By::Days),
        [(
            named("Day 26"),
            vec![words("### Morning\n\nw\n\n## Shopping\n\nb")]
        )]
    );
    let note = "> [!IDEA] pink\n> ## Big\n> n\n";
    assert_eq!(
        told(note, By::Notes),
        [(
            named("pink"),
            vec![(PieceKind::Note, "## Big\nn".to_owned())]
        )]
    );
}

#[test]
fn the_bytes_of_a_piece_are_its_text_in_any_line_ending() {
    for ending in ["\n", "\r\n"] {
        let body = format!("\u{feff}{MONTH}\nñandú").replace('\n', ending);
        let mut seen = 0;
        for piece in entries(&body, By::Days).iter().flat_map(|one| &one.pieces) {
            let raw = &body[bytes(&body, &piece.lines)];
            let lines: Vec<&str> = body.lines().collect();
            assert_eq!(
                raw.replace("\r\n", "\n"),
                lines[piece.lines.clone()].join("\n")
            );
            assert_eq!(raw, raw.trim_end_matches(['\r', '\n']));
            seen += 1;
        }
        assert!(seen > 3);
    }
    assert_eq!(bytes("a\n", &(5..6)), 2..2);
}
