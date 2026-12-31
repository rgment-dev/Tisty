use tisty_core::State;
use tisty_core::model::Task;

use super::super::Refused;
pub(in crate::mcp) use super::super::kept::hands::assistant;
pub(in crate::mcp) use super::super::kept::naming_tasks::task_named;
pub(in crate::mcp) use super::super::kept::note_size::{NOTE_AT_MOST, note_length};
pub(in crate::mcp) use super::super::kept::page_notes::{
    DIGEST_AT_MOST, left_as_assistants, noted_on_page,
};
use tisty_core::api::tasks::task_docs;

// Every pickup reads the latest notes, so a note that runs long is paid for again and again.
pub(in crate::mcp) fn too_long_a_note(
    state: &State,
    task: &Task,
    body: &str,
    rewording: bool,
) -> Option<Refused> {
    let length = note_length(body);
    if length <= NOTE_AT_MOST {
        return None;
    }
    let owner = task_docs::owner(state, task.id);
    let locked = task_docs::of(state, owner).is_some_and(|page| state.shut(page.id));
    let elsewhere = match !locked {
        true => "on the task's page with `doc_edit` (`mode: \"append\"`) and the task's id",
        false => "in a document of its own with `doc_create`",
    };
    Some(Refused::Tool(match rewording {
        false => format!(
            "a journal note says what happened in a line or a paragraph, at most {NOTE_AT_MOST} \
             characters, and this one has {length}. Nothing was noted. Put an analysis, a table \
             or a draft {elsewhere}, then note one line saying where it is."
        ),
        true => format!(
            "a rewritten note may grow only up to {NOTE_AT_MOST} characters, and this one would \
             have {length}. The note was left as it was. Shorten it, or put the long part \
             {elsewhere} and reword the note to one line saying where it is."
        ),
    }))
}
