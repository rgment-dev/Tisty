//! A secret put together from several strings, in one line or in many: whatever is joined to a piece of it is of it too.

use std::ops::Range;

use super::open::undecorated;
use super::pairs::is_quote;
use super::view::View;
use super::{HIDDEN, Hidden};

/// What the end of a line says of the start of the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Goes {
    how: How,
    /// The string was the secret and nothing else, so all that is joined to it is hidden.
    whole: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    /// A sign that joins two strings ends it.
    On,
    /// Inside of a parenthesis, where two strings in a row are one.
    Within,
    /// Only a sign at the start of the next one would join them.
    Maybe,
    /// It was cut in the middle of a word.
    Word,
}

// The longest first, where one starts as another does.
const SIGNS: [&str; 8] = ["++", "+", "..", ".", "||", "<>", "&", "~"];
const LONGEST_COMMENT: usize = 256;
const CARRIES_ON: [&str; 4] = ["\\", "`", "_", "^"];
const BEFORE_A_STRING: [&str; 10] = ["", "b", "r", "f", "u", "L", "$", "@", "rb", "br"];

/// Hides what is joined to anything hidden already, and tells what the last line leaves for the next one.
pub(super) fn find(view: &View, before: Option<Goes>, found: &mut Vec<Hidden>) -> Option<Goes> {
    let mut goes = before;
    for line in view.text.split('\n') {
        let start = line.as_ptr() as usize - view.text.as_ptr() as usize;
        let mut hide = |at: Range<usize>| {
            found.push(Hidden {
                at: view.span(start + at.start..start + at.end),
                named: String::new(),
                more: true,
            });
        };
        let before = goes.take();
        let mut piece = before.and_then(|goes| first(line, goes));
        // Nothing of it stands here, and what comes next is still joined.
        let waits = before.filter(|goes| {
            matches!(goes.how, How::On | How::Within) && uncommented(undecorated(line)).is_empty()
        });
        let mut at = 0;
        loop {
            let last = match piece.take() {
                Some(piece) => {
                    if line[piece.hides.clone()].contains(char::is_alphanumeric) {
                        hide(piece.hides.clone());
                    }
                    if !piece.is_all {
                        at = piece.ends;
                        goes = None;
                        continue;
                    }
                    piece
                }
                None => match hidden(line, at) {
                    Some(one) => one,
                    None => break,
                },
            };
            at = last.ends;
            (piece, goes) = after(line, &last);
            // Left there, it would join the secret to whatever comes after its last piece.
            if goes.is_some_and(|goes| goes.how == How::Word) {
                hide(at..line.len());
            }
        }
        goes = goes.or(waits);
    }
    goes
}

/// A string, or what is known of it, that holds some of a secret.
struct Piece {
    hides: Range<usize>,
    /// Where its words end: at its quote, when it has one.
    ends: usize,
    whole: bool,
    /// Nothing in it is of something else.
    is_all: bool,
    within: bool,
    /// Two strings in a row are one here, with a sign that the line goes on.
    set: bool,
    /// The same in one line, where no shell would take the second one for another word.
    in_a_row: bool,
}

fn hidden(line: &str, from: usize) -> Option<Piece> {
    let start = from + line[from..].find(HIDDEN)?;
    let long = line[start..].find(|one| one != HIDDEN);
    let ends = long.map_or(line.len(), |long| start + long);
    let quote = line[ends..].chars().next().filter(|one| is_quote(*one));
    let opens = quote.and_then(|quote| line[..start].rfind(quote));
    let up_to = opens.map_or("", |at| &line[..at]);
    let before = up_to.trim_end();
    let within = before.ends_with('(');
    let set = before.ends_with('=');
    Some(Piece {
        hides: start..ends,
        ends,
        whole: opens.is_some_and(|at| at + 1 == start),
        is_all: true,
        within,
        set,
        in_a_row: within || (set && before.len() < up_to.len()),
    })
}

// The piece a line starts with, when the one before it said that one comes.
fn first(line: &str, goes: Goes) -> Option<Piece> {
    let bare = undecorated(line);
    let at = line.len() - bare.len();
    if goes.how == How::Word {
        let ends = |one: char| one.is_whitespace() || is_quote(one) || ";|&)".contains(one);
        let long = bare.find(ends).unwrap_or(bare.len());
        return (long > 0).then(|| Piece {
            hides: at..at + long,
            ends: at + long,
            whole: goes.whole,
            is_all: true,
            within: false,
            set: false,
            in_a_row: false,
        });
    }
    let signed = signed(bare);
    // At the start of a line `& "one"` runs a program.
    let runs = bare.trim_start().starts_with('&');
    if goes.how == How::Maybe && (signed.is_none() || runs) {
        return None;
    }
    let mut piece = string(line, signed.unwrap_or(bare), goes.whole)?;
    piece.within = goes.how == How::Within;
    piece.set = goes.how == How::On;
    piece.in_a_row = piece.within;
    Some(piece)
}

// What is joined to a piece in its own line, or what it leaves for the next one.
fn after(line: &str, last: &Piece) -> (Option<Piece>, Option<Goes>) {
    let goes = |how| {
        Some(Goes {
            how,
            whole: last.whole,
        })
    };
    let rest = &line[last.ends..];
    let cut = match rest {
        "\\" | "^" => true,
        // `NAME=value` closes with the one that opened it.
        "`" => line[..last.ends].matches('`').count().is_multiple_of(2),
        _ => false,
    };
    if cut {
        return (None, goes(How::Word));
    }
    let Some(past) = rest.strip_prefix(is_quote) else {
        return (None, None);
    };
    let past = past_a_comment(past);
    let next = |text| {
        string(line, text, last.whole).map(|next| Piece {
            within: last.within,
            in_a_row: last.in_a_row,
            ..next
        })
    };
    let Some(joined) = signed(past) else {
        if last.in_a_row && opens(past.trim_start()).is_some() {
            return (next(past), None);
        }
        let said = uncommented(past);
        let how = match said {
            "" if last.within => How::Within,
            "" => How::Maybe,
            _ if last.set && CARRIES_ON.contains(&said) => How::On,
            _ => return (None, None),
        };
        return (None, goes(how));
    };
    let joined = past_a_comment(joined);
    let said = uncommented(joined);
    if said.is_empty() || CARRIES_ON.contains(&said) {
        return (None, goes(How::On));
    }
    (next(joined), None)
}

/// What stands past a sign that joins two strings.
fn signed(text: &str) -> Option<&str> {
    let bare = text.trim_start();
    let apart = bare.len() < text.len();
    let sign = SIGNS.into_iter().find(|one| bare.starts_with(one))?;
    let past = &bare[sign.len()..];
    let closes = past.is_empty() || past.starts_with(char::is_whitespace);
    // At the end of a sentence it joins nothing.
    let reads = closes && (apart || sign != ".");
    (reads || opens(past).is_some()).then_some(past)
}

/// What is written past the blanks, with the ones at its end only when it is more than a sign.
fn uncommented(text: &str) -> &str {
    let bare = text.trim_start();
    if ["//", "/*", "#"].iter().any(|one| bare.starts_with(one)) {
        return "";
    }
    let sign = CARRIES_ON.into_iter().find(|one| bare.starts_with(one));
    sign.filter(|one| bare[one.len()..].trim_start().is_empty())
        .unwrap_or(bare)
}

// "one" /* the first half */ + "two"
fn past_a_comment(text: &str) -> &str {
    let past = || {
        let said = text.trim_start().strip_prefix("/*")?;
        let ends = said[..said.floor_char_boundary(LONGEST_COMMENT)].find("*/")?;
        Some(&said[ends + 2..])
    };
    past().unwrap_or(text)
}

// Where the words of a string start, and its quote.
fn opens(text: &str) -> Option<(usize, char)> {
    BEFORE_A_STRING.into_iter().find_map(|before| {
        let quote = text.strip_prefix(before)?.chars().next()?;
        is_quote(quote).then(|| (before.len() + quote.len_utf8(), quote))
    })
}

fn string(line: &str, text: &str, whole: bool) -> Option<Piece> {
    let bare = text.trim_start();
    let (from, quote) = opens(bare)?;
    let from = line.len() - bare.len() + from;
    let mut escaped = false;
    let long = line[from..].find(|one| {
        let shuts = one == quote && !escaped;
        escaped = one == '\\' && !escaped;
        shuts
    });
    let ends = long.map_or(line.len(), |long| from + long);
    // Behind the last words of a longer string, only the first ones may still be of it.
    let of_another = |one: char| one.is_whitespace() || is_quote(one) || matches!(one, '&' | '@');
    let long = line[from..ends].find(of_another).filter(|_| !whole);
    Some(Piece {
        hides: from..long.map_or(ends, |long| from + long),
        ends,
        whole,
        is_all: long.is_none(),
        within: false,
        set: false,
        in_a_row: false,
    })
}
