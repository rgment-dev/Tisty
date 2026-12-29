//! What a plugin hears of a conversation: pieces that name no protocol, with the passwords covered.

use tisty_plugin::calls::talks::{
    TalkChoice, TalkDiff, TalkOption, TalkPiece, TalkPlan, TalkState, TalkStep, ToolDoes,
};
use tisty_talks::pieces::{By, Does, Kind, Notice, Piece, Step, Tool};
use tisty_talks::talk::{State, Talk};

use super::covering::Cover;

/// What one answer brings, near enough: a page more is asked for with what it says to send back.
const PAGE: usize = 300_000;
const PATHS_AT_MOST: usize = 50;
const LONGEST_NAME: usize = 1_000;

/// A part of a conversation, as it was when it was looked at.
pub struct Part {
    pieces: Vec<Piece>,
    /// The words still being said, which may end in half a password.
    unfinished: Option<u64>,
    working: bool,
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
    pub next: Option<String>,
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
        let working = matches!(
            talk.state(),
            State::Opening | State::Working | State::Asking
        );
        let mut changed: Vec<&Piece> = talk.log().since(then).collect();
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
        let speaking = |one: &&Piece| matches!(one.kind, Kind::Said(_) | Kind::Thought(_));
        let last = talk
            .log()
            .pieces()
            .filter(speaking)
            .last()
            .map(|one| one.id);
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
            unfinished: last.filter(|_| working),
            working,
            options: options.collect(),
            state: talk.state(),
            asks: talk.asks_first(),
            more,
        }
    }

    pub fn told(mut self, cover: &Cover) -> Told {
        let mut said_by_tisty = Vec::new();
        let mut veiled = 0;
        let mut then = self.then;
        self.pieces.sort_by_key(|one| one.id);
        let mut items = Vec::new();
        for one in self.pieces {
            let id = one.id.to_string();
            let mut hide = |text: &str| {
                let (text, many) = cover.over(&id, text);
                veiled += many;
                text
            };
            let words = match (&one.kind, cover.is_off()) {
                (Kind::Said(text) | Kind::Thought(text), false)
                    if self.unfinished == Some(one.id) =>
                {
                    // Told again whole once it is, so what is sent back stays before it.
                    then = then.min(one.changed.saturating_sub(1));
                    Some(whole_lines(text).to_owned())
                }
                (Kind::Said(text) | Kind::Thought(text) | Kind::Earlier(text), _) => {
                    Some(text.clone())
                }
                _ => None,
            };
            if words.as_ref().is_some_and(String::is_empty) {
                continue;
            }
            let text = words.map(|words| hide(&words)).unwrap_or_default();
            match one.kind {
                Kind::Said(_) => items.push(TalkPiece::Said { id, text }),
                Kind::Thought(_) => items.push(TalkPiece::Thought { id, text }),
                Kind::Earlier(_) => items.push(TalkPiece::Earlier { id, text }),
                Kind::Sent { text, by, beside } => items.push(TalkPiece::Sent {
                    text: hide(&text),
                    id,
                    mine: by == By::Plugin,
                    things: u32::try_from(beside.len()).unwrap_or(u32::MAX),
                }),
                Kind::Did(tool) => {
                    let runs = matches!(tool.step, Step::Pending | Step::Running);
                    let runs = runs && self.working;
                    let half = !cover.is_off() && (tool.cut || runs);
                    if half && runs {
                        then = then.min(one.changed.saturating_sub(1));
                    }
                    let tool = did(id.clone(), tool, half, &mut hide);
                    items.push(tool);
                }
                Kind::Plan(steps) => {
                    let steps = steps.into_iter().map(|one| TalkPlan {
                        text: hide(&one.text),
                        step: step(one.step),
                    });
                    let steps = steps.collect();
                    items.push(TalkPiece::Plan { id, steps });
                }
                Kind::Offers(all) => {
                    for (at, one) in all.into_iter().enumerate() {
                        items.push(TalkPiece::Command {
                            id: format!("{id}.{at}"),
                            text: hide(&one.text),
                            name: hide(&one.name),
                        });
                    }
                }
                Kind::Usage { used, size } => items.push(TalkPiece::Usage { id, used, size }),
                Kind::Notice(Notice::Told(words)) => {
                    let text = hide(&words);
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
        let mut hide = |text: &mut String| {
            let (covered, many) = cover.over("", text);
            veiled += many;
            *text = covered;
        };
        let mut options = self.options;
        for one in &mut options {
            hide(&mut one.title);
            one.values.iter_mut().for_each(|it| hide(&mut it.title));
        }
        let over = matches!(self.state, State::Closed(_)) && !self.more;
        Told {
            state: state(self.state),
            asks: self.asks,
            items,
            said_by_tisty,
            options,
            veiled,
            next: (!over).then(|| then.to_string()),
        }
    }
}

/// Covered before it is cut, or half a password would be left at the end.
fn short(mut text: String) -> String {
    text.truncate(text.floor_char_boundary(LONGEST_NAME));
    text
}

/// What ends midway may end in half a password, which nobody can tell from a word.
fn whole_lines(text: &str) -> &str {
    &text[..text.rfind('\n').map_or(0, |at| at + 1)]
}

fn did(id: String, tool: Tool, half: bool, hide: &mut impl FnMut(&str) -> String) -> TalkPiece {
    let paths = tool.paths.iter().take(PATHS_AT_MOST);
    let mut whole = |text: &str| match half {
        true => hide(whole_lines(text)),
        false => hide(text),
    };
    let output = tool.output.map(|text| whole(&text));
    let diffs: Vec<TalkDiff> = tool
        .diffs
        .iter()
        .map(|one| TalkDiff {
            path: one.path.clone(),
            was: one.was.as_ref().map(|was| whole(was)),
            now: whole(&one.now),
        })
        .collect();
    TalkPiece::Tool {
        id,
        title: short(hide(&tool.title)),
        does: does(tool.does),
        step: step(tool.step),
        paths: paths.map(|one| short(hide(one))).collect(),
        diffs: diffs
            .into_iter()
            .map(|one| TalkDiff {
                path: short(hide(&one.path)),
                ..one
            })
            .collect(),
        output,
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
