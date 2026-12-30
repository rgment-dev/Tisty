//! A table with a column of passwords. Its rows seldom come as neat as its names: a note takes two lines, a cell is
//! missing, a password holds the very sign that parts them.

use super::pairs::is_quote;
use super::value::{self, Name, Written};

const LONGEST_ROW: usize = 4_000;
// How many lines that are no row of it may come between two that are.
const MOST_ASTRAY: usize = 32;
// Before the first one, the names may have been only a few words with a comma.
const MOST_BEFORE: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Table {
    pub with: char,
    pub nth: Vec<usize>,
    pub many: usize,
    named: String,
    // The cell whose quotes a line before left open.
    within: Option<usize>,
    astray: usize,
    proved: bool,
    // How many lines those quotes hold so far.
    quoted: usize,
    // How many cells the line before had: rows that are all wrong in the same way are rows.
    last: usize,
}

impl Table {
    /// url,username,password or | user | password |
    pub fn named(line: &str, name: &str) -> Option<Self> {
        if line.len() > LONGEST_ROW {
            return None;
        }
        let with = [',', ';', '\t', '|']
            .into_iter()
            .find(|one| line.contains(*one))?;
        let (cells, _) = cells(line, with, false);
        let outer = |nth: usize| with == '|' && (nth == 0 || nth + 1 == cells.len());
        let named = |(nth, one): (usize, &&str)| {
            let one = one.trim().trim_matches(is_quote);
            (outer(nth) && one.is_empty())
                || ((1..=40).contains(&one.len())
                    && one.split_whitespace().count() <= 3
                    && one
                        .chars()
                        .all(|one| one.is_alphabetic() || matches!(one, '_' | ' ' | '-')))
        };
        if cells.len() < 2 || !cells.iter().enumerate().all(named) {
            return None;
        }
        let nth = cells.iter().position(|one| one.contains(name))?;
        Some(Self {
            with,
            nth: vec![nth],
            many: cells.len(),
            named: name.to_owned(),
            within: None,
            astray: 0,
            proved: false,
            quoted: 0,
            last: 0,
        })
    }

    /// Hides what one line holds of that column. Whether the table goes on after it.
    pub fn row(&mut self, line: &str, mut hide: impl FnMut(&str, &str)) -> bool {
        if line.trim_start().starts_with("```") {
            return false;
        }
        let mut hide = |piece: &str| hide(piece, &self.named);
        let (all, open) = cells(line, self.with, false);
        let within = self.within.take().filter(|_| self.quoted < MOST_ASTRAY);
        self.quoted = if within.is_some() { self.quoted + 1 } else { 0 };
        if let Some(at) = within {
            let (rest, still) = cells(line, self.with, true);
            for nth in &self.nth {
                if let Some(cell) = nth.checked_sub(at).and_then(|nth| rest.get(nth)) {
                    hidden(cell, Written::Setting, &mut hide);
                }
            }
            self.within = still.then_some(at + rest.len() - 1);
            // The quote may have been only a sign, and this a row like any other.
            if all.len() > 1 {
                self.guessed(line, &all, &mut hide);
            }
            return true;
        }
        self.within = open.then_some(all.len() - 1);
        if all.len() == self.many || open {
            self.astray = 0;
            self.proved = true;
            for cell in self.nth.iter().filter_map(|nth| all.get(*nth)) {
                hidden(cell, Written::Setting, &mut hide);
            }
            return true;
        }
        if all.len() > 1 {
            self.guessed(line, &all, &mut hide);
        }
        let same = all.len() > 1 && all.len() == self.last;
        self.last = all.len();
        self.astray += usize::from(!same);
        let most = if self.proved {
            MOST_ASTRAY
        } else {
            MOST_BEFORE
        };
        self.astray <= most
    }

    // Every cell where the column may have ended up, with more of them than there should be, or with fewer.
    fn guessed(&self, line: &str, all: &[&str], hide: &mut impl FnMut(&str)) {
        let more = all.len().saturating_sub(self.many);
        let fewer = self.many.saturating_sub(all.len());
        for nth in &self.nth {
            let (from, to) = (nth.saturating_sub(fewer), (nth + more).min(all.len() - 1));
            if more == 0 {
                let written = match *nth < all.len() {
                    true => Written::Setting,
                    false => Written::Loose,
                };
                for cell in &all[from..=to] {
                    hidden(cell, written, hide);
                }
            } else if all[from..=to]
                .iter()
                .any(|one| tells(one, Written::Setting))
            {
                let starts = all[from].as_ptr() as usize - line.as_ptr() as usize;
                let ends = all[to].as_ptr() as usize - line.as_ptr() as usize + all[to].len();
                hide(line[starts..ends].trim());
            }
        }
    }
}

fn bare(cell: &str) -> &str {
    cell.trim().trim_matches(is_quote)
}

fn tells(cell: &str, written: Written) -> bool {
    let cell = bare(cell);
    let said = value::mixes(cell);
    (!said.space || said.digit) && value::is_secret(cell, Name::Password, written)
}

fn hidden(cell: &str, written: Written, hide: &mut impl FnMut(&str)) {
    if tells(cell, written) {
        hide(bare(cell).trim());
    }
}

// The cells of a line, and whether the last one is between quotes that did not close.
fn cells(line: &str, with: char, within: bool) -> (Vec<&str>, bool) {
    let mut all = Vec::new();
    let (mut from, mut within) = (0, within);
    let (mut starts, mut escaped) = (!within, false);
    for (at, one) in line.char_indices() {
        match one {
            '"' if with != '|' && (within || starts) => {
                within = !within;
                // Two of them are one that was written.
                starts = !within && line[at + 1..].starts_with('"');
            }
            one if one == with && !within && !escaped => {
                all.push(&line[from..at]);
                from = at + one.len_utf8();
                starts = true;
            }
            _ => starts &= one.is_whitespace(),
        }
        escaped = one == '\\' && with == '|' && !escaped;
    }
    all.push(&line[from..]);
    (all, within)
}
