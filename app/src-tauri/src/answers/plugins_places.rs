use serde::Serialize;

use crate::Session;

#[derive(Serialize)]
pub struct Place {
    id: String,
    name: String,
}

#[derive(Serialize)]
pub struct Places {
    lists: Vec<Place>,
    folders: Vec<Place>,
}

// Two folders may share a name under different parents, so each is shown by its path.
pub(crate) fn path_of(state: &tisty_core::State, from: tisty_core::model::FolderId) -> String {
    let mut names = Vec::new();
    let mut at = Some(from);
    while let Some(id) = at {
        let Some(folder) = state.folders.get(&id) else {
            break;
        };
        if names.len() > state.folders.len() {
            break;
        }
        names.push(folder.name.as_str());
        at = folder.parent;
    }
    names.reverse();
    names.join(" / ")
}

pub(crate) fn places_in(now: &Session) -> Places {
    let mut lists: Vec<Place> = now
        .state
        .lists
        .iter()
        .filter(|(_, list)| !list.archived)
        .map(|(id, list)| Place {
            id: id.to_string(),
            name: list.name.clone(),
        })
        .collect();
    let mut folders: Vec<Place> = now
        .state
        .folders
        .iter()
        .filter(|(id, folder)| !folder.archived && now.state.shows_folder(**id))
        .map(|(id, _)| Place {
            id: id.to_string(),
            name: path_of(&now.state, *id),
        })
        .collect();
    lists.sort_by(|a, b| a.name.cmp(&b.name));
    folders.sort_by(|a, b| a.name.cmp(&b.name));
    Places { lists, folders }
}
