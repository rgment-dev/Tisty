//! What plugins took out of the files of the person, as Tisty keeps it until it goes back.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::json;
use tisty_core::Paths;
use tisty_core::api::syncing::aside::{self, Aside, Why};
use tisty_core::api::syncing::linked::Fault as Trouble;
use tisty_core::api::syncing::mirror::Book;
use tisty_core::api::syncing::pieces::Refused as Unfit;
use tisty_core::event::Whose;
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Cause, Refused};

use crate::plugins::kept::placed::standing::on_this_computer;
use crate::{Session, held};

static WRITING: Mutex<()> = Mutex::new(());

/// Two yeses at once would each find the file as the other had not left it yet.
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    WRITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where the pieces are kept and what the mirrors wrote, let go of the session while a file is looked at.
pub struct Now {
    pub paths: Paths,
}

impl Now {
    pub fn of(session: &Mutex<Session>) -> Self {
        Self {
            paths: held(session).paths.clone(),
        }
    }

    pub fn book(&self) -> Result<Book, Refused> {
        // By the machine and not by the name in the settings, which goes along when they are copied to another one.
        let machine = tisty_core::machine::here().ok_or(Refused::Failed)?;
        Book::open(&self.paths.mirrors(), &machine).map_err(|_| Refused::Failed)
    }
}

/// Whether a look at the file would not start a Linux that is off.
pub fn awake(at: &Path) -> bool {
    on_this_computer(|here| matches!(here.into(at), Ok(None | Some((_, true))))).unwrap_or(false)
}

pub fn inside_of(one: &Aside) -> Option<String> {
    let within = one.at.strip_prefix(&one.root).ok()?;
    let steps: Option<Vec<&str>> = within.iter().map(|step| step.to_str()).collect();
    Some(steps?.join("/"))
}

pub fn one_of(paths: &Paths, by: &Whose, id: &str) -> Result<Aside, Refused> {
    let one = aside::one(&paths.asides(), id, &awake).map_err(refused)?;
    // Another plugin's is not there for this one.
    match one.whose == *by {
        true => Ok(one),
        false => Err(Refused::Missing),
    }
}

/// Those a plugin set aside, the oldest first. One that this Tisty cannot read is the person's to look at, not its.
pub fn all_of(home: &Path, by: &Whose) -> Result<Vec<Aside>, Refused> {
    let all = aside::all(home, &awake).map_err(refused)?;
    let own = all.into_iter().flatten().filter(|one| one.whose == *by);
    Ok(own.collect())
}

/// The files as they were before each piece went out or back.
pub fn copies(paths: &Paths) -> PathBuf {
    paths.asides().join("before")
}

pub fn refused(why: Why) -> Refused {
    match why {
        Why::Refused(Unfit::Gone) | Why::Fault(Trouble::Changed) => Refused::Changed,
        Why::Refused(_) | Why::Kept => Refused::Unfit,
        Why::NotText => Refused::For(Cause::NotText),
        Why::Away => Refused::Behind,
        Why::NoPlace | Why::Missing => Refused::Missing,
        Why::Fault(Trouble::Linked) => Refused::For(Cause::Link),
        Why::Fault(Trouble::TooBig) => Refused::Unfit,
        Why::Already | Why::Unread | Why::Fault(_) => Refused::Failed,
    }
}

pub fn thing(place: &str, inside: &str) -> Result<Thing, Refused> {
    serde_json::from_value(json!({ "place": place, "file": inside })).map_err(|_| Refused::Failed)
}
