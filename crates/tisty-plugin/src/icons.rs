//! The icons of what a plugin adds: one of those Tisty draws, or a drawing of its own in the same line.

use crate::api::NEXT;
use crate::contributes::{Contributes, ICONS};

/// What goes before the line of a drawing: the `d` of one SVG path, on the square of 24 every icon has.
pub const DRAWN: &str = "path:";
pub const LONGEST_DRAWN: usize = 1_024;
const MOST_DIGITS: usize = 4;

#[cfg(all(feature = "contract", tisty_flag = "plugin_api_next"))]
pub(crate) const TAKES: &str = "One of the icons Tisty has, or a drawing of its own: path: and the d of one SVG path, on a square of 24 and up to 1024 characters. Tisty draws its line as wide as that of any other icon and in the same colour, with no fill.";

pub(crate) fn fits(icon: &str) -> bool {
    ICONS.contains(&icon) || (NEXT && of_its_own(icon))
}

pub(crate) fn of_its_own(icon: &str) -> bool {
    icon.strip_prefix(DRAWN).is_some_and(traced)
}

// Only commands and plain numbers, so there is nothing in it to run, to fetch or to be read as markup.
fn traced(line: &str) -> bool {
    line.len() <= LONGEST_DRAWN && line.starts_with(['M', 'm']) && drawn(line) == Some(true)
}

type Point = (f64, f64);

/// Whether some of the line is on the square, or nothing when it is not written as a path is.
fn drawn(line: &str) -> Option<bool> {
    let mut rest = line;
    let (mut at, mut begun): (Point, Point) = ((0.0, 0.0), (0.0, 0.0));
    let mut shows = false;
    while let Some(said) = rest.chars().next() {
        rest = &rest[said.len_utf8()..];
        let command = said.to_ascii_uppercase();
        let many = match command {
            ' ' => continue,
            'Z' => {
                at = begun;
                continue;
            }
            'H' | 'V' => 1,
            'M' | 'L' | 'T' => 2,
            'S' | 'Q' => 4,
            'C' => 6,
            'A' => 7,
            _ => return None,
        };
        let mut moves = command == 'M';
        rest = rest.trim_start_matches(' ');
        loop {
            let mut told = [0.0; 7];
            for (n, one) in told.iter_mut().take(many).enumerate() {
                if n > 0 {
                    rest = apart(rest);
                }
                *one = match command == 'A' && (n == 3 || n == 4) {
                    true => flag(&mut rest)?,
                    false => number(&mut rest)?,
                };
            }
            let from = if said == command { (0.0, 0.0) } else { at };
            let last = told[many - 1];
            let to = match command {
                'H' => (from.0 + last, at.1),
                'V' => (at.0, from.1 + last),
                _ => (from.0 + told[many - 2], from.1 + last),
            };
            match moves {
                true => begun = to,
                false => shows |= on_the_square(at) || on_the_square(to),
            }
            at = to;
            // More pairs after a move are lines.
            moves = false;
            let more = apart(rest);
            if !more.starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c)) {
                break;
            }
            rest = more;
        }
    }
    Some(shows)
}

fn on_the_square((x, y): Point) -> bool {
    let within = 0.0..=24.0;
    within.contains(&x) && within.contains(&y)
}

fn apart(rest: &str) -> &str {
    let rest = rest.trim_start_matches(' ');
    let rest = rest.strip_prefix(',').unwrap_or(rest);
    rest.trim_start_matches(' ')
}

// It is one digit, and what follows may come right after it.
fn flag(rest: &mut &str) -> Option<f64> {
    let said = if rest.starts_with('0') { 0.0 } else { 1.0 };
    *rest = rest.strip_prefix(['0', '1'])?;
    Some(said)
}

fn number(rest: &mut &str) -> Option<f64> {
    let digits = |from: &str| from.bytes().take_while(u8::is_ascii_digit).count();
    let sign = usize::from(rest.starts_with(['+', '-']));
    let whole = digits(&rest[sign..]);
    let point = sign + whole;
    let end = match rest[point..].starts_with('.') {
        true => point + 1 + Some(digits(&rest[point + 1..])).filter(|one| *one > 0)?,
        false => point,
    };
    let (said, left) = rest.split_at(end);
    *rest = left;
    said.parse().ok().filter(|_| whole <= MOST_DIGITS)
}

/// The icon of everything it adds.
pub(crate) fn of(adds: &Contributes) -> impl Iterator<Item = &str> {
    let bars = adds.bars.iter().filter_map(|one| one.icon.as_deref());
    let views = adds.views.iter().map(|one| one.icon.as_str());
    let captures = adds.captures.iter().map(|one| one.icon.as_str());
    let rows = adds.sheets.iter().filter_map(|one| one.row.as_ref());
    let sections = adds.trees.iter().flat_map(|one| &one.sections);
    bars.chain(views)
        .chain(captures)
        .chain(rows.map(|row| row.icon.as_str()))
        .chain(sections.filter_map(|one| one.icon.as_deref()))
}

#[cfg(all(test, tisty_flag = "plugin_api_next"))]
#[path = "icons_test.rs"]
mod tests;
