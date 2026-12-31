use tisty_core::State;
use ulid::Ulid;

use super::refused::Refused;

pub(in crate::mcp) fn trail(state: &State, at: tisty_core::model::FolderId) -> String {
    state.trail(at).join(" / ")
}

pub(in crate::mcp) fn as_path(said: &str) -> String {
    said.split('/')
        .map(str::trim)
        .filter(|one| !one.is_empty())
        .map(tisty_core::text::folded)
        .collect::<Vec<_>>()
        .join("/")
}

pub(in crate::mcp) fn folder_named(
    state: &State,
    said: &str,
) -> Result<tisty_core::model::FolderId, Refused> {
    let found = folder_found(state, said)?;
    match state.folder_away(found) {
        true => Err(Refused::Tool(format!(
            "{said:?} is in the archive, so nothing new goes into it. The person brings it back from the window when it is meant to be used again."
        ))),
        false => Ok(found),
    }
}

pub(in crate::mcp) fn folder_found(
    state: &State,
    said: &str,
) -> Result<tisty_core::model::FolderId, Refused> {
    if let Ok(id) = said.parse::<Ulid>()
        && state.folders.contains_key(&id)
    {
        return Ok(id);
    }
    let wanted = tisty_core::text::folded(said);
    let mut hit: Vec<&tisty_core::model::Folder> = state
        .folders
        .values()
        .filter(|one| state.shows_folder(one.id))
        .filter(|one| tisty_core::text::folded(&one.name) == wanted)
        .collect();

    if hit.len() != 1 {
        let path = as_path(said);
        let walked: Vec<&tisty_core::model::Folder> = state
            .folders
            .values()
            .filter(|one| state.shows_folder(one.id))
            .filter(|one| as_path(&trail(state, one.id)) == path)
            .collect();
        if walked.len() == 1 {
            hit = walked;
        }
    }

    match hit.as_slice() {
        [one] => Ok(one.id),
        [] => Err(Refused::Tool({
            let mut all: Vec<String> = state
                .folders
                .keys()
                .filter(|id| !state.folder_away(**id) && state.shows_folder(**id))
                .map(|id| trail(state, *id))
                .collect();
            all.sort();
            all.dedup();
            match all.is_empty() {
                true => format!(
                    "no folder here is called {said:?}, and there are none at all yet. `doc_organize` \
                     (`action: \"create_folder\"`) makes one."
                ),
                false => format!(
                    "no folder here is called {said:?}. These exist, and each one answers to its \
                     own name or to the whole path: {}. `doc_organize` (`action: \"create_folder\"`) \
                     makes a new one.",
                    all.join(", ")
                ),
            }
        })),
        many => Err(Refused::Tool(format!(
            "{said:?} is the name of {} folders. Send the whole path, or the id, of the one you \
             mean instead: {}.",
            many.len(),
            many.iter()
                .map(|one| format!("{} ({})", one.id, trail(state, one.id)))
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}
