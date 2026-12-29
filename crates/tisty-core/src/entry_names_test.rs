use super::*;
use crate::event::{DeviceId, DocAdd, Entered, Event, Op, Said};
use crate::model::DocId;
use crate::state::State;

const SHEET: &str = "# Sheet\n\n> [!IDEA] 2026-12-26 10:11 · pink\n> Buy stamps\n\n> [!IDEA] 2026-12-26 10:12 · blue\n> Call home\n\n> [!IDEA]\n> No name\n";
const BOOK: &str =
    "# Book\n\nBefore.\n\n## Aims\n\nLearn.\n\n## Notes\n\nOne.\n\n## Notes\n\nTwo.\n";
const MONTH: &str = "# December\n\n## Saturday 26\n\nWords of mine.\n\n> [!IDEA] 2026-12-26 10:11 · pink · right\n> Buy stamps\n\n**2026-12-26 11:30** · Helper\n\nWhat it did.\n\n## Friday 25\n\nBread.\n";

/// What both computers hold of the document in the log.
#[derive(Debug, Clone, Default, PartialEq)]
struct Log {
    led: Led,
    latest: Option<String>,
    told: Vec<Entered>,
}

/// One computer: what it last saw, over a log both share.
#[derive(Default)]
struct Desk {
    seen: Option<Seen>,
}

impl Desk {
    /// A body it wrote, or one that came with the log already telling of it.
    fn reads(&mut self, body: &str, by: By, log: &mut Log) -> Reading {
        let read = telling(body, by, &log.led, self.seen.as_ref());
        if let Some(news) = &read.news {
            log.led.told(news);
            log.told.push(news.clone());
        }
        log.latest = Some(crate::docs::print_of_text(body));
        self.seen = read.seen.clone();
        read
    }
}

/// One that never saw the document and finds it as the log tells it.
fn elsewhere(body: &str, by: By, log: &Log) -> Reading {
    named(body, by, &log.led, log.latest.as_deref(), None)
}

fn anew(body: &str, by: By) -> Reading {
    elsewhere(body, by, &Log::default())
}

fn whole(read: &Reading) -> Vec<&str> {
    let all = read.named.iter().filter(|one| one.at.piece.is_none());
    all.map(|one| one.id.as_str()).collect()
}

fn says<'a>(body: &'a str, by: By, read: &Reading, id: &str) -> Option<&'a str> {
    let at = read.found(id)?.at;
    let entry = &entries(body, by)[at.entry];
    let lines = match at.piece {
        Some(nth) => &entry.pieces[nth].lines,
        None => &entry.lines,
    };
    Some(body[crate::entries::bytes(body, lines)].trim())
}

#[test]
fn two_computers_give_every_entry_the_same_id_with_nothing_written_or_told() {
    for (body, by) in [
        (SHEET, By::Notes),
        (BOOK, By::Headings),
        (MONTH, By::Days),
        ("", By::Days),
    ] {
        let here = anew(body, by);
        let there = anew(&body.replace('\n', "\r\n"), by);
        let ids = |read: &Reading| {
            read.named
                .iter()
                .map(|one| (one.at.entry, one.at.piece, one.id.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&here), ids(&there));
        assert!(here.news.is_none() && there.news.is_none());
        let one_each: BTreeSet<&str> = here.named.iter().map(|one| one.id.as_str()).collect();
        assert_eq!(one_each.len(), here.named.len(), "{body}");
        for id in one_each {
            assert_eq!(id.len(), 10, "{id}");
            assert!(id.starts_with('e') && At::read(id).is_none(), "{id}");
        }
    }
}

#[test]
fn an_id_outlives_the_colour_the_heading_and_the_place_of_its_entry() {
    let cases = [
        (SHEET, SHEET.replace("pink", "green"), By::Notes, 0),
        (
            SHEET,
            SHEET.replace("Buy stamps", "Buy paper"),
            By::Notes,
            0,
        ),
        (SHEET, SHEET.replace("No name", "Still none"), By::Notes, 2),
        (BOOK, BOOK.replace("Aims", "Goals"), By::Headings, 1),
        (BOOK, BOOK.replace("Learn.", "Rest."), By::Headings, 1),
        (BOOK, BOOK.replace("## Aims", "### Aims"), By::Headings, 1),
        (BOOK, BOOK.replace("Two.", "Three."), By::Headings, 3),
        (
            BOOK,
            BOOK.replace("## Aims", "## Notes\n\nNew.\n\n## Aims"),
            By::Headings,
            3,
        ),
        (
            MONTH,
            MONTH.replace("Friday 25", "Thursday 24"),
            By::Days,
            1,
        ),
    ];
    for (was, now, by, nth) in cases {
        let (mut desk, mut log) = (Desk::default(), Log::default());
        let first = desk.reads(was, by, &mut log);
        let id = whole(&first)[nth].to_owned();
        let then = desk.reads(&now, by, &mut log);
        let had = entries(was, by).len();
        let moved = nth + entries(&now, by).len() - had;
        assert_eq!(
            then.found(&id).map(|one| one.at.entry),
            Some(moved),
            "{now}"
        );
        assert_eq!(whole(&then)[moved], id, "it is still shown by it: {now}");
        let other = elsewhere(&now, by, &log);
        assert_eq!(
            other.found(&id).map(|one| one.at.entry),
            Some(moved),
            "elsewhere: {now}"
        );
    }
}

#[test]
fn an_id_whose_entry_went_leads_nowhere_and_never_to_the_one_in_its_place() {
    let (mut desk, mut log) = (Desk::default(), Log::default());
    let first = desk.reads(BOOK, By::Headings, &mut log);
    let ids: Vec<String> = whole(&first).into_iter().map(str::to_owned).collect();

    let left = BOOK.replace("## Notes\n\nOne.\n\n", "");
    let then = desk.reads(&left, By::Headings, &mut log);
    assert!(then.found(&ids[2]).is_none());
    assert_eq!(
        says(&left, By::Headings, &then, &ids[3]),
        Some("## Notes\n\nTwo.")
    );

    let more = format!("{left}\n## Notes\n\nThree.\n");
    let then = desk.reads(&more, By::Headings, &mut log);
    assert!(then.found(&ids[2]).is_none());
    assert_eq!(
        says(&more, By::Headings, &then, &ids[3]),
        Some("## Notes\n\nTwo.")
    );
    let new = whole(&then)[3].to_owned();
    assert!(!ids.contains(&new));
    let elsewhere = elsewhere(&more, By::Headings, &log);
    assert_eq!(whole(&elsewhere), whole(&then));
}

#[test]
fn an_entry_that_changed_its_name_and_its_words_at_once_is_not_guessed() {
    let (mut desk, mut log) = (Desk::default(), Log::default());
    let id = whole(&desk.reads(BOOK, By::Headings, &mut log))[1].to_owned();
    let now = BOOK.replace("## Aims\n\nLearn.", "## Costs\n\nTen.");
    assert!(
        desk.reads(&now, By::Headings, &mut log)
            .found(&id)
            .is_none()
    );
}

#[test]
fn an_entry_taken_out_and_put_back_has_its_id_again() {
    let (mut desk, mut log) = (Desk::default(), Log::default());
    let id = whole(&desk.reads(SHEET, By::Notes, &mut log))[0].to_owned();
    let without = SHEET.replace("> [!IDEA] 2026-12-26 10:11 · pink\n> Buy stamps\n\n", "");
    assert!(
        desk.reads(&without, By::Notes, &mut log)
            .found(&id)
            .is_none()
    );
    let back = desk.reads(SHEET, By::Notes, &mut log);
    assert_eq!(back.found(&id).map(|one| one.at.entry), Some(0));

    desk.reads(&without, By::Notes, &mut log);
    let other = SHEET.replace("Buy stamps", "Something else");
    let then = desk.reads(&other, By::Notes, &mut log);
    assert!(then.found(&id).is_none(), "another one under its name");
}

#[test]
fn a_new_entry_under_a_name_another_left_behind_is_told_apart_from_it() {
    let (mut desk, mut log) = (Desk::default(), Log::default());
    let id = whole(&desk.reads(BOOK, By::Headings, &mut log))[1].to_owned();
    desk.reads(&BOOK.replace("Aims", "Goals"), By::Headings, &mut log);
    let now = format!("{}\n## Aims\n\nOther.\n", BOOK.replace("Aims", "Goals"));
    let then = desk.reads(&now, By::Headings, &mut log);
    assert_eq!(
        says(&now, By::Headings, &then, &id),
        Some("## Goals\n\nLearn.")
    );
    let new = whole(&then)[4].to_owned();
    assert_ne!(new, id);
    let elsewhere = elsewhere(&now, By::Headings, &log);
    assert_eq!(
        says(&now, By::Headings, &elsewhere, &new),
        Some("## Aims\n\nOther.")
    );
}

#[test]
fn a_note_keeps_its_id_on_another_day_and_with_the_type_gone() {
    let (mut desk, mut log) = (Desk::default(), Log::default());
    let first = desk.reads(MONTH, By::Days, &mut log);
    let note = first
        .of(At {
            entry: 0,
            piece: Some(1),
        })
        .unwrap()
        .id
        .clone();
    let day = whole(&first)[1].to_owned();
    let stuck = "> [!IDEA] 2026-12-26 10:11 · pink · right\n> Buy stamps\n\n";
    let moved = format!("{}\n{stuck}", MONTH.replace(stuck, ""));
    let then = desk.reads(&moved, By::Days, &mut log);
    assert_eq!(then.found(&note).unwrap().at.entry, 1);

    desk.reads(MONTH, By::Days, &mut log);
    let plain = desk.reads(MONTH, By::Headings, &mut log);
    assert_eq!(
        says(MONTH, By::Headings, &plain, &day),
        Some("## Friday 25\n\nBread.")
    );
    let again = desk.reads(MONTH, By::Days, &mut log);
    assert_eq!(whole(&again)[1], day);
}

#[test]
fn the_print_of_an_entry_changes_only_with_that_entry() {
    let first = anew(BOOK, By::Headings);
    let now = BOOK.replace("Learn.", "Rest.").replace("Before.", "After.");
    let then = anew(&now, By::Headings);
    let prints = |read: &Reading| -> Vec<String> {
        let all = read.named.iter().filter(|one| one.at.piece.is_none());
        all.map(|one| one.print.clone()).collect()
    };
    let (was, is) = (prints(&first), prints(&then));
    assert_ne!(was[0], is[0]);
    assert_ne!(was[1], is[1]);
    assert_eq!(was[2..], is[2..]);
}

#[test]
fn an_id_told_ahead_of_its_words_waits_for_them_and_is_not_told_back() {
    let (mut here, mut there) = (Desk::default(), Desk::default());
    let mut log = Log::default();
    let id = whole(&here.reads(BOOK, By::Headings, &mut log))[1].to_owned();
    there.reads(BOOK, By::Headings, &mut log);
    let now = BOOK.replace("Aims", "Goals");
    here.reads(&now, By::Headings, &mut log);
    let told = log.clone();

    let latest = log.latest.as_deref();
    let behind = named(BOOK, By::Headings, &log.led, latest, there.seen.as_ref());
    assert!(behind.seen.is_none() && behind.news.is_none());
    assert_eq!(
        says(BOOK, By::Headings, &behind, &id),
        Some("## Aims\n\nLearn.")
    );
    assert_eq!(log, told);
    let level = there.reads(&now, By::Headings, &mut log);
    assert_eq!(
        says(&now, By::Headings, &level, &id),
        Some("## Goals\n\nLearn.")
    );
    assert_eq!(log, told);
}

#[test]
fn one_that_never_saw_the_document_takes_no_new_entry_for_an_old_one_that_was_renamed() {
    let (mut here, mut log) = (Desk::default(), Log::default());
    let id = whole(&here.reads(BOOK, By::Headings, &mut log))[1].to_owned();
    let renamed = BOOK.replace("Aims", "Goals");
    here.reads(&renamed, By::Headings, &mut log);

    let now = format!("{renamed}\n## Aims\n\nOther.\n");
    log.latest = Some(crate::docs::print_of_text(&now));
    let mut fresh = Desk::default();
    let read = fresh.reads(&now, By::Headings, &mut log);
    let goals = Some("## Goals\n\nLearn.");
    assert_eq!(says(&now, By::Headings, &read, &id), goals);
    assert_ne!(whole(&read)[4], id);
    let back = here.reads(&now, By::Headings, &mut log);
    assert_eq!(says(&now, By::Headings, &back, &id), goals);
    assert_eq!(whole(&back), whole(&read));

    let shared = format!("{renamed}\n## Goals\n\nOther.\n\n## Aims\n\nMore.\n");
    let mut told = Log {
        latest: None,
        ..log.clone()
    };
    told.led.print = "older".into();
    let read = Desk::default().reads(&shared, By::Headings, &mut told);
    assert!(read.found(&id).is_none(), "two are called so now");
}

// Each renamed it its own way, the person kept one side, and the last word in the log may be the other's.
#[test]
fn two_computers_that_renamed_one_entry_at_once_end_with_its_id_on_the_one_that_stayed() {
    let ways = [
        BOOK.replace("Aims", "Goals"),
        BOOK.replace("Aims", "Targets"),
    ];
    for (first, last) in [(0, 1), (1, 0)] {
        for stays in 0..2 {
            let mut desks = [Desk::default(), Desk::default()];
            let mut log = Log::default();
            let id = whole(&desks[0].reads(BOOK, By::Headings, &mut log))[1].to_owned();
            desks[1].reads(BOOK, By::Headings, &mut log);

            let mut apart = [log.clone(), log.clone()];
            for nth in 0..2 {
                desks[nth].reads(&ways[nth], By::Headings, &mut apart[nth]);
            }
            log = met(&log, &apart[first], &apart[last]);

            settles(&mut desks, &ways[stays], &mut log);
            for desk in &mut desks {
                let read = desk.reads(&ways[stays], By::Headings, &mut log);
                let said = says(&ways[stays], By::Headings, &read, &id).unwrap();
                assert!(said.ends_with("Learn."), "{said}");
            }
        }
    }
}

// Two logs that went apart, one said after the other: only what each told since is told again.
fn met(both: &Log, first: &Log, last: &Log) -> Log {
    let mut log = both.clone();
    for one in [first, last] {
        for news in &one.told[both.told.len()..] {
            log.led.told(news);
            log.told.push(news.clone());
        }
        log.latest.clone_from(&one.latest);
    }
    log
}

fn settles(desks: &mut [Desk; 2], body: &str, log: &mut Log) {
    for round in 0.. {
        let before = log.told.len();
        for desk in desks.iter_mut() {
            desk.reads(body, By::Headings, log);
        }
        if log.told.len() == before {
            return;
        }
        assert!(round < 4, "they go on answering each other: {:?}", log.led);
    }
}

// A person at two desks, any change in any order: an id never leads to words it was not given for.
// Only a name one gave while the other was away, to an entry the other never saw, may be given twice.
#[test]
fn whatever_two_computers_do_an_id_never_leads_to_another_entry_and_the_log_comes_to_rest() {
    let (mut led, mut twice) = (0, 0);
    for seed in 1..100u64 {
        let mut roll = rolls(seed);
        let mut desks = [Desk::default(), Desk::default()];
        let mut given = [BTreeMap::new(), BTreeMap::new()];
        let mut log = Log::default();
        // Every entry says a word of its own that never changes, so a wrong one is told at once.
        let mut sheet: Vec<(usize, usize, usize)> = (0..4).map(|nth| (nth % 3, nth, 0)).collect();
        let mut next = sheet.len();
        for _ in 0..12 {
            // Whoever writes has read what stands, and only then changes it.
            let which = roll(2);
            desks[which].reads(&written(&sheet), By::Headings, &mut log);
            change(&mut sheet, &mut next, &mut roll);
            let body = written(&sheet);
            // The other one is often away, and finds several changes at once when it is back.
            let back = roll(3) == 0;
            for desk in [which, 1 - which].into_iter().take(1 + usize::from(back)) {
                let read = desks[desk].reads(&body, By::Headings, &mut log);
                let shown = whole(&read);
                let apart: BTreeSet<&&str> = shown.iter().collect();
                assert_eq!(apart.len(), shown.len(), "seed {seed}: one id, two entries");
                for (nth, id) in shown.into_iter().enumerate() {
                    given[desk].entry(id.to_owned()).or_insert(sheet[nth].1);
                }
                for (id, own) in &given[desk] {
                    let Some(said) = says(&body, By::Headings, &read, id) else {
                        continue;
                    };
                    led += 1;
                    if !said.contains(&format!("word{own}.")) {
                        let other = given[1 - desk].get(id);
                        assert!(
                            other.is_some_and(|other| other != own),
                            "seed {seed}: {id} was given for word{own} and leads to {said:?}"
                        );
                        twice += 1;
                    }
                }
            }
            if back {
                settles(&mut desks, &body, &mut log);
            }
        }
    }
    assert!(led > 5_000 && twice * 50 < led, "{twice} of {led}");
}

// Both write without seeing each other, their logs meet in any order and one body stands: the join when there
// is one, or the side the person keeps.
#[test]
fn two_computers_that_wrote_at_once_meet_with_every_id_on_its_entry_or_on_none() {
    let (mut stayed, mut lost, mut joined) = (0, 0, 0);
    for seed in 1..300u64 {
        let mut roll = rolls(seed);
        let mut desks = [Desk::default(), Desk::default()];
        let mut log = Log::default();
        let base: Vec<(usize, usize, usize)> = (0..5).map(|nth| (nth % 4, nth, 0)).collect();
        let body = written(&base);
        let first = desks[0].reads(&body, By::Headings, &mut log);
        desks[1].reads(&body, By::Headings, &mut log);
        let given: Vec<String> = whole(&first).into_iter().map(str::to_owned).collect();

        let mut logs = [log.clone(), log.clone()];
        let mut bodies = [body.clone(), body.clone()];
        for nth in 0..2 {
            let (mut sheet, mut next) = (base.clone(), 10 * (nth + 1));
            for _ in 0..=roll(2) {
                change(&mut sheet, &mut next, &mut roll);
                bodies[nth] = written(&sheet);
                desks[nth].reads(&bodies[nth], By::Headings, &mut logs[nth]);
            }
        }
        let last = roll(2);
        let mut log = met(&log, &logs[1 - last], &logs[last]);
        let stands = match crate::merge::merged(&body, &bodies[0], &bodies[1]) {
            Some(whole) => {
                joined += 1;
                whole
            }
            None => bodies[roll(2)].clone(),
        };

        desks.swap(0, roll(2));
        settles(&mut desks, &stands, &mut log);
        let here = stands.matches("## ").count();
        for desk in &mut desks {
            let read = desk.reads(&stands, By::Headings, &mut log);
            let apart: BTreeSet<&str> = whole(&read).into_iter().collect();
            assert_eq!(apart.len(), here, "seed {seed}");
            for (own, id) in given.iter().enumerate() {
                let word = format!("word{own}.");
                match says(&stands, By::Headings, &read, id) {
                    Some(said) => {
                        assert!(said.contains(&word), "seed {seed}: {id} {word} {said:?}");
                        stayed += 1;
                    }
                    None => lost += usize::from(stands.contains(&word)),
                }
            }
        }
    }
    assert!(joined > 150, "{joined} joined");
    assert!(
        lost * 25 < stayed,
        "{lost} ids led nowhere, {stayed} stayed"
    );
}

fn followed(was: &str, now: &str, by: By) -> Vec<Option<String>> {
    let (mut desk, mut log) = (Desk::default(), Log::default());
    let first = desk.reads(was, by, &mut log);
    let ids: Vec<String> = whole(&first).into_iter().map(str::to_owned).collect();
    let then = desk.reads(now, by, &mut log);
    let said = |id: &String| says(now, by, &then, id).map(str::to_owned);
    ids.iter().map(said).collect()
}

#[test]
fn of_two_entries_alike_in_every_word_an_id_is_never_given_to_the_other() {
    let some = |one: &str| Some(one.to_owned());
    let twins = "## Notes\n\nOne.\n\n## Notes\n\nOne.\n";
    let edited = twins.replacen("One.", "Uno.", 1);
    assert_eq!(
        followed(twins, &edited, By::Headings),
        [some("## Notes\n\nUno."), some("## Notes\n\nOne.")]
    );
    let left = "## Notes\n\nOne.\n";
    assert_eq!(followed(twins, left, By::Headings), [None, None]);

    let notes = "> [!IDEA] Buy milk\n\n> [!IDEA] Call mom\n";
    let left = "> [!IDEA] Call mom\n";
    let call = "> [!IDEA] Call mom";
    assert_eq!(followed(notes, left, By::Notes), [None, some(call)]);

    let days = "## Saturday 26 trip\n\n## Saturday 26 party\n";
    let left = "## Saturday 26 party\n";
    assert_eq!(
        followed(days, left, By::Days),
        [None, some("## Saturday 26 party")]
    );
}

#[test]
fn a_new_entry_somewhere_else_under_an_old_name_is_not_the_old_one() {
    let was = "## Aims\n\nTBD\n\n## Costs\n\nTBD\n";
    let costs = Some("## Costs\n\nTBD".to_owned());
    for now in [
        "## Goals\n\nTBD\n\n## Costs\n\nTBD\n\n## Aims\n\nNew.\n",
        "## Costs\n\nTBD\n\n## Aims\n\nNew.\n",
    ] {
        assert_eq!(followed(was, now, By::Headings), [None, costs.clone()]);
    }
}

#[test]
fn an_id_spent_long_ago_among_hundreds_is_never_given_again() {
    let many: String = (0..400)
        .map(|nth| format!("## Name {nth}\n\nWord {nth}.\n\n"))
        .collect();
    let (mut desk, mut log) = (Desk::default(), Log::default());
    let first = desk.reads(&many, By::Headings, &mut log);
    let ids: Vec<String> = whole(&first).into_iter().map(str::to_owned).collect();
    desk.reads("", By::Headings, &mut log);
    let again = many.replace("Word", "Other");
    let then = desk.reads(&again, By::Headings, &mut log);
    assert!(ids.iter().all(|id| then.found(id).is_none()));
}

#[test]
fn what_the_log_denied_of_words_since_written_over_is_not_given_back() {
    let (mut here, mut there) = (Desk::default(), Desk::default());
    let mut log = Log::default();
    let id = whole(&here.reads(BOOK, By::Headings, &mut log))[1].to_owned();
    there.reads(BOOK, By::Headings, &mut log);
    let without = BOOK.replace("## Aims\n\nLearn.\n\n", "");
    here.reads(&without, By::Headings, &mut log);
    let again = BOOK.replace("Learn.", "Row.");
    here.reads(&again, By::Headings, &mut log);

    let since = again.replace("Two.", "Three.");
    let read = there.reads(&since, By::Headings, &mut log);
    assert!(read.found(&id).is_none());
    let back = here.reads(&since, By::Headings, &mut log);
    assert!(back.found(&id).is_none());
}

#[test]
fn a_snapshot_that_holds_other_entries_than_the_words_is_followed_and_not_trusted() {
    let (mut desk, mut log) = (Desk::default(), Log::default());
    let first = desk.reads(BOOK, By::Headings, &mut log);
    let ids: Vec<String> = whole(&first).into_iter().map(str::to_owned).collect();
    desk.seen.as_mut().unwrap().held.drain(..3);
    let then = desk.reads(BOOK, By::Headings, &mut log);
    assert_eq!(whole(&then).len(), ids.len());
    for (nth, id) in ids.iter().enumerate() {
        let at = then.found(id).map(|one| one.at.entry);
        assert!(at.is_none_or(|at| at == nth), "{nth}: {at:?}");
    }
}

// Entries that say the same few words, so many are alike: what an id leads to is still its own.
#[test]
fn among_entries_alike_an_id_leads_to_its_own_or_to_none() {
    let (mut stayed, mut lost) = (0, 0);
    for seed in 1..400u64 {
        let mut roll = rolls(seed);
        let (mut desk, mut log) = (Desk::default(), Log::default());
        let mut sheet: Vec<(usize, usize, usize)> =
            (0..6).map(|own| (roll(2), roll(2), own)).collect();
        let text = |sheet: &[(usize, usize, usize)]| -> String {
            let said = |(name, word, _): &(usize, usize, usize)| {
                format!("## Name {name}\n\nword {word}\n\n")
            };
            sheet.iter().map(said).collect()
        };
        let mut given: BTreeMap<String, usize> = BTreeMap::new();
        for step in 0..6 {
            let read = desk.reads(&text(&sheet), By::Headings, &mut log);
            for (id, (_, _, own)) in whole(&read).into_iter().zip(&sheet) {
                given.entry(id.to_owned()).or_insert(*own);
            }
            for (id, own) in &given {
                let at = sheet.iter().position(|one| one.2 == *own);
                match (read.found(id), at) {
                    (Some(found), Some(at)) if found.at.entry == at => stayed += 1,
                    (Some(found), _) => panic!(
                        "seed {seed} step {step}: {id} of {own} is {} in {sheet:?}",
                        found.at.entry
                    ),
                    (None, Some(_)) => lost += 1,
                    (None, None) => {}
                }
            }
            let at = roll(sheet.len());
            let twin = |one: &&(usize, usize, usize)| (one.0, one.1) == (sheet[at].0, sheet[at].1);
            let alone = sheet.iter().filter(twin).count() == 1;
            match roll(4) {
                0 if sheet.len() > 1 => {
                    sheet.remove(at);
                }
                1 => sheet[at].0 = roll(3),
                // Two alike that change places leave the same words.
                2 if alone => {
                    let one = sheet.remove(at);
                    sheet.insert(roll(sheet.len() + 1), one);
                }
                _ => sheet[at].1 = 10 + step,
            }
        }
    }
    assert!(lost < stayed, "{lost} led nowhere, {stayed} stayed");
}

fn written(sheet: &[(usize, usize, usize)]) -> String {
    let said = |(name, own, edit): &(usize, usize, usize)| {
        format!("## Name {name}\n\nword{own}. edit {edit}\n\n")
    };
    sheet.iter().map(said).collect()
}

fn change(
    sheet: &mut Vec<(usize, usize, usize)>,
    next: &mut usize,
    roll: &mut impl FnMut(usize) -> usize,
) {
    let at = roll(sheet.len());
    match roll(5) {
        0 if sheet.len() > 1 => {
            sheet.remove(at);
        }
        1 => {
            sheet.insert(at, (roll(3), *next, 0));
            *next += 1;
        }
        2 => sheet[at].0 = roll(4),
        3 => {
            let one = sheet.remove(at);
            sheet.insert(roll(sheet.len() + 1), one);
        }
        _ => sheet[at].2 += 1,
    }
}

fn rolls(mut seed: u64) -> impl FnMut(usize) -> usize {
    seed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    move |upto| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % upto as u64) as usize
    }
}

#[test]
fn a_document_of_nothing_but_equal_headings_is_named_without_going_over_it_twice() {
    let body = "## a\n".repeat(20_000);
    let (mut desk, mut log) = (Desk::default(), Log::default());
    desk.reads(&body, By::Headings, &mut log);
    let begun = std::time::Instant::now();
    desk.reads(&format!("## a\n{body}"), By::Headings, &mut log);
    assert!(begun.elapsed().as_secs() < 20, "{:?}", begun.elapsed());
}

fn ev(at: i64, by: &str, op: Op) -> Event {
    Event::new(
        DeviceId(by.into()),
        jiff::Timestamp::from_second(1_801_500_000 + at).unwrap(),
        op,
    )
}

fn entered(id: DocId, d: Entered) -> Op {
    Op::DocEntry { id, d }
}

fn whole_of(print: &str, from: &str, to: Option<&str>) -> Entered {
    Entered {
        print: print.into(),
        names: Some([(from.to_owned(), to.map(str::to_owned))].into()),
        still: None,
    }
}

#[test]
fn what_the_log_says_of_an_id_moves_nothing_else_and_a_build_without_it_may_skip_it() {
    let id = ulid::Ulid::generate();
    let mut add: DocAdd = serde_json::from_str(r#"{"file":"dev-0001","order":"V"}"#).unwrap();
    add.said = Some(Said::of(BOOK));
    let made = ev(0, "dev_a", Op::DocAdd { id, d: add });
    let mut plain = State::replay(std::slice::from_ref(&made));
    let one = ev(
        1,
        "dev_b",
        entered(id, whole_of("p1", "eone", Some("etwo"))),
    );
    let told = State::replay(&[made, one.clone()]);

    let led = &told.docs[&id].entries_led;
    assert_eq!(led.names["eone"].as_deref(), Some("etwo"));
    plain.docs.get_mut(&id).unwrap().entries_led = led.clone();
    assert_eq!(told.docs, plain.docs);
    assert!(one.op.is_optional() && one.op.settles());
}

#[test]
fn what_two_computers_told_at_once_is_one_or_the_other_and_never_both_mixed() {
    let mut led = Led::default();
    let one = whole_of("p1", "eone", Some("etwo"));
    let other = whole_of("p2", "ethree", None);
    led.told(&one);
    led.told(&other);
    assert_eq!(
        (led.print.as_str(), &led.names),
        ("p2", other.names.as_ref().unwrap())
    );

    let still = |names: &Names, print: &str| Entered {
        print: print.into(),
        names: None,
        still: Some(summed(names)),
    };
    led.told(&still(one.names.as_ref().unwrap(), "p3"));
    assert_eq!(led.print, "p2", "it was said of names no longer here");
    led.told(&still(other.names.as_ref().unwrap(), "p4"));
    assert_eq!(led.print, "p4");
    led.told(&Entered::default());
    assert_eq!(led.print, "p4");
}

#[test]
fn what_was_seen_is_kept_without_a_word_of_the_document_and_goes_with_it() {
    let data = tempfile::tempdir().unwrap();
    let read = anew(MONTH, By::Days);
    assert!(seen(data.path(), "dev-0001").is_none());
    keep(data.path(), "dev-0001", read.seen.as_ref().unwrap()).unwrap();
    assert_eq!(seen(data.path(), "dev-0001"), read.seen);
    let at = crate::docs::resolve(&data.path().join(SEEN), "dev-0001").unwrap();
    let said = std::fs::read_to_string(&at).unwrap();
    for word in ["Saturday", "stamps", "Helper", "Bread", "2026"] {
        assert!(!said.contains(word), "{word}");
    }
    crate::history::forget(data.path(), "dev-0001");
    assert!(!at.exists());
}
