use std::collections::HashSet;
#[cfg(tisty_flag = "plugin_api_next")]
use std::sync::Mutex;

use serde_json::Value;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::Paths;
use tisty_core::State;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::api::syncing::agents;
use tisty_core::model::{Folder, FolderId, Kept};
use tisty_plugin::bridge::PRIVATE;
use tisty_plugin::calls::docs::{DocCard, DocsList, FolderCard};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::calls::docs::{DocsListFolders, FolderOf};
use tisty_plugin::calls::{Fault, Listed, read};

use crate::plugins::Pass;
use crate::plugins::kept::cards::kind;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::folders::Given;
use crate::plugins::kept::found::{folders_up, listed};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::{Session, held};

pub fn doc_card(state: &State, pass: &Pass, kept: &Kept) -> DocCard {
    let above = kept.page_of.and_then(|up| state.docs.get(&up));
    let reached = above.filter(|up| pass.reads(state, up));
    DocCard {
        id: kept.file.clone(),
        title: kept.title.clone(),
        folder: kept.folder.map(|folder| folder.to_string()),
        page_of: reached.map(|up| up.file.clone()),
        kind: kind(state, pass.id(), kept),
        tags: kept.tags.iter().map(ToString::to_string).collect(),
        language: kept.lang.clone(),
        created_at: kept.made.map(|at| at.to_string()),
        changed_at: kept.wrote.map(|at| at.to_string()),
        locked: state.shut(kept.id),
        archived: state.held_away(kept),
        flagged: kept.flagged.is_some(),
    }
}

pub fn docs_listed(
    state: &State,
    pass: &Pass,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Listed<DocCard>, Fault> {
    let DocsList { folder, after, .. } = read(args)?;
    let folder = folder.0.map(|one| one.0.to_string());
    let after = after
        .0
        .map(|one| one.as_str().parse().map_err(|_| Fault::invalid("after")))
        .transpose()?;
    let found = state
        .papers()
        .take_while(|_| !stopped())
        .filter(|kept| after.is_none_or(|at| kept.id > at))
        .filter(|kept| pass.reads(state, kept))
        .filter(|kept| {
            folder
                .as_ref()
                .is_none_or(|asked| folders_up(state, kept.folder).contains(asked))
        });
    Ok(listed(
        found,
        |kept| kept.id.to_string(),
        |kept| doc_card(state, pass, kept),
    ))
}

pub fn folders(state: &State, pass: &Pass) -> Listed<FolderCard> {
    // With docs.private alone, each card names its folder by its id: these are the names of those.
    let holding: HashSet<FolderId> = match pass.holds(PRIVATE) {
        true => state
            .papers()
            .filter(|kept| pass.reads(state, kept))
            .filter_map(|kept| kept.folder)
            .collect(),
        false => HashSet::new(),
    };
    let told = |id: FolderId| {
        state.shows_folder(id) && (holding.contains(&id) || pass.sees_folder(state, id))
    };
    let mut folders: Vec<&Folder> = state.folders.values().filter(|one| told(one.id)).collect();
    folders.sort_by(|one, other| (&one.order, one.id).cmp(&(&other.order, other.id)));
    let cards = folders.into_iter().map(|one| FolderCard {
        id: one.id.to_string(),
        name: one.name.clone(),
        parent: one.parent.filter(|up| told(*up)).map(|up| up.to_string()),
        icon: one.icon.clone(),
        color: one.color.clone(),
        #[cfg(tisty_flag = "plugin_api_next")]
        shown: false,
        #[cfg(tisty_flag = "plugin_api_next")]
        computer: None,
    });
    Listed::whole(cards.collect())
}

#[cfg(tisty_flag = "plugin_api_next")]
pub fn folders_asked(
    session: &Mutex<Session>,
    (state, paths): (&State, &Paths),
    pass: &Pass,
    args: &Value,
) -> Result<Listed<FolderCard>, Fault> {
    let DocsListFolders {} = read(args)?;
    let given = Given::read(state, &paths.private(), &paths.plugins());
    let me = held(session).store.device().clone();
    Ok(folders_given(state, pass, &given, &me))
}

/// The same, each with whether the person has the plugin show it, and whose computer one of assistants is for.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn folders_given(
    state: &State,
    pass: &Pass,
    given: &Given<'_>,
    me: &tisty_core::DeviceId,
) -> Listed<FolderCard> {
    let mut all = folders(state, pass);
    for one in &mut all.items {
        let Some(id) = one
            .id
            .parse()
            .ok()
            .filter(|id| pass.sees_folder(state, *id))
        else {
            continue;
        };
        one.shown = given.is_of(id, pass.id());
        one.computer =
            agents::holds_folder(state, id).then(|| match agents::computer_of(state, Some(id)) {
                None => FolderOf::Everyone,
                Some(one) if one == *me => FolderOf::This,
                Some(_) => FolderOf::Other,
            });
    }
    all
}

#[cfg(test)]
#[path = "cards_test.rs"]
mod tests;
