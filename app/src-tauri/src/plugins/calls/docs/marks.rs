use tisty_core::State;
use tisty_core::model::{Flagged, FlaggedIdea, Kept, TaskId};
use tisty_plugin::calls::docs::{IdeaInstead, IdeaMark, IdeaReason, InsteadKind, MarkedIdea};

use crate::plugins::Pass;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::hands::hand_named;

pub fn all(state: &State, pass: &Pass, kept: &Kept) -> Vec<MarkedIdea> {
    let marked = |one: &FlaggedIdea| MarkedIdea {
        heading: one.idea.heading.clone(),
        text: one.idea.text.clone(),
        mark: of(state, pass, &one.mark),
    };
    kept.ideas_flagged.iter().map(marked).collect()
}

fn of(state: &State, pass: &Pass, mark: &Flagged) -> IdeaMark {
    let instead = mark.instead.as_deref();
    IdeaMark {
        at: mark.at.to_string(),
        said: mark.body.clone(),
        via: mark.via.as_deref().map(hand_named),
        reason: mark.reason.as_deref().and_then(IdeaReason::named),
        instead: instead.map(|said| pointed(state, pass, said)),
    }
}

#[cfg_attr(not(tisty_flag = "plugin_api_next"), expect(unused_variables))]
pub fn pointed(state: &State, pass: &Pass, said: &str) -> IdeaInstead {
    let (id, heading) = match said.split_once('#') {
        Some((id, heading)) => (id.trim(), Some(heading.trim().to_owned())),
        None => (said.trim(), None),
    };
    let task = id.parse::<TaskId>().ok().filter(|_| heading.is_none());
    #[cfg(tisty_flag = "plugin_api_next")]
    let seen = match task {
        Some(task) => {
            let there = state.tasks.get(&task);
            let seen = there.filter(|one| pass.reads_task(one));
            seen.map(|one| Some(one.title.clone()))
        }
        None => {
            let there = doc_named(state, id);
            let seen = there.filter(|one| pass.reads(state, one));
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
