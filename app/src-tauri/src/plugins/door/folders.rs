use tisty_core::State;
use tisty_core::api::syncing::agents;
use tisty_core::model::FolderId;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::model::Kept;
use tisty_plugin::bridge::{Kind, Seen, Target, reaches, reaches_root};
use tisty_plugin::manifest::Root;
use tisty_plugin::record::Installed;

#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::door::reach::doc_within;
use crate::plugins::kept::found::folders_up;

/// Whether a plugin knows of that folder by what `permission` opens to it: it reaches the folder, or a document that
/// stands right in it. One that is only above those, or that nobody made, is to be answered as not there.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn folder_known(state: &State, record: &Installed, permission: &str, id: FolderId) -> bool {
    let takes = |kept: &Kept| doc_within(state, record, kept, permission);
    folder_judged(
        state,
        record,
        permission,
        id,
        (state.folder_away(id), &takes),
    )
}

/// The same, for whoever says by itself what is held back: the folder, and which of its documents it reaches.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn folder_judged(
    state: &State,
    record: &Installed,
    permission: &str,
    id: FolderId,
    (held_back, takes): (bool, &dyn Fn(&Kept) -> bool),
) -> bool {
    if !state.folders.contains_key(&id) {
        return false;
    }
    let up = folders_up(state, Some(id));
    let there = Target::Doc {
        folders: &up,
        root: (reaches_root(record, permission) && agents::holds_folder(state, id))
            .then_some(Root::Agents),
        held_back,
        kind: Kind::DOC,
    };
    reaches(record, permission, there)
        || state
            .papers()
            .any(|kept| kept.folder == Some(id) && takes(kept))
}

pub fn folder_reached(state: &State, record: &Installed, id: FolderId) -> bool {
    let up = folders_up(state, Some(id));
    let common = Kind {
        seen: Seen::Visible,
        types: &[],
    };
    let within = Target::Doc {
        folders: &up,
        root: (reaches_root(record, "docs.read") && agents::holds_folder(state, id))
            .then_some(Root::Agents),
        held_back: state.folder_away(id),
        kind: common,
    };
    reaches(record, "docs.read", within)
}
