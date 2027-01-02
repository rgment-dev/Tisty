//! This computer as the mirrors find it: what each plugin may take, where it may leave it and why not. Whoever tells of
//! them, asks the person or writes gets the same answer from here.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use tisty_core::Paths;
use tisty_core::State;
use tisty_core::api::syncing::mirror::{
    self, Book, Given, KeysSaid, Laid, Place, Ways, Why, unsigned,
};
use tisty_core::event::{DeviceId, Whose};
use tisty_core::model::{FolderId, Kept};
use tisty_plugin::calls::files::{PlaceKind, PlaceState, PlaceUse};
use tisty_plugin::closed::{self, Shut};
use tisty_plugin::placed::{Placed, ends_in};
use tisty_plugin::record::Installed;

use crate::plugins::kept::mirrors::asked;
use crate::plugins::kept::mirrors::earlier::HooksBefore;
use crate::plugins::kept::mirrors::found::Found;
use crate::plugins::kept::mirrors::keys::KeysHere;
use crate::plugins::kept::mirrors::{Judging, Mirrored};
use crate::plugins::kept::placed::standing::{self, Here as Computer};
use crate::plugins::kept::synced::whose;
use crate::wiring::{self, places::Os};

const OBEYED: &str = "mirror.obeyed";
pub const RUNNABLE: &str = "mirror.runnable";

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
    /// The one a call is of, judged by its pass.
    mine: Option<(Whose, &'a dyn Mirrored)>,
    others: Vec<(Whose, Box<dyn Mirrored + 'a>)>,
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
pub fn names(state: &State, plugin: &dyn Mirrored, place: &str) -> bool {
    named(state).contains(&(plugin.whose(), place.to_owned()))
}

impl<'a> Ground<'a> {
    /// `records` are the plugins the person wants on. What any other one set waits.
    pub fn of(
        on: &'a Computer<'a>,
        paths: &'a Paths,
        (judging, records): (Judging, &'a [Installed]),
        named: BTreeSet<(Whose, String)>,
    ) -> Self {
        Self::looked(on, paths, None, (judging, records), named)
    }

    /// The same for a call, whose plugin goes by its pass and is not among the others.
    pub fn asked_by(
        on: &'a Computer<'a>,
        paths: &'a Paths,
        (plugin, others): (&'a dyn Mirrored, &'a [Installed]),
        named: BTreeSet<(Whose, String)>,
    ) -> Self {
        Self::looked(on, paths, Some(plugin), (plugin.judging(), others), named)
    }

    fn looked(
        on: &'a Computer<'a>,
        paths: &'a Paths,
        mine: Option<&'a dyn Mirrored>,
        (judging, others): (Judging, &'a [Installed]),
        named: BTreeSet<(Whose, String)>,
    ) -> Self {
        let mine = mine.map(|one| (one.whose(), one));
        let others: Vec<_> = (others.iter())
            .map(|one| (whose(one), judging(one)))
            .collect();
        let on_here = || {
            let others = others.iter().map(|(by, one)| (by, &**one));
            mine.iter().map(|(by, one)| (by, *one)).chain(others)
        };
        let private = paths.private();
        let look = |(by, place): (Whose, String)| {
            let lent = match on_here().any(|(one, _)| *one == by) {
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
        let outlets = on_here().map(|(by, one)| (by.clone(), one.outlets()));
        let keys = KeysHere::new(paths.clone(), outlets.collect(), titles);
        Self {
            on,
            paths,
            mine,
            others,
            places,
            barred: RefCell::default(),
            keys: Rc::new(keys),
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

    /// The plugin of a mirror, or nothing when the person does not want it on.
    pub fn judged(&self, by: &Whose) -> Option<&dyn Mirrored> {
        let mine = self.mine.as_ref().filter(|(one, _)| one == by);
        let other = || self.others.iter().find(|(one, _)| one == by);
        match mine {
            Some((_, one)) => Some(*one),
            None => other().map(|(_, one)| &**one),
        }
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
                let judged = self.judged(by).ok_or(Why::Off)?;
                judged.store().owned(state, &self.paths.private(), key)
            },
            sees: &|by, folder, ways| self.sees(state, by, folder, ways),
            places: &|by, place, ways| self.place(by, place, ways),
            lets: &|by, place, at, ways| self.lets(by, place, at, ways),
            may_call: &|by, place| self.may_call(by, place),
            calls: &|by, place, one| self.line(by, place, one),
            runs: &runs,
            outside: &found,
            keys: KeysSaid(Some(self.keys.clone())),
            earlier: HooksBefore::of(self.paths, state, self.places_of_agents()),
        };
        mirror::due(&here, book)
    }

    fn places_of_agents(&self) -> BTreeMap<String, Option<String>> {
        let agents = wiring::agents::whose();
        let all = self.places.iter().filter(|((by, _), _)| *by == agents);
        all.filter_map(|((_, place), lent)| Some((place.clone(), lent.as_ref().ok()?)))
            .map(|(place, lent)| (place, lent.distro.clone()))
            .collect()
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
        self.judged(by).is_some_and(|judged| {
            asked::needs(ways).all(|one| judged.still_reaches(state, kept, one))
        })
    }

    fn sees(&self, state: &State, by: &Whose, folder: FolderId, ways: Ways) -> bool {
        self.judged(by).is_some_and(|judged| {
            asked::needs(ways).all(|one| judged.still_sees(state, folder, one))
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
        let judged = self.judged(by).ok_or(Why::Off)?;
        if !asked::needs(ways).all(|one| judged.holds(one)) {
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
        let Some((judged, lent)) = self.judged(by).zip(self.lent(by, place).ok()) else {
            return false;
        };
        let may = |permission, one| judged.holds(permission) && lent.uses.contains(&one);
        brought(lent, at) && (may("mirror.in", PlaceUse::In) || may("files.read", PlaceUse::Read))
    }

    /// Whether it may know of the files there that no mirror keeps.
    pub fn reads_all(&self, by: &Whose, place: &str) -> bool {
        let known = self.judged(by).zip(self.lent(by, place).ok());
        known.is_some_and(|(judged, lent)| {
            judged.holds("files.read") && lent.uses.contains(&PlaceUse::Read)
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
        let judged = self.judged(by).ok_or(Why::Off)?;
        match judged.holds(permission) && lent.uses.contains(&takes) {
            true => Ok(()),
            false => Err(Why::Unagreed),
        }
    }

    fn may_call(&self, by: &Whose, place: &str) -> Result<(), Why> {
        let (judged, lent) = (self.judged(by).ok_or(Why::Off)?, self.lent(by, place)?);
        match judged.holds(RUNNABLE) && lent.uses.contains(&PlaceUse::Runnable) {
            true => Ok(()),
            false => Err(Why::Unagreed),
        }
    }

    /// What calls a script here, for whatever reads the files of a place.
    pub fn line(&self, by: &Whose, place: &str, one: &mirror::Called) -> Result<Given, Why> {
        use tisty_core::api::programs::scripts;
        use tisty_core::api::syncing::mirror::{Half, Shell};

        self.may_call(by, place)?;
        let (judged, lent) = (self.judged(by).ok_or(Why::Off)?, self.lent(by, place)?);
        let key = crate::plugins::kept::mirrors::naming::key(&self.paths.plugins(), judged, one)
            .map_err(|_| Why::Unapproved)?;
        let there = wiring::hooks_place(lent.distro.as_deref()).map_err(|_| Why::Failed)?;
        if !there.open {
            return Err(Why::Failed);
        }
        match one.gives {
            Some(Half::Program) => return Ok(Given::Text(there.command)),
            Some(Half::Args) => return Ok(Given::List(scripts::args(&key))),
            None => (),
        }
        let written = match one.within {
            true => scripts::written_within(&there.command, &key),
            false => scripts::written_for_shells(&there.command, &key),
        };
        let line = match one.windows {
            _ if there.os != Os::Windows => written.sh,
            Shell::Cmd => written.cmd.ok_or(Why::Unfit)?,
            Shell::Powershell => written.powershell,
            Shell::Sh => written.sh,
        };
        Ok(Given::Text(line))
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
