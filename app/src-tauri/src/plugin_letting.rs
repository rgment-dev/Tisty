use std::path::Path;
use std::sync::Mutex;

use serde_json::Value;
use tauri::{AppHandle, Manager};
use tisty_plugin::bridge::{Method, holds};
use tisty_plugin::calls::{Fault, Lacks, Refused};
use tisty_plugin::record::Installed;

use crate::plugin_bridge::lacks;
use crate::plugin_sends::{self, Answered, Door, Heard, Leaves, Pass};
use crate::plugins::kept::approved::Approved;
use crate::{Session, held};

const CONFIRMED: &str = "sends.confirmed";

#[cfg(tisty_flag = "plugin_api_next")]
pub const NO: Refused = Refused::Declined;
// Nobody is asked of a plugin of 1.0, which cannot talk with an agent.
#[cfg(not(tisty_flag = "plugin_api_next"))]
pub const NO: Refused = Refused::Stopped;

/// Whether the person is asked before anything of this plugin leaves. One that talked with an agent and may not ask sends nothing.
fn asks(private: &Path, record: &Installed) -> Result<bool, Refused> {
    let talked = crate::plugins::kept::talked::talks(private, record);
    match talked && !holds(record, CONFIRMED) {
        true => Err(lacks::of(record, CONFIRMED)),
        false => Ok(talked),
    }
}

// They write outside with nobody shown what, so one that talked with an agent never makes them.
fn goes_unseen(method: Method) -> bool {
    matches!(method, Method::AgentsRunSync | Method::AgentsSetSync)
}

fn let_go(private: &Path, record: &Installed, method: Method) -> Result<bool, Refused> {
    match asks(private, record)? {
        true if goes_unseen(method) => Err(lacks::of(record, CONFIRMED)),
        asked => Ok(asked),
    }
}

/// What is still missing for what `method` sends to leave, for whoever asks why it is refused.
pub fn lacking(private: &Path, record: &Installed, method: Method) -> Option<Lacks> {
    match let_go(private, record, method) {
        Err(Refused::Lacks(lacks)) if sends(method) => Some(lacks),
        _ => None,
    }
}

/// What leaves Tisty by another door than the network: a script, a file of the person's or what an agent reads.
pub fn goes_beyond(method: Method) -> bool {
    matches!(
        method,
        Method::ProcessesRun
            | Method::LinkedPropose
            | Method::LinkedResolve
            | Method::AgentsKeep
            | Method::AgentsResolveChange
            | Method::AgentsSetHere
            | Method::AgentsAddLead
            | Method::AgentsCreateRule
            | Method::AgentsCopyRule
            | Method::AgentsCreateSkill
            | Method::AgentsMoveSkill
            | Method::AgentsResolveShort
            | Method::AgentsResolveDraft
            | Method::AgentsRunSync
            | Method::AgentsSetSync
            | Method::AgentsSetHeader
            | Method::AgentsCreateHook
            | Method::AgentsSetHook
            | Method::AgentsRunHook
            | Method::AgentsSetHookEntry
    )
}

fn sends(method: Method) -> bool {
    match method {
        #[cfg(tisty_flag = "plugin_api_next")]
        Method::Next(door) => next_goes_beyond(door.name),
        _ => method == Method::NetworkFetch || goes_beyond(method),
    }
}

/// The same as `goes_beyond` among the calls of the next minor.
#[cfg(tisty_flag = "plugin_api_next")]
pub fn next_goes_beyond(name: &str) -> bool {
    matches!(
        name,
        "files.putBack"
            | "files.setAside"
            | "mirror.set"
            | "mirror.run"
            | "mirror.pause"
            | "mirror.drop"
            | "network.signIn"
            | "processes.keep"
    )
}

/// Whether the person is asked of what `method` does once more here, in place of the question of the window that calls it.
pub fn asked_apart(
    session: &Mutex<Session>,
    record: &Installed,
    method: Method,
) -> Result<bool, Refused> {
    if !goes_beyond(method) {
        return Ok(false);
    }
    let private = held(session).paths.private();
    let runs = matches!(method, Method::ProcessesRun | Method::AgentsRunHook);
    Ok(let_go(&private, record, method)? && runs)
}

#[cfg(tisty_flag = "plugin_api_next")]
pub fn next_allowed(session: &Mutex<Session>, record: &Installed, name: &str) -> Result<(), Fault> {
    if !next_goes_beyond(name) {
        return Ok(());
    }
    unseen_or_not(record, name, allowed_now(session, record)?).map_err(Fault::from)
}

// They may write outside what the person is not shown right then, so one that talked with an agent never makes them.
#[cfg(tisty_flag = "plugin_api_next")]
fn unseen_or_not(record: &Installed, name: &str, asks: bool) -> Result<(), Refused> {
    match asks && ["mirror.run", "mirror.pause"].contains(&name) {
        true => Err(lacks::of(record, CONFIRMED)),
        false => Ok(()),
    }
}

/// Whether the person is asked, or why nothing of this plugin may leave now.
pub fn allowed_now(session: &Mutex<Session>, record: &Installed) -> Result<bool, Refused> {
    let private = held(session).paths.private();
    asks(&private, record)
}

/// Told to the window alone, which then asks nothing itself.
pub fn marked(mut said: Value, apart: bool) -> Value {
    if apart && let Some(said) = said.as_object_mut() {
        said.insert("askedApart".to_owned(), true.into());
    }
    said
}

/// The way out for one call of a plugin, however many things it sends.
pub struct Letting<'a> {
    app: &'a AppHandle,
    record: &'a Installed,
    stopped: &'a dyn Fn() -> bool,
    asks: bool,
}

impl<'a> Letting<'a> {
    pub fn of(
        app: &'a AppHandle,
        record: &'a Installed,
        stopped: &'a dyn Fn() -> bool,
    ) -> Result<Self, Refused> {
        Ok(Self {
            app,
            record,
            stopped,
            asks: allowed_now(&app.state::<Mutex<Session>>(), record)?,
        })
    }

    /// The window that calls it asked nobody, so it is asked here whatever the plugin may do by now.
    pub fn unasked(mut self, unasked: bool) -> Self {
        self.asks |= unasked;
        self
    }

    pub fn asks(&self) -> bool {
        self.asks
    }

    /// Asked here and nowhere else: a plugin nobody is asked of here was already let by its own question.
    pub fn out_unless_asked<T: Leaves>(
        &self,
        what: impl FnOnce() -> Result<T, Refused>,
    ) -> Result<(), Fault> {
        match self.asks {
            true => self.out(what()?).map(drop),
            false => Ok(()),
        }
    }

    pub fn out<T: Leaves>(&self, what: T) -> Result<Pass<T>, Fault> {
        let approved = self.app.state::<Approved>();
        let may_ask = || {
            let now = approved.record(&self.record.id);
            now.is_some_and(|now| holds(&now, CONFIRMED))
        };
        let heard = Heard {
            tell: &|| plugin_sends::tell(self.app),
            stopped: &|| (self.stopped)() || (self.asks && !may_ask()),
        };
        let who = crate::plugins::kept::who::who(self.record);
        let door = self.app.state::<Door>();
        allowed(door.out(who, self.asks, what, heard)?)
    }
}

/// A no is told as one, so the plugin does not take it for a site that is down and send it again.
pub fn allowed<T>(said: Answered<T>) -> Result<Pass<T>, Fault> {
    match said {
        Answered::Let(pass) => Ok(pass),
        Answered::Declined => Err(NO.into()),
    }
}

#[cfg(test)]
#[path = "plugin_letting_test.rs"]
mod tests;
