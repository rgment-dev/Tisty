use serde_json::Value;
use tisty_core::{Paths, State, api::syncing::agents, model::FolderId, model::Kept};

use super::super::Refused;
use super::super::asked::text;
use super::super::mistaken::{NAMES_A_DOCUMENT, NAMES_A_FOLDER};
use tisty_core::api::documents::address;

pub(in crate::mcp) fn proposed_or_left(
    paths: &Paths,
    name: &str,
    args: &Value,
) -> Result<Option<Value>, Refused> {
    if super::super::catalogue::only_reads(name, &serde_json::json!({ "arguments": args })) {
        return Ok(None);
    }
    let state =
        tisty_core::cache::project(&paths.store(), paths.cache()).map_err(super::super::hitch)?;
    let off = went(paths);
    if super::super::drafting::asks(name, args) {
        if off {
            return Err(Refused::Tool(format!("Nothing was proposed. {OFF}")));
        }
        return super::super::drafting::drafted(paths, &state, args).map(Some);
    }
    let mut named = documents_named(args).filter_map(|said| kept_in_agents(paths, &state, said));
    if let Some((kept, exactly)) = named.next() {
        if exactly && super::super::proposing::takes(name, args) && !off {
            return super::super::proposing::proposed(paths, &state, name, args, &kept.file)
                .map(Some);
        }
        return Err(document_kept(paths, kept));
    }
    let into_agents = places_named(name, args).any(|said| place_in_agents(&state, &said))
        || named_alone(name, args).is_some_and(|said| meant_in_agents(&state, &said));
    if into_agents || makes_agents(name, args) {
        return Err(folder_kept(paths));
    }
    Ok(None)
}

/// Nobody keeps the folder of the agents on this computer, so nothing new waits for the person to approve.
pub(in crate::mcp) fn went(paths: &Paths) -> bool {
    let community = super::super::plugin_guides::community_on(paths);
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

const OFF: &str = "The Agents plugin is not installed or is turned off here, so an assistant's files take \
                   no proposal now. Tell the person what you would change, and that they can install \
                   Agents or turn it on in Settings › Plugins; once it is on, propose it again. An \
                   ordinary document goes in any other folder, or in none.";

fn then<'a>(paths: &Paths, on: &'a str) -> &'a str {
    match went(paths) {
        true => OFF,
        false => on,
    }
}

fn document_kept(paths: &Paths, kept: &Kept) -> Refused {
    let title = kept.title.clone().unwrap_or_else(|| kept.file.clone());
    refused(&format!("the document {title:?}"), then(paths, PROPOSE))
}

fn folder_kept(paths: &Paths) -> Refused {
    refused(&format!("the folder {}", agents::FOLDER), then(paths, TELL))
}

fn refused(what: &str, then: &str) -> Refused {
    Refused::Tool(format!(
        "{what} holds an assistant's own files in AGENTS, which only the person changes, in Tisty: \
         nothing an assistant moves, files, marks or sums up there reaches them. {then}"
    ))
}

fn documents_named(args: &Value) -> impl Iterator<Item = &str> {
    NAMES_A_DOCUMENT
        .iter()
        .filter_map(|key| args.get(*key))
        .flat_map(|said| match said {
            Value::Array(many) => many.iter().collect(),
            one => vec![one],
        })
        .filter_map(Value::as_str)
}

// Only the exact name may become a proposal; a loose likeness is refused all the same.
fn kept_in_agents<'a>(paths: &Paths, state: &'a State, said: &str) -> Option<(&'a Kept, bool)> {
    let meant = meant_document(said);
    state
        .docs
        .values()
        .filter_map(|one| {
            let exactly = one.file == said;
            (exactly || loosely(&one.file) == meant).then_some((one, exactly))
        })
        .find(|(one, _)| agents::owns(&paths.docs(), state, one))
}

fn meant_document(said: &str) -> String {
    let plain = loosely(said);
    match address::doc_asked(&plain) {
        Some(id) => id.to_string(),
        None => plain,
    }
}

fn meant_in_agents(state: &State, said: &str) -> bool {
    let meant = loosely(said);
    agents::trees(state).into_iter().any(|at| {
        state.folders.get(&at).is_some_and(|one| {
            [
                one.id.to_string(),
                one.name.clone(),
                state.trail(at).join("/"),
            ]
            .iter()
            .any(|name| loosely(name) == meant)
        })
    })
}

// The tools resolve a place with `folder_named` on this same value; only where it fails is a likeness enough.
fn place_in_agents(state: &State, said: &str) -> bool {
    match super::super::folder_named(state, said) {
        Ok(at) => agents::holds_folder(state, at),
        Err(_) => meant_in_agents(state, said),
    }
}

fn creating_folder(name: &str, args: &Value) -> bool {
    name == "doc_organize" && text(args, "action").as_deref() == Some("create_folder")
}

fn places_named(name: &str, args: &Value) -> impl Iterator<Item = String> {
    let given = NAMES_A_FOLDER.iter().filter_map(|key| text(args, key));
    let under = match creating_folder(name, args) {
        true => super::super::papers::filing::folder_asked(args)
            .ok()
            .and_then(|asked| asked.under),
        false => None,
    };
    given.chain(under)
}

// `create_folder` looks for a name sent alone at every depth, so that name must not be one in AGENTS.
fn named_alone(name: &str, args: &Value) -> Option<String> {
    let asked = creating_folder(name, args)
        .then(|| super::super::papers::filing::folder_asked(args).ok())
        .flatten()?;
    (asked.under.is_none() && text(args, "folder").is_none()).then_some(asked.name)
}

fn makes_agents(name: &str, args: &Value) -> bool {
    creating_folder(name, args)
        && super::super::papers::filing::folder_asked(args)
            .is_ok_and(|asked| loosely(&asked.name) == loosely(agents::FOLDER))
}

// Two names that read alike once blanks, controls, invisible marks, case and accents are gone.
fn loosely(said: &str) -> String {
    let kept: String = said
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control() && !agents::invisible(*c))
        .collect();
    tisty_core::text::folded(&kept)
}

#[cfg(test)]
#[path = "agents_kept_test.rs"]
mod tests;
