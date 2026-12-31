use tisty_core::api::documents::docs;
use tisty_core::api::syncing::agents;
use tisty_core::api::tasks::{task_docs, task_front};
use tisty_core::{Paths, State};

use super::hitching::hitch;
use super::masked::masked;
use super::reachable::reachable_or;
use super::refused::Refused;

pub(in crate::mcp) fn synced_place(paths: &Paths) -> Result<Option<std::path::PathBuf>, Refused> {
    Ok(tisty_carrier::place_of(
        tisty_core::Config::load_or_init(paths)
            .map_err(hitch)?
            .sync
            .as_ref(),
    ))
}

pub(in crate::mcp) fn destination(
    paths: &Paths,
    said: &str,
) -> Result<std::path::PathBuf, Refused> {
    let asked = std::path::Path::new(said);
    let into = reachable_or(paths, said, asked, "leave files")?;
    if !into.is_dir() {
        return Err(Refused::Tool(format!(
            "{said:?} is not a folder. Name one that exists, and the files are left inside it."
        )));
    }
    if agents::inside_an_assistant(&into) {
        return Err(Refused::Tool(format!(
            "{said:?} is inside an assistant's own folder, which only the Agents folder writes. \
             Name a folder outside it."
        )));
    }
    Ok(into)
}

pub(in crate::mcp) fn laid_out(
    paths: &Paths,
    state: &State,
    which: &str,
    kept: &tisty_core::model::Kept,
    into: &std::path::Path,
) -> Result<(docs::Taken, Vec<String>), Refused> {
    let body = match kept.task_of {
        Some(_) => docs::read(&paths.docs(), which).map_err(hitch)?,
        None => docs::read(&paths.docs(), which).unwrap_or_default(),
    };
    let pages: Vec<String> = state
        .pages_read(kept.id, &body)
        .iter()
        .map(|one| one.file.clone())
        .collect();
    let beside = synced_place(paths)?;
    // A task's page goes out with its properties written, under the task's own name.
    let task = kept.task_of.and_then(|_| {
        let owner = task_docs::behind(state).get(which).copied()?;
        state.tasks.get(&owner)
    });
    let masked = |text: &str| masked(state, text);
    let taken = match task {
        Some(task) => {
            let list = task
                .list
                .and_then(|at| state.lists.get(&at))
                .map(|one| one.name.as_str());
            let dressed = task_front::dressed(&body, task, list);
            docs::laid_out_from(
                paths.data(),
                which,
                &dressed,
                &pages,
                into,
                &docs::TakenOut {
                    called: Some(&docs::spelled(&task.title)),
                    also: beside.as_deref(),
                    shown: &masked,
                },
            )
        }
        None => docs::laid_out_from(
            paths.data(),
            which,
            &state.keyed(which, &body),
            &pages,
            into,
            &docs::TakenOut {
                called: None,
                also: beside.as_deref(),
                shown: &masked,
            },
        ),
    }
    .map_err(hitch)?;
    Ok((taken, pages))
}
