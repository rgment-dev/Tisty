#[cfg(tisty_flag = "plugin_api_next")]
use std::collections::BTreeMap;
use std::collections::BTreeSet;

use serde_json::Value;
use tisty_core::model::Step;
use tisty_core::{State, Task};
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::search::{FOUND, TasksSearch};
use tisty_plugin::calls::{Fault, read};

use super::cards::task_card;
use crate::plugins::Pass;
use crate::plugins::kept::searching::{Asked, Cards};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::selected_tasks::Wanted;

pub fn asked(
    state: &State,
    pass: &Pass,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Asked, Fault> {
    let TasksSearch {
        query,
        limit,
        #[cfg(tisty_flag = "plugin_api_next")]
        every,
    } = read(args)?;
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    let meets = |_: &Task| true;
    #[cfg(tisty_flag = "plugin_api_next")]
    let wanted = match every.0 {
        Some(every) => Wanted::of(*every, "every")?,
        None => Wanted::default(),
    };
    #[cfg(tisty_flag = "plugin_api_next")]
    let meets = |task: &Task| wanted.holds(state, &|up| pass.reads_task(up), task);
    let readable = readable_tasks(state, pass, &meets, stopped);
    let whole = readable.tasks.keys().filter_map(|id| state.tasks.get(id));
    let cards = whole
        .map(|task| (task.id, task_card(state, pass, task)))
        .collect();
    Ok(Asked {
        plugin: pass.id().to_owned(),
        method: Method::TasksSearch,
        query: query.into_string(),
        most: limit.0.map_or(FOUND, |limit| limit.0),
        readable,
        cards: Cards::Tasks(cards),
        #[cfg(tisty_flag = "plugin_api_next")]
        above: BTreeMap::new(),
    })
}

fn readable_tasks(
    state: &State,
    pass: &Pass,
    meets: &dyn Fn(&Task) -> bool,
    stopped: &dyn Fn() -> bool,
) -> State {
    let mut readable = State::default();
    readable.tasks = state
        .tasks
        .values()
        .take_while(|_| !stopped())
        .filter(|task| pass.reads_task(task) && meets(task))
        .map(|task| (task.id, as_told(task)))
        .collect();
    // The same page `tasks.get` gives: the first the task has, and none at all when the plugin does not read that one.
    let mut paged = BTreeSet::new();
    for kept in state.docs.values() {
        let Some(task) = kept.task_of.filter(|id| readable.tasks.contains_key(id)) else {
            continue;
        };
        if paged.insert(task) && pass.reads_page(state, kept, task) {
            readable.docs.insert(kept.id, kept.clone());
        }
    }
    readable
}

// What `tasks.get` tells of it and no more: found by its notes or records, it would give them away word by word.
fn as_told(task: &Task) -> Task {
    let mut told = Task::new(task.id, task.title.clone(), String::new());
    told.status = task.status;
    told.completed_at = task.completed_at;
    told.list = task.list;
    told.description = task.description.clone();
    told.tags = task.tags.clone();
    told.steps = task
        .steps
        .iter()
        .map(|step| Step {
            id: step.id,
            text: step.text.clone(),
            done: step.done,
            ..Step::default()
        })
        .collect();
    told
}
