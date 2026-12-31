//! This computer as the mirrors find it: what each plugin may take, where it may leave it and why not. Whoever tells of
//! them, asks the person or writes gets the same answer from here.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use tisty_core::Paths;
use tisty_core::State;
use tisty_core::api::syncing::mirror::{self, Book, KeysSaid, Laid, Place, Ways, Why, unsigned};
use tisty_core::event::{DeviceId, Whose};
use tisty_core::model::{FolderId, Kept};
use tisty_plugin::bridge::{holds, unlocks};
use tisty_plugin::calls::files::{PlaceKind, PlaceState, PlaceUse};
use tisty_plugin::closed::{self, Shut};
use tisty_plugin::placed::{Placed, ends_in};
use tisty_plugin::record::Installed;

use super::found::Found;
use super::keys::KeysHere;
use super::{asked, folder_seen, reached_when};
use crate::plugin_next::store;
use crate::plugins::kept::placed::standing::{self, Here as Computer};
use crate::plugins::kept::synced::whose;
use crate::wiring::{self, places::Os};

const OBEYED: &str = "mirror.obeyed";
pub const RUNNABLE: &str = "mirror.runnable";
const KEEP: &str = "processes.keep";

/// A folder the person gave a plugin, as it stands now.
struct Lent {
    title: String,
    root: PathBuf,
    uses: Vec<PlaceUse>,
    /// The Linux it is in, where no file ends its lines as Windows does.
    distro: Option<String>,
    /// Those of the files that come from it. With none, any does.
    endings: Vec<String>,
}

/// Each place some mirror names, looked at once and before anything else: one may be on a slow disk, or in a Linux
/// that is off.
pub struct Ground<'a> {
    on: &'a Computer<'a>,
    paths: &'a Paths,
    plugins: Vec<(Whose, &'a Installed)>,
    places: BTreeMap<(Whose, String), Result<Lent, Why>>,
    /// Which folders are Tisty's own or keep passwords. A mirror asks it of each of its files.
    barred: RefCell<BTreeMap<PathBuf, bool>>,
    keys: Rc<KeysHere>,
}

/// The places the mirrors name, and whose.
pub fn named(state: &State) -> BTreeSet<(Whose, String)> {
    let of = |set: mirror::Set<'_>| {
        let to = set.union.map(|union| union.to).unwrap_or_default();
        let whose = set.whose.clone();
        to.into_iter()
            .map(move |target| (whose.clone(), target.place))
    };
    state.mirrors().flat_map(of).collect()
}

/// Whether one of the plugin's own mirrors names that place, whatever those of another say.
pub fn names(state: &State, record: &Installed, place: &str) -> bool {
    named(state).contains(&(whose(record), place.to_owned()))
}

impl<'a> Ground<'a> {
    /// `records` are the plugins the person wants on. What any other one set waits.
    pub fn of(
        on: &'a Computer<'a>,
        paths: &'a Paths,
        records: &'a [Installed],
        named: BTreeSet<(Whose, String)>,
    ) -> Self {
        let plugins: Vec<_> = records.iter().map(|one| (whose(one), one)).collect();
        let private = paths.private();
        let look = |(by, place): (Whose, String)| {
            let lent = match plugins.iter().any(|(one, _)| *one == by) {
                true => lent(on, &private, &by.plugin, &place),
                false => Err(Why::Off),
            };
            ((by, place), lent)
        };
        let places: BTreeMap<_, _> = named.into_iter().map(look).collect();
        let title = |(at, lent): (&(Whose, String), &Result<Lent, Why>)| {
            let lent = lent.as_ref().ok()?;
            Some((at.clone(), lent.title.clone()))
        };
        let titles = places.iter().filter_map(title).collect();
        let owned = plugins.iter().map(|(by, one)| (by.clone(), (*one).clone()));
        let owned = owned.collect();
        Self {
            on,
            paths,
            plugins,
            places,
            barred: RefCell::default(),
            keys: Rc::new(KeysHere::new(paths.clone(), owned, titles)),
        }
    }

    pub fn computer(&self) -> &'a Computer<'a> {
        self.on
    }

    pub fn private(&self) -> PathBuf {
        self.paths.private()
    }

    pub fn keys(&self) -> &KeysHere {
        &self.keys
    }

    pub fn record(&self, by: &Whose) -> Option<&'a Installed> {
        let one = self.plugins.iter().find(|(one, _)| one == by);
        one.map(|(_, record)| *record)
    }

    /// What each mirror has to keep now, and what it cannot even look at.
    pub fn laid(&self, state: &State, computer: &DeviceId, book: &Book) -> Laid {
        let found = Found::of(self, state);
        self.keys.looks(state);
        let here = mirror::Here {
            state,
            root: &self.paths.docs(),
            cache: None,
            computer,
            reaches: &|by, kept, ways| self.reaches(state, by, kept, ways),
            owned: &|by, key| {
                let record = self.record(by).ok_or(Why::Off)?;
                store::owned(state, &self.paths.private(), record, key)
            },
            sees: &|by, folder, ways| self.sees(state, by, folder, ways),
            places: &|by, place, ways| self.place(by, place, ways),
            lets: &|by, place, at, ways| self.lets(by, place, at, ways),
            may_call: &|by, place| self.may_call(by, place),
            calls: &|by, place, one| self.line(by, place, one),
            runs: &runs,
            outside: &found,
            keys: KeysSaid(Some(self.keys.clone())),
        };
        mirror::due(&here, book)
    }

    /// Asked again right before a file is written, taken away or brought, of a `Ground` made then: this one tells of the
    /// places as they were when it was made. `from` is what signs the file, and `ways` those it was to go.
    pub fn stands(&self, state: &State, from: &str, at: &Path, ways: Ways) -> Result<(), Why> {
        let (by, key, place) = unsigned(from).ok_or(Why::Unread)?;
        let mut all = state.mirrors();
        let set = all.find(|one| *one.whose == by && one.key == key);
        set.and_then(|one| one.union).ok_or(Why::Unagreed)?;
        let lent = self.place(&by, place, ways)?;
        match at.starts_with(&lent.root) {
            true => self.lets(&by, place, at, ways),
            false => Err(Why::Moved),
        }
    }

    fn reaches(&self, state: &State, by: &Whose, kept: &Kept, ways: Ways) -> bool {
        let Some(record) = self.record(by) else {
            return false;
        };
        // What the person put away stays in its mirror, and there it waits.
        let shut = !unlocks(record) && state.shut(kept.id);
        asked::needs(ways).all(|one| reached_when(state, record, kept, one, shut))
    }

    fn sees(&self, state: &State, by: &Whose, folder: FolderId, ways: Ways) -> bool {
        self.record(by).is_some_and(|record| {
            asked::needs(ways).all(|one| folder_seen(state, record, folder, one))
        })
    }

    /// Whether the plugin may go all of these ways in a place, and why not.
    pub fn gives(&self, by: &Whose, place: &str, ways: Ways) -> Result<(), Why> {
        self.place(by, place, ways).map(|_| ())
    }

    /// Why nothing goes to a place now, whatever its plugin may do there.
    pub fn lacks(&self, by: &Whose, place: &str) -> Option<Why> {
        self.lent(by, place).err()
    }

    /// Which of these ways it may not go in a place while it may go the other.
    pub fn short(&self, by: &Whose, place: &str, ways: Ways) -> Ways {
        let lacks = |one: Ways| self.gives(by, place, one).is_err();
        let short = Ways {
            out: ways.out
                && lacks(Ways {
                    back: false,
                    ..ways
                }),
            back: ways.back && lacks(Ways { out: false, ..ways }),
        };
        match short == ways {
            true => Ways::default(),
            false => short,
        }
    }

    fn place(&self, by: &Whose, place: &str, ways: Ways) -> Result<Place, Why> {
        let record = self.record(by).ok_or(Why::Off)?;
        if !asked::needs(ways).all(|one| holds(record, one)) {
            return Err(Why::Unagreed);
        }
        let lent = self.lent(by, place)?;
        if !given_for(&lent.uses, ways) {
            return Err(Why::Unagreed);
        }
        Ok(Place {
            root: lent.root.clone(),
            plain: lent.distro.is_some(),
        })
    }

    pub fn root(&self, by: &Whose, place: &str) -> Option<PathBuf> {
        self.lent(by, place).ok().map(|lent| lent.root.clone())
    }

    /// What the person calls a place, and where it is.
    pub fn called(&self, by: &Whose, place: &str) -> Option<(String, PathBuf)> {
        let lent = self.lent(by, place).ok()?;
        Some((lent.title.clone(), lent.root.clone()))
    }

    /// Those of the files that come from a place. With none, any does.
    pub fn endings(&self, by: &Whose, place: &str) -> Vec<String> {
        let lent = self.lent(by, place);
        lent.map_or_else(|_| Vec::new(), |lent| lent.endings.clone())
    }

    /// Whether the person said that such a file comes from there.
    pub fn brings(&self, by: &Whose, place: &str, at: &Path) -> bool {
        self.lent(by, place).is_ok_and(|lent| brought(lent, at))
    }

    /// Whether the plugin may know what a file there says, and so anything that depends on it.
    pub fn reads(&self, by: &Whose, place: &str, at: &Path) -> bool {
        let Some((record, lent)) = self.record(by).zip(self.lent(by, place).ok()) else {
            return false;
        };
        let may = |permission, one| holds(record, permission) && lent.uses.contains(&one);
        brought(lent, at) && (may("mirror.in", PlaceUse::In) || may("files.read", PlaceUse::Read))
    }

    /// Whether it may know of the files there that no mirror keeps.
    pub fn reads_all(&self, by: &Whose, place: &str) -> bool {
        let known = self.record(by).zip(self.lent(by, place).ok());
        known.is_some_and(|(record, lent)| {
            holds(record, "files.read") && lent.uses.contains(&PlaceUse::Read)
        })
    }

    fn lent(&self, by: &Whose, place: &str) -> Result<&Lent, Why> {
        let found = self.places.get(&(by.clone(), place.to_owned()));
        found.ok_or(Why::Unchosen)?.as_ref().map_err(|why| *why)
    }

    /// Whether one file may be kept there. What another program obeys or runs takes a yes of its own, and Tisty is who
    /// tells it, by where the file ends up: the plugin is never asked, and the name may be another one each time.
    fn lets(&self, by: &Whose, place: &str, at: &Path, ways: Ways) -> Result<(), Why> {
        if self.barred(at) {
            return Err(Why::Barred);
        }
        let lent = self.lent(by, place)?;
        if ways.back && !brought(lent, at) {
            return Err(Why::Unagreed);
        }
        if !ways.out {
            return Ok(());
        }
        let (permission, takes) = match self.taken(by, place, at) {
            Some(PlaceUse::Runnable) => (RUNNABLE, PlaceUse::Runnable),
            Some(_) => (OBEYED, PlaceUse::Obeyed),
            None => return Ok(()),
        };
        let record = self.record(by).ok_or(Why::Off)?;
        match holds(record, permission) && lent.uses.contains(&takes) {
            true => Ok(()),
            false => Err(Why::Unagreed),
        }
    }

    fn may_call(&self, by: &Whose, place: &str) -> Result<(), Why> {
        let (record, lent) = (self.record(by).ok_or(Why::Off)?, self.lent(by, place)?);
        match holds(record, RUNNABLE) && lent.uses.contains(&PlaceUse::Runnable) {
            true => Ok(()),
            false => Err(Why::Unagreed),
        }
    }

    /// The line that calls a script here, for whatever reads the files of a place.
    pub fn line(&self, by: &Whose, place: &str, one: &mirror::Called) -> Result<String, Why> {
        use tisty_core::api::programs::scripts;
        use tisty_core::api::syncing::mirror::Shell;

        self.may_call(by, place)?;
        let (record, lent) = (self.record(by).ok_or(Why::Off)?, self.lent(by, place)?);
        let home = self.paths.plugins();
        let key = scripts::approved_key(&home, &record.id, &one.script, one.line.as_deref());
        let key = key.filter(|_| holds(record, KEEP)).ok_or(Why::Unapproved)?;
        let there = wiring::hooks_place(lent.distro.as_deref()).map_err(|_| Why::Failed)?;
        if !there.open {
            return Err(Why::Failed);
        }
        let written = scripts::written_for_shells(&there.command, &key);
        match one.windows {
            _ if there.os != Os::Windows => Ok(written.sh),
            Shell::Cmd => written.cmd.ok_or(Why::Unfit),
            Shell::Powershell => Ok(written.powershell),
            Shell::Sh => Ok(written.sh),
        }
    }

    /// What another program does with a file there, when it obeys it or runs it.
    pub fn taken(&self, by: &Whose, place: &str, at: &Path) -> Option<PlaceUse> {
        let obeyed = |lent: &Lent| lent.uses.contains(&PlaceUse::Obeyed);
        match closed::written(at) {
            Some(Shut::Runs) => Some(PlaceUse::Runnable),
            Some(Shut::Obeys) => Some(PlaceUse::Obeyed),
            // The person said that what is there is obeyed, whatever its name.
            _ => (self.lent(by, place).is_ok_and(obeyed)).then_some(PlaceUse::Obeyed),
        }
    }

    fn barred(&self, at: &Path) -> bool {
        if closed::path(at, false) == Some(Shut::Keys) {
            return true;
        }
        let Some(folder) = at.parent() else {
            return true;
        };
        let mut seen = self.barred.borrow_mut();
        *seen
            .entry(folder.to_owned())
            .or_insert_with(|| self.on.barred(folder, PlaceKind::Folder))
    }
}

/// Whether a place given for those uses takes what goes those ways.
pub fn given_for(uses: &[PlaceUse], ways: Ways) -> bool {
    (!ways.out || uses.contains(&PlaceUse::Out)) && (!ways.back || uses.contains(&PlaceUse::In))
}

/// Whether another program runs a file by its name, which the person was told they would see before each change.
pub fn runs(at: &Path) -> bool {
    closed::written(at) == Some(Shut::Runs)
}

fn brought(lent: &Lent, at: &Path) -> bool {
    let name = at.file_name().unwrap_or_default().to_string_lossy();
    ends_in(&lent.endings, &name)
}

fn lent(on: &Computer<'_>, private: &Path, id: &str, place: &str) -> Result<Lent, Why> {
    let all = crate::plugins::kept::placed::read(private, id).map_err(|_| Why::Failed)?;
    let one: &Placed = all.get(place).ok_or(Why::Unchosen)?;
    if one.kind != PlaceKind::Folder {
        return Err(Why::Unfit);
    }
    let stood = on.stands(one);
    let why = match stood.state {
        PlaceState::Ready => None,
        PlaceState::Moved => Some(Why::Moved),
        PlaceState::Missing | PlaceState::Stopped => Some(Why::NoPlace),
        PlaceState::Unset => Some(Why::Unchosen),
        PlaceState::Barred => Some(Why::Shut),
    };
    match (why, stood.real) {
        (Some(why), _) => Err(why),
        // As it is written everywhere else, or the same file would be two for the book.
        (None, Some(real)) => Ok(Lent {
            title: one.title.clone(),
            root: PathBuf::from(standing::shown(&real)),
            uses: one.uses.clone(),
            distro: one.distro.as_ref().map(|one| one.name.clone()),
            endings: one.endings.clone(),
        }),
        (None, None) => Err(Why::Failed),
    }
}

#[cfg(test)]
#[path = "here_test.rs"]
pub(crate) mod tests;
