use serde_json::{Value, json};
use tisty_core::api::documents::docs;
use tisty_core::api::links::brainstorm;
use tisty_core::event::Idea;
use tisty_core::model::Kept;
use tisty_core::{Paths, State, Store};

use super::sheet;
use crate::mcp::documents::told::retold;
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::filed_ideas::Filed;
use crate::mcp::kept::store_opened;

// Filing moves the idea, as the window's «File in a document» does, so the sheet holds only what waits.
pub(in crate::mcp) fn filed_off(
    paths: &Paths,
    state: &State,
    store: &mut Store,
    said: &str,
    into: &str,
) -> Option<Filed> {
    if !brainstorm::files_an_idea(said) {
        return None;
    }
    let (kept, body) = sheet(paths, state)?;
    if kept.file == into {
        return None;
    }
    let named = doc_named(state, &kept.file);
    let on = brainstorm::ideas_on(&body);
    let quoted = brainstorm::quoted(said);
    let same_words = |one: &Idea| {
        quoted
            .as_deref()
            .is_some_and(|words| one.text.split_whitespace().eq(words.split_whitespace()))
    };
    let head = tisty_markdown::idea_head(said.trim_start());
    let headed_alike = |one: &Idea| {
        let theirs = tisty_markdown::idea_parts(&one.heading);
        theirs.when == head.when && (head.hue.is_none() || theirs.hue == head.hue)
    };
    let found = on
        .iter()
        .find(|one| headed_alike(one) && same_words(one))
        .or_else(|| on.iter().find(|one| same_words(one)));
    // A note headed like no idea on the sheet is a sticky note of its own, not a filing.
    let Some(idea) = found.cloned() else {
        let named_one = on.iter().find(|one| headed_alike(one))?;
        return Some(Filed {
            said: format!(
                " This note is headed as «{}» on {named}, but its words are not that idea's, so \
                 the sheet still holds it: a filed idea goes alone, its words as the sheet has \
                 them. If this note files it, mark that idea `moved` with `doc_annotate` (`action: \
                 \"flag\"`), `instead` \"{into}\", rather than adding the note again.",
                named_one.text
            ),
            off: false,
        });
    };
    Some(match taken_off(paths, state, store, kept, &idea) {
        Some(()) => Filed {
            said: format!(" The idea it quotes left {named}, as filing it from the window does."),
            off: true,
        },
        None => still_waits(&named, &idea, &format!("\"{into}\"")),
    })
}

pub(super) fn taken_off(
    paths: &Paths,
    state: &State,
    store: &mut Store,
    kept: &Kept,
    idea: &Idea,
) -> Option<()> {
    let whole = docs::amend(
        &paths.docs(),
        &store_opened::writing(paths),
        &kept.file,
        |was| brainstorm::without(was, idea),
    )
    .ok()??;
    let _ = retold(state, store, &kept.file, &whole);
    Some(())
}

pub(super) fn still_waits(named: &str, idea: &Idea, into: &str) -> Filed {
    Filed {
        said: format!(
            " «{}» could not be taken off {named} just now, so it still waits there: mark it \
             `moved` with `doc_annotate` (`action: \"flag\"`), `instead` {into}.",
            idea.text
        ),
        off: false,
    }
}

pub(in crate::mcp) fn filed_too(mut answer: Value, filed: Option<Filed>) -> Value {
    let Some(filed) = filed else {
        return answer;
    };
    for at in ["/content/0/text", "/structuredContent/said"] {
        if let Some(Value::String(said)) = answer.pointer_mut(at) {
            said.push_str(&filed.said);
        }
    }
    if let Some(Value::Object(kept)) = answer.pointer_mut("/structuredContent") {
        kept.insert("idea_filed".into(), json!(filed.off));
    }
    answer
}
