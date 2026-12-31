//! The places outside Tisty a person chose for a plugin: what the sheet offers them, what they said yes to and what
//! is kept of it. A plugin learns a name for each, and never where it is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;
use tisty_core::api::syncing::agents;
use tisty_core::api::syncing::mirror::Book;
use tisty_core::event::Whose;
use tisty_platform::{Current, FolderNotices};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::files::{
    PlaceCard, PlaceKind, PlaceState, PlaceTitle, PlaceUse, PlacesAsk, Suggest,
};
use tisty_plugin::calls::noticed::HEAR;
use tisty_plugin::calls::things::Inside;
use tisty_plugin::calls::{Fault, Listed, Refused};
use tisty_plugin::placed::{Distro, Leads, Placed, Places, Suggested, Told, endings, id_of};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::PLACES;
use ulid::Ulid;

use crate::plugin_bridge::lacks;
use crate::plugin_next::live;
use crate::plugins::kept::approved::Approved;
use crate::wiring::places::Registered;
use crate::{Answer, Refusal, Session, held};

pub mod standing;

use standing::{Here, on_this_computer};

/// As `Paths::plugin_places` has it.
const KEPT: &str = "addon-places";
/// As `Paths::mirrors` has it.
const MIRRORS: &str = "mirrors";
const OF_THE_OLD_ROUND: &str = "agents";
const WSL: &str = "platform.wsl";
/// How many folders one suggestion with a wildcard may offer.
const MOST_FOUND: usize = 50;
/// How many names that start so are looked at, to find them.
const MOST_LOOKED: usize = 2_000;

fn locked<T>(one: &Mutex<T>) -> MutexGuard<'_, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the person is being asked, by plugin, and what they chose for one time alone, by plugin and window.
#[derive(Default)]
pub struct Placing {
    sheets: Mutex<BTreeMap<String, Sheet>>,
    once: Mutex<BTreeMap<(String, String), Places>>,
}

impl Placing {
    pub fn closed(&self, window: &str) {
        let mut all = locked(&self.once);
        all.retain(|(_, at), _| at != window);
        locked(&self.sheets).retain(|_, one| one.window != window);
    }

    // What it asked goes too: a yes on its way would be kept for the next page of the plugin.
    fn page_closed(&self, plugin: &str, window: &str) {
        let mut all = locked(&self.once);
        all.remove(&(plugin.to_owned(), window.to_owned()));
        locked(&self.sheets).retain(|id, one| id != plugin || one.window != window);
    }

    fn keep_once(
        &self,
        plugin: &str,
        asked: &Sheet,
        chosen: Vec<Placed>,
    ) -> Result<Vec<Placed>, Refused> {
        let mut all = locked(&self.once);
        let stands = locked(&self.sheets)
            .get(plugin)
            .is_some_and(|one| one.ticket == asked.ticket);
        if !stands {
            return Err(Refused::Cancelled);
        }
        let mine = all
            .entry((plugin.to_owned(), asked.window.clone()))
            .or_default();
        kept(mine, chosen)
    }

    fn for_once(&self, plugin: &str, window: &str) -> Places {
        locked(&self.once)
            .get(&(plugin.to_owned(), window.to_owned()))
            .cloned()
            .unwrap_or_default()
    }
}

/// One question to the person: what it is for, and each place it offers under a ticket only Tisty's window holds.
#[derive(Debug, Clone)]
struct Sheet {
    ticket: String,
    print: String,
    window: String,
    kind: PlaceKind,
    uses: Vec<PlaceUse>,
    once: bool,
    endings: Vec<String>,
    /// The place it asks anew about.
    again: Option<Placed>,
    offers: BTreeMap<String, Placed>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Offer {
    ticket: String,
    title: String,
    at: String,
    /// Where it leads, when it is a link.
    leads: Option<String>,
    /// Whether it is there now. One that is not counts once it is.
    there: bool,
    distro: Option<String>,
}

/// A place and where it is: a plugin may have said what it is called, so the person never reads the one without the other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Named {
    title: String,
    at: String,
}

impl Named {
    fn of(one: &Placed) -> Self {
        Self {
            title: one.title.clone(),
            at: standing::shown(&one.at),
        }
    }
}

/// What the window draws. The plugin is told `had` alone.
#[derive(Debug, Clone, Serialize)]
pub struct Shown {
    sheet: String,
    kind: PlaceKind,
    uses: Vec<PlaceUse>,
    /// Of the files that come from a folder, when it is not of all.
    endings: Vec<String>,
    once: bool,
    again: Option<Named>,
    offers: Vec<Offer>,
    /// The distributions that are not running, so nobody looked in them.
    stopped: BTreeSet<String>,
    /// Whether the folders above keep their name while it listens to these.
    held: bool,
    /// All it asks for was given before, so there is nothing to ask. Told without a look at anything else: whether
    /// the person is asked must say nothing of what is on their disk.
    whole: bool,
    had: Vec<PlaceCard>,
}

fn file(private: &Path, id: &str) -> PathBuf {
    private.join(KEPT).join(format!("{id}.json"))
}

static WRITING: Mutex<()> = Mutex::new(());
static TURNS: AtomicU64 = AtomicU64::new(0);

/// Goes up each time what the person gives or takes back changes, so whoever listens to a folder lets go at once.
pub fn turns() -> u64 {
    TURNS.load(Ordering::Acquire)
}

// One that is there and cannot be read is never taken for an empty one: what the person chose would be written over.
pub(crate) fn read(private: &Path, id: &str) -> Result<Places, Refused> {
    match std::fs::read(file(private, id)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| Refused::Failed),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(Places::default()),
        Err(_) => Err(Refused::Failed),
    }
}

/// The places a plugin was given for good. None of those for one time alone is among them.
pub fn lasting(private: &Path, id: &str) -> Result<Places, Refused> {
    read(private, id)
}

fn changed<T>(
    private: &Path,
    id: &str,
    change: impl FnOnce(&mut Places) -> Result<T, Refused>,
) -> Result<T, Refused> {
    let _one = locked(&WRITING);
    let mut all = read(private, id)?;
    let told = change(&mut all)?;
    let at = file(private, id);
    let written = || -> tisty_core::Result<()> {
        if let Some(folder) = at.parent() {
            std::fs::create_dir_all(folder)?;
        }
        tisty_core::store::write_atomic(&at, &serde_json::to_vec(&all)?)
    };
    written().map_err(|_| Refused::Failed)?;
    TURNS.fetch_add(1, Ordering::AcqRel);
    Ok(told)
}

/// A removed plugin takes with it what the person chose for it, and their yes to what it kept there: another one with its
/// id finds nothing.
pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    crate::plugin_passing::kept::forget(private, id)?;
    ungranted(private, id, None)?;
    let _one = locked(&WRITING);
    TURNS.fetch_add(1, Ordering::AcqRel);
    match std::fs::remove_file(file(private, id)) {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

/// Takes back the yes to the mirrors of a plugin, or to one place of theirs. By its id alone, whoever vouches for it.
fn ungranted(private: &Path, id: &str, place: Option<&str>) -> std::io::Result<()> {
    // With no name for this computer no yes was ever kept on it.
    let Some(here) = tisty_core::machine::here() else {
        return Ok(());
    };
    let of = |loose| Whose {
        plugin: id.to_owned(),
        loose,
    };
    Book::take_back(&private.join(MIRRORS), &here, |book| {
        for whose in [of(false), of(true)] {
            match place {
                Some(place) => book.ungrant_place(&whose, place),
                None => book.ungrant_all(&whose),
            }
        }
    })
    .and_then(|()| match id == OF_THE_OLD_ROUND {
        // Theirs may be in the old book alone, from before there were mirrors.
        true => agents::spent(&private.join(MIRRORS), &here, &of(false), place),
        false => Ok(()),
    })
    .map_err(|why| std::io::Error::other(format!("{why:?}")))
}

fn permission(one: PlaceUse, kind: PlaceKind, once: bool) -> &'static [&'static str] {
    match one {
        PlaceUse::Read if once && kind == PlaceKind::Files => &["files.pick", "files.read"],
        PlaceUse::Read => &["files.read"],
        PlaceUse::In => &["mirror.in"],
        PlaceUse::Out => &["mirror.out"],
        PlaceUse::Obeyed => &["mirror.obeyed"],
        PlaceUse::Runnable => &["mirror.runnable"],
    }
}

/// Everything it means to do there has to be the plugin's to do already: the sheet gives a place, never a permission.
fn may(record: &Installed, uses: &[PlaceUse], kind: PlaceKind, once: bool) -> Result<(), Refused> {
    for one in uses {
        let any = permission(*one, kind, once);
        if !any.iter().any(|id| holds(record, id)) {
            return Err(Refused::Lacks(lacks::missing(record, any[0])));
        }
    }
    Ok(())
}

fn card(here: &Here<'_>, one: &Placed, once: bool) -> PlaceCard {
    PlaceCard {
        place: one.id.clone(),
        title: one.title.clone(),
        kind: one.kind,
        uses: one.uses.clone(),
        once,
        state: here.stands(one).state,
        suggested: one.suggested.as_ref().map(|told| told.name.clone()),
        distro: one.distro.as_ref().map(|distro| distro.name.clone()),
    }
}

/// What the home folder and a whole drive are called.
type Called<'a> = (&'a str, &'a str);

// The home folder is called after its owner, which no plugin is to learn.
fn title_of(at: &Path, home: &Path, (called, whole): Called<'_>) -> String {
    let own = at == home || at.canonicalize().ok() == home.canonicalize().ok();
    match at.file_name() {
        Some(name) if !own => name.to_string_lossy().into_owned(),
        // The root of a share may say whose it is.
        None if !own => whole.to_owned(),
        _ => called.to_owned(),
    }
}

/// What a plugin calls a place it suggests, where it is, and what the person is to see it called.
type Suggesting<'a> = (&'a str, &'a str, Option<&'a str>);

struct Look<'a> {
    here: &'a Here<'a>,
    called: Called<'a>,
    kind: PlaceKind,
    uses: &'a [PlaceUse],
    /// Those the person is told that come from a folder.
    endings: &'a [String],
}

impl Look<'_> {
    fn placed(&self, id: String, at: PathBuf, home: &Path) -> Option<Placed> {
        let real = self.here.reaches(&at, self.kind)?;
        // A drive of the network may be one of its folders, and only where it leads says so.
        let into = self.here.into(&real).ok()?;
        Some(Placed {
            id,
            title: title_of(&at, home, self.called),
            kind: self.kind,
            uses: self.uses.to_vec(),
            distro: into.map(|(one, _)| tied_to(one)),
            real,
            at,
            suggested: None,
            endings: self.endings.to_vec(),
        })
    }

    fn fits(&self, at: &Path) -> bool {
        match std::fs::metadata(at) {
            Ok(told) => match self.kind {
                PlaceKind::Folder => told.is_dir(),
                PlaceKind::Files => told.is_file(),
            },
            Err(_) => true,
        }
    }

    /// What one suggestion is here, or in a distribution. What no yes could open is left out, and nobody is told.
    fn suggested(
        &self,
        (name, said, title): Suggesting<'_>,
        inside: Option<&Registered>,
        stopped: &mut BTreeSet<String>,
    ) -> Vec<Placed> {
        let unsaid = |_: &str| None;
        let found = Suggested::read(said).and_then(|one| match inside {
            Some(distro) => {
                let home = self.here.home_in(distro)?;
                Some((one.leads(&home, &unsaid)?, home))
            }
            None => Some((
                one.leads(&self.here.home, self.here.env)?,
                self.here.home.clone(),
            )),
        });
        let Some((leads, home)) = found else {
            return Vec::new();
        };
        let (Leads::To(at) | Leads::Among(at, _)) = &leads;
        // It may lead into a distribution of its own, by its variable or by a link.
        let into = match (inside, self.here.into(at)) {
            (Some(one), _) => Some(one),
            (None, Ok(None)) => None,
            (None, Ok(Some((one, true)))) => Some(one),
            (None, Ok(Some((one, false)))) => {
                stopped.insert(one.name.clone());
                return Vec::new();
            }
            (None, Err(())) => return Vec::new(),
        };
        let all = match leads {
            Leads::To(at) => vec![(None, at)],
            Leads::Among(folder, starts) => among(&folder, &starts),
        };
        let distro = into.map(tied_to);
        all.into_iter()
            // Each one a wildcard finds may be a link of its own.
            .filter(|(_, at)| match self.here.into(at) {
                Ok(Some((led, _))) => into.is_some_and(|one| one.id == led.id),
                Ok(None) => into.is_none() || inside.is_some(),
                Err(()) => false,
            })
            .filter(|(_, at)| self.fits(at))
            .filter_map(|(found, at)| {
                let id = id_of(name, inside.map(|one| one.name.as_str()), found.as_deref());
                let new = self.placed(id, at, &home)?;
                // Those a wildcard finds are told apart by the names of their folders alone.
                let title = title.filter(|_| found.is_none());
                Some(Placed {
                    title: title.map_or_else(|| new.title.clone(), str::to_owned),
                    suggested: Some(Told {
                        name: name.to_owned(),
                        at: said.to_owned(),
                        inside: inside.is_some(),
                    }),
                    ..new
                })
                .map(|one| Placed {
                    distro: distro.clone().or_else(|| one.distro.clone()),
                    ..one
                })
            })
            .take(MOST_FOUND)
            .collect()
    }
}

fn among(folder: &Path, starts: &str) -> Vec<(Option<String>, PathBuf)> {
    let Ok(all) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = all
        .flatten()
        .filter_map(|one| one.file_name().into_string().ok())
        .filter(|name| name.starts_with(starts) && name.len() > starts.len())
        .take(MOST_LOOKED)
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| (Some(name.clone()), folder.join(name)))
        .collect()
}

fn offered(one: &Placed) -> (String, Offer) {
    let ticket = Ulid::generate().to_string();
    let plain = |at: &Path| standing::shown(at);
    let leads = (!standing::same(&one.real, &one.at)).then(|| plain(&one.real));
    let offer = Offer {
        ticket: ticket.clone(),
        title: one.title.clone(),
        at: plain(&one.at),
        leads: leads.filter(|real| *real != plain(&one.at)),
        there: one.at.exists(),
        distro: one.distro.as_ref().map(|distro| distro.name.clone()),
    };
    (ticket, offer)
}

/// What the plugin has already goes back as it is; the rest is for the person to look at.
fn sheet(
    here: &Here<'_>,
    record: &Installed,
    window: &str,
    asked: PlacesAsk,
    (kept, called): (&Places, Called<'_>),
) -> Result<(Sheet, Shown), Refused> {
    let once = asked.once.0.unwrap_or(false);
    let mut uses: Vec<PlaceUse> = Vec::new();
    for one in asked.uses {
        if !uses.contains(&one) {
            uses.push(one);
        }
    }
    if uses.is_empty() {
        return Err(Refused::Invalid);
    }
    may(record, &uses, asked.kind, once)?;
    let said = asked.endings.0.into_iter().flatten().collect::<Vec<_>>();
    let said = said.iter().map(|one| one.as_str());
    // Elsewhere they only filter what the picker shows, which on Linux tells capitals apart.
    let (endings, told) = match brings(asked.kind, &uses) {
        true => {
            let told = endings(said).ok_or(Refused::Invalid)?;
            (told.clone(), told)
        }
        false => {
            let bare = said.map(|one| one.trim_start_matches('.').to_owned());
            (bare.collect(), Vec::new())
        }
    };
    let distros = asked.distros.0.unwrap_or(false);
    if distros && !holds(record, WSL) {
        return Err(Refused::Lacks(lacks::missing(record, WSL)));
    }
    let again = match &asked.place.0 {
        Some(id) => {
            let one = kept.get(id.as_str()).ok_or(Refused::Missing)?;
            if one.kind != asked.kind || asked.suggest.0.is_some() {
                return Err(Refused::Invalid);
            }
            Some(one.clone())
        }
        None => None,
    };
    let look = Look {
        here,
        called,
        kind: asked.kind,
        uses: &uses,
        endings: &told,
    };
    let suggested: Vec<Suggest> = asked.suggest.0.into_iter().flatten().collect();
    let names: BTreeSet<&str> = suggested.iter().map(|one| one.place.as_str()).collect();
    if names.len() < suggested.len() {
        return Err(Refused::Invalid);
    }
    let enough = |old: &Placed| {
        old.kind == asked.kind
            && uses.iter().all(|one| old.uses.contains(one))
            && (!brings(asked.kind, &uses) || old.brings(&told))
    };
    let given = |one: &Suggest| {
        kept.get(one.place.as_str())
            .filter(|old| {
                enough(old)
                    && old
                        .suggested
                        .as_ref()
                        .is_none_or(|told| told.at == one.at.as_str())
            })
            .filter(|old| still_there(here, old))
    };
    let all: Option<Vec<&Placed>> = match &again {
        Some(old) => {
            (enough(old) && here.stands(old).state == PlaceState::Ready).then(|| vec![old])
        }
        None if suggested.is_empty() || distros => None,
        None => suggested.iter().map(given).collect(),
    };
    let whole = all.is_some();
    let mut had: Vec<PlaceCard> = all
        .iter()
        .flatten()
        .map(|one| card(here, one, once))
        .collect();
    let (mut found, mut stopped) = (Vec::new(), BTreeSet::new());
    let within: Vec<Option<&Registered>> = match distros {
        true => std::iter::once(None)
            .chain(
                here.distros()
                    .iter()
                    .filter(|(_, runs)| *runs)
                    .map(|(one, _)| Some(one)),
            )
            .collect(),
        false => vec![None],
    };
    if distros {
        stopped.extend(
            here.distros()
                .iter()
                .filter(|(_, runs)| !runs)
                .map(|(one, _)| one.name.clone()),
        );
    }
    for one in suggested.iter().filter(|_| !whole) {
        for inside in &within {
            let title = one.title.0.as_ref().map(PlaceTitle::as_str);
            let suggesting = (one.place.as_str(), one.at.as_str(), title);
            for new in look.suggested(suggesting, *inside, &mut stopped) {
                match kept.get(&new.id) {
                    Some(old) if gives(here, old, &new) => had.push(card(here, old, once)),
                    _ => found.push(new),
                }
            }
        }
    }
    // The one it asks about, when it is only to do more there.
    if let Some(old) = again.as_ref().filter(|_| !whole)
        && here.stands(old).state == PlaceState::Ready
    {
        found.push(Placed {
            uses: uses.clone(),
            endings: told.clone(),
            ..old.clone()
        });
    }
    let ticket = Ulid::generate().to_string();
    let (mut offers, mut shown) = (BTreeMap::new(), Vec::new());
    for one in found {
        let (key, offer) = offered(&one);
        shown.push(offer);
        offers.insert(key, one);
    }
    let heard = !once && asked.kind == PlaceKind::Folder && uses.contains(&PlaceUse::Read);
    let held = heard && Current::HOLDS_THOSE_ABOVE && holds(record, HEAR);
    let shown = Shown {
        sheet: ticket.clone(),
        kind: asked.kind,
        uses: uses.clone(),
        endings: told,
        once,
        again: again.as_ref().map(Named::of),
        offers: shown,
        stopped,
        held,
        whole,
        had,
    };
    let sheet = Sheet {
        ticket,
        print: record.print.clone(),
        window: window.to_owned(),
        kind: asked.kind,
        uses,
        once,
        endings,
        again,
        offers,
    };
    Ok((sheet, shown))
}

/// Whether what was given before is all that is asked now, in the same folder.
fn gives(here: &Here<'_>, old: &Placed, new: &Placed) -> bool {
    // One the person looked for by hand under that name stands for the suggestion.
    let same = old.real == new.real && old.distro == new.distro;
    (same || old.suggested.is_none())
        && old.kind == new.kind
        && new.uses.iter().all(|one| old.uses.contains(one))
        && (!brings(new.kind, &new.uses) || old.brings(&new.endings))
        && still_there(here, old)
}

/// Whether it is a folder that files come from, the only place where their endings count.
fn brings(kind: PlaceKind, uses: &[PlaceUse]) -> bool {
    kind == PlaceKind::Folder && uses.contains(&PlaceUse::In)
}

/// Whether it is the one the person said yes to, though it may not be reached now.
fn still_there(here: &Here<'_>, old: &Placed) -> bool {
    let state = here.stands(old).state;
    !matches!(state, PlaceState::Moved | PlaceState::Unset)
}

fn session_of(app: &tauri::AppHandle) -> (PathBuf, Called<'static>) {
    let session = app.state::<Mutex<Session>>();
    let session = held(&session);
    let lang = crate::native::lang(session.locale.as_deref());
    let said = |key| tisty_core::i18n::t(lang, key);
    (
        session.paths.private(),
        (said("core.homeFolder"), said("core.wholeDrive")),
    )
}

fn all_of(
    app: &tauri::AppHandle,
    private: &Path,
    id: &str,
    window: &str,
) -> Result<(Places, Places), Refused> {
    let once = app.state::<Placing>().for_once(id, window);
    Ok((read(private, id)?, once))
}

/// Whether the plugin keeps that place, and has it for more than this once.
pub fn stays(app: &tauri::AppHandle, id: &str, place: &str) -> bool {
    let (private, _) = session_of(app);
    read(&private, id).is_ok_and(|all| all.get(place).is_some())
}

/// What places.ask looks up before the person is shown anything. The window asks them, and says what they chose.
pub fn ask(
    app: &tauri::AppHandle,
    window: &str,
    record: &Installed,
    asked: PlacesAsk,
) -> Result<Shown, Fault> {
    let (private, called) = session_of(app);
    let (kept, for_once) = all_of(app, &private, &record.id, window)?;
    let once = asked.once.0.unwrap_or(false);
    let before = if once { &for_once } else { &kept };
    let (sheet, shown) =
        on_this_computer(|here| sheet(here, record, window, asked, (before, called)))
            .ok_or(Refused::Failed)??;
    locked(&app.state::<Placing>().sheets).insert(record.id.clone(), sheet);
    Ok(shown)
}

pub fn list(
    app: &tauri::AppHandle,
    window: &str,
    record: &Installed,
) -> Result<Listed<PlaceCard>, Fault> {
    let (private, _) = session_of(app);
    let (kept, for_once) = all_of(app, &private, &record.id, window)?;
    let all = on_this_computer(|here| {
        let lasting = kept.iter().map(|one| card(here, one, false));
        lasting
            .chain(for_once.iter().map(|one| card(here, one, true)))
            .collect()
    });
    Ok(Listed::whole(all.ok_or(Refused::Failed)?))
}

/// The place of that name the person chose for good, when it may do all of that in it.
pub fn chosen_for(
    private: &Path,
    record: &Installed,
    uses: &[PlaceUse],
    place: &str,
) -> Result<Placed, Refused> {
    let one = read(private, &record.id)?
        .get(place)
        .cloned()
        .ok_or(Refused::Missing)?;
    may(record, uses, one.kind, false)?;
    match uses.iter().all(|all| one.uses.contains(all)) {
        true => Ok(one),
        false => Err(Refused::Unapproved),
    }
}

/// The place of that name the person let the plugin read, for good or for this time.
pub fn to_read(
    app: &tauri::AppHandle,
    window: &str,
    record: &Installed,
    place: &str,
) -> Result<Placed, Refused> {
    let (private, _) = session_of(app);
    let (kept, for_once) = all_of(app, &private, &record.id, window)?;
    readable(record, &kept, &for_once, place)
}

/// The places the person chose for this time on that window.
pub fn for_once(app: &tauri::AppHandle, window: &str, id: &str) -> Places {
    app.state::<Placing>().for_once(id, window)
}

/// The same as `to_read`, for whoever has the ones chosen for this time.
pub fn to_read_among(
    private: &Path,
    record: &Installed,
    for_once: &Places,
    place: &str,
) -> Result<Placed, Refused> {
    readable(record, &read(private, &record.id)?, for_once, place)
}

fn readable(
    record: &Installed,
    kept: &Places,
    for_once: &Places,
    place: &str,
) -> Result<Placed, Refused> {
    let mut why = Refused::Missing;
    for (all, once) in [(kept, false), (for_once, true)] {
        let Some(one) = all.get(place) else {
            continue;
        };
        if !one.uses.contains(&PlaceUse::Read) {
            why = Refused::Unapproved;
            continue;
        }
        match may(record, &[PlaceUse::Read], one.kind, once) {
            Ok(()) => return Ok(one.clone()),
            Err(lacks) => why = lacks,
        }
    }
    Err(why)
}

fn asked_now(
    placing: &Placing,
    approved: &Approved,
    (id, ticket, window): (&str, &str, &str),
) -> Answer<(Installed, Sheet)> {
    let record = approved.record(id).ok_or_else(|| Refusal::of("stopped"))?;
    let sheet = locked(&placing.sheets)
        .get(id)
        .filter(|one| one.ticket == ticket && one.window == window && one.print == record.print)
        .cloned()
        .ok_or_else(|| Refusal::of("stopped"))?;
    may(&record, &sheet.uses, sheet.kind, sheet.once).map_err(|_| Refusal::of("stopped"))?;
    Ok((record, sheet))
}

/// The system's own picker. What the person chooses there joins what the sheet offers, and is given nothing yet.
#[tauri::command(async)]
pub fn plugin_placed_pick(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    placing: tauri::State<'_, Placing>,
    id: String,
    sheet: String,
) -> Answer<Vec<Offer>> {
    let (_, asked) = asked_now(&placing, &approved, (&id, &sheet, window.label()))?;
    let dialog = window.dialog().file().set_parent(&window);
    let chosen = match asked.kind {
        PlaceKind::Folder => dialog.blocking_pick_folder().map(|one| vec![one]),
        PlaceKind::Files => {
            let endings: Vec<&str> = asked.endings.iter().map(String::as_str).collect();
            let dialog = match endings.is_empty() {
                true => dialog,
                false => dialog.add_filter(endings.join(", "), &endings),
            };
            match asked.again.is_some() {
                true => dialog.blocking_pick_file().map(|one| vec![one]),
                false => dialog.blocking_pick_files(),
            }
        }
    };
    let chosen: Vec<PathBuf> = chosen
        .into_iter()
        .flatten()
        .filter_map(|one| one.into_path().ok())
        .collect();
    if chosen.is_empty() {
        return Ok(Vec::new());
    }
    let (_, called) = session_of(&app);
    let found = on_this_computer(|here| picked(here, &asked, chosen, called))
        .flatten()
        .ok_or_else(|| Refusal::of("placeShut"))?;
    let mut sheets = locked(&placing.sheets);
    let now = sheets
        .get_mut(&id)
        .filter(|one| one.ticket == sheet)
        .ok_or_else(|| Refusal::of("stopped"))?;
    Ok(found
        .into_iter()
        .map(|one| {
            let (ticket, offer) = offered(&one);
            now.offers.insert(ticket, one);
            offer
        })
        .collect())
}

fn picked(
    here: &Here<'_>,
    sheet: &Sheet,
    chosen: Vec<PathBuf>,
    called: Called<'_>,
) -> Option<Vec<Placed>> {
    let endings = match brings(sheet.kind, &sheet.uses) {
        true => sheet.endings.as_slice(),
        false => &[],
    };
    let look = Look {
        here,
        called,
        kind: sheet.kind,
        uses: &sheet.uses,
        endings,
    };
    chosen
        .into_iter()
        .map(|at| {
            let id = match &sheet.again {
                Some(old) => old.id.clone(),
                None => Ulid::generate().to_string().to_lowercase(),
            };
            let inside = match here.into(&at) {
                Ok(None) => return look.placed(id, at, &here.home),
                Ok(Some((one, true))) => one,
                _ => return None,
            };
            let home = here.home_in(inside).unwrap_or_else(|| here.home.clone());
            Some(Placed {
                distro: Some(tied_to(inside)),
                ..look.placed(id, at, &home)?
            })
        })
        .collect()
}

fn tied_to(one: &Registered) -> Distro {
    Distro {
        name: one.name.clone(),
        id: one.id.clone(),
    }
}

/// The person's yes: only to what this sheet showed them.
#[tauri::command(async)]
pub fn plugin_placed_yes(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    placing: tauri::State<'_, Placing>,
    id: String,
    sheet: String,
    tickets: Vec<String>,
) -> Answer<Vec<PlaceCard>> {
    let (_, asked) = asked_now(&placing, &approved, (&id, &sheet, window.label()))?;
    let chosen = tickets
        .iter()
        .map(|one| asked.offers.get(one).cloned())
        .collect::<Option<Vec<Placed>>>()
        .filter(|all| !all.is_empty())
        .ok_or_else(|| Refusal::of("stopped"))?;
    let (private, _) = session_of(&app);
    let told = |why: Refused| {
        Refusal::of(match why {
            Refused::Full => "placesFull",
            Refused::Cancelled => "stopped",
            _ => "unwritable",
        })
    };
    // Removed or changed since it was asked, it would find this waiting for it when it came back.
    let still = || {
        let now = approved.record(&id);
        match now.is_some_and(|one| one.print == asked.print) {
            true => Ok(()),
            false => Err(Refused::Cancelled),
        }
    };
    let chosen = if asked.once {
        // Asked before the lock, which the window's thread takes: the answer may wait for the disk.
        still().and_then(|()| placing.keep_once(&id, &asked, chosen))
    } else {
        changed(&private, &id, |all| {
            still().and_then(|()| kept(all, chosen))
        })
    }
    .map_err(told)?;
    // What waited for a folder goes to it now.
    crate::plugin_mirroring::wake(&app, crate::plugin_mirroring::Wake::Look);
    if !asked.once {
        crate::plugin_next::scripts::places_changed(&app, &id)?;
    }
    locked(&placing.sheets).remove(&id);
    live::moved(&app, PLACES, Some(&id));
    on_this_computer(|here| {
        chosen
            .iter()
            .map(|one| card(here, one, asked.once))
            .collect()
    })
    .ok_or_else(|| Refusal::of("unwritable"))
}

/// A folder the person already let a plugin work in, before places had names.
pub struct Used<'a> {
    pub name: &'a str,
    /// What the plugin suggests it by.
    pub at: &'a str,
    pub real: &'a Path,
    pub uses: &'a [PlaceUse],
}

/// Keeps those as the places they would be had the person been asked, and says the names it kept. It asks nobody, so
/// it is for what Tisty itself carries over, and no call of a plugin nor of the window leads here.
#[expect(dead_code, reason = "what carries over the folders of before calls it")]
pub fn keep_used(
    app: &tauri::AppHandle,
    record: &Installed,
    used: &[Used<'_>],
) -> Result<Vec<String>, Refused> {
    let (private, called) = session_of(app);
    on_this_computer(|here| used_here(here, record, (&private, called), used))
        .ok_or(Refused::Failed)?
}

fn used_here(
    here: &Here<'_>,
    record: &Installed,
    (private, called): (&Path, Called<'_>),
    used: &[Used<'_>],
) -> Result<Vec<String>, Refused> {
    let mut new = Vec::new();
    for one in used {
        may(record, one.uses, PlaceKind::Folder, false)?;
        let look = Look {
            here,
            called,
            kind: PlaceKind::Folder,
            uses: one.uses,
            endings: &[],
        };
        let Ok(real) = one.real.canonicalize() else {
            continue;
        };
        new.extend(
            look.suggested((one.name, one.at, None), None, &mut BTreeSet::new())
                .into_iter()
                .find(|led| led.at.is_dir() && standing::same(&led.real, &real)),
        );
    }
    let had = read(private, &record.id)?;
    // What the person chose under that name since then is what stands.
    new.retain(|one| had.get(&one.id).is_none());
    if new.is_empty() {
        return Ok(Vec::new());
    }
    changed(private, &record.id, |all| {
        new.retain(|one| all.get(&one.id).is_none());
        Ok(kept(all, new)?.into_iter().map(|one| one.id).collect())
    })
}

fn kept(all: &mut Places, chosen: Vec<Placed>) -> Result<Vec<Placed>, Refused> {
    // The same folder looked for twice is one place, which may do more.
    let mut new = chosen;
    for one in new.iter_mut().filter(|one| one.suggested.is_none()) {
        let twin = all.iter().find(|old| {
            old.suggested.is_none()
                && old.real == one.real
                && old.kind == one.kind
                && old.distro == one.distro
        });
        if let Some(old) = twin
            && all.get(&one.id).is_none()
        {
            one.id = old.id.clone();
        }
    }
    if !all.fits(&new) {
        return Err(Refused::Full);
    }
    let ids: Vec<String> = new.iter().map(|one| one.id.clone()).collect();
    for one in new {
        all.keep(one);
    }
    Ok(ids.iter().filter_map(|id| all.get(id)).cloned().collect())
}

/// Where a file of a place is, for the person alone: only in one they gave the plugin to read or to bring in from, and
/// never through a link that leads out of it.
fn whereabouts(
    here: &Here<'_>,
    record: &Installed,
    (one, once): (&Placed, bool),
    file: Option<&Inside>,
) -> Option<String> {
    let sees = [PlaceUse::Read, PlaceUse::In]
        .into_iter()
        .any(|its| one.uses.contains(&its) && may(record, &[its], one.kind, once).is_ok());
    let real = here.stands(one).real.filter(|_| sees)?;
    let Some(file) = file else {
        return Some(standing::shown(&one.at));
    };
    let within = |from: &Path| {
        let steps = file.as_str().split('/');
        steps.fold(from.to_owned(), |at, step| at.join(step))
    };
    let at = within(&real);
    let stays = match here.into(&at) {
        Ok(None) => one.distro.is_none(),
        Ok(Some((led, _))) => one.distro.as_ref().is_some_and(|its| its.id == led.id),
        Err(()) => false,
    };
    if one.kind != PlaceKind::Folder || !stays {
        return None;
    }
    let led = at.canonicalize().ok()?;
    let kind = match led.is_dir() {
        true => PlaceKind::Folder,
        false => PlaceKind::Files,
    };
    (led.starts_with(&real) && !here.barred(&led, kind)).then(|| standing::shown(&within(&one.at)))
}

/// A file as the plugin itself could name it, or nothing when it stands in no place it was given to read.
fn named_in(
    here: &Here<'_>,
    record: &Installed,
    (one, once): (&Placed, bool),
    at: &Path,
) -> Option<Inside> {
    let inside = |at: &Path| -> Option<Inside> {
        let steps = at.strip_prefix(&one.at).ok()?.components();
        let steps: Vec<_> = steps
            .map(|step| step.as_os_str().to_string_lossy())
            .collect();
        serde_json::from_value(steps.join("/").into()).ok()
    };
    let file = inside(at)?;
    // One not there yet is told as the nearest folder above it that is.
    let there = at
        .ancestors()
        .find(|up| std::fs::symlink_metadata(up).is_ok())?;
    let seen = match there == one.at {
        true => whereabouts(here, record, (one, once), None),
        false => whereabouts(here, record, (one, once), Some(&inside(there)?)),
    };
    seen.map(|_| file)
}

/// Of those files, each the plugin sees, by its place and its path in it.
pub(crate) fn seen_among(
    app: &tauri::AppHandle,
    window: &str,
    record: &Installed,
    all: &[PathBuf],
) -> Vec<(String, Inside)> {
    let (private, _) = session_of(app);
    let Ok((kept, once)) = all_of(app, &private, &record.id, window) else {
        return Vec::new();
    };
    let places = || {
        let lasting = kept.iter().map(|one| (one, false));
        lasting.chain(once.iter().map(|one| (one, true)))
    };
    let seen = on_this_computer(|here| {
        let named = |at: &PathBuf| {
            places().find_map(|(one, once)| {
                Some((one.id.clone(), named_in(here, record, (one, once), at)?))
            })
        };
        all.iter().filter_map(named).collect()
    });
    seen.unwrap_or_default()
}

/// In the place that lasts, or in the one of the same name for once when that one gives none.
fn led_to(
    here: &Here<'_>,
    record: &Installed,
    (kept, once): (&Places, &Places),
    place: &str,
    file: Option<&Inside>,
) -> Option<String> {
    [(kept, false), (once, true)]
        .into_iter()
        .find_map(|(all, once)| whereabouts(here, record, (all.get(place)?, once), file))
}

fn pointed(
    (window, app): (&tauri::WebviewWindow, &tauri::AppHandle),
    approved: &Approved,
    (id, place, file): (&str, &str, Option<String>),
) -> Answer<Option<String>> {
    let record = approved.record(id).ok_or_else(|| Refusal::of("stopped"))?;
    let file: Option<Inside> = file
        .map(|one| serde_json::from_value(one.into()))
        .transpose()
        .map_err(|_| Refusal::of("invalid"))?;
    let (private, _) = session_of(app);
    let (kept, once) =
        all_of(app, &private, id, window.label()).map_err(|_| Refusal::of("failed"))?;
    on_this_computer(|here| led_to(here, &record, (&kept, &once), place, file.as_ref()))
        .ok_or_else(|| Refusal::of("failed"))
}

/// The whole path of one file of a place, which Tisty's window copies and the plugin is never told.
#[tauri::command(async)]
pub fn plugin_placed_at(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    place: String,
    file: Option<String>,
) -> Answer<Option<String>> {
    pointed((&window, &app), &approved, (&id, &place, file))
}

/// Shows it in the folder it is in, picked out and never opened. Looked for again, since it may not be there any more.
#[tauri::command(async)]
pub fn plugin_placed_show(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    place: String,
    file: Option<String>,
) -> Answer<()> {
    let at = pointed((&window, &app), &approved, (&id, &place, file))?;
    let at = at.ok_or_else(|| Refusal::of("gone"))?;
    crate::show(Path::new(&at), &at)
}

/// One place as the person sees it in Settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Seen {
    place: String,
    title: String,
    at: String,
    uses: Vec<PlaceUse>,
    endings: Vec<String>,
    state: PlaceState,
    distro: Option<String>,
}

#[tauri::command(async)]
pub fn plugin_placed(app: tauri::AppHandle, id: String) -> Answer<Vec<Seen>> {
    let (private, _) = session_of(&app);
    let all = read(&private, &id).map_err(|_| Refusal::of("unwritable"))?;
    on_this_computer(|here| {
        all.iter()
            .map(|one| Seen {
                place: one.id.clone(),
                title: one.title.clone(),
                at: standing::shown(&one.at),
                uses: one.uses.clone(),
                endings: one.endings.clone(),
                state: here.stands(one).state,
                distro: one.distro.as_ref().map(|distro| distro.name.clone()),
            })
            .collect()
    })
    .ok_or_else(|| Refusal::of("unwritable"))
}

/// The yes goes first: cut in between, nothing is written there and the place is still in sight to take away.
fn taken_away(private: &Path, id: &str, place: &str) -> Result<(), Refused> {
    ungranted(private, id, Some(place)).map_err(|_| Refused::Failed)?;
    changed(private, id, |all| {
        all.forget(place);
        Ok(())
    })
}

/// Taken back from the next call on, whether the plugin is open or not.
#[tauri::command(async)]
pub fn plugin_placed_forget(app: tauri::AppHandle, id: String, place: String) -> Answer<()> {
    let (private, _) = session_of(&app);
    taken_away(&private, &id, &place).map_err(|_| Refusal::of("unwritable"))?;
    crate::plugin_mirroring::wake(&app, crate::plugin_mirroring::Wake::Look);
    live::moved(&app, PLACES, Some(&id));
    // What was said of the passwords in it goes with it.
    let place = crate::plugin_files::source_of(&place);
    crate::plugin_passing::kept::let_go(&private, &id, &place, None)
        .map_err(|_| Refusal::of("unwritable"))?;
    crate::plugin_next::scripts::places_changed(&app, &id)
}

/// The page that asked is gone, and with it what was for one time alone.
#[tauri::command]
pub fn plugin_placed_page_gone(
    window: tauri::WebviewWindow,
    placing: tauri::State<'_, Placing>,
    id: String,
) {
    placing.page_closed(&id, window.label());
}

#[cfg(test)]
#[path = "plugin_placed_test.rs"]
mod tests;
