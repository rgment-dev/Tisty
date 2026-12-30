//! Two texts that come from one, put together where `merged` says they fit, with every byte nobody touched as it was:
//! the blank lines between two blocks and how a line ends are of the text too, though they tell no blocks apart.
use std::ops::Range;

use super::{CELLS_AT_MOST, One, Step, front_of, merged, parted, plan, shared, spans};

/// `there` is the one written over: what neither side changed keeps its bytes.
pub fn joined(base: &str, mine: &str, there: &str) -> Option<String> {
    let (base, mine) = (ended_as(there, base), ended_as(there, mine));
    let whole = merged(&base, &mine, there)?;
    let front = match alike(parted(there).0, parted(&mine).0) {
        true => there,
        false => front_of(&base, &mine, there)?,
    };
    let texts = [&base, &mine, there].map(|text| Text::of(parted(text).1));
    let [base, mine, there_said] = &texts;

    let mut out = Whole::under(parted(front));
    let mut at = [0; 3];
    for step in plan(base.body, mine.body, there_said.body)? {
        let (many, one) = match step {
            Step::Kept(said) => (said.len(), None),
            Step::One(one) => (one.said.len(), Some(one)),
            Step::Torn(_) => return None,
        };
        let moves = one.as_ref().map_or([many; 3], moved);
        let of = usize::from(one.is_none_or(|one| one.theirs)) + 1;
        for nth in 0..many {
            // Inside what one side put there, only as many blocks as there were have a gap of their own to compare.
            let gap = match nth == 0 || moves == [many; 3] {
                true => gap(&texts, at.map(|at| at + nth)),
                false => texts[of].gap(at[of] + nth),
            };
            out.takes(gap, texts[of].block(at[of] + nth));
        }
        for (at, by) in at.iter_mut().zip(moves) {
            *at += by;
        }
    }
    let out = lines_ended_as(there, ended_as(there, &out.ended(gap(&texts, at))));
    (super::blocks(&out) == super::blocks(&whole)).then_some(out)
}

/// How many blocks each text goes on past what one side changed, or both alike.
fn moved(one: &One) -> [usize; 3] {
    let past = |changed: bool| if changed { one.said.len() } else { one.was };
    [one.was, past(one.mine), past(one.theirs)]
}

/// What goes before the block each text is at. Of blank lines both changed, those that are there stay: no word goes with
/// them.
fn gap<'a>([base, mine, there]: &[Text<'a>; 3], at: [usize; 3]) -> &'a str {
    let (was, mine, there) = (base.gap(at[0]), mine.gap(at[1]), there.gap(at[2]));
    match alike(there, was) && !alike(there, mine) {
        true => mine,
        false => there,
    }
}

struct Whole<'a> {
    text: String,
    /// The blank lines left under the properties by the side they came from.
    under: Option<&'a str>,
    begun: bool,
}

impl<'a> Whole<'a> {
    fn under((front, body): (&'a str, &'a str)) -> Self {
        Self {
            text: front.to_owned(),
            under: (!front.is_empty()).then(|| Text::of(body).gap(0)),
            begun: false,
        }
    }

    fn takes(&mut self, gap: &str, block: &str) {
        // What goes at either end of a text may not tell two blocks apart.
        let parts = !self.begun || gap.matches('\n').count() > 1;
        let gap = self.under.take().unwrap_or(gap);
        self.text.push_str(if parts { gap } else { "\n\n" });
        self.text.push_str(block);
        self.begun = true;
    }

    fn ended(mut self, gap: &str) -> String {
        self.text.push_str(gap);
        self.text
    }
}

enum Ends {
    Lf,
    Crlf,
    Both,
}

fn ends(text: &str) -> Ends {
    match (text.matches("\r\n").count(), text.matches('\n').count()) {
        (0, _) => Ends::Lf,
        (crlf, all) if crlf == all => Ends::Crlf,
        _ => Ends::Both,
    }
}

/// The same words with their lines ended as those of `there`, or as they are when it ends them in both ways.
fn ended_as(there: &str, text: &str) -> String {
    let flat = || text.replace("\r\n", "\n");
    match ends(there) {
        Ends::Lf => flat(),
        Ends::Crlf => flat().replace('\n', "\r\n"),
        Ends::Both => text.to_owned(),
    }
}

/// Where `there` ends its lines in both ways, each line of the text ends as the one it was there, or was written over,
/// and the new ones as the one before them.
fn lines_ended_as(there: &str, text: String) -> String {
    if !matches!(ends(there), Ends::Both) {
        return text;
    }
    let lines = |text: &str| -> Vec<(String, &'static str)> {
        let all = text.split_inclusive('\n');
        all.map(
            |line| match (line.strip_suffix("\r\n"), line.strip_suffix('\n')) {
                (Some(said), _) => (said.to_owned(), "\r\n"),
                (None, Some(said)) => (said.to_owned(), "\n"),
                (None, None) => (line.to_owned(), ""),
            },
        )
        .collect()
    };
    let (was, mut now) = (lines(there), lines(&text));
    if (was.len() + 1).saturating_mul(now.len() + 1) > CELLS_AT_MOST {
        return text;
    }
    let said =
        |all: &[(String, &str)]| all.iter().map(|(said, _)| said.clone()).collect::<Vec<_>>();
    let mut own = vec![None; now.len()];
    let (mut from, mut upto) = (0, 0);
    let ended = std::iter::once((was.len(), now.len()));
    for (at, to) in shared(&said(&was), &said(&now)).into_iter().chain(ended) {
        // As many as there were, each was written over its own.
        if at - from == to - upto {
            for nth in 0..at - from {
                own[upto + nth] = Some(was[from + nth].1);
            }
        }
        if let (Some(own), Some(was)) = (own.get_mut(to), was.get(at)) {
            *own = Some(was.1);
        }
        (from, upto) = (at + 1, to + 1);
    }
    let own: Vec<_> = own
        .into_iter()
        .map(|end| end.filter(|end| !end.is_empty()))
        .collect();
    let first = own.iter().flatten().next().copied();
    let mut last = first.unwrap_or("\n");
    for ((_, end), own) in now.iter_mut().zip(own) {
        last = own.unwrap_or(last);
        if !end.is_empty() {
            *end = last;
        }
    }
    now.into_iter().map(|(said, end)| said + end).collect()
}

/// What was written over `there` alone, with every line that stays ended as it was.
pub fn written_over(there: &str, text: &str) -> String {
    lines_ended_as(there, ended_as(there, text))
}

/// Whether two texts say the same, however their lines end.
pub fn alike(one: &str, other: &str) -> bool {
    one == other || one.replace("\r\n", "\n") == other.replace("\r\n", "\n")
}

struct Text<'a> {
    body: &'a str,
    at: Vec<Range<usize>>,
}

impl<'a> Text<'a> {
    fn of(body: &'a str) -> Self {
        Self {
            body,
            at: spans(body),
        }
    }

    fn block(&self, nth: usize) -> &'a str {
        &self.body[self.at[nth].clone()]
    }

    /// What goes before that block, or after the last.
    fn gap(&self, nth: usize) -> &'a str {
        let from = nth.checked_sub(1).map_or(0, |before| self.at[before].end);
        let to = self.at.get(nth).map_or(self.body.len(), |at| at.start);
        &self.body[from..to]
    }
}

#[cfg(test)]
#[path = "bytes_test.rs"]
mod tests;
