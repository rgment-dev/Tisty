use super::*;
use crate::entries_changed::attack::{at, made_up, places, rolls};

const SHEET: &str = "---\nview: notes\n---\n\n# Ideas\n\nLoose.\n\n> [!IDEA] 2026-12-20 09:30 · teal\n> Bread\n\n\n> [!IDEA] Groceries\n>tight  \n\n> [!IDEA] lime\n> Rye\n";
const MONTH: &str = "# 2026-12\n\n## Tuesday 29\n\nMine.\n\n> [!IDEA] pink\n> First\n\nMore.\n\n## Monday 28\n\nOther.\n\n> [!IDEA] lime\n> Second\n";
const PAPER: &str = "# T\n\nOpening.\n\n## A\n\na\n\n### A one\n\na1\n\n## B\n\nb\n\n> [!IDEA] pink\n> n\n\n## C\n\nc\n";

fn moved(body: &str, by: By, at: At, before: Option<At>) -> Result<String, Unplaced> {
    super::moved(body, by, at, before).map(|one| one.whole)
}

fn added(body: &str, by: By, new: &New<'_>, before: Option<At>) -> Result<(String, At), Unplaced> {
    super::added(body, by, new, before).map(|(one, at)| (one.whole, at))
}

fn taken(body: &str, by: By, all: &[At]) -> Result<String, Unplaced> {
    super::taken(body, by, all).map(|one| one.whole)
}

fn back(was: &str, by: By, all: &[At], now: &str) -> Result<(String, Vec<At>), Unplaced> {
    super::back(was, by, all, now).map(|(one, left)| (one.whole, left))
}

fn told(body: &str, by: By) -> Vec<String> {
    let all = entries(body, by);
    all.iter()
        .map(|one| {
            let texts: Vec<&str> = one.pieces.iter().map(|one| one.text.as_str()).collect();
            [one.heading.as_deref().unwrap_or("-"), &texts.join("|")].join(": ")
        })
        .collect()
}

fn lines_of(body: &str) -> Vec<&str> {
    let mut all: Vec<&str> = body
        .split('\n')
        .map(|one| one.strip_suffix('\r').unwrap_or(one))
        .filter(|one| !one.trim().is_empty())
        .collect();
    all.sort_unstable();
    all
}

#[test]
fn a_note_goes_before_another_or_after_them_all_byte_for_byte() {
    let up = moved(SHEET, By::Notes, at("3"), Some(at("1"))).unwrap();
    assert_eq!(
        up,
        "---\nview: notes\n---\n\n# Ideas\n\nLoose.\n\n> [!IDEA] lime\n> Rye\n\n> [!IDEA] 2026-12-20 09:30 · teal\n> Bread\n\n\n> [!IDEA] Groceries\n>tight  \n"
    );
    let last = moved(SHEET, By::Notes, at("2"), None).unwrap();
    assert!(
        last.ends_with("> Rye\n\n> [!IDEA] Groceries\n>tight  \n"),
        "{last:?}"
    );
    let ended = "# T\n\n> [!IDEA] pink\n> a\n\n> [!IDEA] lime\n>b  \n";
    let ended = ["---\nview: notes\n---\n\n", ended].concat();
    let last = moved(&ended, By::Notes, at("0"), None).unwrap();
    assert!(last.ends_with(">b  \n\n> [!IDEA] pink\n> a\n"), "{last:?}");
    for (one, before) in [("2", Some("2")), ("2", Some("3")), ("3", None)] {
        let same = moved(SHEET, By::Notes, at(one), before.map(at));
        assert_eq!(same.as_deref(), Ok(SHEET), "{one} {before:?}");
    }
}

#[test]
fn a_section_goes_with_those_under_it_and_never_takes_those_of_another() {
    let down = moved(PAPER, By::Headings, at("1"), Some(at("4"))).unwrap();
    assert_eq!(
        told(&down, By::Headings),
        ["-: Opening.", "B: b|n", "A: a", "A one: a1", "C: c"]
    );
    for (one, before, why) in [
        ("1", Some("2"), Unplaced::Nowhere),
        ("3", Some("2"), Unplaced::Nowhere),
        ("3", Some("0"), Unplaced::Nowhere),
        ("0", None, Unplaced::Fixed),
        ("3.0", None, Unplaced::Fixed),
        ("3.1", Some("1"), Unplaced::Nowhere),
        ("9", None, Unplaced::Gone),
        ("1", Some("9"), Unplaced::Gone),
    ] {
        let said = moved(PAPER, By::Headings, at(one), before.map(at));
        assert_eq!(said, Err(why), "{one} {before:?}");
    }
}

#[test]
fn a_day_stays_by_its_date_and_its_notes_move_between_days() {
    assert_eq!(moved(MONTH, By::Days, at("0"), None), Err(Unplaced::Fixed));
    let to = moved(MONTH, By::Days, at("0.1"), Some(at("1.1"))).unwrap();
    assert_eq!(
        to,
        "# 2026-12\n\n## Tuesday 29\n\nMine.\n\nMore.\n\n## Monday 28\n\nOther.\n\n> [!IDEA] pink\n> First\n\n> [!IDEA] lime\n> Second\n"
    );
    let end = moved(MONTH, By::Days, at("0.1"), None).unwrap();
    assert!(end.contains("Mine.\n\nMore.\n\n> [!IDEA] pink\n> First\n\n## Monday 28"));
}

#[test]
fn an_entry_that_comes_is_written_as_those_of_its_document() {
    let new = New {
        heading: Some("Shop"),
        text: "one\n\ntwo",
        hue: None,
    };
    let (whole, place) = added(SHEET, By::Notes, &new, Some(at("2"))).unwrap();
    assert_eq!(place, at("2"));
    assert_eq!(
        whole,
        SHEET.replace(
            "> [!IDEA] Groceries",
            "> [!IDEA] Shop\n> one\n>\n> two\n\n> [!IDEA] Groceries"
        )
    );
    let hued = New {
        hue: Some("teal"),
        ..new
    };
    let (whole, place) = added(SHEET, By::Notes, &hued, None).unwrap();
    assert_eq!(place, at("4"));
    assert_eq!(
        whole,
        format!("{SHEET}\n> [!IDEA] teal\n> Shop\n> one\n>\n> two\n")
    );

    let teal = New {
        heading: Some("teal"),
        ..new
    };
    let (whole, _) = added(SHEET, By::Notes, &teal, None).unwrap();
    assert!(whole.ends_with("\n> [!IDEA]\n> teal\n> one\n>\n> two\n"));

    let (whole, place) = added(PAPER, By::Headings, &new, Some(at("2"))).unwrap();
    assert_eq!(place, at("2"));
    assert!(whole.contains("a\n\n### Shop\n\none\n\ntwo\n\n### A one"));
    let deeper = New {
        text: "one\n\n### Under\n\nit",
        ..new
    };
    let (whole, _) = added(PAPER, By::Headings, &deeper, None).unwrap();
    assert!(whole.ends_with("c\n\n## Shop\n\none\n\n### Under\n\nit\n"));
    for text in ["one\n\n## Another", "```\nopen", "one\n\n# Top"] {
        let said = added(PAPER, By::Headings, &New { text, ..new }, Some(at("3")));
        assert_eq!(said, Err(Unplaced::Breaks), "{text}");
    }
    let (whole, _) = added("# T\n", By::Headings, &new, None).unwrap();
    assert_eq!(whole, "# T\n\n## Shop\n\none\n\ntwo\n");
    assert_eq!(added(MONTH, By::Days, &new, None), Err(Unplaced::Fixed));
}

#[test]
fn several_go_at_once_and_come_back_as_they_were() {
    let all = [at("3"), at("1")];
    let left = taken(SHEET, By::Notes, &all).unwrap();
    assert_eq!(
        told(&left, By::Notes),
        ["-: Loose.", "Groceries: Groceries\ntight"]
    );
    assert_eq!(
        back(SHEET, By::Notes, &all, &left),
        Ok((SHEET.to_owned(), Vec::new()))
    );
    assert_eq!(
        taken(SHEET, By::Notes, &[at("1"), at("1.0")]),
        Err(Unplaced::Nowhere)
    );
    assert_eq!(
        taken(SHEET, By::Notes, &[at("1"), at("8")]),
        Err(Unplaced::Gone)
    );
}

#[test]
fn what_was_written_meanwhile_stays_when_they_come_back() {
    let all = [at("1"), at("3")];
    let left = taken(SHEET, By::Notes, &all).unwrap();
    let since = left.replace("Loose.", "Looser.") + "\n> [!IDEA] cyan\n> New\n";
    let (whole, lost) = back(SHEET, By::Notes, &all, &since).unwrap();
    assert!(lost.is_empty());
    assert_eq!(
        told(&whole, By::Notes),
        [
            "-: Looser.",
            "2026-12-20 09:30 · teal: Bread",
            "Groceries: Groceries\ntight",
            "lime: Rye",
            "cyan: New"
        ]
    );

    let days = [at("0.1"), at("1")];
    let left = taken(MONTH, By::Days, &days).unwrap();
    let since = left.replace("Mine.", "Mine, longer.");
    let (whole, lost) = back(MONTH, By::Days, &days, &since).unwrap();
    assert!(lost.is_empty());
    assert!(whole.contains("## Monday 28\n\nOther.\n\n> [!IDEA] lime\n> Second\n"));
    assert!(whole.contains("> [!IDEA] pink\n> First\n"));

    let gone = back(
        MONTH,
        By::Days,
        &[at("0.1")],
        "# 2026-12\n\n## Monday 28\n\nOther.\n",
    );
    let (whole, lost) = gone.unwrap();
    assert_eq!(whole, "# 2026-12\n\n## Monday 28\n\nOther.\n");
    assert_eq!(lost, [at("0.1")]);
}

#[test]
fn a_day_goes_whole_with_its_last_piece_and_comes_back_whole() {
    let all = [at("1.0"), at("1.1")];
    let left = taken(MONTH, By::Days, &all).unwrap();
    assert!(!left.contains("Monday 28"));
    assert_eq!(
        back(MONTH, By::Days, &all, &left),
        Ok((MONTH.to_owned(), Vec::new()))
    );
    let since = left.replace("More.", "More and more.");
    let (whole, lost) = back(MONTH, By::Days, &all, &since).unwrap();
    assert!(lost.is_empty());
    assert!(whole.ends_with("## Monday 28\n\nOther.\n\n> [!IDEA] lime\n> Second\n"));
}

#[test]
fn fuzz_what_moves_goes_whole_and_nothing_else_does() {
    let mut roll = rolls(4242);
    let (mut done, mut refused) = (0, 0);
    let mut wrong = Vec::new();
    for _ in 0..150 {
        let (_, body) = made_up(&mut roll);
        for by in [By::Notes, By::Headings, By::Days] {
            let all = entries(&body, by);
            let all = places(&all);
            for one in &all {
                let before = match roll(4) {
                    0 => None,
                    _ => Some(all[roll(all.len())]),
                };
                match moved(&body, by, *one, before) {
                    Ok(whole) => {
                        done += 1;
                        if lines_of(&whole) != lines_of(&body) {
                            wrong.push(format!("{body:?} {by:?} {one:?} {before:?} -> {whole:?}"));
                        }
                    }
                    Err(Unplaced::Breaks) => refused += 1,
                    Err(_) => {}
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(3)]
    );
    assert!(done > refused, "{done} done, {refused} refused");
}

#[test]
fn fuzz_what_is_taken_out_comes_back_beside_what_was_written_since() {
    let mut roll = rolls(777);
    let (mut done, mut lost) = (0, 0);
    let mut wrong = Vec::new();
    for _ in 0..150 {
        let (_, body) = made_up(&mut roll);
        for by in [By::Notes, By::Headings, By::Days] {
            let all = places(&entries(&body, by));
            if all.is_empty() {
                continue;
            }
            let mut some: Vec<At> = (0..=roll(3)).map(|_| all[roll(all.len())]).collect();
            some.sort_by_key(|one| (one.entry, one.piece));
            some.dedup();
            let Ok(left) = taken(&body, by, &some) else {
                continue;
            };
            if back(&body, by, &some, &left) != Ok((body.clone(), Vec::new())) {
                wrong.push(format!("not as it was: {body:?} {by:?} {some:?}"));
            }
            let since = format!("{}\n\nAdded since.\n", left.trim_end_matches(['\r', '\n']));
            let (whole, stay) = back(&body, by, &some, &since).unwrap();
            let mut expected = lines_of(&body);
            expected.push("Added since.");
            expected.sort_unstable();
            match stay.is_empty() {
                true => {
                    done += 1;
                    if lines_of(&whole) != expected {
                        wrong.push(format!("{body:?} {by:?} {some:?} -> {whole:?}"));
                    }
                }
                false => {
                    lost += 1;
                    let kept = lines_of(&since);
                    let has = lines_of(&whole);
                    if !kept.iter().all(|one| has.contains(one)) {
                        wrong.push(format!("lost: {body:?} {by:?} {some:?} -> {whole:?}"));
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(3)]
    );
    assert!(done > lost, "{done} back, {lost} not");
}

#[test]
fn words_nobody_named_stay_when_the_ones_before_them_go() {
    let signed = "# 2026-12\n\n## Tuesday 29\n\n**2026-12-29 11:30** · Helper\n\nTheirs.\n\n> [!IDEA] pink\n> First\n\nMore.\n";
    let paper = "# T\n\n## A\n\nfirst\n\n> [!IDEA] pink\n> n\n\nMore.\n\n## B\n\nb\n";
    let opening = "# T\n\nfirst\n\n> [!IDEA] pink\n> n\n\nMore.\n\n## B\n\nb\n";
    let mut lost = Vec::new();
    for (body, by) in [
        (MONTH, By::Days),
        (signed, By::Days),
        (paper, By::Headings),
        (opening, By::Headings),
    ] {
        let left = taken(body, by, &[at("0.0"), at("0.1")]).unwrap();
        if !left.contains("More.") {
            lost.push(left);
        }
    }
    assert_eq!(lost, Vec::<String>::new());
}

#[test]
fn fuzz_only_what_was_named_goes() {
    let mut roll = rolls(99);
    let mut wrong = Vec::new();
    for _ in 0..600 {
        let (_, body) = made_up(&mut roll);
        for by in [By::Notes, By::Headings, By::Days] {
            let all = entries(&body, by);
            let places = places(&all);
            if places.is_empty() {
                continue;
            }
            let mut some: Vec<At> = (0..=roll(3)).map(|_| places[roll(places.len())]).collect();
            some.sort_by_key(|one| (one.entry, one.piece));
            some.dedup();
            let Ok(left) = taken(&body, by, &some) else {
                continue;
            };
            let named = |line: usize| {
                some.iter().any(|at| {
                    let one = &all[at.entry];
                    let piece = at
                        .piece
                        .filter(|_| by != By::Notes || one.heading.is_none());
                    let its = piece.map_or(&one.lines, |nth| &one.pieces[nth].lines);
                    // A day goes with the last of its pieces.
                    its.contains(&line) || (by == By::Days && line == one.lines.start)
                })
            };
            let has = lines_of(&left);
            let mut stay = body.lines().enumerate().filter(|(nth, _)| !named(*nth));
            if stay.any(|(_, one)| !one.trim().is_empty() && !has.contains(&one)) {
                wrong.push(format!("{body:?} {by:?} {some:?} -> {left:?}"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(3)]
    );
}

#[test]
fn what_is_there_already_does_not_come_back_twice() {
    for (body, by, one) in [(SHEET, By::Notes, "2"), (PAPER, By::Headings, "1")] {
        let (whole, _) = back(body, by, &[at(one)], body).unwrap();
        assert_eq!(whole, body);
    }
}

#[test]
fn a_day_begun_again_is_not_there_twice_when_the_one_that_went_comes_back() {
    let all = [at("0")];
    let left = taken(MONTH, By::Days, &all).unwrap();
    let since = left.replace("## Monday 28", "## Tuesday 29\n\nAnew.\n\n## Monday 28");
    let (whole, _) = back(MONTH, By::Days, &all, &since).unwrap();
    assert!(whole.contains("Anew.") && whole.contains("Mine."));
    assert_eq!(whole.matches("## Tuesday 29").count(), 1, "{whole:?}");
}

#[test]
fn what_stays_when_another_goes_is_still_what_it_was() {
    let signed = "# 2026-12\n\n## Tuesday 29\n\n**2026-12-29 11:30** · Helper\n\nTheirs.\n\n> [!IDEA] pink\n> First\n\nMine.\n";
    let mut wrong = Vec::new();
    for (body, by, one, stays) in [
        (signed, By::Days, "0.1", "Mine."),
        ("## A\n\na\n\n# Big\n\nb\n", By::Headings, "0", "b"),
        (
            "> [!IDEA] pink\n> n\n\n---\nstatus: open\n---\n\nb\n",
            By::Headings,
            "0.0",
            "b",
        ),
    ] {
        let heading = |body: &str| {
            let all = entries(body, by);
            let mut its = all
                .iter()
                .flat_map(|one| one.pieces.iter().map(move |piece| (&one.heading, piece)));
            let found = its.find(|(_, piece)| piece.text == stays);
            found.map(|(heading, piece)| (heading.clone(), piece.via.clone()))
        };
        let left = taken(body, by, &[at(one)]).unwrap_or_else(|_| body.to_owned());
        if heading(&left) != heading(body) {
            wrong.push(left);
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn a_note_that_comes_holds_all_of_its_words_whatever_parts_its_lines() {
    let new = New {
        heading: Some("Shop"),
        text: "one\r\rtwo",
        hue: None,
    };
    let (whole, _) = added("---\nview: notes\n---\n", By::Notes, &new, None).unwrap();
    let drawn = tisty_markdown::read(&whole);
    assert_eq!(drawn.blocks().len(), 2, "{whole:?}");
}

#[test]
fn a_document_with_no_last_line_end_keeps_the_ones_it_has() {
    let body = "# T\r\n\r\n## A\r\n\r\na\r\n\r\n## B\r\n\r\nb";
    let new = New {
        heading: Some("N"),
        text: "one\ntwo",
        hue: None,
    };
    let (whole, _) = added(body, By::Headings, &new, None).unwrap();
    let last = moved(body, By::Headings, at("0"), None).unwrap();
    let mixed = |one: &str| one.replace("\r\n", "").contains('\n');
    assert_eq!((mixed(&whole), mixed(&last)), (false, false), "{whole:?}");
}

#[test]
fn fuzz_what_comes_touches_no_byte_before_or_after_it() {
    let texts = [
        "x",
        "one\n\n- two",
        "\tcode",
        "> q",
        "```\nf\n```",
        "```\nopen",
        "### Sub\n\ns",
        "<!-- open",
        "***",
        "> [!IDEA] pink\n> in",
        "words\n---",
        "[a]: b",
    ];
    let headings = [None, Some("New"), Some("Same"), Some("teal"), Some("C#")];
    let mut roll = rolls(31);
    let mut done = 0;
    for _ in 0..300 {
        let (_, body) = made_up(&mut roll);
        for by in [By::Notes, By::Headings] {
            let all = entries(&body, by);
            let before = (roll(3) > 0 && !all.is_empty()).then(|| At {
                entry: roll(all.len()),
                piece: None,
            });
            let new = New {
                heading: headings[roll(headings.len())],
                text: texts[roll(texts.len())],
                hue: None,
            };
            let Ok((whole, _)) = added(&body, by, &new, before) else {
                continue;
            };
            done += 1;
            let line = before.map(|at| all[at.entry].lines.start);
            let from = line.map_or(body.len(), |line| Lines::of(&body).begins(line));
            assert!(
                whole.starts_with(body[..from].trim_end()) && whole.ends_with(&body[from..]),
                "{body:?} {before:?} {new:?} -> {whole:?}"
            );
        }
    }
    assert!(done > 200, "{done}");
}

#[test]
fn each_entry_is_told_from_where_it_was() {
    let here = |one: &str| From::Here(at(one));
    let placed = super::moved(PAPER, By::Headings, at("3"), Some(at("1"))).unwrap();
    let heads: Vec<(From, At)> = placed.from;
    for (from, to) in [
        ("1", "2"),
        ("2", "3"),
        ("3", "1"),
        ("3.1", "1.1"),
        ("4", "4"),
    ] {
        assert!(
            heads.contains(&(here(from), at(to))),
            "{from} to {to}: {heads:?}"
        );
    }
    let new = New {
        heading: Some("N"),
        text: "n",
        hue: None,
    };
    let (placed, _) = super::added(PAPER, By::Headings, &new, Some(at("3"))).unwrap();
    assert!(placed.from.contains(&(From::New, at("3"))));
    assert!(placed.from.contains(&(here("3"), at("4"))));
    let left = super::taken(PAPER, By::Headings, &[at("1"), at("3")]).unwrap();
    assert!(left.from.contains(&(here("4"), at("2"))));
    for since in [left.whole.clone(), left.whole + "\nMore.\n"] {
        let (placed, _) = super::back(PAPER, By::Headings, &[at("1"), at("3")], &since).unwrap();
        assert!(placed.from.contains(&(From::Back(at("3")), at("3"))));
        assert!(
            placed.from.contains(&(here("2"), at("4"))),
            "{:?}",
            placed.from
        );
    }
}
