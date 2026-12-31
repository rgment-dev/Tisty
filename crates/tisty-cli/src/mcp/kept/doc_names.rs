use tisty_core::State;
use tisty_core::api::documents::address;
use tisty_core::api::tasks::task_docs;

pub(in crate::mcp) fn named_doc(state: &State, id: tisty_core::model::DocId) -> Option<String> {
    state.docs.get(&id).map(|one| one.file.clone())
}

// The id stays in brackets, for the next call, and an untitled document is still called something.
pub(in crate::mcp) fn doc_named(state: &State, which: &str) -> String {
    if let Some(task) = page_task(state, which) {
        return format!("the page of {:?} [{which}]", task.title);
    }
    let Some(kept) = state.docs.values().find(|one| one.file == which) else {
        return format!("[{which}]");
    };
    match kept
        .title
        .as_deref()
        .map(str::trim)
        .filter(|one| !one.is_empty())
    {
        Some(title) => format!("{title:?} [{which}]"),
        None => format!("an untitled document [{which}]"),
    }
}

// A task's page opens on a section, not a title, so it goes by its task.
pub(in crate::mcp) fn page_task<'a>(
    state: &'a State,
    which: &str,
) -> Option<&'a tisty_core::model::Task> {
    task_docs::task_of_file(which)?;
    state
        .docs
        .values()
        .find(|one| one.file == which)
        .filter(|one| state.doc_in_sight(one))?;
    task_docs::behind(state)
        .get(which)
        .and_then(|id| state.tasks.get(id))
}

pub(in crate::mcp) fn title_of(state: &State, which: &str, title: String) -> String {
    page_task(state, which).map_or(title, |task| task.title.clone())
}

pub(in crate::mcp) fn doc_titled(state: &State, which: &str) -> String {
    state
        .docs
        .values()
        .find(|one| one.file == which)
        .and_then(|kept| kept.title.as_deref())
        .map(str::trim)
        .filter(|one| !one.is_empty())
        .map_or_else(|| "a document".to_string(), |title| format!("{title:?}"))
}

pub(in crate::mcp) fn linked_task(title: &str, id: &str) -> String {
    address::linked(title, &address::of_task(id))
}
