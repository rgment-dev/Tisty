use tisty_core::State;
use tisty_core::api::documents::{address, docs};

use crate::mcp::kept::doc_names::{doc_named, linked_task, named_doc, page_task, title_of};

pub(in crate::mcp) fn named_all(state: &State, files: &[String]) -> String {
    files
        .iter()
        .map(|one| doc_named(state, one))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(in crate::mcp) fn link_for_the_person(state: &State, which: &str, title: &str) -> String {
    if let Some(task) = page_task(state, which) {
        return linked_task(&task.title, &task.id.to_string());
    }
    let kept = state.docs.values().find(|one| one.file == which);
    let shown = match title.trim() {
        "" => kept
            .and_then(|one| one.title.as_deref())
            .unwrap_or_default(),
        title => title,
    };
    let address = address::of_placed(
        state,
        kept.and_then(|one| one.folder),
        kept.and_then(|one| one.page_of),
        Some(shown),
        which,
    );
    address::linked(shown, &address)
}

pub(in crate::mcp) fn named_as(state: &State, which: &str, title: &str) -> String {
    match page_task(state, which) {
        Some(task) => format!("the page of {:?}", task.title),
        None => format!("{title:?}"),
    }
}

pub(in crate::mcp) fn written_title(state: &State, which: &str, whole: &str) -> String {
    title_of(state, which, docs::titled(whole))
}

pub(in crate::mcp) fn written_name(state: &State, which: &str, whole: &str) -> String {
    named_as(state, which, &docs::titled(whole))
}

pub(in crate::mcp) fn up_named(state: &State, id: tisty_core::model::DocId) -> Option<String> {
    let which = named_doc(state, id)?;
    Some(doc_named(state, &which))
}

pub(in crate::mcp) fn holder(state: &State, kept: &tisty_core::model::Kept) -> String {
    if state.closed_with_its_task(kept) {
        return "the task it belongs to, which is closed".to_string();
    }
    let up = kept.page_of.and_then(|up| up_named(state, up));
    match (kept.folder.is_some_and(|at| state.folder_away(at)), up) {
        (false, Some(up)) => format!("the document that holds it, {up}"),
        _ => "the folder that holds it".to_string(),
    }
}
