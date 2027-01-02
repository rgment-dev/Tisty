use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde_json::Value;
use tisty_core::api::mcp::agent::from_a_plugin;
use tisty_core::api::mcp::hook_meter::{self, Marks, Period};
use tisty_core::api::mcp::hook_runs::{self, Calls};
use tisty_core::api::syncing::agents::Card;
use tisty_core::event::DeviceId;
use tisty_core::{Event, Paths, State};
use tisty_plugin::calls::activity::{Activities, ActivityGet, ActivityItem, MOST_DAYS_IN_ALL};
use tisty_plugin::calls::things::{MadeBy, Maker, Thing};
use tisty_plugin::calls::{Fault, Refused, read};

use super::docs::kept_here;
use super::facts::{Facts, person};
use super::laid_out::laid_out;
use super::scripts;
use super::strangers::Stranger;
use super::window::Window;
use crate::answers::agents_sync::here;
use crate::answers::skill_meter::{self, Skills};
use crate::answers::tasks::unheld_log;
use crate::answers::user_hooks::{self, HookMeter};
use crate::plugins::Pass;
use crate::plugins::asking::called::Called;
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::hands::hand_named;
use crate::plugins::kept::why::told;
use crate::session::{Aside, Reads};
use crate::wiring::agents::Homes;
use crate::{Session, held};

const DISTROS: &str = "platform.wsl";

pub fn answer(called: &Called<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = called.app.state::<Mutex<Session>>();
    caught_up(&session)?;
    let homes = Homes::here();
    let looked = Looked {
        session: &session,
        pass: called.pass,
        stopped: called.stopped,
        here: &here(),
        homes: homes.as_ref(),
        now: Timestamp::now(),
        zone: TimeZone::system(),
        seen: Seen::default(),
    };
    Ok(tisty_plugin::calls::json(
        &looked.told(read(called.args)?)?,
    )?)
}

pub(super) struct Looked<'a> {
    pub(super) session: &'a Mutex<Session>,
    pub(super) pass: &'a Pass,
    pub(super) stopped: &'a dyn Fn() -> bool,
    pub(super) here: &'a str,
    pub(super) homes: Option<&'a Homes>,
    pub(super) now: Timestamp,
    pub(super) zone: TimeZone,
    pub(super) seen: Seen,
}

/// What every thing of one call is told from, each read once and only if one of them needs it.
#[derive(Default)]
pub(super) struct Seen {
    pub(super) whole: OnceCell<Whole>,
    pub(super) hooks: OnceCell<Hooks>,
    /// By from when they count, or `None` for the mark of the person.
    pub(super) meters: RefCell<BTreeMap<Option<Timestamp>, Rc<Vec<HookMeter>>>>,
    pub(super) skills: OnceCell<Skills>,
    pub(super) scripts: OnceCell<scripts::Called>,
    pub(super) strangers: OnceCell<Vec<Stranger>>,
}

/// All that was written, and how it stands.
pub(super) struct Whole {
    pub(super) log: Vec<Event>,
    pub(super) state: Arc<State>,
    pub(super) paths: Paths,
}

pub(super) struct Hooks {
    /// The name the calls of each are kept under and its document, first the one those are told of.
    pub(super) files: Vec<(String, String)>,
    /// Each name a yes lets run here or in a distro, and the document it was given to.
    pub(super) yes: Vec<(String, String)>,
    pub(super) calls: Calls,
    pub(super) marks: Marks,
}

impl Looked<'_> {
    fn told(&self, asked: ActivityGet) -> Result<Activities, Fault> {
        let window = self.window(&asked)?;
        let things: Vec<Thing> = asked.of.into_iter().collect();
        let many = i64::try_from(things.len()).unwrap_or(i64::MAX);
        if many.saturating_mul(window.many()) > MOST_DAYS_IN_ALL {
            return Err(Refused::TooBig.into());
        }
        let mut items = Vec::new();
        let mut lacking = Vec::new();
        for of in things {
            self.going()?;
            let activity = match self.of_one(&of, &window) {
                Ok(facts) => {
                    let mut said = laid_out(facts, &window, self.now);
                    if !self.pass.holds(DISTROS) {
                        said.places.clear();
                    }
                    Some(said)
                }
                Err(fault) if fault.why == Refused::Missing => None,
                Err(fault) if fault.why == Refused::Denied => {
                    lacking.push(fault);
                    None
                }
                Err(fault) => return Err(fault),
            };
            items.push(ActivityItem { of, activity });
        }
        if items.is_empty() {
            return Err(Fault::invalid("of"));
        }
        if lacking.len() == items.len() {
            return Err(lacking.swap_remove(0));
        }
        Ok(Activities { items })
    }

    fn of_one(&self, of: &Thing, window: &Window) -> Result<Facts<'_>, Fault> {
        match of {
            Thing::Doc {
                doc,
                entry: None,
                version: None,
            } => self.of_a_doc(doc.as_str(), window),
            Thing::Task { task } => self.of_a_task(task.0, window),
            Thing::Script { script } => self.of_a_script(script.as_str(), window),
            _ => Err(Refused::Unfit.into()),
        }
    }

    pub(super) fn whole(&self) -> Result<&Whole, Fault> {
        if let Some(whole) = self.seen.whole.get() {
            return Ok(whole);
        }
        let (log, (state, paths)) =
            unheld_log(self.session, |now| (now.state.clone(), now.paths.clone())).map_err(told)?;
        Ok(self.seen.whole.get_or_init(|| Whole { log, state, paths }))
    }

    pub(super) fn hooks(&self) -> &Hooks {
        self.seen.hooks.get_or_init(|| {
            let seen = Aside::of(&held(self.session));
            let cache = seen.paths().cache();
            let here = |card: &Card| kept_here(card, seen.device());
            Hooks {
                yes: user_hooks::hook_yeses(&seen),
                files: user_hooks::hook_files_of(&seen, here),
                calls: hook_runs::read_calls(cache, self.month()),
                marks: hook_meter::marks(cache, self.now),
            }
        })
    }

    pub(super) fn meters(&self, from: Option<Timestamp>) -> Rc<Vec<HookMeter>> {
        let mut seen = self.seen.meters.borrow_mut();
        let meters = seen
            .entry(from)
            .or_insert_with(|| Rc::new(user_hooks::hook_meters(self.session, Period::Month, from)));
        Rc::clone(meters)
    }

    pub(super) fn skills(&self) -> &Skills {
        self.seen
            .skills
            .get_or_init(|| skill_meter::skills(self.session, self.here, self.homes, self.now))
    }

    pub(super) fn going(&self) -> Result<(), Fault> {
        match (self.stopped)() {
            true => Err(Refused::Cancelled.into()),
            false => Ok(()),
        }
    }

    // Another plugin did it, and which one is nobody else's.
    pub(super) fn made_by(
        &self,
        state: &State,
        by: Option<&DeviceId>,
        via: Option<&str>,
    ) -> MadeBy {
        let agent = by.is_some_and(|one| state.assistants.contains(one));
        match via {
            Some(via) if from_a_plugin(via) => {
                let id = hand_named(via);
                MadeBy {
                    kind: Maker::Plugin,
                    name: (id == self.pass.id()).then_some(id),
                }
            }
            _ if agent => MadeBy {
                kind: Maker::Agent,
                name: via.map(hand_named),
            },
            _ => person(),
        }
    }

    pub(super) fn lang(&self) -> &'static str {
        crate::native::lang(held(self.session).locale.as_deref())
    }

    pub(super) fn month(&self) -> Timestamp {
        let month = jiff::SignedDuration::from_hours(24 * hook_meter::DAYS);
        self.now.checked_sub(month).unwrap_or(self.now)
    }
}

#[cfg(test)]
#[path = "answer_test.rs"]
mod tests;
