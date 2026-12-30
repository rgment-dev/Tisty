//! The days a repeat falls on, told by the calendar of who wrote it.

use jiff::civil::{Date, DateTime, Weekday, date};

use super::rule::DAYS;

/// More than any calendar lists in one part of a rule.
const LISTED_AT_MOST: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// A weekday, and which of the month: the second, or the last when it counts back. None is all of them.
type OfWeek = (Option<i8>, Weekday);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Rule {
    freq: Freq,
    every: i64,
    count: Option<usize>,
    pub until: Option<String>,
    days: Vec<OfWeek>,
    of_month: Vec<i8>,
    months: Vec<i8>,
    places: Vec<i32>,
    begins: Weekday,
}

fn weekday(said: &str) -> Option<Weekday> {
    let at = DAYS.iter().position(|one| *one == said)?;
    Weekday::from_monday_zero_offset(i8::try_from(at).ok()?).ok()
}

fn of_week(said: &str) -> Option<OfWeek> {
    let (which, day) = said.split_at_checked(said.len().checked_sub(2)?)?;
    let which = match which {
        "" => None,
        some => Some(some.trim_start_matches('+').parse().ok()?),
    };
    Some((which, weekday(day)?))
}

fn all<T: PartialEq>(said: &str, one: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    let mut out = Vec::new();
    for part in said.split(',') {
        let part = one(part.trim())?;
        if !out.contains(&part) {
            out.push(part);
        }
        if out.len() > LISTED_AT_MOST {
            return None;
        }
    }
    Some(out)
}

/// So many days of one turn are a look more.
const DAYS_IN_ONE: u32 = 4;

fn number<T: std::str::FromStr>(said: &str) -> Option<T> {
    said.trim_start_matches('+').parse().ok()
}

impl Rule {
    /// None when it says something that is not followed here: it is never followed wrongly.
    pub fn read(said: &str, own: DateTime) -> Option<Self> {
        let mut rule = Self {
            freq: Freq::Daily,
            every: 1,
            count: None,
            until: None,
            days: Vec::new(),
            of_month: Vec::new(),
            months: Vec::new(),
            places: Vec::new(),
            begins: Weekday::Monday,
        };
        let mut freq = None;
        for part in said.split(';').filter(|one| !one.is_empty()) {
            let (key, value) = part.split_once('=')?;
            let restates = |own: i8| number::<i8>(value) == Some(own);
            match key {
                "FREQ" => {
                    freq = Some(match value {
                        "DAILY" => Freq::Daily,
                        "WEEKLY" => Freq::Weekly,
                        "MONTHLY" => Freq::Monthly,
                        "YEARLY" => Freq::Yearly,
                        _ => return None,
                    });
                }
                "INTERVAL" => rule.every = number::<u16>(value).filter(|one| *one > 0)?.into(),
                "COUNT" => rule.count = Some(number(value).filter(|one| *one > 0)?),
                "UNTIL" => rule.until = Some(value.to_owned()),
                "WKST" => rule.begins = weekday(value)?,
                "BYDAY" => rule.days = all(value, of_week)?,
                "BYMONTHDAY" => rule.of_month = all(value, number)?,
                "BYMONTH" => rule.months = all(value, number)?,
                "BYSETPOS" => rule.places = all(value, number)?,
                "BYHOUR" if restates(own.hour()) => {}
                "BYMINUTE" if restates(own.minute()) => {}
                "BYSECOND" if restates(own.second()) => {}
                _ => return None,
            }
        }
        rule.freq = freq?;
        let by_month = matches!(rule.freq, Freq::Monthly | Freq::Yearly);
        let which = rule.days.iter().any(|(which, _)| which.is_some());
        let of_year = rule.freq == Freq::Yearly && !rule.days.is_empty() && rule.months.is_empty();
        let followed = (by_month || !which)
            && !(which && !rule.of_month.is_empty())
            && !of_year
            && (rule.freq != Freq::Weekly || rule.of_month.is_empty());
        followed.then_some(rule)
    }

    /// Each turn that may fall between two days, and the first one always. None when it takes more looks than are left.
    pub fn turns(
        &self,
        own: DateTime,
        (first, last): (Date, Date),
        left: &mut u32,
    ) -> Option<Vec<DateTime>> {
        let mut out = vec![own];
        // Those of long ago are gone past at once, unless they count.
        let mut nth = match self.count {
            Some(_) => 0,
            None => self.before(own.date(), first),
        };
        while let Some((begins, days)) = self.period(own.date(), nth) {
            if begins > last {
                break;
            }
            let looks = if self.freq == Freq::Yearly { 12 } else { 1 };
            *left = left.checked_sub(looks.max(days.len() as u32 / DAYS_IN_ONE))?;
            for day in self.placed(days) {
                if self.count.is_some_and(|most| out.len() >= most) || day > last {
                    return Some(out);
                }
                if day > own.date() {
                    out.push(day.to_datetime(own.time()));
                }
            }
            nth += 1;
        }
        Some(out)
    }

    fn before(&self, own: Date, first: Date) -> i64 {
        let days = own.duration_until(first).as_hours() / 24;
        let long = match self.freq {
            Freq::Daily => 1,
            Freq::Weekly => 7,
            Freq::Monthly => 31,
            Freq::Yearly => 366,
        };
        (days / long / self.every - 1).max(0)
    }

    fn placed(&self, mut days: Vec<Date>) -> Vec<Date> {
        days.sort_unstable();
        days.dedup();
        if self.places.is_empty() {
            return days;
        }
        let long = i32::try_from(days.len()).unwrap_or(i32::MAX);
        let mut at: Vec<i32> = self
            .places
            .iter()
            .map(|one| if *one < 0 { long + one } else { one - 1 })
            .collect();
        at.sort_unstable();
        at.dedup();
        at.into_iter()
            .filter_map(|one| days.get(usize::try_from(one).ok()?).copied())
            .collect()
    }

    /// The day the turn begins on and the days it has. None past what the calendar holds.
    fn period(&self, own: Date, nth: i64) -> Option<(Date, Vec<Date>)> {
        let steps = nth.checked_mul(self.every)?;
        let none = jiff::Span::new();
        match self.freq {
            Freq::Daily => {
                let day = own.checked_add(none.try_days(steps).ok()?).ok()?;
                let fits = self.in_months(day)
                    && (self.days.is_empty() || self.on_weekday(day))
                    && (self.of_month.is_empty() || self.on_month_day(day));
                Some((day, fits.then_some(day).into_iter().collect()))
            }
            Freq::Weekly => {
                let back = own.weekday().since(self.begins);
                let begins = own.checked_sub(none.try_days(back).ok()?).ok()?;
                let begins = begins.checked_add(none.try_weeks(steps).ok()?).ok()?;
                let days = (0..7)
                    .filter_map(|one| begins.checked_add(none.days(one)).ok())
                    .filter(|day| match self.days.is_empty() {
                        true => day.weekday() == own.weekday(),
                        false => self.on_weekday(*day),
                    })
                    .filter(|day| self.in_months(*day))
                    .collect();
                Some((begins, days))
            }
            Freq::Monthly => {
                let begins = own.first_of_month();
                let begins = begins.checked_add(none.try_months(steps).ok()?).ok()?;
                let days = match self.in_months(begins) {
                    true => self.of_a_month(begins, own.day()),
                    false => Vec::new(),
                };
                Some((begins, days))
            }
            Freq::Yearly => {
                let year = i16::try_from(i64::from(own.year()).checked_add(steps)?).ok()?;
                let begins = Date::new(year, 1, 1).ok()?;
                let months = match (self.months.is_empty(), self.of_month.is_empty()) {
                    (true, true) => vec![own.month()],
                    (true, false) => (1..=12).collect(),
                    (false, _) => self.months.clone(),
                };
                let days = months
                    .into_iter()
                    .filter_map(|month| Date::new(year, month, 1).ok())
                    .flat_map(|first| self.of_a_month(first, own.day()))
                    .collect();
                Some((begins, days))
            }
        }
    }

    fn of_a_month(&self, first: Date, own: i8) -> Vec<Date> {
        let on = |day: i8| Date::new(first.year(), first.month(), day).ok();
        let long = first.days_in_month();
        if !self.of_month.is_empty() {
            return (1..=long)
                .filter_map(on)
                .filter(|day| self.on_month_day(*day))
                .filter(|day| self.days.is_empty() || self.on_weekday(*day))
                .collect();
        }
        if self.days.is_empty() {
            return on(own).into_iter().collect();
        }
        self.days
            .iter()
            .flat_map(|(which, weekday)| match which {
                Some(which) => first
                    .nth_weekday_of_month(*which, *weekday)
                    .into_iter()
                    .collect(),
                None => (1..=long)
                    .filter_map(on)
                    .filter(|day| day.weekday() == *weekday)
                    .collect::<Vec<_>>(),
            })
            .collect()
    }

    fn in_months(&self, day: Date) -> bool {
        self.months.is_empty() || self.months.contains(&day.month())
    }

    fn on_weekday(&self, day: Date) -> bool {
        self.days.iter().any(|(_, one)| *one == day.weekday())
    }

    fn on_month_day(&self, day: Date) -> bool {
        let back = day.day() - day.days_in_month() - 1;
        self.of_month
            .iter()
            .any(|one| *one == day.day() || *one == back)
    }
}

/// A year on each side of a day: what a repeat without an end is told within.
pub(super) fn around(today: Date) -> (Date, Date) {
    let year = jiff::Span::new().years(1);
    (
        today.checked_sub(year).unwrap_or(date(1, 1, 1)),
        today.checked_add(year).unwrap_or(date(9999, 12, 31)),
    )
}
