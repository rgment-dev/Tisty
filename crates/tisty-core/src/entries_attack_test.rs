use std::collections::BTreeMap;

use super::*;
use crate::entries::bytes;

type Said = (Option<String>, Option<u8>, Vec<String>);

pub(crate) fn at(said: &str) -> At {
    At::read(said).unwrap()
}

fn said(one: &Entry) -> Said {
    let pieces = one.pieces.iter().map(|one| one.text.clone()).collect();
    (one.heading.clone(), one.level, pieces)
}

fn others(body: &str, by: By, but: usize) -> Vec<Said> {
    let all = entries(body, by);
    let all = all.iter().enumerate().filter(|(nth, _)| *nth != but);
    all.map(|(_, one)| said(one)).collect()
}

pub(crate) fn rolls(mut seed: u64) -> impl FnMut(usize) -> usize {
    move |most| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % most as u64).unwrap()
    }
}

const PIECES: &[&str] = &[
    "Plain words",
    "two\nlines",
    "tab\there  ",
    "\tcode by tab",
    "cr\rinside",
    "cr\r\rblank inside",
    "- one\n- two",
    "> quote\n> > nested",
    "```\n## 7 fenced\n> [!IDEA] pink\n> code\n```",
    "Setext\n===",
    "Under\n---",
    "## Day 3",
    "## Day 4",
    "### Deep",
    "## Same",
    "## Same",
    "> [!IDEA] 2026-12-20 09:30 · teal\n> Bread",
    "> [!IDEA] 2026-12-20 09:30 · teal\n> Bread",
    "> [!IDEA] Groceries\n> milk",
    "> [!IDEA]\n> Same",
    "> [!IDEA]\n> Same",
    ">[!idea] lime\n>tight\nlazy",
    ":::idea\nInside\n:::",
    ":::idea\n\nApart\n\n:::",
    "**2026-12-31 11:30** · Helper\n\nDone.",
    "| a |\n| - |\n| b |",
    "<div>\nhtml\n</div>",
    "<!-- closed -->",
    "***",
];

const GAPS: &[&str] = &[
    "\n",
    "\n\n",
    "\n\n",
    "\n\n",
    "\n\n\n",
    "\r\n",
    "\r\n\r\n",
    "\r\n\n",
    "\n\u{a0}\n",
    "\n\n\u{a0}\n\n",
    "\n\u{2028}\n",
    "\n\u{85}\n\n",
    "\n  \n",
    "\n\t\n\n",
    "\n\u{c}\n",
];

const HEADS: &[&str] = &[
    "",
    "# T\n\n",
    "\u{feff}# T\n\n",
    "---\ntags: a\n---\n\n# T\n\n",
    "---\r\nview: notes\r\n---\r\n\r\n",
    "T\n===\n",
];
const TAILS: &[&str] = &["", "\n", "\n\n\n", "\r\n", "\n\u{a0}", "\n\u{a0}\n"];

// One in two has nothing but common blank lines, so what breaks only by an odd one is told apart.
pub(crate) fn made_up(roll: &mut impl FnMut(usize) -> usize) -> (&'static str, String) {
    let odd = roll(2) == 1;
    let mut body = HEADS[roll(HEADS.len())].to_owned();
    let many = 1 + roll(5);
    for nth in 0..many {
        if nth > 0 {
            body.push_str(GAPS[roll(if odd { GAPS.len() } else { 8 })]);
        }
        let piece = PIECES[roll(PIECES.len())];
        body.push_str(if odd || !piece.contains('\r') {
            piece
        } else {
            "Words"
        });
    }
    body.push_str(TAILS[roll(if odd { TAILS.len() } else { 4 })]);
    (if odd { "odd" } else { "common" }, body)
}

#[derive(Default)]
struct Broken(BTreeMap<String, (usize, String)>);

impl Broken {
    fn told(&mut self, what: &str, how: String) {
        let one = self
            .0
            .entry(what.to_owned())
            .or_insert_with(|| (0, how.clone()));
        one.0 += 1;
        if how.len() < one.1.len() {
            one.1 = how;
        }
    }

    fn none(self) {
        let all: Vec<String> = self
            .0
            .iter()
            .map(|(what, (many, how))| format!("{what} ×{many}: {how}"))
            .collect();
        assert!(all.is_empty(), "\n{}", all.join("\n"));
    }
}

const BYS: [By; 3] = [By::Days, By::Notes, By::Headings];

pub(crate) fn places(all: &[Entry]) -> Vec<At> {
    let each = all.iter().enumerate();
    each.flat_map(|(entry, one)| {
        let pieces = (0..one.pieces.len()).map(Some);
        std::iter::once(None)
            .chain(pieces)
            .map(move |piece| At { entry, piece })
    })
    .collect()
}

fn place_of(all: &[Entry], at: At) -> Range<usize> {
    let (entry, piece) = found(all, at).unwrap();
    piece.map_or(entry.words..entry.lines.end, |one| one.lines.clone())
}

#[test]
fn fuzz_words_that_say_nothing_odd_touch_nothing_around_them() {
    let mut roll = rolls(0x5eed_0001);
    let mut broken = Broken::default();
    let tos = [
        Changed {
            text: Some("Other"),
            titled: true,
            ..Changed::default()
        },
        Changed {
            hue: Some(Some("blue")),
            ..Changed::default()
        },
        Changed {
            hue: Some(None),
            ..Changed::default()
        },
        Changed {
            text: Some(""),
            titled: true,
            ..Changed::default()
        },
        Changed::default(),
    ];
    for _ in 0..80 {
        let (sort, body) = made_up(&mut roll);
        for by in BYS {
            let all = entries(&body, by);
            for place in places(&all) {
                let lines = place_of(&all, place);
                // Of a whole entry, from its first words to its last; the blanks around them are not its own.
                let whole = lines.is_empty() || body[bytes(&body, &lines)].trim().is_empty();
                let said: Vec<&str> = body.lines().collect();
                let first = lines.clone().find(|one| !said[*one].trim().is_empty());
                let last = lines.clone().rfind(|one| !said[*one].trim().is_empty());
                let own = match (first, last) {
                    (Some(first), Some(last)) if !whole => bytes(&body, &(first..last + 1)),
                    _ => 0..0,
                };
                for to in &tos {
                    let made = match changed(&body, by, place, to) {
                        Ok(made) => made,
                        Err(Unchanged::Breaks) if sort == "odd" => continue,
                        Err(Unchanged::Breaks) => {
                            broken.told(
                                &format!("{sort}: refused"),
                                format!("{body:?} {by:?} {place:?} {to:?}"),
                            );
                            continue;
                        }
                        Err(_) => continue,
                    };
                    let how = format!("{body:?} {by:?} {place:?} {to:?} -> {made:?}");
                    if *to == Changed::default() {
                        if made != body {
                            broken.told(
                                &format!("{sort}: nothing changed and it is not the same"),
                                how,
                            );
                        }
                        continue;
                    }
                    if others(&made, by, place.entry) != others(&body, by, place.entry) {
                        broken.told(&format!("{sort}: others"), how.clone());
                    }
                    if own.is_empty() {
                        continue;
                    }
                    let (before, after) = (&body[..own.start], &body[own.end..]);
                    if !made.starts_with(before) {
                        broken.told(&format!("{sort}: bytes before"), how.clone());
                    }
                    if !made.ends_with(after) {
                        broken.told(&format!("{sort}: bytes after"), how);
                    } else if place.piece.is_some_and(|nth| {
                        all[place.entry].pieces[nth].kind == PieceKind::Words && to.text.is_some()
                    }) && made[before.len()..made.len() - after.len()].trim() != "Other"
                    {
                        broken.told(&format!("{sort}: bytes between"), how);
                    }
                }
            }
        }
    }
    broken.none();
}

#[test]
fn fuzz_what_is_taken_out_leaves_the_others_as_they_were() {
    let mut roll = rolls(0x5eed_0002);
    let mut broken = Broken::default();
    for _ in 0..80 {
        let (sort, body) = made_up(&mut roll);
        for by in BYS {
            let all = entries(&body, by);
            for place in places(&all) {
                let Ok(made) = without(&body, by, place) else {
                    continue;
                };
                let how = format!("{body:?} {by:?} {place:?} -> {made:?}");
                let (entry, piece) = found(&all, place).unwrap();
                let own = bytes(&body, &leaving(entry, piece, by));
                let kept = |said: &str| said.replace(char::is_whitespace, "");
                let rest = format!("{}{}", &body[..own.start], &body[own.end..]);
                if kept(&made) != kept(&rest) {
                    broken.told(&format!("{sort}: words"), how.clone());
                }
                let left: Vec<Said> = others(&body, by, place.entry);
                let now: Vec<Said> = entries(&made, by).iter().map(said).collect();
                let mut now = now.iter();
                // The first heading of a document that has no title becomes it once nothing is above.
                let titled = by == By::Headings && place.entry == 0;
                if sort != "odd" && !titled && !left.iter().all(|one| now.any(|other| other == one))
                {
                    broken.told(&format!("{sort}: others"), how);
                }
            }
            for nth in 0..all.len() {
                let Ok(made) = without_words(&body, by, nth) else {
                    continue;
                };
                let how = format!("{body:?} {by:?} {nth} -> {made:?}");
                if others(&made, by, nth) != others(&body, by, nth) {
                    broken.told(&format!("{sort}: others without words"), how);
                }
            }
        }
    }
    broken.none();
}

const HOSTILE: &[&str] = &[
    "```\n~~~\n```",
    "```js x```",
    "    ```",
    "~~~\n```\n~~~",
    "```",
    "<!--",
    "a\r\r## Stolen",
    "a\r## Stolen",
    ":::",
    "a\n:::\nb",
    ":::idea",
    "===",
    "---",
    "- a\n\n  - b",
    "[^1]: note",
    "| a |\n| - |",
    "a\u{2028}## x",
    "<div>",
    "$$",
    "a\n\n\tcode",
    "a\\",
    "> [!IDEA] pink\n> Mine",
];

#[test]
fn fuzz_whatever_a_plugin_sends_the_other_entries_are_still_there() {
    let mut roll = rolls(0x5eed_0003);
    let mut broken = Broken::default();
    for _ in 0..20 {
        let (sort, body) = made_up(&mut roll);
        for by in BYS {
            let all = entries(&body, by);
            for place in places(&all) {
                for text in HOSTILE {
                    let Ok(made) = corrected(&body, by, place, text) else {
                        continue;
                    };
                    let left = others(&body, by, place.entry);
                    let now: Vec<Said> = entries(&made, by).iter().map(said).collect();
                    let mut now = now.iter();
                    if !left.iter().all(|one| now.any(|other| other == one)) {
                        broken.told(
                            &format!("{sort} {by:?} {text:?}"),
                            format!("{body:?} {place:?} -> {made:?}"),
                        );
                    }
                }
            }
        }
    }
    broken.none();
}

#[test]
fn a_note_under_a_loose_line_is_not_taken_in_by_the_note_above_it() {
    let sheet = "> [!IDEA] pink\n> One\nloose line\n> [!IDEA] blue\n> Two\n";
    assert_eq!(entries(sheet, By::Notes).len(), 2);
    let made = corrected(sheet, By::Notes, at("0"), "Other").unwrap_or_else(|_| sheet.to_owned());
    assert_eq!(entries(&made, By::Notes).len(), 2, "{made:?}");
}

#[test]
fn a_heading_under_an_odd_blank_line_keeps_its_name() {
    let body = "# T\n\n## A\n\n<!-- a -->\n\u{a0}\nUnder\n---\n\nb\n";
    let names = |body: &str| -> Vec<Option<String>> {
        let all = entries(body, By::Headings);
        all.into_iter().map(|one| one.heading).collect()
    };
    let made = corrected(body, By::Headings, at("0"), "Other").unwrap_or_else(|_| body.to_owned());
    assert_eq!(names(&made), names(body), "{made:?}");
}

const MONTH: &str =
    "# December\n\n## Day 31\n\nMine.\n\n## Day 30\n\nLast.\n\n## Day 29\n\nFirst.\n";

#[test]
fn code_a_plugin_closes_well_does_not_take_the_next_days_into_its_own() {
    for text in ["```\n~~~\n```", "```js x``` is code"] {
        let made = corrected(MONTH, By::Days, at("0"), text).unwrap_or_else(|_| MONTH.to_owned());
        assert_eq!(entries(&made, By::Days).len(), 3, "{made}");
    }
}

#[test]
fn a_day_changed_twice_takes_no_words_of_another() {
    let made = corrected(MONTH, By::Days, at("0"), "```js x``` is code");
    let made = made.unwrap_or_else(|_| MONTH.to_owned());
    let made = corrected(&made, By::Days, at("0"), "Done.").unwrap();
    assert!(
        made.contains("Last.") && made.contains("First."),
        "{made:?}"
    );
}

#[test]
fn a_note_glued_to_the_words_above_changes_with_no_byte_put_before_it() {
    let body = "# T\n\n## A\n\nOne\n> [!IDEA] pink\n> note\n\n## B\n\nb\n";
    let made = corrected(body, By::Headings, at("0.1"), "other").unwrap();
    assert_eq!(made, body.replace("note", "other"));
}

#[test]
fn what_stood_apart_from_a_note_is_not_joined_to_the_words_above_when_it_goes() {
    for blank in ["\u{a0}", "\u{2028}", "\u{c}"] {
        let body =
            format!("# T\n\n## A\n\nOne\n{blank}\n> [!IDEA] pink\n> note\n\nTwo\n---\n\nb\n");
        let heads = |body: &str| -> Vec<Option<String>> {
            let all = entries(body, By::Headings);
            all.into_iter().map(|one| one.heading).collect()
        };
        assert_eq!(heads(&body).len(), 2);
        let made = without(&body, By::Headings, at("0.1")).unwrap();
        assert_eq!(heads(&made), heads(&body), "{made:?}");
    }
}

#[test]
fn what_a_plugin_writes_in_a_note_stays_in_the_note() {
    let mut broken = Broken::default();
    for (by, body) in [
        (
            By::Notes,
            "> [!IDEA] pink\n> One\n\n> [!IDEA] blue\n> Two\n",
        ),
        (By::Headings, "# T\n\n> [!IDEA] pink\n> One\n\n## B\n\nb\n"),
        (By::Headings, "# T\n\n:::idea\n\nOne\n\n:::\n\n## B\n\nb\n"),
    ] {
        for text in HOSTILE {
            let Ok(made) = corrected(body, by, at("0.0"), text) else {
                continue;
            };
            let (was, now) = (entries(body, by), entries(&made, by));
            let kinds = |all: &[Entry]| -> Vec<Vec<PieceKind>> {
                all.iter()
                    .map(|one| one.pieces.iter().map(|one| one.kind).collect())
                    .collect()
            };
            if kinds(&was) != kinds(&now) {
                broken.told(&format!("{text:?} in {body:?}"), format!("{made:?}"));
            }
        }
    }
    broken.none();
}

#[test]
fn a_date_or_a_word_of_the_first_line_is_never_lost_with_the_colour() {
    let mut broken = Broken::default();
    for head in [
        "2026-12-20 09:30 · teal",
        "2026-12-20 09:30 · teal · My title",
        "teal · Groceries",
        "TEAL · left",
        "2026-12-20 09:30  ·  teal",
        "Blue sky",
        "Groceries [a]",
        "left",
    ] {
        let body = format!("> [!IDEA] {head}\n> words\n");
        for hue in [Some("blue"), None] {
            let to = Changed {
                hue: Some(hue),
                titled: true,
                ..Changed::default()
            };
            let made = changed(&body, By::Notes, at("0"), &to).unwrap();
            for word in [
                "2026-12-20 09:30",
                "My title",
                "Groceries",
                "left",
                "sky",
                "[a]",
                "words",
            ] {
                if body.contains(word) && !made.contains(word) {
                    broken.told(word, format!("{body:?} {hue:?} -> {made:?}"));
                }
            }
        }
    }
    broken.none();
}
