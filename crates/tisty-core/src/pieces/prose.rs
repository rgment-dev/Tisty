//! A line in a file of any words.

use std::ops::Range;

use super::{BOM, Hit, Laid, Made, Seen, Unfit, newline};

struct Line {
    /// Without its blanks at both ends.
    said: Range<usize>,
    whole: Range<usize>,
    fenced: bool,
}

fn lines(text: &str) -> Vec<Line> {
    let mut at = text.len() - text.trim_start_matches(BOM).len();
    let mut all: Vec<Line> = text[at..]
        .split_inclusive('\n')
        .map(|line| {
            let whole = at..at + line.len();
            at = whole.end;
            let from = whole.start + (line.len() - line.trim_start().len());
            Line {
                said: from..(from + line.trim().len()),
                whole,
                fenced: false,
            }
        })
        .collect();
    fence(text, &mut all);
    all
}

// One never closed fences nothing: taken for a fence, it would hide the line Tisty puts at the end.
fn fence(text: &str, all: &mut [Line]) {
    let mark = |line: &Line| -> Option<(char, usize, bool)> {
        let said = &text[line.said.clone()];
        let one = said.chars().next().filter(|one| "`~".contains(*one))?;
        let many = said.chars().take_while(|other| *other == one).count();
        let rest = &said[many..];
        let opens = many >= 3 && !(one == '`' && rest.contains('`'));
        opens.then_some((one, many, rest.trim().is_empty()))
    };
    let mut unclosed = [('`', usize::MAX), ('~', usize::MAX)];
    let mut at = 0;
    while at < all.len() {
        let opened = mark(&all[at]).filter(|(one, many, _)| {
            unclosed
                .iter()
                .any(|(other, least)| one == other && many < least)
        });
        let Some((one, many, _)) = opened else {
            at += 1;
            continue;
        };
        let shuts = |line: &Line| {
            mark(line).is_some_and(|(other, more, bare)| other == one && more >= many && bare)
        };
        match all[at + 1..].iter().position(shuts) {
            Some(to) => {
                let to = at + 1 + to;
                all[at..=to].iter_mut().for_each(|line| line.fenced = true);
                at = to + 1;
            }
            None => {
                for (other, least) in &mut unclosed {
                    if *other == one {
                        *least = many;
                    }
                }
                at += 1;
            }
        }
    }
}

/// Wider than what Tisty takes for one: who reads the file may take more. One that nothing closes yet is all of it.
pub fn header(text: &str) -> &str {
    let text = text.trim_start_matches(|one: char| one == BOM || one.is_whitespace());
    let Some(mark) = ["---", "+++"].into_iter().find(|one| text.starts_with(one)) else {
        return "";
    };
    let mut at = 0;
    for (nth, line) in text.split_inclusive('\n').enumerate() {
        at += line.len();
        let said = line.trim_end();
        if nth > 0 && (said == mark || said == "...") {
            return &text[..at];
        }
    }
    text
}

// Whole words: `@notes.md` does not start `@notes.md.old`.
fn starts(said: &str, at: &str) -> bool {
    said.strip_prefix(at).is_some_and(|rest| {
        let open = at.ends_with(|one: char| !one.is_alphanumeric());
        open || rest.is_empty()
            || rest.starts_with(|one: char| one.is_whitespace() || "=:".contains(one))
    })
}

pub fn a_line(words: &str, at: &str) -> Result<String, Unfit> {
    let said = words.trim();
    let one = !said.is_empty() && !said.contains(['\n', '\r', '\0']);
    // Any of these would hide or make code of what the person writes below.
    let one =
        one && !said.contains("<!--") && !["```", "~~~"].iter().any(|by| said.starts_with(by));
    (one && starts(said, at))
        .then(|| said.to_owned())
        .ok_or(Unfit::Words)
}

/// The lines that start so, each with its place among all of them.
pub fn told<'a>(text: &'a str, at: &str) -> Vec<(usize, &'a str)> {
    let all = lines(text).into_iter().enumerate();
    all.filter(|(_, one)| !one.fenced)
        .map(|(nth, one)| (nth, &text[one.said]))
        .filter(|(_, said)| starts(said, at))
        .collect()
}

pub fn lines_seen(text: &str, at: &str, left: Option<&str>, words: Option<&str>) -> Seen {
    let hits = lines(text)
        .into_iter()
        .enumerate()
        .filter(|(_, one)| !one.fenced && starts(&text[one.said.clone()], at))
        .map(|(nth, one)| {
            let said = &text[one.said.clone()];
            Hit {
                nth,
                as_left: left == Some(said),
                as_words: words == Some(said),
                span: one.said,
            }
        });
    Seen {
        hits: hits.collect(),
        last_wins: true,
        bare: false,
    }
}

pub fn line_put(text: &str, words: &str) -> Laid {
    let end = newline(text);
    let lead = match text.is_empty() || text.ends_with(['\n', BOM]) {
        true => "",
        false => end,
    };
    Laid {
        text: format!("{text}{lead}{words}{end}"),
        said: words.to_owned(),
        made: Made {
            lead: lead.to_owned(),
            trail: end.to_owned(),
            ..Made::default()
        },
    }
}

pub fn line_taken(text: &str, hit: &Hit, made: &Made) -> String {
    let all = lines(text);
    let whole = all
        .get(hit.nth)
        .map_or(hit.span.clone(), |one| one.whole.clone());
    let (head, tail) = (&text[..whole.start], &text[whole.end..]);
    let head = match tail.is_empty() && !made.lead.is_empty() {
        true => head.strip_suffix(made.lead.as_str()).unwrap_or(head),
        false => head,
    };
    format!("{head}{tail}")
}
