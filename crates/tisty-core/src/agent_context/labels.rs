use std::ops::Range;

use tisty_markdown::refs::{DOC, TASK};

use crate::out_of_sight::label_start;

pub(super) const OUT_OF_SIGHT: &str = "something out of sight";
const ANOTHERS: &str = "something of another person";

/// How much of a link is told: all of it, where it leads and not what it is called, or nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sight {
    Whole,
    Unnamed,
    Nothing,
}

struct Labelled {
    whole: Range<usize>,
    label: Range<usize>,
    target: Range<usize>,
}

fn written(text: &str) -> impl Iterator<Item = Labelled> + '_ {
    text.match_indices("](").filter_map(|(at, _)| {
        let label = label_start(&text[..at])?..at;
        let from = at + 2;
        let ends = from + text[from..].find([')', '\n'])?;
        let inside = text[from..ends].trim_start_matches(['<', ' ']);
        let start = ends - inside.len();
        let long = inside.find([' ', '>', '"']).unwrap_or(inside.len());
        let closes = usize::from(text[ends..].starts_with(')'));
        let picture = usize::from(text[..label.start - 1].ends_with('!'));
        Some(Labelled {
            whole: label.start - 1 - picture..ends + closes,
            label,
            target: start..start + long,
        })
    })
}

fn anchored(text: &str) -> impl Iterator<Item = Labelled> + '_ {
    text.match_indices("href=").filter_map(|(at, _)| {
        let opens = text[..at].rfind('<')?;
        let quoted = &text[at + 5..];
        let quote = quoted
            .chars()
            .next()
            .filter(|one| matches!(one, '"' | '\''))?;
        let from = at + 6;
        let target = from..from + text[from..].find(quote)?;
        let start = target.end + text[target.end..].find('>')? + 1;
        let end = start + text[start..].find("</")?;
        let closes = end + text[end..].find('>')? + 1;
        Some(Labelled {
            whole: opens..closes,
            label: start..end,
            target,
        })
    })
}

fn outermost(mut all: Vec<Labelled>) -> Vec<Labelled> {
    all.sort_by_key(|one| (one.whole.start, std::cmp::Reverse(one.whole.end)));
    let mut ends = 0;
    all.retain(|one| {
        let clear = one.whole.start >= ends;
        if clear {
            ends = one.whole.end;
        }
        clear
    });
    all
}

fn of_tisty(target: &str) -> bool {
    tisty_markdown::refs::addressed(target).is_some()
        || target.starts_with(DOC)
        || target.starts_with(TASK)
}

// An address given to be read carries names before its id, wherever it is written.
fn unnamed(text: &str, seen: &impl Fn(&str) -> Sight) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    let lower = text.to_ascii_lowercase();
    for (at, scheme) in lower.match_indices("tisty://") {
        let rest = &text[at..];
        let Some(asked) = rest.find("?id=") else {
            break;
        };
        let id = asked + "?id=".len();
        let long = rest[id..]
            .find(|one: char| !(one.is_ascii_alphanumeric() || matches!(one, '_' | '-')))
            .unwrap_or(rest.len() - id);
        let named = scheme.len() + rest[scheme.len()..].find('/').unwrap_or(asked);
        let address = &rest[..id + long];
        if at >= from && named < asked && !address.contains('\n') && seen(address) != Sight::Whole {
            out.push_str(&text[from..at + named]);
            from = at + asked;
        }
    }
    out.push_str(&text[from..]);
    out
}

/// The text with each link to something of Tisty's told only as far as `seen` lets it be.
pub(super) fn hidden(text: &str, seen: impl Fn(&str) -> Sight) -> String {
    let text = &unnamed(text, &seen);
    let mut out = text.to_owned();
    let all = written(text).chain(anchored(text)).filter(|one| {
        let target = &text[one.target.clone()];
        of_tisty(target) && seen(target) != Sight::Whole
    });
    // From the end, so no place moves under another; of two within one another, the outer goes whole.
    for one in outermost(all.collect()).into_iter().rev() {
        let target = &text[one.target.clone()];
        let told = match seen(target) {
            Sight::Unnamed => format!("[{ANOTHERS}]({target})"),
            _ => OUT_OF_SIGHT.to_owned(),
        };
        out.replace_range(one.whole, &told);
    }
    out
}

/// The text with each link as only its words, for a line that has no room for where it leads.
pub(super) fn bare(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for one in outermost(written(text).chain(anchored(text)).collect()) {
        out.push_str(&text[from..one.whole.start]);
        out.push_str(&text[one.label]);
        from = one.whole.end;
    }
    out.push_str(&text[from..]);
    out
}
