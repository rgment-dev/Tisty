use tisty_core::State;
use tisty_core::model::{Flagged, FlaggedIdea, Kept, TaskId};
use tisty_plugin::calls::docs::{IdeaInstead, IdeaMark, IdeaReason, InsteadKind, MarkedIdea};
use tisty_plugin::record::Installed;

use super::hand_named;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::door::reach::{doc_reached, task_reached};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::found::doc_named;

pub fn all(state: &State, record: &Installed, kept: &Kept) -> Vec<MarkedIdea> {
    let marked = |one: &FlaggedIdea| MarkedIdea {
        heading: one.idea.heading.clone(),
        text: one.idea.text.clone(),
        mark: of(state, record, &one.mark),
    };
    kept.ideas_flagged.iter().map(marked).collect()
}

fn of(state: &State, record: &Installed, mark: &Flagged) -> IdeaMark {
    let instead = mark.instead.as_deref();
    IdeaMark {
        at: mark.at.to_string(),
        said: mark.body.clone(),
        via: mark.via.as_deref().map(hand_named),
        reason: mark.reason.as_deref().and_then(IdeaReason::named),
        instead: instead.map(|said| pointed(state, record, said)),
    }
}

#[cfg_attr(not(tisty_flag = "plugin_api_next"), expect(unused_variables))]
pub fn pointed(state: &State, record: &Installed, said: &str) -> IdeaInstead {
    let (id, heading) = match said.split_once('#') {
        Some((id, heading)) => (id.trim(), Some(heading.trim().to_owned())),
        None => (said.trim(), None),
    };
    let task = id.parse::<TaskId>().ok().filter(|_| heading.is_none());
    #[cfg(tisty_flag = "plugin_api_next")]
    let seen = match task {
        Some(task) => {
            let there = state.tasks.get(&task);
            let seen = there.filter(|one| task_reached(record, one));
            seen.map(|one| Some(one.title.clone()))
        }
        None => {
            let there = doc_named(state, id);
            let seen = there.filter(|one| doc_reached(state, record, one));
            seen.map(|one| one.title.clone())
        }
    };
    IdeaInstead {
        kind: match task {
            Some(_) => InsteadKind::Task,
            None => InsteadKind::Doc,
        },
        id: id.to_owned(),
        heading,
        #[cfg(tisty_flag = "plugin_api_next")]
        gone: seen.is_none(),
        #[cfg(tisty_flag = "plugin_api_next")]
        title: seen.flatten(),
    }
}
