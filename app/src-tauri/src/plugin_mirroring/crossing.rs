//! Takes what the person already let Agents write on this computer over to its mirrors, without asking them again.

use std::collections::BTreeSet;
use std::fs::TryLockError;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

use jiff::Timestamp;
use tisty_core::api::syncing::agents::{self, Ledger, Old, Room, SKILL_FILE, Went};
use tisty_core::api::syncing::mirror::{Book, DRAWER, Laid, Pause, signed, unsigned};
use tisty_core::event::{DeviceId, Whose};
use tisty_core::witness::{self, channel};
use tisty_core::{Paths, State};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;

mod hooks;

use super::stopped::Stopped;
use super::turn::{self, Look};
use crate::answers::agents_gate::gated_on;
use crate::answers::agents_sync::agents_write;
use crate::answers::{agents_leads, agents_rest};
use crate::plugin_next::mirror::here::{Ground as Judge, named};
use crate::plugin_sheets::{lets_mirrors_out, mirrors_agents};
use crate::plugins::kept::mirrors::Mirrored;
use crate::plugins::kept::placed::carried::keep_used;
use crate::plugins::kept::placed::led::Called;
use crate::plugins::kept::placed::standing::Here as Computer;
use crate::plugins::kept::stored;
use crate::session::{Aside, Reads};
use crate::surviving::survived;
use crate::wiring::agents::{self as places, Homes, whose};
use crate::wiring::skill_readers::detected_dedicated;
use crate::{Session, held};

/// How many times in a row it is tried before the person is told. It is tried again after that too, only not so soon.
const TRIES: u8 = 3;

/// What is counted from one look to the next.
#[derive(Default)]
pub(super) struct Tries {
    /// How many times in a row it could not go.
    failed: AtomicU8,
    /// How many looks in a row found the old book damaged. One that is locked or away is no such look.
    damaged: AtomicU8,
}

/// How it stands with what has to go over on this computer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Crossed {
    /// Nothing is left to go, or nobody let it.
    #[default]
    Settled,
    Again,
    /// It could not go for long enough to say so.
    Stuck,
    /// The person does not let it write, so the old round ended too and every file stays as it is.
    Denied,
    /// Nobody could tell what the old book said, so it was put aside and the person is asked again.
    Anew,
}

/// What the old book of this computer says about it.
enum Led {
    /// The old round never wrote here, so there is nothing to wait for.
    Nothing,
    /// One is kept and nobody can tell what it says now.
    Unread,
    /// The same, and no wait mends it.
    Damaged,
    Before(Ledger),
    Over(Ledger),
}

impl Led {
    #[allow(clippy::disallowed_methods)]
    fn of(data: &Path, machine: &str) -> Self {
        match Ledger::whole(data, machine) {
            Some(one) if !one.consented() => Self::Nothing,
            Some(one) if agents::not_yet(&one) => Self::Before(one),
            Some(one) => Self::Over(one),
            None if !Ledger::is_kept(data) => Self::Nothing,
            None if Ledger::is_damaged(data) => Self::Damaged,
            None if Ledger::mine(data, machine).is_none() => Self::Nothing,
            None => Self::Unread,
        }
    }
}

/// Whether what it asks of its mirrors has to wait, as the old round is still the one that writes. Once it was told that
/// it cannot go over, nothing is waited for.
pub(super) fn busy(tries: &Tries, (data, machine): (&Path, &str), plugin: &dyn Mirrored) -> bool {
    (plugin.speaks_next() && plugin.whose() == whose())
        && ["mirror.out", "mirror.obeyed"]
            .iter()
            .all(|one| plugin.holds(one))
        && tries.failed.load(Ordering::Relaxed) < TRIES
        && !matches!(Led::of(data, machine), Led::Nothing | Led::Over(_))
}

pub(super) struct Crossing<'a> {
    pub session: &'a Mutex<Session>,
    pub machine: &'a str,
    pub homes: &'a Homes,
    /// Shows what there is outside Tisty on this computer.
    pub on: &'a dyn Fn(Look<'_>),
    /// The plugin as the person has it now, or nothing when it is off, paused, withdrawn or gone.
    pub standing: &'a dyn Fn(&Whose) -> Option<Installed>,
    pub called: Called<'a>,
    pub tries: &'a Tries,
}

/// What the mirrors are weighed with.
struct Ground<'a> {
    here: &'a Computer<'a>,
    records: &'a [Installed],
    state: &'a State,
    paths: &'a Paths,
    device: &'a DeviceId,
}

impl Ground<'_> {
    fn laid(&self, book: &Book) -> Laid {
        let judge = Judge::of(self.here, self.paths, self.records, named(self.state));
        judge.laid(self.state, self.device, book)
    }
}

impl Crossing<'_> {
    /// Goes over when it still has to, or takes along a folder that is back since. Each thing it keeps leaves the old
    /// round going until the last one, so cut anywhere it is done again to the same end.
    pub fn goes(&self) -> Crossed {
        let Some(record) = (self.standing)(&whose()).filter(mirrors_agents) else {
            return self.settled();
        };
        let paths = held(self.session).paths.clone();
        let led = Led::of(paths.data(), self.machine);
        if !lets_mirrors_out(&record) {
            let settled = self.settled();
            let wrote = matches!(led, Led::Before(_));
            return if wrote { Crossed::Denied } else { settled };
        }
        Stopped::let_write(paths.data(), self.machine);
        match led {
            Led::Nothing => return self.anew(&paths),
            Led::Before(_) | Led::Over(_) => Stopped::answered(paths.data(), self.machine),
            Led::Unread | Led::Damaged => {}
        }
        let broke = "taking over from the old round broke halfway";
        let tried = survived(|| self.tried(&paths, &record), channel::CLOUD, broke, &[]);
        tried.unwrap_or_else(|| self.failed())
    }

    fn tried(&self, paths: &Paths, record: &Installed) -> Crossed {
        // Whoever goes round now ends first. Nobody waits for it here.
        let home = paths.mirrors();
        let _alone = match turn::turn(&home) {
            Ok(one) => one,
            Err(TryLockError::WouldBlock) => return Crossed::Again,
            Err(TryLockError::Error(_)) => return self.failed(),
        };
        let led = Led::of(paths.data(), self.machine);
        if matches!(led, Led::Damaged) {
            return match more(&self.tries.damaged) < TRIES {
                true => self.failed(),
                false => self.aside(paths, &home).unwrap_or_else(|| self.failed()),
            };
        }
        self.tries.damaged.store(0, Ordering::Relaxed);
        let done = self.looks(|here| match &led {
            Led::Nothing => Some(()),
            Led::Unread | Led::Damaged => None,
            Led::Before(ledger) => {
                self.opens(here, record, ledger).ok()?;
                self.over(here, record)
            }
            Led::Over(ledger) => {
                let _ = self.opens(here, record, ledger);
                Some(())
            }
        });
        match done.flatten() {
            Some(()) => self.settled(),
            None => self.failed(),
        }
    }

    /// With the session held, so that the old round puts no other in its place meanwhile.
    fn aside(&self, paths: &Paths, home: &Path) -> Option<Crossed> {
        let alone = held(self.session);
        Stopped::asks_anew(paths.data(), self.machine).ok()?;
        let at = (paths.data(), home, self.machine);
        if !agents::put_aside(at, &whose()).ok()? {
            return Some(Crossed::Again);
        }
        drop(alone);
        let what =
            "the old book of the agents was damaged, so it was put aside and all is asked again";
        witness::warn(channel::CLOUD, what, &[]);
        Some(self.anew(paths))
    }

    /// What was put aside is asked again until the person says yes to one, or takes all of them back.
    fn anew(&self, paths: &Paths) -> Crossed {
        let settled = self.settled();
        if !Stopped::is_asked_anew(paths.data(), self.machine) {
            return settled;
        }
        let Ok(book) = Book::open(&paths.mirrors(), self.machine) else {
            return Crossed::Anew;
        };
        let session = held(self.session);
        let its = (session.state.mirrors()).filter(|one| *one.whose == whose());
        let its: Vec<(String, String)> = its.map(|one| (one.name(), one.print())).collect();
        let yes = (its.iter()).any(|(name, print)| book.granted(name, print).is_some());
        let none = !its.is_empty() && its.iter().all(|(name, _)| book.is_spent(name));
        if !yes && !none {
            return Crossed::Anew;
        }
        Stopped::answered(paths.data(), self.machine);
        settled
    }

    fn settled(&self) -> Crossed {
        for each in [&self.tries.failed, &self.tries.damaged] {
            each.store(0, Ordering::Relaxed);
        }
        Crossed::Settled
    }

    fn failed(&self) -> Crossed {
        match more(&self.tries.failed) < TRIES {
            true => Crossed::Again,
            false => Crossed::Stuck,
        }
    }

    fn looks<T>(&self, how: impl Fn(&Computer<'_>) -> T) -> Option<T> {
        let mut seen = None;
        (self.on)(&mut |here| seen = Some(how(here)));
        seen
    }

    /// The places first and then the links that name them, each only where the old round wrote. Nothing goes through them
    /// yet: that takes the yes of this computer, which comes with the pauses.
    fn opens(&self, here: &Computer<'_>, record: &Installed, led: &Ledger) -> Result<(), Fault> {
        let paths = held(self.session).paths.clone();
        keep_used(here, record, (&paths, self.machine), self.called)?;
        let rooms = places::rooms(self.homes);
        let mut session = held(self.session);
        let unset = agents::unset(led, &each_room(&rooms), &session.state, &whose());
        let (at, by) = (Timestamp::now(), session.config.device_id.clone());
        let ops = session
            .state
            .mirroring(&by, at, &whose(), unset)
            .map_err(|_| Refused::Failed)?;
        stored::keep(&mut session, record, DRAWER, at, ops)
    }

    /// With the session held, so that the old round neither writes nor notes anything meanwhile.
    fn over(&self, here: &Computer<'_>, record: &Installed) -> Option<()> {
        let session = held(self.session);
        let (state, paths) = (&session.state, &session.paths);
        let (data, device) = (paths.data(), &session.config.device_id);
        let mut ledger = Ledger::whole(data, self.machine)?;
        let gate = gated_on((state, paths, device), &ledger);
        // What the old round notes before it writes, which the mirrors go by too.
        if agents_rest::noted(self.homes, &gate, &mut ledger).0 {
            ledger.keep(data).ok()?;
        }
        let rooms = places::rooms(self.homes);
        let old = Old {
            whose: &whose(),
            ledger: &ledger,
            gate: &gate,
            targets: &agents_rest::going_to(self.homes, &gate, &ledger),
            rooms: &each_room(&rooms),
        };
        let ground = Ground {
            here,
            records: std::slice::from_ref(record),
            state,
            paths,
            device,
        };
        let at = (data, paths.mirrors());
        let at = (at.0, at.1.as_path(), self.machine);
        agents::go_over(&old, state, at, &|book| ground.laid(book))?;
        witness::note(channel::CLOUD, "the agents went over to their mirrors", &[]);
        Some(())
    }

    /// What signs the files of Agents that stand still in this round: all while the old one writes, and then those of a
    /// folder that could not be opened yet.
    pub fn before(&self, seen: &Aside, home: &Path) -> BTreeSet<String> {
        let data = seen.paths().data();
        let ledger = match Led::of(data, self.machine) {
            Led::Nothing => return BTreeSet::new(),
            Led::Over(ledger) => ledger,
            Led::Before(_) | Led::Unread | Led::Damaged => return every(seen.state()),
        };
        let Some(record) = (self.standing)(&whose()).filter(mirrors_agents) else {
            return every(seen.state());
        };
        let left = self.looks(|here| {
            let ground = self.ground(here, &record, seen);
            let judge = Judge::of(here, ground.paths, ground.records, named(ground.state));
            let named = agents::links().places.into_keys();
            let opened = named.filter(|one| judge.root(&whose(), one).is_some());
            let opened: BTreeSet<String> = opened.collect();
            let rooms = places::rooms(self.homes);
            let gate = gated_on((ground.state, ground.paths, ground.device), &ledger);
            let old = Old {
                whose: &whose(),
                ledger: &ledger,
                gate: &gate,
                targets: &agents_rest::going_to(self.homes, &gate, &ledger),
                rooms: &each_room(&rooms),
            };
            let at = (data, home, self.machine);
            let left = agents::arrive(&old, ground.state, at, &|book| ground.laid(book), &opened)?;
            {
                // Its switches keep this book and that one with the session held.
                let _session = held(self.session);
                let ledger = Ledger::whole(data, self.machine).filter(Ledger::went_over)?;
                agents::handed_over((&ledger, old.rooms, &whose()), at)?;
            }
            self.left_to_them(&ledger, &ground, old.rooms, home)?;
            Some(left)
        });
        left.flatten().unwrap_or_else(|| every(seen.state()))
    }

    /// A document that comes later to a folder the person left to what was there stays out of it too.
    fn left_to_them(
        &self,
        ledger: &Ledger,
        ground: &Ground<'_>,
        rooms: &[Room<'_>],
        home: &Path,
    ) -> Option<()> {
        if !ledger.keeps_any_theirs() {
            return Some(());
        }
        let book = Book::open(home, self.machine).ok()?;
        let laid = ground.laid(&book);
        let parts = laid.due.iter().filter_map(|due| {
            let thing = due.thing();
            let (_, _, place) = unsigned(thing.from).filter(|one| one.0 == whose())?;
            let room = rooms.iter().find(|one| one.place == place)?;
            let at = room.root.join(thing.at.strip_prefix(thing.root).ok()?);
            let mut folders = at.ancestors().skip(1);
            let left = folders.any(|one| ledger.kept_theirs(one) == Some(true));
            let stands = book.paused(&due.mirror, thing.doc, place);
            (left && !stands).then(|| Pause {
                mirror: due.mirror.clone(),
                doc: Some(thing.doc.to_owned()),
                place: Some(place.to_owned()),
            })
        });
        let parts: BTreeSet<Pause> = parts.collect();
        if parts.is_empty() {
            return Some(());
        }
        let stop = |book: &mut Book| {
            for one in parts {
                book.pause_aside(one, true);
            }
        };
        Book::change(home, self.machine, stop).ok()
    }

    /// Tells the old book what stands still now and which folders the mirrors wrote, for an earlier Tisty and for the
    /// windows that read it.
    pub fn after(&self) {
        let seen = Aside::of(&held(self.session));
        let (data, home) = (seen.paths().data(), seen.paths().mirrors());
        if !matches!(Led::of(data, self.machine), Led::Over(_)) {
            return;
        }
        let Some(record) = (self.standing)(&whose()).filter(mirrors_agents) else {
            return;
        };
        let rooms = places::rooms(self.homes);
        self.looks(|here| {
            let ground = self.ground(here, &record, &seen);
            let laid = ground.laid(&Book::open(&home, self.machine).ok()?);
            let judge = Judge::of(here, ground.paths, ground.records, named(ground.state));
            // Its switches keep this book and that one with the session held.
            let session = held(self.session);
            let book = Book::open(&home, self.machine).ok()?;
            let went = Went::open(data, self.machine)?;
            let was = Ledger::whole(data, self.machine).filter(Ledger::went_over)?;
            let mut now = was.clone();
            let rooms = each_room(&rooms);
            went.hold_back(&mut now, &rooms, (&session.state, &whose()), (&book, &laid));
            for folder in self.skills_written(&book, &rooms, &judge) {
                if now.kept_theirs(&folder).is_none() {
                    now.keep_theirs(&folder, false);
                }
            }
            (now == was).then_some(()).or_else(|| now.keep(data).ok())
        });
        let session = held(self.session);
        let ledger = Ledger::whole(data, self.machine).filter(Ledger::went_over);
        if let Some(mut ledger) = ledger.filter(|_| agents_write(&*session)) {
            agents_leads::followed(&session, self.homes, &mut ledger);
        }
    }

    fn ground<'g>(
        &self,
        here: &'g Computer<'g>,
        record: &'g Installed,
        seen: &'g Aside,
    ) -> Ground<'g> {
        Ground {
            here,
            records: std::slice::from_ref(record),
            state: seen.state(),
            paths: seen.paths(),
            device: seen.device(),
        }
    }

    /// The folders whose skill a mirror of Agents wrote for an assistant with a folder of its own, as the old book spells
    /// them. One with another file beside a skill of somebody else is still of whoever wrote that.
    fn skills_written(
        &self,
        book: &Book,
        rooms: &[Room<'_>],
        judge: &Judge<'_>,
    ) -> BTreeSet<PathBuf> {
        let dedicated = detected_dedicated(self.homes);
        let of = |at: &Path| {
            let (_, _, skills) = dedicated.iter().find(|one| at.starts_with(&one.2))?;
            let folder = at.parent().filter(|one| one.parent() == Some(skills))?;
            at.ends_with(SKILL_FILE).then(|| folder.to_owned())
        };
        let ours = book.rows().filter(|row| !row.only_in());
        ours.filter_map(|row| {
            let (by, _, place) = unsigned(&row.from).filter(|one| one.0 == whose())?;
            let room = rooms.iter().find(|one| one.place == place)?;
            let inside = row.at.strip_prefix(judge.root(&by, place)?).ok()?;
            of(&room.root.join(inside))
        })
        .collect()
    }
}

fn more(count: &AtomicU8) -> u8 {
    let now = count.load(Ordering::Relaxed).saturating_add(1);
    count.store(now, Ordering::Relaxed);
    now
}

fn each_room<'r>(rooms: &'r [(&'static str, PathBuf, &'static str)]) -> Vec<Room<'r>> {
    rooms.iter().map(places::as_room).collect()
}

/// What signs all that the mirrors of Agents write.
pub(super) fn every(state: &State) -> BTreeSet<String> {
    let its = state.mirrors().filter(|one| *one.whose == whose());
    its.flat_map(|one| {
        let to = one.union.iter().flat_map(|union| &union.to);
        let all = to.map(|to| signed(&one.name(), &to.place));
        all.collect::<Vec<_>>()
    })
    .collect()
}

#[cfg(test)]
#[path = "crossing_test.rs"]
mod tests;

#[cfg(test)]
#[path = "crossing_stopped_test.rs"]
mod stopped_tests;

#[cfg(test)]
#[path = "crossing_switched_test.rs"]
mod switched_tests;

#[cfg(test)]
#[path = "crossing_leads_test.rs"]
mod leads_tests;
