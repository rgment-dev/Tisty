use tisty_core::State;
use tisty_core::api::links::refs;

use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::refused::Refused;

pub(in crate::mcp) fn line_of(lines: &[String], id: &str) -> Option<usize> {
    refs::paper_lines(&lines.join("\n"))
        .into_iter()
        .find(|(one, _)| one == id)
        .map(|(_, at)| at)
}

pub(in crate::mcp) fn card_alone(line: &str, id: &str) -> bool {
    card_any(line) && refs::papers(line.trim()) == vec![id.to_string()]
}

fn blank(lines: &[String], at: usize) -> bool {
    lines.get(at).is_none_or(|one| one.trim().is_empty())
}

pub(in crate::mcp) enum Held {
    After(String),
    Before(String),
    At(Spot<'static>),
}

impl Held {
    pub(in crate::mcp) fn spot(&self) -> Spot<'_> {
        match self {
            Held::After(one) => Spot::After(one),
            Held::Before(one) => Spot::Before(one),
            Held::At(one) => *one,
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::mcp) enum Spot<'a> {
    After(&'a str),
    Before(&'a str),
    First,
    Last,
}

impl Spot<'_> {
    pub(in crate::mcp) fn anchor(&self) -> Option<&str> {
        match self {
            Spot::After(one) | Spot::Before(one) => Some(one),
            Spot::First | Spot::Last => None,
        }
    }

    pub(in crate::mcp) fn said(&self) -> &'static str {
        match self {
            Spot::After(_) => "after",
            Spot::Before(_) => "before",
            Spot::First => "first",
            Spot::Last => "last",
        }
    }
}

fn cards_in(lines: &[String]) -> Vec<usize> {
    let mut at: Vec<usize> = refs::paper_lines(&lines.join("\n"))
        .into_iter()
        .map(|(_, at)| at)
        .collect();
    at.dedup();
    at
}

fn card_any(line: &str) -> bool {
    let said = line.trim();
    said.starts_with("![")
        && said.ends_with(')')
        && refs::extract(said).len() == 1
        && refs::papers(said).len() == 1
}

pub(in crate::mcp) fn card_moved(
    body: &str,
    which: &str,
    title: &str,
    spot: Spot,
) -> Option<String> {
    let ending = match body.contains("\r\n") {
        true => "\r\n",
        false => "\n",
    };
    let mut lines: Vec<String> = body.lines().map(str::to_string).collect();
    if let Some(at) = line_of(&lines, which) {
        lines.remove(at);
        if at > 0 && at < lines.len() && blank(&lines, at) && blank(&lines, at - 1) {
            lines.remove(at);
        }
    }
    let at = match spot {
        Spot::After(anchor) => line_of(&lines, anchor)? + 1,
        Spot::Before(anchor) => line_of(&lines, anchor)?,
        Spot::First => cards_in(&lines).first().copied().unwrap_or(lines.len()),
        Spot::Last => match cards_in(&lines).last() {
            Some(one) => one + 1,
            None => {
                while lines.last().is_some_and(|one| one.trim().is_empty()) {
                    lines.pop();
                }
                lines.len()
            }
        },
    };
    lines.insert(at, refs::card(which, title));
    if !blank(&lines, at + 1) {
        lines.insert(at + 1, String::new());
    }
    if at > 0 && !blank(&lines, at - 1) {
        lines.insert(at, String::new());
    }
    let mut out = lines.join(ending);
    if !out.ends_with('\n') {
        out.push_str(ending);
    }
    Some(out)
}

pub(in crate::mcp) fn carried_off(
    state: &State,
    parent: &str,
    which: &str,
    at: usize,
    line: &str,
) -> Refused {
    Refused::Tool(format!(
        "line {} of {} names {} and says other things besides, so moving that line would carry \
         them off with it: {:?}. Nothing was moved. Put the line on its own with `doc_edit` \
         (`mode: \"patch\"`) first, or move it there yourself.",
        at + 1,
        doc_named(state, parent),
        doc_named(state, which),
        line.trim()
    ))
}
