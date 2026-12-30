use std::path::Path;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;

use crate::plugin_bridge::{Approved, lacks};
use crate::plugin_sends::{self, Answered, Door, Heard, Leaves, Pass};
use crate::{Session, held};

const CONFIRMED: &str = "sends.confirmed";

#[cfg(tisty_flag = "plugin_api_next")]
pub const NO: Refused = Refused::Declined;
// Nobody is asked of a plugin of 1.0, which cannot talk with an agent.
#[cfg(not(tisty_flag = "plugin_api_next"))]
pub const NO: Refused = Refused::Stopped;

/// Whether the person is asked before anything of this plugin leaves. One that talked with an agent and may not ask sends nothing.
fn asks(private: &Path, record: &Installed) -> Result<bool, Refused> {
    let talked =
        crate::plugin_docs::converses(record) || crate::plugin_talked::ever(private, &record.id);
    match talked && !holds(record, CONFIRMED) {
        true => Err(lacks::of(record, CONFIRMED)),
        false => Ok(talked),
    }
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
        let private = held(&app.state::<Mutex<Session>>()).paths.private();
        Ok(Self {
            app,
            record,
            stopped,
            asks: asks(&private, record)?,
        })
    }

    pub fn asks(&self) -> bool {
        self.asks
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
        let who = crate::answers::plugins::who(self.record);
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
