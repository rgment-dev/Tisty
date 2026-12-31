use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use tisty_core::State;
use tisty_core::model::Kept;
use tisty_plugin::bridge::{LOCKED, Method, holds, unlocks};
use tisty_plugin::calls::Refused;
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::Installed;

use super::lacks;
use super::reach::{Place, put_away};
use crate::plugins::kept::approved::Approved;

/// One call let in, and what it asked of what the person granted. Only the door makes one.
pub(crate) struct Pass {
    record: Installed,
    method: Method,
    used: Mutex<Vec<Question>>,
    whole: AtomicBool,
}

#[derive(Debug, PartialEq, Eq)]
enum Question {
    Holds(String),
    Doc(String, Place),
    Site(String, String),
}

impl Question {
    fn is_yes(&self, record: &Installed) -> bool {
        match self {
            Self::Holds(permission) => holds(record, permission),
            Self::Doc(permission, place) => place.is_reached(record, permission),
            Self::Site(permission, host) => lacks::gives(
                record,
                permission,
                &|one| matches!(&one.reach, Reach::Hosts(hosts) if hosts.contains(host)),
            ),
        }
    }
}

pub(crate) fn let_in(record: Installed, method: Method) -> Result<Pass, Refused> {
    match lacks::nowhere(method).or_else(|| lacks::person(&record, method)) {
        Some(lacks) => Err(Refused::Lacks(lacks)),
        None => Ok(Pass {
            record,
            method,
            used: Mutex::default(),
            whole: AtomicBool::new(false),
        }),
    }
}

#[cfg_attr(
    not(all(test, tisty_flag = "plugin_api_next")),
    expect(dead_code, reason = "each family begins to ask as it takes the pass")
)]
impl Pass {
    pub(crate) fn holds(&self, permission: &str) -> bool {
        self.asks(Question::Holds(permission.to_owned()))
    }

    pub(crate) fn doc_within(&self, state: &State, kept: &Kept, permission: &str) -> bool {
        // To tell a document is put away may walk every task, so one that may see those leans on that instead.
        let unlocked = unlocks(&self.record);
        let held_back = !unlocked && put_away(state, kept);
        let place = Place::of(state, &self.record, kept, permission, held_back);
        let reached = self.asks(Question::Doc(permission.to_owned(), place));
        reached && (!unlocked || self.asks(Question::Holds(LOCKED.to_owned())))
    }

    pub(crate) fn site(&self, permission: &str, host: &str) -> bool {
        self.asks(Question::Site(permission.to_owned(), host.to_owned()))
    }
}

impl Pass {
    pub(crate) fn id(&self) -> &str {
        &self.record.id
    }

    /// All that was granted, for who does not ask the pass yet: taking any of it back ends the call.
    pub(crate) fn whole(&self) -> &Installed {
        self.whole.store(true, Ordering::SeqCst);
        &self.record
    }

    // Only a yes is leaned on: what was a no cannot be taken back.
    fn asks(&self, question: Question) -> bool {
        let yes = question.is_yes(&self.record);
        let mut used = self.used();
        if yes && !used.contains(&question) {
            used.push(question);
        }
        yes
    }

    fn used(&self) -> MutexGuard<'_, Vec<Question>> {
        self.used.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the call may go on: its plugin open as it was, and a yes still said to all it asked.
    pub(crate) fn stands(&self, approved: &Approved) -> bool {
        if self.whole.load(Ordering::SeqCst) || !matches!(self.method, Method::Next(_)) {
            return approved.stands(&self.record, self.method);
        }
        approved.is_open_as(&self.record.id, |now| {
            *now == self.record
                || (now.print == self.record.print
                    && lacks::person(now, self.method).is_none()
                    && self.used().iter().all(|one| one.is_yes(now)))
        })
    }
}

#[cfg(test)]
#[path = "pass_testing.rs"]
pub mod testing;
#[cfg(all(test, tisty_flag = "plugin_api_next"))]
#[path = "pass_test.rs"]
mod tests;
