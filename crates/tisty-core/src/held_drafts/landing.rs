use tisty_markdown::diagrams::{Seek, as_read, sought_in};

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
        (To::Into { .. }, Some(_)) => Stands::Same,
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
    if matches!(draft.to, To::New { .. }) {
        return Landing::Takes(text.clone());
    }
    let Some(now) = now else {
        return Landing::Lost;
    };
    if draft.to.is_new() {
        return Landing::Takes(text.clone());
    }
    // A block is written back with an end to its last line, whatever the page said.
    let same = |one: &str, other: &str| match draft.to.weaves() {
        true => alike(one, other),
        false => as_read(one) == as_read(other),
    };
    if same(now, text) {
        return Landing::There;
    }
    let Some(base) = &draft.base else {
        return Landing::Waits;
    };
    if same(&base.text, now) {
        return Landing::Takes(written_over(now, text));
    }
    let whole = draft.weaves().then(|| joined(&base.text, text, now));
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
    Some(block_at(draft, body)?.says)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// Its place among those of its language.
    pub nth: usize,
    pub says: String,
    /// Whether it could be no other: of several that said the same, one more or one less leaves it in doubt.
    pub sure: bool,
}

pub fn block_at(draft: &Draft, body: &str) -> Option<Block> {
    let To::Block { language, nth, .. } = &draft.to else {
        return None;
    };
    let all = sought_in(body, Seek::Fence(language));
    let twin = draft.base.as_ref().and_then(|base| base.twin);
    let reads = |said: &str| {
        let said = as_read(said);
        let same = all.iter().enumerate();
        let same = same.filter(|(_, one)| as_read(&one.source) == said);
        let same: Vec<usize> = same.map(|(at, _)| at).collect();
        let own = twin.filter(|twin| twin.of == same.len());
        let own = own.and_then(|twin| same.get(twin.nth));
        let near = same.iter().min_by_key(|at| at.abs_diff(*nth))?;
        let alone = same.len() == 1 && twin.is_none_or(|twin| twin.of < 2);
        Some((*own.unwrap_or(near), own.is_some() || alone))
    };
    let was = draft.base.as_ref().and_then(|base| reads(&base.text));
    // Its own words elsewhere are its own only once they went out: another block may say them too.
    let went = || Some((reads(&draft.sent.as_ref()?.text)?.0, true));
    // Changed since, it is the one in its place, as far as none was put in or taken out.
    let there = || Some((*nth, twin.is_none_or(|twin| twin.all == all.len())));
    let (nth, sure) = was.or_else(went).or_else(there)?;
    Some(Block {
        nth,
        says: all.get(nth)?.source.to_owned(),
        sure,
    })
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
