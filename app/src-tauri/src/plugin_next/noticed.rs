//! Tells a plugin that something changed in a folder the person gave it: which place it was, and nothing else.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::Manager;
use tisty_core::witness::channel;
use tisty_platform::watching::{Watch, watch};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::files::{PlaceKind, PlaceState, PlaceUse};
use tisty_plugin::calls::noticed::{HEAR, MOST_HEARD};
use tisty_plugin::closed::{self, Shut};
use tisty_plugin::placed::{Distro, Placed};
use tisty_plugin::record::Installed;
use tisty_plugin::targets::inside;

use crate::platform::{Current, Distros};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::own_folders::OwnFolders;
use crate::plugins::kept::placed;
use crate::plugins::kept::placed::standing::{Here, on_this_computer};
use crate::to_window::{PlacesTold, ToWindow};
use crate::{Answer, Session, held};

const READ: &str = "files.read";
const TO: &str = "main";
const EVERY: Duration = Duration::from_secs(1);
/// How long a place that came, went or stopped may go unnoticed, when nobody touched what the person gave.
const LOOKS_AGAIN: Duration = Duration::from_secs(30);
/// Past what the page has for all its places, each in its turn.
const WITHIN: Duration = Duration::from_mins(10);
const LEAST_APART: Duration = Duration::from_mins(1);
const MOST_APART: Duration = Duration::from_mins(5);
/// Long enough that the places of one distribution ask once, short enough that one just stopped is not started.
const RUNS_FOR: Duration = Duration::from_secs(2);

type Place = (String, String);

struct Ear {
    place: Placed,
    own: Vec<PathBuf>,
    stirred: Arc<AtomicBool>,
    _watch: Watch,
}

impl Ear {
    fn is_for(&self, one: &Placed, own: &[PathBuf]) -> bool {
        let place = &self.place;
        let own = near(own, &one.real);
        (&place.at, &place.real, &place.distro) == (&one.at, &one.real, &one.distro)
            && self.own == own
    }
}

/// A folder that never rests would keep the page of its plugin open for good, so each word comes later than the last.
struct Pause {
    told: Instant,
    apart: Duration,
}

impl Pause {
    fn over(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.told) >= self.apart
    }

    fn after(before: Option<&Self>, now: Instant) -> Self {
        let apart = before
            .filter(|one| now.saturating_duration_since(one.told) < one.apart * 2)
            .map_or(LEAST_APART, |one| (one.apart * 2).min(MOST_APART));
        Self { told: now, apart }
    }
}

struct Waits {
    plugin: String,
    places: Vec<String>,
    since: Instant,
}

/// What the page was told and has not answered, and what no page could hear.
#[derive(Default)]
struct Kept {
    waiting: BTreeMap<String, Waits>,
    again: BTreeSet<Place>,
    /// Those the page left without an answer last time.
    silenced: BTreeSet<Place>,
}

impl Kept {
    /// The page may have heard what it did not answer, and each silence counts against it, so that is told once more
    /// and no further.
    fn ended(&mut self, ticket: &str, heard: &[String], silent: Option<&str>) {
        let Some(told) = self.waiting.remove(ticket) else {
            return;
        };
        for place in told.places {
            let (was_heard, went_silent) = (heard.contains(&place), silent == Some(&*place));
            let one = (told.plugin.clone(), place);
            if was_heard || (went_silent && self.silenced.contains(&one)) {
                self.silenced.remove(&one);
                continue;
            }
            if went_silent {
                self.silenced.insert(one.clone());
            }
            self.again.insert(one);
        }
    }

    /// What went silent goes last, so it keeps no other from being told.
    fn in_turn(&self, plugin: &str, mut places: Vec<String>) -> Vec<String> {
        places.sort_by_key(|one| self.silenced.contains(&(plugin.to_owned(), one.clone())));
        places
    }

    fn silent(&mut self, now: Instant) {
        let late = |one: &Waits| now.saturating_duration_since(one.since) > WITHIN;
        let all = self.waiting.iter().filter(|(_, one)| late(one));
        let tickets: Vec<String> = all.map(|(ticket, _)| ticket.clone()).collect();
        for ticket in tickets {
            self.ended(&ticket, &[], None);
        }
    }

    fn waits(&self, plugin: &str) -> bool {
        self.waiting.values().any(|one| one.plugin == plugin)
    }
}

#[derive(Default)]
pub struct Noticed(Mutex<Kept>);

impl Noticed {
    fn held(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn may(record: &Installed) -> bool {
    holds(record, HEAR) && holds(record, READ)
}

fn heard(one: &Placed) -> bool {
    one.kind == PlaceKind::Folder && one.uses.contains(&PlaceUse::Read)
}

/// Whether it may be told of now. That it went away is news too, and places.list says as much.
fn stands(here: &Here<'_>, one: &Placed) -> bool {
    let stood = here.stands(one);
    heard(one) && (stood.real.is_some() || stood.state == PlaceState::Missing)
}

/// Where a program keeps passwords or keys, and what Tisty writes itself, or one word would bring the next.
fn counts(own: &[PathBuf], at: &Path) -> bool {
    let keys = |is_folder| closed::path(at, is_folder) == Some(Shut::Keys);
    !keys(true) && !keys(false) && !own.iter().any(|one| inside(one, at))
}

/// Looking into a distribution that is stopped would start it.
fn runs(distro: &str) -> bool {
    static LAST: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if last.as_ref().is_none_or(|(at, _)| at.elapsed() >= RUNS_FOR) {
        *last = Some((Instant::now(), Current.running()));
    }
    last.as_ref()
        .is_some_and(|(_, all)| all.iter().any(|one| one == distro))
}

/// Says each time it is asked whether that folder may be looked at. None when it is in a distribution nobody knows.
pub fn awake(at: &Path) -> Option<impl Fn() -> bool + Send + 'static> {
    let led = on_this_computer(|here| {
        let led = here.into(at)?;
        Ok(led.map(|(one, _)| one.name.clone()))
    });
    let distro = led.and_then(Result::<_, ()>::ok)?;
    Some(move || distro.as_deref().is_none_or(runs))
}

/// Those of Tisty that hold the folder or are in it. The others may come and go and say nothing of it.
fn near(own: &[PathBuf], real: &Path) -> Vec<PathBuf> {
    let all = own.iter();
    all.filter(|one| inside(one, real) || inside(real, one))
        .cloned()
        .collect()
}

fn listens(one: &Placed, own: &[PathBuf]) -> Option<Ear> {
    let stirred = Arc::new(AtomicBool::new(false));
    let own = near(own, &one.real);
    let (says, theirs, real) = (stirred.clone(), own.clone(), one.real.clone());
    let distro = one.distro.clone();
    let watch = watch(
        &one.at,
        move || distro.as_ref().is_none_or(|one: &Distro| runs(&one.name)),
        move |inside| counts(&theirs, &real.join(inside)),
        move |_| says.store(true, Ordering::Release),
    );
    Some(Ear {
        place: one.clone(),
        own,
        stirred,
        _watch: watch.ok()?,
    })
}

#[derive(PartialEq, Eq)]
struct Given {
    who: Vec<String>,
    turns: u64,
}

#[derive(Default)]
struct Listening {
    ears: BTreeMap<Place, Ear>,
    pauses: BTreeMap<String, Pause>,
    looked: Option<(Instant, Given)>,
}

impl Listening {
    fn round(&mut self, app: &tauri::AppHandle) {
        let approved = app.state::<Approved>();
        let mut who: Vec<String> = approved
            .records()
            .iter()
            .filter(|one| may(one))
            .map(|one| one.id.clone())
            .collect();
        who.sort();
        self.pauses.retain(|one, _| who.contains(one));
        if who.is_empty() {
            self.ears.clear();
            self.looked = None;
            return;
        }
        let given = Given {
            who,
            turns: placed::turns(),
        };
        let private = || held(&app.state::<Mutex<Session>>()).paths.private();
        let still = self
            .looked
            .as_ref()
            .is_some_and(|(at, before)| *before == given && at.elapsed() < LOOKS_AGAIN);
        if !still {
            self.settle(&private(), &given.who);
            self.looked = Some((Instant::now(), given));
        }
        self.missed(app, Instant::now());
        for plugin in self.due(app, Instant::now()) {
            // Judged again right before it is told: what was taken back since is told to nobody.
            let places = self.judged(&private(), &plugin, approved.record(&plugin).as_ref());
            if !places.is_empty() {
                self.tells(app, plugin, places);
            }
        }
    }

    fn settle(&mut self, private: &Path, who: &[String]) {
        let wanted = on_this_computer(|here| {
            let mut wanted = BTreeMap::new();
            for plugin in who {
                let Ok(places) = placed::read(private, plugin) else {
                    continue;
                };
                for one in places.iter().filter(|one| heard(one)).take(MOST_HEARD) {
                    if stands(here, one) {
                        wanted.insert((plugin.clone(), one.id.clone()), one.clone());
                    }
                }
            }
            wanted
        })
        .unwrap_or_default();
        self.listens_to(wanted, &OwnFolders::default().all());
    }

    fn listens_to(&mut self, wanted: BTreeMap<Place, Placed>, own: &[PathBuf]) {
        self.ears.retain(|key, _| wanted.contains_key(key));
        for (key, one) in wanted {
            let before = self.ears.get(&key);
            if before.is_some_and(|ear| ear.is_for(&one, own)) {
                continue;
            }
            // What changed between the two, that the folder went away too, would be heard by neither.
            let anew = before.is_some();
            match listens(&one, own) {
                Some(ear) => {
                    ear.stirred.fetch_or(anew, Ordering::AcqRel);
                    self.ears.insert(key, ear);
                }
                None => drop(self.ears.remove(&key)),
            }
        }
    }

    fn missed(&self, app: &tauri::AppHandle, now: Instant) {
        let noticed = app.state::<Noticed>();
        let mut kept = noticed.held();
        kept.silent(now);
        for place in std::mem::take(&mut kept.again) {
            if let Some(ear) = self.ears.get(&place) {
                ear.stirred.store(true, Ordering::Release);
            }
        }
    }

    fn due(&self, app: &tauri::AppHandle, now: Instant) -> BTreeSet<String> {
        let noticed = app.state::<Noticed>();
        let kept = noticed.held();
        self.ears
            .iter()
            .filter(|(_, ear)| ear.stirred.load(Ordering::Acquire))
            .map(|((plugin, _), _)| plugin)
            .filter(|plugin| !kept.waits(plugin))
            .filter(|plugin| self.pauses.get(*plugin).is_none_or(|one| one.over(now)))
            .cloned()
            .collect()
    }

    /// One that cannot be told of now is let go of: listened to anew, it is told of once.
    fn judged(&mut self, private: &Path, plugin: &str, record: Option<&Installed>) -> Vec<String> {
        let mine = self.ears.iter().filter(|((whose, _), _)| whose == plugin);
        let stirred: Vec<String> = mine
            .filter(|(_, ear)| ear.stirred.swap(false, Ordering::AcqRel))
            .map(|((_, place), _)| place.clone())
            .collect();
        let told = told_of(private, plugin, record, &stirred);
        for place in stirred {
            if !told.contains(&place) {
                self.ears.remove(&(plugin.to_owned(), place));
            }
        }
        told
    }

    fn tells(&mut self, app: &tauri::AppHandle, plugin: String, places: Vec<String>) {
        let ticket = ulid::Ulid::generate().to_string();
        let now = Instant::now();
        let noticed = app.state::<Noticed>();
        let places = noticed.held().in_turn(&plugin, places);
        let waits = Waits {
            plugin: plugin.clone(),
            places: places.clone(),
            since: now,
        };
        noticed.held().waiting.insert(ticket.clone(), waits);
        let pause = Pause::after(self.pauses.get(&plugin), now);
        self.pauses.insert(plugin.clone(), pause);
        let told = PlacesTold {
            ticket: ticket.clone(),
            plugin,
            places,
        };
        if ToWindow::PluginPlaces(told).to(app, TO).is_err() {
            noticed.held().ended(&ticket, &[], None);
        }
    }
}

fn told_of(
    private: &Path,
    plugin: &str,
    record: Option<&Installed>,
    stirred: &[String],
) -> Vec<String> {
    if !record.is_some_and(may) {
        return Vec::new();
    }
    let Ok(places) = placed::read(private, plugin) else {
        return Vec::new();
    };
    on_this_computer(|here| {
        let stand = |id: &&String| places.get(id).is_some_and(|one| stands(here, one));
        stirred.iter().filter(stand).cloned().collect()
    })
    .unwrap_or_default()
}

/// On a thread of its own: a share that stopped answering may hold it for long.
pub fn listen(app: tauri::AppHandle) {
    app.manage(Noticed::default());
    let run = move || {
        let mut listening = Listening::default();
        loop {
            std::thread::sleep(EVERY);
            if app.get_webview_window(TO).is_none() {
                continue;
            }
            crate::surviving::survived(
                || listening.round(&app),
                channel::HERALD,
                "the folders of the plugins could not be listened to",
                &[],
            );
        }
    };
    let _ = std::thread::Builder::new()
        .name("plugin-folders".into())
        .spawn(run);
}

#[tauri::command(async)]
pub fn plugin_places_heard(
    window: tauri::WebviewWindow,
    noticed: tauri::State<'_, Noticed>,
    ticket: String,
    heard: Vec<String>,
    silent: Option<String>,
) -> Answer<()> {
    crate::plugins::kept::from_window::only(&window, TO)?;
    noticed.held().ended(&ticket, &heard, silent.as_deref());
    Ok(())
}

#[cfg(test)]
#[path = "noticed_test.rs"]
mod tests;
