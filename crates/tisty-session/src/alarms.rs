//! When somebody asked to be woken. Each ring is a numbered turn, so no change of clock, zone or start rings it twice.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use jiff::civil::{Date, DateTime};
use jiff::tz::{AmbiguousOffset, TimeZone};
use jiff::{SignedDuration, Span, Timestamp};
use serde::{Deserialize, Serialize};

/// Those the person turned off count too, or asking under another name would bring them back for ever.
pub const MOST: usize = 20;
/// Of one owner, all its alarms together. What does not fit rings once the next day.
pub const MOST_A_DAY: u16 = 100;
/// More often than this, one alarm alone would spend the day's rings and be silent for the rest of it.
pub const LEAST_APART: SignedDuration = SignedDuration::from_mins(15);
/// How many files that could not be read wait for each plugin.
const MOST_APART: usize = 5;
/// Past this it is told as late.
pub const LATE_AFTER: SignedDuration = SignedDuration::from_mins(1);
/// How long before one nobody heard is handed over again.
pub const AGAIN_AFTER: SignedDuration = SignedDuration::from_mins(1);
// Whoever puts a clock right by hand moves it an hour or so, and nothing that rang in it rings again.
const PUT_RIGHT: SignedDuration = SignedDuration::from_hours(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Unit {
    Minute,
    Hour,
    Day,
    Week,
    Month,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Every {
    pub count: u16,
    pub unit: Unit,
}

impl Every {
    /// What the turns are apart in time that passes, or nothing where the calendar says it.
    fn passes(self) -> Option<SignedDuration> {
        let count = i64::from(self.count.max(1));
        match self.unit {
            Unit::Minute => Some(SignedDuration::from_mins(count)),
            Unit::Hour => Some(SignedDuration::from_hours(count)),
            Unit::Day | Unit::Week | Unit::Month => None,
        }
    }

    fn after(self, turns: i64) -> Option<Span> {
        let all = i64::from(self.count.max(1)).checked_mul(turns)?;
        let span = Span::new();
        match self.unit {
            Unit::Minute => span.try_minutes(all),
            Unit::Hour => span.try_hours(all),
            Unit::Day => span.try_days(all),
            Unit::Week => span.try_weeks(all),
            Unit::Month => span.try_months(all),
        }
        .ok()
    }

    /// How many turns fit between two days: never more than one away from the real one.
    fn about(self, from: Date, to: Date) -> i64 {
        let days = from.duration_until(to).as_hours() / 24;
        let months = (i64::from(to.year()) - i64::from(from.year())) * 12 + i64::from(to.month())
            - i64::from(from.month());
        let all = match self.unit {
            Unit::Week => days / 7,
            Unit::Month => months,
            _ => days,
        };
        all / i64::from(self.count.max(1))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Alarm {
    at: DateTime,
    every: Option<Every>,
    /// When it was asked for, which tells the two hours apart on the night the clocks go back.
    asked: Timestamp,
    /// Fixed when asked for: what comes every so many minutes or hours takes no notice of a flight.
    first: Timestamp,
    /// The last turn that came, rung or passed before it was asked for.
    came: Option<i64>,
    /// The turn nobody answered yet.
    owed: Option<i64>,
    /// The furthest one answered: when a clock that went back is put right, it is not told again.
    #[serde(default)]
    told: Option<i64>,
    #[serde(default)]
    off: bool,
}

impl Alarm {
    fn asked(
        (at, every): (DateTime, Option<Every>),
        now: Timestamp,
        here: &TimeZone,
    ) -> Option<Self> {
        let mut alarm = Self {
            at,
            every,
            asked: now,
            first: now,
            came: None,
            owed: None,
            told: None,
            off: false,
        };
        alarm.first = alarm.instant(at, here)?;
        alarm.came = alarm.latest(now, here);
        alarm.next(now, here).is_some().then_some(alarm)
    }

    fn instant(&self, at: DateTime, here: &TimeZone) -> Option<Timestamp> {
        let told = here.to_ambiguous_timestamp(at);
        let twice = matches!(told.offset(), AmbiguousOffset::Fold { .. });
        let first = told.compatible().ok()?;
        match twice && first <= self.asked {
            true => told.later().ok(),
            false => Some(first),
        }
    }

    fn turn(&self, turn: i64, here: &TimeZone) -> Option<Timestamp> {
        let Some(every) = self.every else {
            return (turn == 0).then(|| self.instant(self.at, here)).flatten();
        };
        match every.passes() {
            Some(apart) => {
                let all = apart.checked_mul(i32::try_from(turn).ok()?)?;
                self.first.checked_add(all).ok()
            }
            None => self.instant(self.at.checked_add(every.after(turn)?).ok()?, here),
        }
    }

    /// The last turn whose time is here, if any is.
    fn latest(&self, now: Timestamp, here: &TimeZone) -> Option<i64> {
        if self.turn(0, here)? > now {
            return None;
        }
        let Some(every) = self.every else {
            return Some(0);
        };
        if let Some(apart) = every.passes() {
            return Some(now.duration_since(self.first).as_secs() / apart.as_secs());
        }
        let about = every.about(self.at.date(), here.to_datetime(now).date()) + 1;
        (0..=about)
            .rev()
            .take(4)
            .find(|turn| self.turn(*turn, here).is_some_and(|at| at <= now))
            .or(Some(0))
    }

    /// Takes the turn that came, unless it was taken before.
    fn comes(&mut self, now: Timestamp, here: &TimeZone) -> bool {
        let latest = self.latest(now, here);
        if self.came_too_far(now, here) {
            self.came = latest;
        }
        if latest <= self.came {
            return false;
        }
        self.came = latest;
        if latest == self.told {
            return false;
        }
        self.owed = latest;
        true
    }

    // The clock was ahead by mistake and was put right: without this it would be silent until then.
    fn came_too_far(&self, now: Timestamp, here: &TimeZone) -> bool {
        let Some(before) = self.came.and_then(|came| came.checked_sub(1)) else {
            return false;
        };
        self.turn(before, here)
            .is_some_and(|at| at.duration_since(now) > PUT_RIGHT)
    }

    fn next(&self, now: Timestamp, here: &TimeZone) -> Option<Timestamp> {
        let after = self.came.max(self.latest(now, here));
        self.turn(after.map_or(0, |turn| turn + 1), here)
    }

    fn spent(&self) -> bool {
        self.every.is_none() && self.came.is_some() && self.owed.is_none() && !self.off
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ring {
    pub alarm: String,
    /// In the person's own time.
    pub at: DateTime,
    /// Told a while after its time: Tisty was closed, or the computer slept.
    pub late: bool,
    turn: i64,
    /// Set anew under the same name, it is another alarm, and its turns start over.
    asked: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    pub alarm: String,
    pub every: Option<Every>,
    pub next: Option<DateTime>,
    /// The person turned it off.
    pub off: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Set {
    Done,
    /// The person turned it off, and only they bring it back.
    Declined,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// It already passed, and it does not repeat.
    Past,
    TooOften,
    Full,
    /// It could not be kept.
    Failed,
}

/// The alarms of one owner.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Alarms {
    #[serde(default)]
    all: BTreeMap<String, Alarm>,
    #[serde(default)]
    day: Option<Date>,
    #[serde(default)]
    rung: u16,
    /// Those the person turned off of which nothing else could be read: still off until they say otherwise.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    only_off: BTreeSet<String>,
}

impl Alarms {
    fn set(
        &mut self,
        name: &str,
        when: (DateTime, Option<Every>),
        now: Timestamp,
        here: &TimeZone,
    ) -> Result<Set, Refused> {
        if self.only_off.contains(name) {
            return Ok(Set::Declined);
        }
        if let Some(before) = self.all.get(name) {
            if before.off {
                return Ok(Set::Declined);
            }
            if (before.at, before.every) == when {
                return Ok(Set::Done);
            }
        }
        let apart = when.1.and_then(Every::passes);
        if apart.is_some_and(|apart| apart < LEAST_APART) {
            return Err(Refused::TooOften);
        }
        if self.all.len() + self.only_off.len() >= MOST && !self.all.contains_key(name) {
            return Err(Refused::Full);
        }
        let alarm = Alarm::asked(when, now, here).ok_or(Refused::Past)?;
        self.all.insert(name.to_owned(), alarm);
        Ok(Set::Done)
    }

    fn stop(&mut self, name: &str) {
        if self.all.get(name).is_some_and(|one| !one.off) {
            self.all.remove(name);
        }
    }

    fn turned(&mut self, name: &str, off: bool, now: Timestamp, here: &TimeZone) {
        if let Some(one) = self.all.get_mut(name) {
            one.off = off;
            one.owed = None;
            one.came = one.came.max(one.latest(now, here));
        }
        if !off {
            self.only_off.remove(name);
        }
        self.all.retain(|_, one| !one.spent());
    }

    fn come(&mut self, now: Timestamp, here: &TimeZone) {
        let today = here.to_datetime(now).date();
        // A day ahead of today is the clock put back, or a flight west: it is not another day to spend.
        let same = self.day.is_some_and(|day| {
            day == today || (day > today && today.tomorrow().is_ok_and(|next| next == day))
        });
        let rung = if same { self.rung } else { 0 };
        let mut left = MOST_A_DAY.saturating_sub(rung);
        for one in self.all.values_mut().filter(|one| !one.off) {
            if left > 0 && one.comes(now, here) {
                left -= 1;
                if !same {
                    self.day = Some(today);
                }
                self.rung = MOST_A_DAY - left;
            }
        }
    }

    fn owed(&self, now: Timestamp, here: &TimeZone) -> Vec<Ring> {
        self.all
            .iter()
            .filter(|(_, one)| !one.off)
            .filter_map(|(name, one)| {
                let turn = one.owed?;
                let at = one.turn(turn, here)?;
                Some(Ring {
                    alarm: name.clone(),
                    at: here.to_datetime(at),
                    late: now.duration_since(at) > LATE_AFTER,
                    turn,
                    asked: one.asked,
                })
            })
            .collect()
    }

    fn answered(&mut self, ring: &Ring) {
        if let Some(one) = self.all.get_mut(&ring.alarm)
            && one.asked == ring.asked
        {
            one.told = one.told.max(Some(ring.turn));
            if one.owed == Some(ring.turn) {
                one.owed = None;
            }
        }
        self.all.retain(|_, one| !one.spent());
    }

    fn standing(&self, now: Timestamp, here: &TimeZone) -> Vec<Standing> {
        self.all
            .iter()
            .filter(|(_, one)| one.off || one.next(now, here).is_some())
            .map(|(name, one)| Standing {
                alarm: name.clone(),
                every: one.every,
                next: one.next(now, here).map(|at| here.to_datetime(at)),
                off: one.off,
            })
            .chain(self.only_off.iter().map(|name| Standing {
                alarm: name.clone(),
                every: None,
                next: None,
                off: true,
            }))
            .collect()
    }
}

/// Whose, which one, and when it was asked for.
type Key = (String, String, Timestamp);

/// Every owner's alarms, one file each in a folder of this computer.
pub struct Book {
    folder: PathBuf,
    all: BTreeMap<String, Alarms>,
    /// Whose file says something this version cannot read: it is put apart before anything is written.
    unread: BTreeSet<String>,
    /// Whose file could not even be opened, as when another program holds it: it is tried again.
    shut: BTreeSet<String>,
    /// Handed over and not answered; with a time, nobody heard it and it waits until then.
    handed: HashMap<Key, Option<Timestamp>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wake {
    pub owner: String,
    pub ring: Ring,
}

impl Wake {
    fn key(&self) -> Key {
        (self.owner.clone(), self.ring.alarm.clone(), self.ring.asked)
    }
}

impl Book {
    pub fn open(folder: PathBuf) -> Self {
        let mut book = Self {
            folder,
            all: BTreeMap::new(),
            unread: BTreeSet::new(),
            shut: BTreeSet::new(),
            handed: HashMap::new(),
        };
        let owners: Vec<String> = std::fs::read_dir(&book.folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|one| {
                let at = one.path();
                let ours = at.extension().is_some_and(|its| its == "json");
                ours.then(|| at.file_stem()?.to_str().map(str::to_owned))?
            })
            .collect();
        for owner in owners {
            // One that cannot be opened is tried again at each round.
            let _ = book.kept(&owner);
        }
        book
    }

    fn file(&self, owner: &str) -> PathBuf {
        self.folder.join(named(owner))
    }

    // One that is there and cannot be read is never taken for an empty one: it would be written over.
    fn kept(&mut self, owner: &str) -> Result<Alarms, Refused> {
        if let Some(alarms) = self.all.get(owner) {
            return Ok(alarms.clone());
        }
        let alarms = match std::fs::read(self.file(owner)) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| {
                self.unread.insert(owner.to_owned());
                understood(&bytes)
            }),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Alarms::default(),
            Err(_) => {
                self.shut.insert(owner.to_owned());
                return Err(Refused::Failed);
            }
        };
        // Kept at once: whoever asked may be refused, and these ring all the same.
        self.shut.remove(owner);
        self.all.insert(owner.to_owned(), alarms.clone());
        Ok(alarms)
    }

    fn change<T>(
        &mut self,
        owner: &str,
        what: impl FnOnce(&mut Alarms) -> Result<T, Refused>,
    ) -> Result<T, Refused> {
        let before = self.kept(owner)?;
        let mut alarms = before.clone();
        let said = what(&mut alarms)?;
        if alarms != before {
            self.writes(owner, &alarms)?;
        }
        self.all.insert(owner.to_owned(), alarms);
        Ok(said)
    }

    fn writes(&mut self, owner: &str, alarms: &Alarms) -> Result<(), Refused> {
        let at = self.file(owner);
        // Copied, not moved: if what follows cannot be written, the one there still says what could be read.
        if self.unread.contains(owner) {
            put_apart(&at).map_err(|_| Refused::Failed)?;
        }
        written(&at, alarms)?;
        self.unread.remove(owner);
        Ok(())
    }

    /// Whether some of its alarms could not be read, now or before: they do not ring, and the person is told.
    pub fn lost(&self, owner: &str) -> bool {
        let unread = self.unread.contains(owner) || self.shut.contains(owner);
        unread || apart(&self.file(owner)).any(|one| one.exists())
    }

    pub fn set(
        &mut self,
        owner: &str,
        alarm: &str,
        when: (DateTime, Option<Every>),
        now: Timestamp,
        here: &TimeZone,
    ) -> Result<Set, Refused> {
        self.change(owner, |all| all.set(alarm, when, now, here))
    }

    pub fn stop(&mut self, owner: &str, alarm: &str) -> Result<(), Refused> {
        self.change(owner, |all| {
            all.stop(alarm);
            Ok(())
        })
    }

    /// Said by the person alone.
    pub fn turn(
        &mut self,
        owner: &str,
        alarm: &str,
        off: bool,
        now: Timestamp,
        here: &TimeZone,
    ) -> Result<(), Refused> {
        self.change(owner, |all| {
            all.turned(alarm, off, now, here);
            Ok(())
        })
    }

    pub fn standing(&self, owner: &str, now: Timestamp, here: &TimeZone) -> Vec<Standing> {
        self.all
            .get(owner)
            .map(|all| all.standing(now, here))
            .unwrap_or_default()
    }

    /// Each is kept as come before it is handed over, so a fall in between tells it again, and never once answered.
    pub fn wakes(
        &mut self,
        now: Timestamp,
        here: &TimeZone,
        may: impl Fn(&str) -> bool,
    ) -> Vec<Wake> {
        let known = self.all.keys().chain(&self.shut);
        let owners: Vec<String> = known.filter(|one| may(one)).cloned().collect();
        let mut wakes = Vec::new();
        for owner in owners {
            let Ok(before) = self.kept(&owner) else {
                continue;
            };
            let mut alarms = before.clone();
            alarms.come(now, here);
            if alarms != before {
                // Told all the same if it cannot be kept: twice after a restart is better than never.
                let _ = self.writes(&owner, &alarms);
            }
            let owed = alarms.owed(now, here);
            self.all.insert(owner.clone(), alarms);
            for ring in owed {
                let key = (owner.clone(), ring.alarm.clone(), ring.asked);
                let waits = self
                    .handed
                    .get(&key)
                    .is_some_and(|again| again.is_none_or(|again| still_ahead(again, now)));
                if !waits {
                    self.handed.insert(key, None);
                    let owner = owner.clone();
                    wakes.push(Wake { owner, ring });
                }
            }
        }
        wakes
    }

    /// Taken here even when it could not be written: it may be told again after a restart, not before.
    pub fn answered(&mut self, wake: &Wake) -> Result<(), Refused> {
        self.handed.remove(&wake.key());
        let Some(all) = self.all.get_mut(&wake.owner) else {
            return Ok(());
        };
        let before = all.clone();
        all.answered(&wake.ring);
        if *all == before {
            return Ok(());
        }
        let now = all.clone();
        self.writes(&wake.owner, &now)
    }

    /// There was no page to hear it, so it is handed over again in a while.
    pub fn unheard(&mut self, wake: &Wake, now: Timestamp) {
        self.handed
            .insert(wake.key(), now.checked_add(AGAIN_AFTER).ok());
    }

    pub fn forget(&mut self, owner: &str) -> std::io::Result<()> {
        let at = self.file(owner);
        for one in apart(&at).chain([at.clone()]) {
            match std::fs::remove_file(one) {
                Err(why) if why.kind() != std::io::ErrorKind::NotFound => return Err(why),
                _ => {}
            }
        }
        self.unread.remove(owner);
        self.shut.remove(owner);
        self.all.remove(owner);
        self.handed.retain(|(whose, ..), _| whose != owner);
        Ok(())
    }
}

/// Whoever holds the book says what may be an owner: here it is a file's name.
fn named(owner: &str) -> String {
    format!("{owner}.json")
}

/// Where each file that could not be read waits, as it was.
fn apart(at: &Path) -> impl Iterator<Item = PathBuf> {
    (1..=MOST_APART).map(|one| match one {
        1 => at.with_extension("kept-unread"),
        _ => at.with_extension(format!("kept-unread-{one}")),
    })
}

/// Never over one that waits there, until there is no room for another: then the last one gives way.
fn put_apart(at: &Path) -> std::io::Result<()> {
    let bytes = std::fs::read(at)?;
    let mut last = at.to_owned();
    for one in apart(at) {
        match std::fs::read(&one) {
            // A write that failed after the copy comes here again.
            Ok(kept) if kept == bytes => return Ok(()),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {
                return std::fs::write(one, bytes);
            }
            _ => last = one,
        }
    }
    std::fs::write(last, bytes)
}

/// The alarms of a file that can be read, when others in it cannot.
fn understood(bytes: &[u8]) -> Alarms {
    let said: serde_json::Value = serde_json::from_slice(bytes).unwrap_or_default();
    let mut alarms = Alarms::default();
    for (name, one) in said["all"].as_object().into_iter().flatten() {
        if let Ok(read) = serde_json::from_value(one.clone()) {
            alarms.all.insert(name.clone(), read);
        } else if one["off"] == true {
            alarms.only_off.insert(name.clone());
        }
    }
    let off = said["only_off"].as_array().into_iter().flatten();
    let named = off.filter_map(|one| one.as_str().map(str::to_owned));
    alarms.only_off.extend(named);
    alarms
}

// Further ahead than it was ever put, the clock went back meanwhile.
fn still_ahead(again: Timestamp, now: Timestamp) -> bool {
    again > now && again.duration_since(now) <= AGAIN_AFTER
}

fn written(at: &Path, alarms: &Alarms) -> Result<(), Refused> {
    let laid = || -> tisty_core::Result<()> {
        if let Some(folder) = at.parent() {
            std::fs::create_dir_all(folder)?;
        }
        tisty_core::store::write_atomic(at, &serde_json::to_vec(alarms)?)
    };
    laid().map_err(|_| Refused::Failed)
}

#[cfg(test)]
#[path = "alarms_test.rs"]
mod tests;
