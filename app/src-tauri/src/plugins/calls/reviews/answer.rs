use std::sync::Mutex;

#[cfg(test)]
use crate::plugins::door::pass::testing::passing;
use serde::Serialize;
use serde_json::Value;
use tisty_core::api::documents::awaiting::{Became, Shelf};
use tisty_plugin::calls::reviews::{ReviewOutcome, ReviewsDrop, ReviewsOutcome};
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::calls::{Fault, Refused, read};
use tisty_plugin::family::Does;
#[cfg(test)]
use tisty_plugin::record::Installed;

use crate::plugins::Pass;
use crate::plugins::asking::called::Called;
use crate::plugins::asking::reviews::{became, made, proposed_as, settled, take_back};
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::waiting::moved;
use crate::plugins::kept::why::failed;
use crate::{Session, held};

pub fn answer(asked: &Called<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = asked.app.state::<Mutex<Session>>();
    caught_up(&session)?;
    let desk = Desk {
        session: &session,
        pass: asked.pass,
        stopped: asked.stopped,
    };
    let answer = desk.answered(asked.door.name, asked.args)?;
    if asked.door.does != Does::Reads {
        moved(asked.app);
    }
    Ok(answer)
}

#[cfg(test)]
pub(crate) fn told_to(
    session: &Mutex<Session>,
    record: &Installed,
    name: &str,
    args: &Value,
) -> Result<Value, Fault> {
    let desk = Desk {
        session,
        pass: &passing(record),
        stopped: &|| false,
    };
    desk.answered(name, args)
}

pub(super) struct Desk<'a> {
    pub(super) session: &'a Mutex<Session>,
    pub(super) pass: &'a Pass,
    pub(super) stopped: &'a dyn Fn() -> bool,
}

impl Desk<'_> {
    fn answered(&self, name: &str, args: &Value) -> Result<Value, Fault> {
        match name {
            "reviews.propose" => said(&self.proposed(&read(args)?)?),
            "reviews.list" => said(&self.listed(read(args)?)?),
            "reviews.open" => said(&self.opened(&read(args)?)?),
            "reviews.drop" => said(&self.dropped(&read(args)?)?),
            "reviews.outcome" => said(&self.ended(&read(args)?)?),
            _ => Err(Refused::Unknown.into()),
        }
    }

    /// How what it proposed itself ended, and nothing of what the person saw or wrote.
    fn ended(&self, asked: &ReviewsOutcome) -> Result<ReviewOutcome, Fault> {
        let name = asked.review.as_str();
        let now = held(self.session);
        let answer = match became(&now, &self.pass.whose(), name)? {
            Became::Waits => Outcome::Waiting,
            Became::Taken => Outcome::Done,
            Became::Left => Outcome::Declined,
            Became::Gone => return Err(Refused::Missing.into()),
        };
        let things = match answer {
            Outcome::Done => made(&now, self.pass, name)?,
            _ => Vec::new(),
        };
        Ok(ReviewOutcome { answer, things })
    }

    fn dropped(&self, asked: &ReviewsDrop) -> Result<Settled, Fault> {
        let id = proposed_as(asked.review.as_str()).ok_or(Refused::Missing)?;
        let shelf = Shelf::of(&held(self.session).paths);
        match take_back(&shelf, id, &self.pass.whose()).map_err(failed)? {
            true => Ok(settled(Outcome::Done, None)),
            false => Err(Refused::Missing.into()),
        }
    }
}

/// Whether anything of a mirror can be its own.
pub(super) fn mirrors(pass: &Pass) -> bool {
    ["mirror.out", "mirror.in"]
        .iter()
        .any(|one| pass.holds(one))
}

fn said<T: Serialize>(value: &T) -> Result<Value, Fault> {
    Ok(tisty_plugin::calls::json(value)?)
}

#[cfg(test)]
#[path = "answer_test.rs"]
pub(crate) mod tests;
