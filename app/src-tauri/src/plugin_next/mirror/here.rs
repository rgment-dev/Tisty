//! This computer as the mirrors find it: what each plugin may take, where it may leave it and why not. Whoever tells of
//! them, asks the person or writes gets the same answer from here.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use tisty_core::Paths;
use tisty_core::State;
use tisty_core::api::syncing::mirror::{self, Book, Laid, Owned, Place, Ways, Why, unsigned};
use tisty_core::event::{DeviceId, Whose};
use tisty_core::model::Kept;
use tisty_plugin::bridge::{holds, unlocks};
use tisty_plugin::calls::files::{PlaceKind, PlaceState, PlaceUse};
use tisty_plugin::closed::{self, Shut};
use tisty_plugin::placed::Placed;
use tisty_plugin::record::Installed;

use super::super::store;
use super::{asked, reached_when};
use crate::plugin_placed::standing::{self, Here as Computer};
use crate::plugin_synced::whose;

/// A folder the person gave a plugin, as it stands now.
struct Lent {
    root: PathBuf,
    uses: Vec<PlaceUse>,
    /// In Linux no file ends its lines as Windows does.
    plain: bool,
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
                false => Err(Why::Unagreed),
            };
            ((by, place), lent)
        };
        let places = named.into_iter().map(look).collect();
        Self {
            on,
            paths,
            plugins,
            places,
            barred: RefCell::default(),
        }
    }

    fn record(&self, by: &Whose) -> Option<&'a Installed> {
        let one = self.plugins.iter().find(|(one, _)| one == by);
        one.map(|(_, record)| *record)
    }

    /// What each mirror has to keep now, and what it cannot even look at.
    pub fn laid(&self, state: &State, computer: &DeviceId, book: &Book) -> Laid {
        let here = mirror::Here {
            state,
            root: &self.paths.docs(),
            cache: None,
            computer,
            reaches: &|by, kept, ways| self.reaches(state, by, kept, ways),
            owned: &|by, key| self.owned(state, by, key),
            places: &|by, place, ways| self.place(by, place, ways),
            lets: &|by, place, at, ways| self.lets(by, place, at, ways),
        };
        mirror::due(&here, book)
    }

    /// Asked again right before a file is written, taken away or brought, of a `Ground` made then: this one tells of the
    /// places as they were when it was made. `from` is what signs the file.
    // The round of the app is who asks it, and it is not here yet.
    #[cfg_attr(not(test), expect(dead_code))]
    pub fn stands(&self, state: &State, from: &str, at: &Path) -> Result<(), Why> {
        let (by, key, place) = unsigned(from).ok_or(Why::Unread)?;
        let mut all = state.mirrors();
        let set = all.find(|one| *one.whose == by && one.key == key);
        let union = set.and_then(|one| one.union).ok_or(Why::Unagreed)?;
        let lent = self.place(&by, place, union.ways)?;
        match at.starts_with(&lent.root) {
            true => self.lets(&by, place, at, union.ways),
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

    // Taken back, the permission says nothing of what is there, and taken for gone its file would be let go of.
    fn owned(&self, state: &State, by: &Whose, key: &str) -> Result<Option<Owned>, Why> {
        let record = self.record(by).ok_or(Why::Unagreed)?;
        store::owned(state, &self.paths.private(), record, key)
    }

    fn place(&self, by: &Whose, place: &str, ways: Ways) -> Result<Place, Why> {
        let record = self.record(by).ok_or(Why::Unagreed)?;
        if !asked::needs(ways).all(|one| holds(record, one)) {
            return Err(Why::Unagreed);
        }
        let lent = self.lent(by, place)?;
        let given = |one: PlaceUse| lent.uses.contains(&one);
        if (ways.out && !given(PlaceUse::Out)) || (ways.back && !given(PlaceUse::In)) {
            return Err(Why::Unagreed);
        }
        Ok(Place {
            root: lent.root.clone(),
            plain: lent.plain,
        })
    }

    pub fn root(&self, by: &Whose, place: &str) -> Option<PathBuf> {
        self.lent(by, place).ok().map(|lent| lent.root.clone())
    }

    pub fn may(&self, by: &Whose, place: &str, ways: Ways) -> bool {
        self.place(by, place, ways).is_ok()
    }

    fn lent(&self, by: &Whose, place: &str) -> Result<&Lent, Why> {
        let found = self.places.get(&(by.clone(), place.to_owned()));
        found.ok_or(Why::Unchosen)?.as_ref().map_err(|why| *why)
    }

    /// Whether one file may be kept there. What another program obeys or runs takes a yes of its own, and Tisty is who
    /// tells it, by the file: the plugin is never asked.
    fn lets(&self, by: &Whose, place: &str, at: &Path, ways: Ways) -> Result<(), Why> {
        if self.barred(at) {
            return Err(Why::Barred);
        }
        let Some((permission, what)) = beyond(at).filter(|_| ways.out) else {
            return Ok(());
        };
        let record = self.record(by).ok_or(Why::Unagreed)?;
        match holds(record, permission) && self.lent(by, place)?.uses.contains(&what) {
            true => Ok(()),
            false => Err(Why::Barred),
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

fn lent(on: &Computer<'_>, private: &Path, id: &str, place: &str) -> Result<Lent, Why> {
    let all = crate::plugin_placed::read(private, id).map_err(|_| Why::Failed)?;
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
        PlaceState::NotHere => Some(Why::NotHere),
        PlaceState::Barred => Some(Why::Shut),
    };
    match (why, stood.real) {
        (Some(why), _) => Err(why),
        // As it is written everywhere else, or the same file would be two for the book.
        (None, Some(real)) => Ok(Lent {
            root: PathBuf::from(standing::shown(&real)),
            uses: one.uses.clone(),
            plain: one.distro.is_some(),
        }),
        (None, None) => Err(Why::Failed),
    }
}

/// What agents read as orders, wherever it is.
const ORDERS: &[&str] = &[
    "agents.md",
    "agents.override.md",
    "agent.md",
    "claude.md",
    "claude.local.md",
    "gemini.md",
    "skill.md",
    "copilot-instructions.md",
    ".cursorrules",
    ".windsurfrules",
    ".clinerules",
];

/// The permission a file takes besides the one to write it, and the use its place has to have.
fn beyond(at: &Path) -> Option<(&'static str, PlaceUse)> {
    if closed::path(at, false) == Some(Shut::Runs) {
        return Some(("mirror.runnable", PlaceUse::Runnable));
    }
    // macOS takes `ſ` for an `s`, which lower case leaves apart.
    let name = at.file_name()?.to_string_lossy();
    let name = name.to_uppercase().to_lowercase();
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    let hidden = || {
        let mut above = at.ancestors().skip(1);
        above.any(|one| {
            let name = one.file_name().map(|name| name.to_string_lossy());
            name.is_some_and(|name| name.starts_with('.'))
        })
    };
    let markdown = matches!(ending, "md" | "markdown");
    let obeyed = ending == "mdc" || ORDERS.contains(&name.as_str()) || (markdown && hidden());
    obeyed.then_some(("mirror.obeyed", PlaceUse::Obeyed))
}

#[cfg(test)]
#[path = "here_test.rs"]
pub(crate) mod tests;
