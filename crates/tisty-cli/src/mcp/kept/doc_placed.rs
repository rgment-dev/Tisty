use tisty_core::State;

use super::doc_names::{doc_titled, named_doc, page_task};
use super::folders::trail;
use super::naming_tasks::placed;

/// The words to tell the person what was written: its title and where it sits, never its id.
pub(in crate::mcp) fn for_the_person(state: &State, which: &str, title: &str) -> String {
    if let Some(task) = page_task(state, which) {
        return format!(
            "the page of the task {:?}, {}",
            task.title,
            placed(state, task)
        );
    }
    let kept = state.docs.values().find(|one| one.file == which);
    let called = match title.trim() {
        "" => "an untitled document".to_string(),
        title => format!("the document {title:?}"),
    };
    let up = kept
        .and_then(|one| one.page_of)
        .and_then(|up| named_doc(state, up));
    match (up, kept.and_then(|one| one.folder)) {
        (Some(up), _) => format!("{called}, a page of {}", doc_titled(state, &up)),
        (None, Some(at)) => format!("{called}, in the folder {}", trail(state, at)),
        (None, None) => format!("{called}, outside any folder"),
    }
}
