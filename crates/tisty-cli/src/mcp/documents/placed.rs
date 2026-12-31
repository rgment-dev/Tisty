use tisty_core::api::documents::places::{Places, Ruled};
use tisty_core::model::Kept;
use tisty_core::{Op, Paths, State};

use crate::mcp::documents::ideas;
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::mistaken;
use crate::mcp::kept::refused::Refused;

/// The core rules what Ideas, the diary and AGENTS take; here it is only worded for an assistant.
pub(in crate::mcp) fn refused(state: &State, file: &str, ruled: Ruled) -> Refused {
    match ruled.0 {
        "ideasStayPut" | "ideasAreOne" | "ideasStay" => ideas::sheet_stays_put(state, file),
        "ideasHoldNoPages" | "ideasHoldOnlyIdeas" => ideas::no_pages_on_a_sheet(state, file),
        _ => Refused::Tool(format!(
            "{} keeps only its own: the person's diary holds only its days, and AGENTS only the \
             assistants' files. A document of any other kind goes in another folder, or in none. \
             Nothing was changed.",
            doc_named(state, file)
        )),
    }
}

/// Joining languages: Ideas and the diary are one each.
pub(in crate::mcp) fn may_join(places: &Places, state: &State, kept: &Kept) -> Result<(), Refused> {
    places
        .may_join(state, kept)
        .map_err(|ruled| refused(state, &kept.file, ruled))
}

/// Joining also moves a document beside the other, and a common one does not go into a folder of AGENTS.
pub(in crate::mcp) fn may_carry(
    places: &Places,
    state: &State,
    kept: &Kept,
    ops: &[Op],
) -> Result<(), Refused> {
    places
        .may_carry(state, ops)
        .map_err(|ruled| refused(state, &kept.file, ruled))
}

/// Copying or translating, which also makes no common document in AGENTS.
pub(in crate::mcp) fn may_copy(places: &Places, state: &State, kept: &Kept) -> Result<(), Refused> {
    places
        .may_copy(state, kept)
        .map_err(|ruled| refused(state, &kept.file, ruled))
}

/// Letting pages go takes each out of its document, so a day leaves no diary and nothing leaves Ideas.
pub(in crate::mcp) fn pages_let_go(
    paths: &Paths,
    state: &State,
    many: &[String],
) -> Result<(), Refused> {
    let pages: Vec<String> = many
        .iter()
        .filter_map(|which| mistaken::named_document(state, which))
        .filter(|kept| kept.page_of.is_some())
        .map(|kept| kept.file.clone())
        .collect();
    let places = Places::read(&paths.docs(), state);
    match first_staying(state, &places, &pages) {
        Some((kept, ruled)) => Err(refused(state, &kept.file, ruled)),
        None => Ok(()),
    }
}

/// The first document of `many` that may not leave where it stands, with why.
pub(in crate::mcp) fn first_staying<'a>(
    state: &'a State,
    places: &Places,
    many: &[String],
) -> Option<(&'a Kept, Ruled)> {
    many.iter()
        .filter_map(|file| state.docs.values().find(|one| one.file == *file))
        .find_map(|kept| {
            places
                .may_file(state, kept)
                .err()
                .map(|ruled| (kept, ruled))
        })
}

#[cfg(test)]
#[path = "places_matrix_test.rs"]
mod matrix;
