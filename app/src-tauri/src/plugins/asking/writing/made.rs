use serde_json::Value;
use tisty_core::api::documents::docs::{self, Doc};
use tisty_core::api::documents::places::Making as Makes;
use tisty_core::api::syncing::agents;
use tisty_plugin::calls::docs::{DocsCreate, MOST_MADE_BYTES, New};
use tisty_plugin::calls::things::Outcome;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::manifest::Root;

use super::{Asked, PERMISSION, Whose, Written, body, shown_first};
use crate::Session;
use crate::answers::papers::{Making, made_all};
use crate::plugins::kept::kinds::own_kinds;
use crate::viewing::Stirred;

impl Asked<'_> {
    pub(super) fn created(&self, asked: &DocsCreate) -> Result<Written, Fault> {
        let all = asked.all()?;
        let said: usize = all.iter().map(|(text, _)| text.len()).sum();
        if asked.several() && said as u64 > MOST_MADE_BYTES {
            return Err(Refused::TooBig.into());
        }
        for (text, _) in &all {
            self.may_say(body(text)?, asked.several())?;
        }
        let mut now = crate::held(self.session);
        for one in &all {
            self.may_go(&now, one)?;
        }
        if (self.stopped)() {
            return Err(Refused::Cancelled.into());
        }
        if asked.only_tries() {
            return Ok(Written::nothing());
        }
        let making: Vec<Making<'_>> = all.iter().map(making).collect();
        let made = self
            .signing(&mut now, Whose::Plugin, |now| made_all(now, &making))
            .map_err(super::refused)?;
        match made.as_slice() {
            [one] if !asked.several() => {
                let says = docs::settled(all[0].0);
                self.written(&now, &one.id, ("", &says), true)
            }
            made => Ok(told(made, &all)),
        }
    }

    /// Whether the plugin may write these words as a document of its own. One of several is never for an assistant.
    fn may_say(&self, seed: &str, several: bool) -> Result<(), Fault> {
        let claimed = agents::claimed(seed);
        let adds = self
            .pass
            .holds_root(tisty_plugin::bridge::ADD, Root::Agents);
        match claimed || !own_kinds(seed, self.pass.id()) {
            true if claimed && adds && !several => Err(shown_first()),
            true => Err(Refused::Unfit.into()),
            false => Ok(()),
        }
    }

    fn may_go(&self, now: &Session, &(_, folder): &New<'_>) -> Result<(), Fault> {
        let reached = |one: &str| self.pass.reaches_into(&now.state, folder, one);
        let reached = reached(PERMISSION) || reached(tisty_plugin::bridge::ADD);
        if !reached || folder.is_some_and(|at| !now.state.folders.contains_key(&at)) {
            return Err(Refused::Missing.into());
        }
        if let Some(at) = folder {
            crate::folder_open(&now.state, at, true).map_err(super::refused)?;
        }
        crate::answers::placing::may_make(now, folder, None, Makes::Doc)
            .map_err(|_| Refused::Unfit)?;
        Ok(())
    }
}

fn making<'a>(&(seed, folder): &New<'a>) -> Making<'a> {
    Making {
        id: ulid::Ulid::generate(),
        folder,
        page_of: None,
        seed,
    }
}

/// Of several each one is named, in the order they were asked for, and none by a print.
fn told(made: &[Doc], all: &[New<'_>]) -> Written {
    let things: Vec<Value> = made
        .iter()
        .map(|one| serde_json::json!({ "doc": one.id }))
        .collect();
    let stirred = made.iter().zip(all);
    Written {
        said: serde_json::json!({
            "answer": Outcome::Done,
            "id": "",
            "print": "",
            "things": things,
            "entry": null,
            "review": null,
        }),
        docs: made.iter().map(|one| one.id.clone()).collect(),
        stirred: stirred
            .map(|(one, (text, _))| Stirred::of(&one.id, "", &docs::settled(text)))
            .collect(),
        told: true,
        task: None,
    }
}
