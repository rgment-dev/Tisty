use std::cell::RefCell;
use std::collections::BTreeSet;

use serde_json::Value;
use tisty_core::api::documents::policy::{self, Sight};
use tisty_core::model::{DocId, FOLDER_NAME_AT_MOST};
use tisty_core::{DeviceId, Paths, State};

use super::asked::text;
use super::mistaken::no_document_called;
use super::refused::Refused;

thread_local! {
    pub(in crate::mcp) static SPENT_NOW: RefCell<BTreeSet<DocId>> = const { RefCell::new(BTreeSet::new()) };
}

pub(in crate::mcp) fn agent_here(paths: &Paths) -> Option<DeviceId> {
    tisty_core::Config::load_or_init(paths).ok()?.agent_id
}

pub(in crate::mcp) fn out_of_sight(paths: &Paths, state: &mut State, agent: Option<&DeviceId>) {
    let here = agent.cloned().or_else(|| agent_here(paths));
    SPENT_NOW.with(|spent| {
        policy::out_of_sight_for(&paths.docs(), state, here.as_ref(), &spent.borrow());
    });
}

// A task the person put out of sight keeps its words out of sight too, as `read` does.
pub(in crate::mcp) fn in_sight(
    state: &State,
    kept: &tisty_core::model::Kept,
    which: &str,
) -> Result<(), Refused> {
    match state.doc_in_sight(kept) {
        true => Ok(()),
        false => Err(Refused::Missing(no_document_called(state, which))),
    }
}

/// `doc: "Ideas"` names the person's sheet whatever title it carries, never a document titled so.
pub(in crate::mcp) const RESERVED: &str = "Ideas";

pub(in crate::mcp) fn reserved(said: &str) -> bool {
    tisty_core::text::folded(said.trim()) == tisty_core::text::folded(RESERVED)
}

pub(in crate::mcp) fn is_sheet(body: &str) -> bool {
    tisty_markdown::front::brainstorm(body)
}

pub(in crate::mcp) const NO_SHEET_YET: &str = "The person has no Ideas sheet yet: the first `doc_edit` \
    (`mode: \"append\"`, `doc: \"Ideas\"`) makes it, in no folder, and jots the ideas on it.";

pub(in crate::mcp) const KEPT_FROM_AGENTS: &str = "The person keeps Ideas from agents: none reads it, adds to it or \
    makes another. Tell them the ideas here, and they jot the ones they want.";

/// Said whether there is a sheet or not, so a sheet out of sight is neither given away nor made twice.
pub(in crate::mcp) fn kept_from_agents(state: &State) -> bool {
    policy::agents_see(state, policy::IDEAS) != Sight::Shown
}

pub(in crate::mcp) fn no_ideas_in_sight(state: &State) -> &'static str {
    match kept_from_agents(state) {
        true => KEPT_FROM_AGENTS,
        false => NO_SHEET_YET,
    }
}

const NONE_IN_REACH: &str = "No diary is within your reach: the person has not begun one, or it is \
    not open to agents. Tell them so: they begin it from Diary, in Tisty's Library, and open it to \
    agents there or in Settings › Agents › Door.";

const OPEN_NOT_BEGUN: &str = "The person's diary is open to agents, but they have not begun it, and \
    only they do: tell them to open Diary, in Tisty's Library, once.";

/// The same answer for a diary kept from agents as for none, so neither is given away.
pub(in crate::mcp) fn no_diary_in_sight(state: &State) -> &'static str {
    match policy::agents_see(state, policy::DIARY) {
        Sight::Shown => OPEN_NOT_BEGUN,
        Sight::Asks | Sight::Hidden => NONE_IN_REACH,
    }
}

pub(in crate::mcp) struct FolderAsked {
    pub(in crate::mcp) under: Option<String>,
    pub(in crate::mcp) name: String,
}

// The door reads `name` through this same function, so it judges the folder the tool will touch.
pub(in crate::mcp) fn folder_asked(args: &Value) -> Result<FolderAsked, Refused> {
    let Some(said) = text(args, "name") else {
        return Err(Refused::Tool("a folder needs a `name`.".into()));
    };
    let steps: Vec<&str> = said
        .split('/')
        .map(str::trim)
        .filter(|one| !one.is_empty())
        .collect();
    let under = match steps.len() > 1 {
        true => Some(steps[..steps.len() - 1].join(" / ")),
        false => None,
    };
    let Some(said) = steps.last().map(|one| (*one).to_string()) else {
        return Err(Refused::Tool(
            "a folder needs a `name` with something in it.".into(),
        ));
    };
    let name = tisty_core::text::plainly(&said);
    if name.chars().count() > FOLDER_NAME_AT_MOST {
        return Err(Refused::Tool(format!(
            "a folder name is at most {FOLDER_NAME_AT_MOST} characters, and {name:?} is longer. \
             It has to fit a rail on screen: name it in a word or two."
        )));
    }
    if name.is_empty() {
        return Err(Refused::Tool("a folder needs a `name`.".into()));
    }
    Ok(FolderAsked { under, name })
}
