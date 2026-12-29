use super::Proposal;
use crate::docs::print_of_text;
use crate::merge::Pick;
use crate::merge::lines::{Piece, pieces, uneven, woven};

/// What a yes would do, against what the thing says now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landing<'a> {
    /// It says so already.
    There,
    /// Nobody touched it since: it takes the words proposed, whole.
    Takes(&'a str),
    /// Somebody wrote there since, and both fit: this is what they make together.
    Joins(String),
    /// Both touched the same lines, and the person picks for each torn piece. Mine is what it says now, and theirs what is
    /// proposed. All the pieces are here, for what the proposal changes elsewhere is part of the yes too.
    Torn(Vec<Piece<'a>>),
    /// What it would change is gone.
    Lost,
}

pub fn landing<'a>(proposal: &'a Proposal, now: Option<&'a str>) -> Landing<'a> {
    let text = proposal.text.as_str();
    let (base, now) = match (proposal.base.as_deref(), now) {
        (None, _) => return Landing::Takes(text),
        (Some(_), None) => return Landing::Lost,
        (Some(base), Some(now)) => (base, now),
    };
    // Written once, a joined text can join again and say things twice; what a yes was about to leave tells it apart.
    let landed = |print: &String| *print == print_of_text(now);
    if now == text || proposal.card.agreed.as_ref().is_some_and(landed) {
        return Landing::There;
    }
    if now == base {
        return Landing::Takes(text);
    }
    let pieces = pieces(base, now, text);
    match woven(&pieces, &[]) {
        Some(whole) if whole == now => Landing::There,
        Some(whole) => Landing::Joins(whole),
        None => Landing::Torn(pieces),
    }
}

/// The words a yes would leave, and what they would be written over. The window shows these words, never only the picks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lands {
    pub text: String,
    /// Names what it says now; none for something new.
    pub over: Option<String>,
    /// Put together from two hands, it may say a line twice or leave out one that both kept, and the window says so.
    pub uneven: bool,
}

/// What the window showed when the person said yes, each by its print.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown<'a> {
    pub text: &'a str,
    pub over: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotLanded {
    /// Nothing to do: it says so already.
    There,
    Lost,
    /// It was decided or taken back, or its words are lost.
    Settled,
    /// The picks are not one for each torn piece.
    Unpicked,
    /// Not what the person was shown.
    Changed,
}

pub fn lands(proposal: &Proposal, now: Option<&str>, picks: &[Pick]) -> Result<Lands, NotLanded> {
    let (text, together) = match landing(proposal, now) {
        Landing::There => return Err(NotLanded::There),
        Landing::Lost => return Err(NotLanded::Lost),
        Landing::Torn(pieces) => (woven(&pieces, picks).ok_or(NotLanded::Unpicked)?, true),
        _ if !picks.is_empty() => return Err(NotLanded::Unpicked),
        Landing::Takes(text) => (text.to_string(), false),
        Landing::Joins(text) => (text, true),
    };
    let over = proposal.base.is_some().then_some(now).flatten();
    Ok(Lands {
        over: over.map(print_of_text),
        uneven: together && uneven(&text, now.unwrap_or_default(), &proposal.text),
        text,
    })
}

pub(super) fn agreed(
    proposal: &Proposal,
    now: Option<&str>,
    picks: &[Pick],
    shown: Shown<'_>,
) -> Result<Lands, NotLanded> {
    let lands = lands(proposal, now, picks)?;
    match lands.over.as_deref() == shown.over && print_of_text(&lands.text) == shown.text {
        true => Ok(lands),
        false => Err(NotLanded::Changed),
    }
}
