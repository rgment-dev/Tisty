//! What a plugin hears of a conversation: pieces that name no protocol, with the passwords covered.

use tisty_core::api::sharing::veiled::{Found, Hides};
use tisty_plugin::calls::talks::{
    TalkChoice, TalkDiff, TalkOption, TalkPiece, TalkPlan, TalkState, TalkStep, ToolDoes,
};
use tisty_talks::pieces::{By, Does, End, Kind, Notice, Piece, Step, Tool, whole_lines};
use tisty_talks::talk::{State, Talk};

use super::covering::{Cover, HALF_A_LINE, hides};
use crate::plugins::kept::passing::Word;

/// What one answer brings, near enough: a page more is asked for with what it says to send back.
const PAGE: usize = 300_000;
const PATHS_AT_MOST: usize = 50;
const LONGEST_NAME: usize = 1_000;
/// What begins at its own beginning.
const WHOLE: (bool, &str) = (false, "");

/// A part of a conversation, as it was when it was looked at.
pub struct Part {
    pieces: Vec<Piece>,
    options: Vec<TalkOption>,
    state: State,
    asks: bool,
    then: u64,
    more: bool,
}

/// What is told of it, and the notices whose words are the window's to say, by their place.
pub struct Told {
    pub state: TalkState,
    pub asks: bool,
    pub items: Vec<TalkPiece>,
    pub said_by_tisty: Vec<(String, &'static str)>,
    pub options: Vec<TalkOption>,
    pub veiled: u32,
    pub next: Option<u64>,
    /// The pieces with something covered that will not change by themselves, in the order they are told.
    pub holding: Vec<Held>,
}

/// One piece as it was at that change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub at: At,
    pub found: Vec<Found>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct At {
    id: u64,
    changed: u64,
}

impl std::fmt::Display for At {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(to, "{}.{}", self.id, self.changed)
    }
}

pub fn state(state: State) -> TalkState {
    match state {
        State::Opening | State::Working => TalkState::Working,
        State::Asking => TalkState::Asking,
        State::Resting => TalkState::Resting,
        State::Closed(_) => TalkState::Closed,
    }
}

impl Part {
    /// Taken in one look, and as little as goes in a page, so whoever talks is not held up while it is covered.
    pub fn since(talk: &Talk, then: u64) -> Self {
        // While it is said again nobody knows yet what of it was left midway.
        let opening = talk.state() == State::Opening;
        let mut changed: Vec<&Piece> = talk.log().since(then).filter(|_| !opening).collect();
        changed.sort_by_key(|one| one.changed);
        let mut room = PAGE;
        let many = changed.len();
        let fits = changed.iter().take_while(|one| {
            let fits = room > 0;
            room = room.saturating_sub(one.kind.weight());
            fits
        });
        let pieces: Vec<Piece> = fits.map(|one| (*one).clone()).collect();
        let more = pieces.len() < many;
        let options = talk.choices().iter().filter(|one| !talk.guards(&one.id));
        let options = options.map(|one| TalkOption {
            option: one.id.clone(),
            title: one.title.clone(),
            value: one.value.clone(),
            values: one
                .values
                .iter()
                .map(|value| TalkChoice {
                    value: value.value.clone(),
                    title: value.title.clone(),
                })
                .collect(),
        });
        Self {
            then: pieces.last().map_or(then, |one| one.changed),
            pieces,
            options: options.collect(),
            state: talk.state(),
            asks: talk.asks_first(),
            more,
        }
    }

    /// `said`: what the person wants done with what is secret in each piece. What still arrives is only covered.
    pub fn told(&self, cover: &Cover, said: &dyn Fn(At) -> Word) -> Told {
        let mut said_by_tisty = Vec::new();
        let mut hidden = Hidden {
            cover,
            word: Word::Covered,
            at: None,
            many: 0,
            found: Vec::new(),
        };
        let mut pieces = self.pieces.clone();
        pieces.sort_by_key(|one| one.id);
        let mut items = Vec::new();
        let mut holding = Vec::new();
        for one in pieces {
            let id = one.id.to_string();
            let at = At {
                id: one.id,
                changed: one.changed,
            };
            holding.extend(hidden.leaves());
            let stands = stands(&one);
            hidden.word = if stands { said(at) } else { Word::Covered };
            hidden.at = stands.then_some(at);
            let known = |hidden: &mut Hidden<'_>, text: &str| hidden.over(&id, text, Hides::Known);
            match one.kind {
                Kind::Said(ref text) | Kind::Thought(ref text) | Kind::Earlier(ref text) => {
                    let begins = (one.starts_midway, one.before.as_str());
                    let text = hidden.lines(&id, text, begins, one.end, Hides::Known);
                    // Nothing of it can be told yet, and it is told again as soon as it changes.
                    if text.is_empty() && one.end == End::Open {
                        continue;
                    }
                    items.push(match one.kind {
                        Kind::Thought(_) => TalkPiece::Thought { id, text },
                        Kind::Earlier(_) => TalkPiece::Earlier { id, text },
                        _ => TalkPiece::Said { id, text },
                    });
                }
                Kind::Sent { text, by, beside } => items.push(TalkPiece::Sent {
                    text: known(&mut hidden, &text),
                    id,
                    mine: by == By::Plugin,
                    things: u32::try_from(beside.len()).unwrap_or(u32::MAX),
                }),
                Kind::Did(tool) => items.push(did(id, &tool, &mut hidden)),
                Kind::Plan(steps) => {
                    let steps = steps.iter().enumerate().map(|(nth, one)| TalkPlan {
                        text: hidden.over(&format!("{id} step {nth}"), &one.text, Hides::Known),
                        step: step(one.step),
                    });
                    let steps = steps.collect();
                    items.push(TalkPiece::Plan { id, steps });
                }
                Kind::Offers(all) => {
                    let all = all.into_iter().filter(|one| cover.leaves(&one.name));
                    items.extend(all.enumerate().map(|(nth, one)| {
                        let id = format!("{id}.{nth}");
                        TalkPiece::Command {
                            text: short(hidden.over(&id, &one.text, Hides::Known)),
                            name: one.name,
                            id,
                        }
                    }));
                }
                Kind::Usage { used, size } => items.push(TalkPiece::Usage { id, used, size }),
                Kind::Notice(Notice::Told(words)) => {
                    let text = known(&mut hidden, &words);
                    items.push(TalkPiece::Notice { id, text });
                }
                Kind::Notice(notice) => {
                    said_by_tisty.push((id.clone(), named(&notice)));
                    let text = String::new();
                    items.push(TalkPiece::Notice { id, text });
                }
                Kind::Unknown => items.push(TalkPiece::Unknown { id }),
            }
        }
        holding.extend(hidden.leaves());
        hidden.word = Word::Covered;
        let options = offered(self.options.clone(), &mut hidden);
        let over = matches!(self.state, State::Closed(_)) && !self.more;
        Told {
            state: state(self.state),
            asks: self.asks,
            items,
            said_by_tisty,
            options,
            veiled: hidden.many,
            next: (!over).then_some(self.then),
            holding,
        }
    }
}

/// Whether it is over: what still arrives is told again when it changes, and only then is anybody asked about it.
fn stands(one: &Piece) -> bool {
    match &one.kind {
        // With more names than are kept all of it is covered, and there is no key to ask about.
        Kind::Did(tool) => !tool.about.crowded() && matches!(tool.step, Step::Done | Step::Failed),
        // Each of these has a name that is said back, and one with a password in it is left out.
        Kind::Offers(_) => false,
        _ => one.end != End::Open,
    }
}

struct Hidden<'a> {
    cover: &'a Cover,
    word: Word,
    /// The piece it is at, once that one stands.
    at: Option<At>,
    many: u32,
    found: Vec<Found>,
}

impl Hidden<'_> {
    fn over(&mut self, place: &str, text: &str, hides: Hides) -> String {
        if self.word == Word::AsIs || text.is_empty() {
            return text.to_owned();
        }
        let (text, found) = self.cover.over(place, text, hides);
        self.noted(found);
        self.left(text)
    }

    fn leaves(&mut self) -> Option<Held> {
        let found = std::mem::take(&mut self.found);
        let at = self.at.take()?;
        (!found.is_empty()).then_some(Held { at, found })
    }

    fn noted(&mut self, found: Vec<Found>) {
        self.many += u32::try_from(found.len()).unwrap_or(u32::MAX);
        self.found.extend(found);
    }

    fn left(&self, text: String) -> String {
        match self.word {
            Word::LeftOut => HALF_A_LINE.to_owned(),
            _ => text,
        }
    }

    /// Only its whole lines, but to whom may have the passwords: half of one reads as any other word.
    fn lines(
        &mut self,
        place: &str,
        text: &str,
        (midway, before): (bool, &str),
        end: End,
        hides: Hides,
    ) -> String {
        if self.word == Word::AsIs || text.is_empty() {
            return text.to_owned();
        }
        let from = match midway {
            true => text.find('\n').map_or(text.len(), |at| at + 1),
            false => 0,
        };
        let whole = match end {
            End::Whole => &text[from..],
            End::Open | End::Cut => whole_lines(&text[from..]),
        };
        let left = end == End::Cut && from + whole.len() < text.len();
        let before = format!("{before}{}", &text[..from]);
        let (mut said, found) = self.cover.over_after(&before, place, whole, hides);
        self.noted(found);
        if from > 0 {
            self.many += 1;
            said.insert_str(0, &format!("{HALF_A_LINE}\n"));
        }
        if left {
            self.many += 1;
            said.push_str(HALF_A_LINE);
        }
        self.left(said)
    }
}

/// One whose name would have to be covered is left out: its name is what is said back.
fn offered(mut options: Vec<TalkOption>, hidden: &mut Hidden<'_>) -> Vec<TalkOption> {
    let cover = hidden.cover;
    options.retain(|one| cover.leaves(&one.option) && cover.leaves(&one.value));
    for one in &mut options {
        one.title = short(hidden.over("option", &one.title, Hides::Known));
        one.values.retain(|it| cover.leaves(&it.value));
        for it in &mut one.values {
            it.title = short(hidden.over("value", &it.title, Hides::Known));
        }
    }
    options
}

/// Covered before it is cut, or half a password would be left at the end.
fn short(mut text: String) -> String {
    text.truncate(text.floor_char_boundary(LONGEST_NAME));
    text
}

/// Whether it says no more than what is done to one file, as `cat .env` does, with no value to cover.
fn only_names(title: &str) -> bool {
    let mut words = title.split_whitespace();
    let does = words.next().unwrap_or_default();
    let of = words.next().unwrap_or_default();
    does.chars().all(char::is_alphabetic)
        && !of.contains(['=', '<', '>', '|', ';', '&'])
        && words.next().is_none()
}

fn did(id: String, tool: &Tool, hidden: &mut Hidden<'_>) -> TalkPiece {
    let end = match tool.step {
        Step::Pending | Step::Running => End::Open,
        _ if tool.unended => End::Cut,
        Step::Done | Step::Failed => End::Whole,
    };
    let hides_all = match tool.about.crowded() {
        true => Hides::Every,
        false => hides(tool.about.names()),
    };
    let hides_title = match only_names(&tool.title) {
        true => Hides::Known,
        false => hides_all,
    };
    let at = |part: &str, nth: usize| format!("{id} {part} {nth}");
    let paths = tool.paths.iter().take(PATHS_AT_MOST).enumerate();
    let diffs = tool.diffs.iter().enumerate().map(|(nth, one)| {
        // With no word of which file it is, it may be any of those the call is about.
        let hides = match one.path.is_empty() {
            true => hides_all,
            false => hides([one.path.as_str()]),
        };
        TalkDiff {
            path: short(hidden.over(&at("at", nth), &one.path, Hides::Known)),
            was: one
                .was
                .as_ref()
                .map(|was| hidden.lines(&at("was", nth), was, WHOLE, end, hides)),
            now: hidden.lines(&at("now", nth), &one.now, WHOLE, end, hides),
        }
    });
    let diffs = diffs.collect();
    TalkPiece::Tool {
        title: short(hidden.over(&at("title", 0), &tool.title, hides_title)),
        does: does(tool.does),
        step: step(tool.step),
        paths: paths
            .map(|(nth, one)| short(hidden.over(&at("path", nth), one, Hides::Known)))
            .collect(),
        diffs,
        output: tool
            .output
            .as_ref()
            .map(|text| hidden.lines(&at("output", 0), text, WHOLE, end, hides_all)),
        id,
    }
}

const fn does(it: Does) -> ToolDoes {
    match it {
        Does::Read => ToolDoes::Read,
        Does::Change => ToolDoes::Change,
        Does::Delete => ToolDoes::Delete,
        Does::Move => ToolDoes::Move,
        Does::Run => ToolDoes::Run,
        Does::Search => ToolDoes::Search,
        Does::Other => ToolDoes::Other,
    }
}

const fn step(it: Step) -> TalkStep {
    match it {
        Step::Pending => TalkStep::Pending,
        Step::Running => TalkStep::Running,
        Step::Done => TalkStep::Done,
        Step::Failed => TalkStep::Failed,
    }
}

/// The window says it in the person's language.
const fn named(notice: &Notice) -> &'static str {
    match notice {
        Notice::AsksNoMore => "asks-no-more",
        Notice::Compacted => "compacted",
        Notice::CutShort => "cut-short",
        Notice::Declined => "declined",
        Notice::Failed => "failed",
        Notice::OldestGone => "oldest-gone",
        Notice::SignedOut => "signed-out",
        Notice::Stopped => "stopped",
        Notice::Told(_) => "",
    }
}

#[cfg(test)]
#[path = "told_test.rs"]
mod tests;
