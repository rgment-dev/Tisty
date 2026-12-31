use tisty_core::api::syncing::agents;
use tisty_core::model::{FolderId, Kept};
use tisty_core::{Paths, State};

use super::community::community_on;
use super::refused::Refused;

/// Nobody keeps the folder of the agents on this computer, so nothing new waits for the person to approve.
pub(in crate::mcp) fn went(paths: &Paths) -> bool {
    let community = community_on(paths);
    tisty_plugin::keeping::folder_kept_by(&paths.plugins(), &paths.private(), community).is_none()
}

/// Only a document with the `agent:` key is kept so, and one holding a page that has it: any other in AGENTS is as
/// common as in any folder.
pub(in crate::mcp) fn left_out(paths: &Paths, state: &State, kept: &Kept) -> Result<(), Refused> {
    let docs = paths.docs();
    let owns = agents::owning(&docs, state);
    let own_page = || state.pages_of(kept.id).into_iter().any(&owns);
    if owns(kept) {
        return Err(document_kept(paths, kept));
    }
    match own_page() {
        true => Err(refused(
            &format!(
                "the document {:?}",
                kept.title.clone().unwrap_or_else(|| kept.file.clone())
            ),
            "One of its pages is an assistant's file: tell the person what to change, and they do it from the window.",
        )),
        false => Ok(()),
    }
}

/// Nothing comes into AGENTS through the tools: no page hung under a document there, no language beside one.
pub(in crate::mcp) fn nothing_brought(
    paths: &Paths,
    state: &State,
    up: &Kept,
) -> Result<(), Refused> {
    match agents::holds(state, up) {
        true => Err(folder_kept(paths)),
        false => Ok(()),
    }
}

// An `agent:` line added or changed anywhere would make an assistant's file, which only the person makes in AGENTS.
pub(in crate::mcp) fn agent_line_kept(before: &str, after: &str) -> Result<(), Refused> {
    let address = |body: &str| agents::Card::of(body).map(|card| (card.address(), card.computer));
    let after_card = address(after);
    // The key alone makes it one, though no card reads from it.
    let claims = agents::claimed(after) && !agents::claimed(before);
    match claims || after_card.is_some() && after_card != address(before) {
        true => Err(Refused::Tool(
            "an `agent:` line makes an assistant's own file, which only the person makes, in \
             AGENTS. Leave that line as it was. Nothing was written."
                .into(),
        )),
        false => Ok(()),
    }
}

pub(in crate::mcp) fn folder_left_out(
    paths: &Paths,
    state: &State,
    at: Option<FolderId>,
    named: &str,
) -> Result<(), Refused> {
    let inside = at.is_some_and(|at| agents::holds_folder(state, at));
    match inside || loosely(named) == loosely(agents::FOLDER) {
        true => Err(folder_kept(paths)),
        false => Ok(()),
    }
}

const PROPOSE: &str = "To change its text, propose it with `doc_edit`: `mode: \"rewrite\"` with \
                       `print` and full `content`, `mode: \"patch\"`, or `mode: \"append\"` at \
                       its end (on a hook, `rewrite` or `patch` of its script or its trigger lines), and \
                       nothing else with them. The person approves or discards it \
                       on the document's card.";

const TELL: &str = "To make a new rule, skill, hook or memory there, propose it with `doc_create` \
                    and `agent`; to change one, `doc_edit` on it. The person places, approves and \
                    applies it in the window; anything else, tell them and they do it from there. An \
                    ordinary document never goes in AGENTS: create or move it in any other folder, \
                    or in none by leaving `folder` out.";

pub(in crate::mcp) const OFF: &str = "The Agents plugin is not installed or is turned off here, so an assistant's files take \
                   no proposal now. Tell the person what you would change, and that they can install \
                   Agents or turn it on in Settings › Plugins; once it is on, propose it again. An \
                   ordinary document goes in any other folder, or in none.";

fn then<'a>(paths: &Paths, on: &'a str) -> &'a str {
    match went(paths) {
        true => OFF,
        false => on,
    }
}

pub(in crate::mcp) fn document_kept(paths: &Paths, kept: &Kept) -> Refused {
    let title = kept.title.clone().unwrap_or_else(|| kept.file.clone());
    refused(&format!("the document {title:?}"), then(paths, PROPOSE))
}

pub(in crate::mcp) fn folder_kept(paths: &Paths) -> Refused {
    refused(&format!("the folder {}", agents::FOLDER), then(paths, TELL))
}

fn refused(what: &str, then: &str) -> Refused {
    Refused::Tool(format!(
        "{what} holds an assistant's own files in AGENTS, which only the person changes, in Tisty: \
         nothing an assistant moves, files, marks or sums up there reaches them. {then}"
    ))
}

// Two names that read alike once blanks, controls, invisible marks, case and accents are gone.
pub(in crate::mcp) fn loosely(said: &str) -> String {
    let kept: String = said
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control() && !agents::invisible(*c))
        .collect();
    tisty_core::text::folded(&kept)
}
