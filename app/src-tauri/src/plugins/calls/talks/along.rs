//! What a plugin names to go along with what it says.

use std::cell::RefCell;
use std::sync::Mutex;

use serde_json::{Value, json};
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Refused};
use tisty_talks::talk::Beside;

use crate::Session;
use crate::plugins::Pass;
use crate::plugins::kept::approved::Approved;

type Reading =
    fn(&Mutex<Session>, &Pass, Method, &Value, &dyn Fn() -> bool) -> Result<Value, Fault>;

/// How a call that reads is answered, for whoever brings what the plugin may read.
#[derive(Clone, Copy)]
pub struct Reads(pub Reading);

pub struct Along<'a> {
    pass: &'a Pass,
    session: &'a Mutex<Session>,
    approved: &'a Approved,
    reads: Reads,
    stopped: &'a dyn Fn() -> bool,
    /// What let each thing be read: with one taken back, none of it goes.
    read: RefCell<Vec<Pass>>,
}

impl<'a> Along<'a> {
    pub const fn of(
        pass: &'a Pass,
        (session, reads): (&'a Mutex<Session>, Reads),
        approved: &'a Approved,
        stopped: &'a dyn Fn() -> bool,
    ) -> Self {
        Self {
            pass,
            session,
            approved,
            reads,
            stopped,
            read: RefCell::new(Vec::new()),
        }
    }

    pub fn ended(&self) -> bool {
        let fell = |one: &Pass| !one.keeps_its_yeses(self.approved);
        (self.stopped)() || self.read.borrow().iter().any(fell)
    }

    /// What a thing says, read as the plugin itself would read it: naming one gives no right over it.
    pub fn brings(&self, thing: &Thing) -> Result<Beside, Fault> {
        let (method, args) = match thing {
            Thing::Text { text } => return Ok(Beside::Text(text.as_str().to_owned())),
            Thing::Doc {
                doc,
                entry: None,
                version: None,
            } => (Method::DocsGet, json!({ "id": doc })),
            Thing::Task { task } => (Method::TasksGet, json!({ "id": task })),
            _ => return Err(Refused::Absent.into()),
        };
        let pass = self.pass.also(method)?;
        let ended = || self.ended() || !pass.keeps_its_yeses(self.approved);
        let read = (self.reads.0)(self.session, &pass, method, &args, &ended)?;
        self.read.borrow_mut().push(pass);
        Ok(Beside::Text(read.to_string()))
    }
}

#[cfg(test)]
#[path = "along_test.rs"]
mod tests;
