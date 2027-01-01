use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use tisty_plugin::calls::activity::{
    ActivityGet, FEW_THINGS, FEWER_LATEST, MOST_DAYS, MOST_LATEST,
};
use tisty_plugin::calls::{Day, Fault, Refused};

use super::answer::Looked;

const DAYS_BACK: i64 = 30;

/// The time asked for, up to `until` and without it.
pub(super) struct Window {
    pub(super) from: Timestamp,
    pub(super) until: Timestamp,
    pub(super) first: Date,
    pub(super) last: Date,
    pub(super) zone: TimeZone,
    /// Whether it said from when, which goes before the mark the person put.
    pub(super) says_from: bool,
    /// From when the plugin wants the runs counted, instead of from that mark.
    pub(super) counts: Option<Timestamp>,
    /// How many of what happened to each thing are told one by one.
    pub(super) latest: usize,
}

impl Window {
    pub(super) fn day_of(&self, at: Timestamp) -> Date {
        at.to_zoned_datetime(self.zone.clone()).date()
    }

    pub(super) fn holds(&self, at: Timestamp) -> bool {
        (self.from..self.until).contains(&at)
    }

    pub(super) fn many(&self) -> i64 {
        self.first.duration_until(self.last).as_hours() / 24 + 1
    }

    pub(super) fn days(&self) -> impl Iterator<Item = Date> {
        self.first
            .series(1.day())
            .take_while(|day| *day <= self.last)
    }
}

impl Looked<'_> {
    pub(super) fn window(&self, asked: &ActivityGet) -> Result<Window, Fault> {
        let at = |then: DateTime, named| {
            then.to_zoned_datetime(self.zone.clone())
                .map(|one| one.timestamp())
                .map_err(|_| Fault::invalid(named))
        };
        let start = |day, named| match day {
            Day::Whole(day) => at(day.into(), named),
            Day::At(then) => at(then, named),
        };
        let day_of = |at: Timestamp| at.to_zoned_datetime(self.zone.clone()).date();
        let to = asked.to.0.unwrap_or(Day::Whole(day_of(self.now)));
        let until = match to {
            Day::Whole(day) => {
                let next = day.tomorrow().map_err(|_| Fault::invalid("to"))?;
                at(next.into(), "to")?
            }
            Day::At(then) => at(then, "to")?,
        };
        let last = day_of(until.checked_sub(1.nanosecond()).unwrap_or(until));
        let from = match asked.from.0 {
            Some(day) => start(day, "from")?,
            None => {
                let day = last.checked_sub(DAYS_BACK.days());
                at(day.map_err(|_| Fault::invalid("to"))?.into(), "to")?
            }
        };
        if from >= until {
            return Err(Fault::invalid("from"));
        }
        let counts = asked.count_from.0.map(|day| start(day, "countFrom"));
        let first = day_of(from);
        let window = Window {
            from,
            until,
            first,
            last,
            zone: self.zone.clone(),
            says_from: asked.from.0.is_some(),
            counts: counts.transpose()?.map(|at| at.min(self.now)),
            latest: match asked.of.iter().count() > FEW_THINGS {
                true => FEWER_LATEST,
                false => MOST_LATEST,
            },
        };
        match window.many() > MOST_DAYS {
            true => Err(Refused::TooBig.into()),
            false => Ok(window),
        }
    }
}
