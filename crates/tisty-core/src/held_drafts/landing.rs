use tisty_markdown::diagrams::{Seek, sought_in};

use super::{Draft, To};
use crate::merge::bytes::{alike, joined, written_over};

/// What saving a draft does to its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landing {
    /// The place says it already.
    There,
    /// The place takes these words, whole.
    Takes(String),
    /// Somebody else wrote there and both do not fit: the person decides, and the draft stays.
    Waits,
    /// The place is gone: the draft stays and is offered.
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    Same,
    Changed,
    Lost,
}

/// `now` is what the place says, and nothing when it is not there.
pub fn stands(draft: &Draft, now: Option<&str>) -> Stands {
    match (&draft.to, now) {
        (To::New { .. }, _) => Stands::Same,
        (_, None) => Stands::Lost,
        (_, Some(now)) => match draft
            .base
            .as_ref()
            .is_some_and(|base| alike(&base.text, now))
        {
            true => Stands::Same,
            false => Stands::Changed,
        },
    }
}

pub fn landing(draft: &Draft, now: Option<&str>) -> Landing {
    let text = &draft.text;
    if draft.to.is_new() {
        return Landing::Takes(text.clone());
    }
    let Some(now) = now else {
        return Landing::Lost;
    };
    if alike(now, text) {
        return Landing::There;
    }
    let Some(base) = &draft.base else {
        return Landing::Waits;
    };
    if alike(&base.text, now) {
        return Landing::Takes(written_over(now, text));
    }
    let whole = draft.to.weaves().then(|| joined(&base.text, text, now));
    whole.flatten().map_or(Landing::Waits, Landing::Takes)
}

/// What Tisty does by itself when the page closes; `draft.closed` says whether the person is asked about what waits.
pub fn on_closing(draft: &Draft, now: Option<&str>) -> Landing {
    match draft.closed.saves() {
        true => landing(draft, now),
        false => Landing::Waits,
    }
}

/// What the block a draft was written over says now: the one that still reads as it did, or whatever took its place.
pub fn block_now(draft: &Draft, body: &str) -> Option<String> {
    Some(block_at(draft, body)?.1)
}

/// The same, with its place among those of its language.
pub fn block_at(draft: &Draft, body: &str) -> Option<(usize, String)> {
    let To::Block { language, nth, .. } = &draft.to else {
        return None;
    };
    let all = sought_in(body, Seek::Fence(language));
    let reads = |said: &str| {
        all.iter()
            .enumerate()
            .filter(|(_, one)| one.source == said)
            .min_by_key(|(at, _)| at.abs_diff(*nth))
            .map(|(at, one)| (at, one.source.to_owned()))
    };
    let was = draft.base.as_ref().and_then(|base| reads(&base.text));
    was.or_else(|| reads(&draft.text))
        .or_else(|| all.get(*nth).map(|one| (*nth, one.source.to_owned())))
}

/// The one change that turns a text into another: what it takes out, from where to where, and what it puts in.
pub(super) fn change<'a>(was: &str, now: &'a str) -> (usize, usize, &'a str) {
    let mut head = was
        .bytes()
        .zip(now.bytes())
        .take_while(|(one, other)| one == other)
        .count();
    while !was.is_char_boundary(head) || !now.is_char_boundary(head) {
        head -= 1;
    }
    let (left, right) = (&was[head..], &now[head..]);
    let mut tail = left
        .bytes()
        .rev()
        .zip(right.bytes().rev())
        .take_while(|(one, other)| one == other)
        .count();
    while !left.is_char_boundary(left.len() - tail) || !right.is_char_boundary(right.len() - tail) {
        tail -= 1;
    }
    (head, was.len() - tail, &now[head..now.len() - tail])
}
