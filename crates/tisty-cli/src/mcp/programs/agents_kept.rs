use serde_json::Value;
use tisty_core::{Paths, State, api::syncing::agents, model::Kept};

use super::super::Refused;
use super::super::asked::text;
use super::super::kept::out_of_bounds::{OFF, document_kept, folder_kept, loosely};
pub(in crate::mcp) use super::super::kept::out_of_bounds::{
    agent_line_kept, folder_left_out, left_out, nothing_brought, went,
};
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

#[cfg(test)]
#[path = "agents_kept_test.rs"]
mod tests;
