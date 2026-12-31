use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::merge::{CELLS_AT_MOST, shared};

/// The document with those words in an entry, where only the lines that changed do: its notes and all nobody touched stay
/// where they are, as they were written. Refused when the entry would not hold those words and no others.
pub fn woven(body: &str, by: By, at: At, said: &str) -> Result<String, Unchanged> {
    let (was, will) = (words(body, by, at)?, put(by, said));
    if was == will {
        return Ok(body.to_owned());
    }
    let all = entries(body, by);
    let line_by_line = by_lines(body, &all, at, (&was, &will));
    let holds = |whole: &String| holds(whole, by, at, (&all, &will));
    if let Some(whole) = line_by_line.filter(holds) {
        return Ok(whole);
    }
    let to = Changed {
        text: Some(said),
        titled: true,
        ..Changed::default()
    };
    let whole = changed(body, by, at, &to)?;
    holds(&whole).then_some(whole).ok_or(Unchanged::Breaks)
}

fn by_lines(body: &str, all: &[Entry], at: At, (was, will): (&str, &str)) -> Option<String> {
    let (entry, piece) = found(all, at).ok()?;
    let note = piece.filter(|one| one.kind == PieceKind::Note);
    if was.trim().is_empty() || will.trim().is_empty() || note.is_some_and(|one| one.idea.is_none())
    {
        return None;
    }
    let place = match (piece, note) {
        (_, Some(note)) => note.lines.start + 1..note.lines.end,
        (Some(piece), None) => piece.lines.clone(),
        (None, None) => entry.words..entry.lines.end,
    };
    let lines = Lines::of(body);
    let says = |nth: usize| {
        let said = lines.each[nth].said.trim();
        match note {
            Some(_) => said.strip_prefix('>').unwrap_or(said).trim(),
            None => said,
        }
    };
    let apart = |nth: usize| {
        let notes = entry.pieces.iter().filter(|_| piece.is_none());
        let mut notes = notes.filter(|one| one.kind == PieceKind::Note);
        notes.any(|one| one.lines.contains(&nth))
    };
    let split = |said: &str| said.lines().map(str::to_owned).collect::<Vec<_>>();
    let (old, new) = (split(was), split(will));
    if (old.len() + 1).saturating_mul(new.len() + 1) > CELLS_AT_MOST {
        return None;
    }
    let mut stands = Vec::with_capacity(old.len());
    let mut from = place.start;
    for one in &old {
        let mut left = (from..place.end).filter(|nth| !apart(*nth));
        let nth = left.find(|nth| says(*nth) == one.trim() || !says(*nth).is_empty())?;
        if says(nth) != one.trim() {
            return None;
        }
        stands.push(nth);
        from = nth + 1;
    }

    let mut goes: BTreeSet<usize> = BTreeSet::new();
    let mut comes: BTreeMap<usize, &[String]> = BTreeMap::new();
    let (mut a, mut b) = (0, 0);
    let ended = std::iter::once((old.len(), new.len()));
    for (upto, to) in shared(&old, &new).into_iter().chain(ended) {
        goes.extend(&stands[a..upto]);
        if to > b {
            let place = match a {
                _ if upto > a => stands[a],
                0 => stands[0],
                _ => stands[a - 1] + 1,
            };
            comes.insert(place, &new[b..to]);
        }
        (a, b) = (upto + 1, to + 1);
    }
    let quoted = |said: &str, near: usize| {
        let close = lines.each.get(near).is_some_and(|one| {
            let marked = one.said.trim_start().strip_prefix('>');
            marked.is_some_and(|rest| !rest.is_empty() && !rest.starts_with(char::is_whitespace))
        });
        match (note, said.is_empty()) {
            (None, _) => said.to_owned(),
            (Some(_), true) => ">".to_owned(),
            (Some(_), false) if close && !said.starts_with([' ', '\t']) => format!(">{said}"),
            (Some(_), false) => format!("> {said}"),
        }
    };
    let mut out: Vec<(String, &str)> = Vec::with_capacity(lines.each.len() + new.len());
    for nth in 0..=lines.each.len() {
        let ending = lines.ending(nth.min(lines.each.len() - 1));
        let put = comes.get(&nth).into_iter().flat_map(|all| all.iter());
        out.extend(put.map(|said| (quoted(said, nth), ending)));
        if let Some(line) = lines.each.get(nth).filter(|_| !goes.contains(&nth)) {
            let ending = Some(line.ending)
                .filter(|one| !one.is_empty())
                .unwrap_or(ending);
            out.push((line.said.to_owned(), ending));
        }
    }
    if !body.ends_with('\n')
        && let Some(last) = out.last_mut()
    {
        last.1 = "";
    }
    Some(
        out.into_iter()
            .map(|(said, ending)| said + ending)
            .collect(),
    )
}

fn holds(whole: &str, by: By, at: At, (was, will): (&[Entry], &str)) -> bool {
    let now = entries(whole, by);
    let lines = |said: &str| -> Vec<String> {
        let all = said
            .lines()
            .map(str::trim_end)
            .filter(|one| !one.is_empty());
        all.map(str::to_owned).collect()
    };
    let says = |one: &Entry, other: &Entry, but: Option<Option<usize>>| {
        let pieces = |entry: &Entry| -> Vec<(PieceKind, String, Option<String>)> {
            let all = entry.pieces.iter().enumerate();
            let all = all.filter(|(nth, piece)| match but {
                None => true,
                Some(None) => piece.kind == PieceKind::Note,
                Some(Some(own)) => *nth != own,
            });
            all.map(|(_, one)| (one.kind, one.text.clone(), one.via.clone()))
                .collect()
        };
        let whole = |one: &Entry| (one.heading.clone(), one.level, one.day);
        // The heading of a note is its first line, which stays as it was.
        whole(one) == whole(other) && pieces(one) == pieces(other)
    };
    let own = found(was, at).ok().and_then(|(entry, piece)| {
        let piece = piece?;
        entry.pieces.iter().position(|one| one == piece)
    });
    was.len() == now.len()
        && was.iter().zip(&now).enumerate().all(|(nth, (one, other))| {
            let but = (nth == at.entry).then_some(own);
            says(one, other, but)
        })
        && words(whole, by, at).is_ok_and(|said| lines(&said) == lines(will))
}
