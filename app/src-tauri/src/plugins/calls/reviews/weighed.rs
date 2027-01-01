//! What the words that wait bring for the person to look at, and what was there before them.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;

use tisty_core::api::documents::awaiting::{Kind, Name, Shelf, Waits};
use tisty_core::api::mcp::hook_meter::SignalKind;
use tisty_core::api::sharing::veiled::{Hides, Seal, holds_a_mark, unnumbered, veiled};
use tisty_core::api::syncing::agents;
use tisty_core::api::syncing::linked::printed;
use tisty_core::event::Thing as Kept;
use tisty_markdown::fences::fenced_spans;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::reviews::ReviewSign;
use tisty_plugin::calls::things::Thing;
use tisty_plugin::record::Installed;

use crate::answers::hook_signals::added;
use crate::plugin_bridge::agents::again;
use crate::plugins::asking::reviews::readable;
use crate::plugins::asking::versions::Versions;
use crate::{Session, held};

/// The files a mirror writes that are words and not code, unless a block of them says so.
const PROSE: [&str; 4] = ["md", "markdown", "mdc", "txt"];

type Weighed = (Option<Thing>, Option<Vec<ReviewSign>>);

pub(super) fn of_words(session: &Mutex<Session>, record: &Installed, one: &Waits) -> Weighed {
    let (texts, base) = {
        let now = held(session);
        (texts(&now, record, one), base(&now, one))
    };
    let before = base.and_then(|(file, print)| {
        let pass = again(record)(Method::named("reviews.list")?).ok()?;
        let versions = Versions {
            session,
            pass: &pass,
            stopped: &|| false,
        };
        versions.named_then(&file, &print)
    });
    let (before, was) = before.unzip();
    let was = was.unwrap_or_default();
    let signs = texts.map(|all| {
        let each = all.iter().flat_map(|text| in_a_document(&was, text));
        in_order(each.collect())
    });
    (before, signs)
}

/// The words of a clash that are not in Tisty yet, only while they are those that were listed.
pub(super) fn of_a_file((at, print): &(PathBuf, String)) -> Option<Vec<ReviewSign>> {
    let bytes = std::fs::read(at).ok()?;
    if printed(&bytes) != *print {
        return None;
    }
    let text = String::from_utf8_lossy(&bytes);
    let ending = at.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    if PROSE.iter().any(|one| one.eq_ignore_ascii_case(ending)) {
        return Some(in_order(in_a_document("", &text)));
    }
    let shown = marked(&text, Hides::of(&at.to_string_lossy()));
    let mut signs = read_in("", &unnumbered(&shown));
    signs.extend(hidden_in("", &shown));
    Some(in_order(signs))
}

/// Those of every document a yes would leave, and nothing when the plugin may not read them.
fn texts(now: &Session, record: &Installed, one: &Waits) -> Option<Vec<String>> {
    let text = readable(now, record, one)?;
    let Name::AgentDraft(id) = one.name else {
        return Some(vec![text]);
    };
    let made = &now.state.drafts.get(&id)?.made;
    let whom = agents::suggested(made)?;
    let docs = agents::documents(made, &whom, &now.config.device_id).ok()?;
    Some(docs.into_iter().map(|(_, body)| body).collect())
}

/// The document a change is of, and the print of what it was proposed over.
fn base(now: &Session, one: &Waits) -> Option<(String, String)> {
    let Some(Kept::Doc(id)) = &one.of else {
        return None;
    };
    let print = match one.name {
        _ if one.kind != Kind::Change => None,
        Name::Proposed(id) => Shelf::of(&now.paths).read(id)?.card.base,
        Name::AgentChange(id) => now.state.proposals.get(&id)?.base.clone(),
        Name::AgentDraft(_) | Name::Called(_) | Name::Other(_) => None,
    };
    Some((now.state.docs.get(id)?.file.clone(), print?))
}

fn marked(text: &str, hides: Hides) -> String {
    veiled(text, hides, &Seal::new([0; 32], "")).text
}

// By what is seen of each line, as `history.compare` does: that a secret is the same one is never told.
fn hidden_in(was: &str, shown: &str) -> Option<ReviewSign> {
    let old: BTreeSet<&str> = was.lines().map(str::trim).collect();
    let new = |line: &str| holds_a_mark(line) && !old.contains(unnumbered(line).trim());
    shown.lines().any(new).then_some(ReviewSign::Secret)
}

// Prose names `fetch` or `socket` with nothing to run, and the bar of a table reads as a pipe.
fn in_a_document(was: &str, text: &str) -> Vec<ReviewSign> {
    let code = |text: &str| -> String {
        let spans = fenced_spans(text).into_iter();
        spans.map(|(from, to)| &text[from..to]).collect()
    };
    let prose = |text: &str| -> String {
        let lines = text.split_inclusive('\n');
        let bare = |line: &str| match line.trim_start().starts_with('|') {
            true => line.replace('|', " "),
            false => line.to_owned(),
        };
        lines.map(bare).collect()
    };
    let was = unnumbered(&marked(was, Hides::Known));
    let shown = marked(text, Hides::Known);
    let text = unnumbered(&shown);
    let mut signs = read_in(&code(&was), &code(&text));
    let all = read_in(&prose(&was), &prose(&text));
    signs.extend(all.into_iter().filter(|sign| *sign == ReviewSign::Fetched));
    signs.extend(hidden_in(&was, &shown));
    signs
}

fn read_in(was: &str, words: &str) -> Vec<ReviewSign> {
    let signs = added(was.as_bytes(), words.as_bytes()).into_iter();
    signs.filter_map(|sign| sign_of(sign.kind)).collect()
}

fn sign_of(kind: SignalKind) -> Option<ReviewSign> {
    match kind {
        SignalKind::Fetched => Some(ReviewSign::Fetched),
        SignalKind::Network => Some(ReviewSign::Network),
        SignalKind::Credentials => Some(ReviewSign::Credentials),
        // Both are told apart: who wrote it, and what is covered.
        SignalKind::ThirdParty | SignalKind::Secret => None,
    }
}

fn in_order(mut signs: Vec<ReviewSign>) -> Vec<ReviewSign> {
    signs.sort();
    signs.dedup();
    signs
}

#[cfg(test)]
#[path = "weighed_test.rs"]
mod tests;
