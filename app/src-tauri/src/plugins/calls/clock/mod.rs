//! When a plugin asks to be woken, and what it asked already.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use serde_json::Value;
use tisty_plugin::calls::clock::{
    ClockAlarm, ClockEvery, ClockList, ClockSet, ClockUnit, ClockWhen,
};
use tisty_plugin::calls::things::{Opened, Outcome};
use tisty_plugin::calls::{Call, Change, Count, Day, Fault, Listed, Refused, json, read};
use tisty_session::alarms::{self, Book, Every, Unit};

use crate::plugins::asking::called::Called;
use crate::plugins::kept::alarms::{told, with};

fn when(asked: &ClockWhen) -> Result<(DateTime, Option<Every>), Refused> {
    let at = match asked.at {
        Day::Whole(day) => day.to_datetime(jiff::civil::Time::midnight()),
        Day::At(at) => at,
    };
    let every = asked
        .every
        .0
        .as_ref()
        .map(|every| {
            let unit = match every.unit {
                ClockUnit::Minute => Unit::Minute,
                ClockUnit::Hour => Unit::Hour,
                ClockUnit::Day => Unit::Day,
                ClockUnit::Week => Unit::Week,
                ClockUnit::Month => Unit::Month,
            };
            let count = u16::try_from(every.count.0).map_err(|_| Refused::Invalid)?;
            Ok::<_, Refused>(Every { count, unit })
        })
        .transpose()?;
    Ok((at, every))
}

fn refused(why: alarms::Refused) -> Refused {
    match why {
        alarms::Refused::Past => Refused::Invalid,
        alarms::Refused::TooOften => Refused::Unfit,
        alarms::Refused::Full => Refused::Full,
        alarms::Refused::Failed => Refused::Failed,
    }
}

fn set(
    book: &mut Book,
    plugin: &str,
    asked: &ClockSet,
    (now, here): (Timestamp, &TimeZone),
) -> Result<Outcome, Refused> {
    let name = asked.alarm.as_str();
    let said = match &asked.when {
        Change::Set(one) => book.set(plugin, name, when(one)?, now, here),
        Change::Clear => book.stop(plugin, name).map(|()| alarms::Set::Done),
        Change::Keep => return Err(Refused::Invalid),
    };
    said.map_err(refused).map(|said| match said {
        alarms::Set::Done => Outcome::Done,
        alarms::Set::Declined => Outcome::Declined,
    })
}

fn listed(book: &Book, plugin: &str, (now, here): (Timestamp, &TimeZone)) -> Listed<ClockAlarm> {
    let every = |one: Every| ClockEvery {
        count: Count(one.count.into()),
        unit: match one.unit {
            Unit::Minute => ClockUnit::Minute,
            Unit::Hour => ClockUnit::Hour,
            Unit::Day => ClockUnit::Day,
            Unit::Week => ClockUnit::Week,
            Unit::Month => ClockUnit::Month,
        },
    };
    let all = book.standing(plugin, now, here).into_iter();
    Listed::whole(
        all.map(|one| ClockAlarm {
            alarm: one.alarm,
            every: one.every.map(every),
            next: one.next.filter(|_| !one.off).map(told),
            off: one.off,
        })
        .collect(),
    )
}

pub fn answer(called: &Called<'_>) -> Result<Value, Fault> {
    match called.door.name {
        ClockSet::NAME => sets(called),
        ClockList::NAME => {
            read::<ClockList>(called.args)?;
            let now = (Timestamp::now(), &TimeZone::system());
            let own = with(called.app, |kept| listed(&kept.book, called.pass.id(), now));
            Ok(json(&own)?)
        }
        _ => Err(Refused::Unknown.into()),
    }
}

fn sets(called: &Called<'_>) -> Result<Value, Fault> {
    let call = read::<ClockSet>(called.args)?;
    let now = (Timestamp::now(), &TimeZone::system());
    let answer = with(called.app, |kept| {
        // Looked at with the book in hand: one that was just removed never leaves an alarm behind.
        if (called.stopped)() {
            return Err(Refused::Cancelled);
        }
        set(&mut kept.book, called.pass.id(), &call, now)
    })?;
    Ok(json(&Opened { answer })?)
}

#[cfg(test)]
#[path = "clock_test.rs"]
mod tests;
