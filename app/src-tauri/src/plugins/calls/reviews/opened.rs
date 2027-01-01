use serde::Serialize;
use tisty_core::api::documents::awaiting::{Name, Shelf};
use tisty_plugin::calls::reviews::ReviewsOpen;
use tisty_plugin::calls::{Fault, Refused};

use super::answer::Desk;
use crate::held;
use crate::plugin_next::mirror::clashes::may_open;
use crate::plugins::asking::reviews::{shown, shown_to, told_print, waits, with_agents};
use crate::plugins::kept::why::failed;

impl Desk<'_> {
    /// What the window is to show. Nothing of it reaches the plugin.
    pub(super) fn opened(&self, asked: &ReviewsOpen) -> Result<Opening, Fault> {
        let name: Name = asked
            .review
            .as_str()
            .parse()
            .map_err(|()| Refused::Missing)?;
        if let Name::Other(_) = name {
            return may_open(self.session, self.pass.whole(), asked)
                .map(|review| Opening::Clash { review });
        }
        let now = held(self.session);
        let proposed = Shelf::of(&now.paths).cards().map_err(failed)?;
        let calls = shown_to(&now, self.pass).map_err(failed)?;
        let calls = calls.into_iter().map(|call| waits(&now, self.pass, call));
        let one = with_agents(&now, proposed)
            .into_iter()
            .chain(calls)
            .filter(|one| one.of.as_ref().is_none_or(|of| now.state.thing_stands(of)))
            .find(|one| one.name == name)
            .filter(|one| shown(&now, self.pass, one))
            .ok_or(Refused::Missing)?;
        if let Some(seen) = &asked.print.0
            && *seen != told_print(&now, &one)?
        {
            return Err(Refused::Changed.into());
        }
        let print = one.print;
        Ok(match one.name {
            Name::Proposed(_) => Opening::Proposed {
                review: name.to_string(),
            },
            Name::Called(_) => Opening::Call {
                review: name.to_string(),
            },
            Name::AgentChange(id) => Opening::Change {
                file: now
                    .state
                    .docs
                    .get(&id)
                    .map(|kept| kept.file.clone())
                    .ok_or(Refused::Missing)?,
                print,
            },
            Name::AgentDraft(id) => Opening::Draft {
                id: id.to_string(),
                print,
            },
            Name::Other(_) => return Err(Refused::Missing.into()),
        })
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "waits", rename_all = "camelCase")]
pub(super) enum Opening {
    Proposed {
        review: String,
    },
    Call {
        review: String,
    },
    Change {
        file: String,
        print: String,
    },
    Draft {
        id: String,
        print: String,
    },
    /// Of a mirror of its own.
    Clash {
        review: String,
    },
}
