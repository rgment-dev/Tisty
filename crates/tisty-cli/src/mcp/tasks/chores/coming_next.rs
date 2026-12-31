use tisty_core::State;
use tisty_core::api::tasks::up_next;
use tisty_core::model::Task;

/// What comes next by its words: a step's text, or the title of the part up next on a mother.
pub(in crate::mcp) fn up_next_named(state: &State, task: &Task) -> Option<String> {
    match up_next::up_next(state, task)?.what {
        // A ticked step comes up again only for the alert on it, which is what is left to do.
        up_next::Ahead::Step(id) => task.step(id).map(|step| match step.open() {
            true => step.text.clone(),
            false => format!(
                "{} (ticked; its {} comes first)",
                step.text,
                alert_word(state, task)
            ),
        }),
        up_next::Ahead::Part(id) => state.tasks.get(&id).map(|part| part.title.clone()),
    }
}

fn alert_word(state: &State, task: &Task) -> &'static str {
    match up_next::up_next(state, task).map(|one| one.why) {
        Some(up_next::Why::OpenIssue) => "open issue",
        _ => "failed PR",
    }
}

/// The part up next on a mother, said with its own step. With steps of the mother's own still
/// unticked, a part only waiting to be said done never comes up ahead of them.
pub(super) fn part_up_next(state: &State, task: &Task) -> Option<String> {
    let ahead = up_next::up_next(state, task)?;
    let up_next::Ahead::Part(id) = ahead.what else {
        return None;
    };
    let part = state.tasks.get(&id)?;
    Some(match up_next::up_next_step(state, part) {
        Some(step) => format!("the part {:?}, its step {:?}", part.title, step.text),
        None => format!("the part {:?}", part.title),
    })
}
