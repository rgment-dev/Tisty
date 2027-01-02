//! Keeps the mirrors of every plugin going while Tisty is open, whether any page of a plugin is or not.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant};

use tauri::Manager;
use tisty_core::State;
use tisty_core::api::syncing::mirror::{Act, Stood, mended};
use tisty_core::event::{OWN, Whose};
use tisty_core::state::same_name;
use tisty_core::witness::{self, Fact, channel};
use tisty_platform::watching::{Watch, watch};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::{MIRROR, PROCESSES};

use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::mirrors::found;
use crate::plugins::kept::mirrors::waking::{Mirroring, Wake, noted};
use crate::plugins::kept::placed::led::called;
use crate::plugins::kept::placed::standing::on_this_computer;
use crate::plugins::kept::watches;
use crate::plugins::running::noticed::awake;
use crate::session::Reads;
use crate::surviving::survived;
use crate::wiring::agents::{Homes, whose};
use crate::{Session, held};

pub(crate) mod answering;
mod bringing;
mod crossing;
pub(crate) mod forming;
pub(crate) mod in_settings;
pub(crate) mod leeway;
pub(crate) mod placed_still;
pub(crate) mod shape;
pub(crate) mod staying;
mod stopped;
mod telling;
mod turn;

use crate::to_window::{ToWindow, wrote_beyond, wrote_in};
use crossing::{Crossed, Crossing};
use forming::Forms;
use telling::{Alone, Telling};
use turn::{Ground, Ran, Stuck, Told, Waits};

/// Why folders that a plugin keeps up to date are not, for Settings to say it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase", tag = "why", content = "plugins")]
pub enum Stands {
    Unread,
    Newer,
    /// Only those of these plugins.
    Unready(BTreeSet<String>),
    /// The person does not let these write.
    Denied(BTreeSet<String>),
    /// What the person had let these do cannot be read any more, and is asked again.
    Anew(BTreeSet<String>),
}

impl From<Stuck> for Stands {
    fn from(why: Stuck) -> Self {
        match why {
            Stuck::Unread => Self::Unread,
            Stuck::Newer => Self::Newer,
        }
    }
}

impl Stands {
    fn word(&self) -> &'static str {
        match self {
            Self::Unread => "unread",
            Self::Newer => "newer",
            Self::Unready(_) => "unready",
            Self::Denied(_) => "denied",
            Self::Anew(_) => "anew",
        }
    }
}

fn lock<T>(one: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Why they stand still now, for who opens Settings.
#[derive(Default)]
struct Still(Mutex<Option<Stands>>);

fn stands(app: &tauri::AppHandle, now: Option<Stands>) {
    let Some(one) = app.try_state::<Still>() else {
        return;
    };
    let was = {
        let mut held = lock(&one.0);
        std::mem::replace(&mut *held, now.clone())
    };
    if was != now {
        if let Some(why) = now {
            let why = [("why", Fact::Word(why.word()))];
            witness::warn(channel::CLOUD, "mirrors stand still on this computer", &why);
        }
        let _ = ToWindow::PluginMirrors.everywhere(app);
    }
}

#[tauri::command(async)]
pub fn plugin_mirrors_stuck(app: tauri::AppHandle) -> Option<Stands> {
    let one = app.try_state::<Still>()?;
    let now = lock(&one.0);
    now.clone()
}

#[derive(Debug, Clone, Copy)]
struct Pace {
    /// How long it must be still before a round, as a person goes on typing.
    calm: Duration,
    /// How long it may go on changing without one.
    longest: Duration,
    /// Until another look when somebody else was at it.
    busy: Duration,
    /// Between two looks though nobody said a word, in case one was missed.
    slowest: Duration,
}

const PACE: Pace = Pace {
    calm: Duration::from_millis(800),
    longest: Duration::from_secs(5),
    busy: Duration::from_secs(5),
    slowest: Duration::from_secs(10 * 60),
};

/// When the next round is, and whether it goes though nothing of the mirrors moved.
#[derive(Debug)]
struct Due {
    first: Option<Instant>,
    at: Instant,
    whole: bool,
    /// Somebody waits for it, so nothing that changes meanwhile puts it off.
    soon: bool,
}

impl Due {
    /// The first is when the window has said which plugins are open. Before that none is.
    fn began(now: Instant, pace: &Pace) -> Self {
        Self {
            first: None,
            at: now + pace.slowest,
            whole: false,
            soon: false,
        }
    }

    fn woken(&mut self, wake: Wake, now: Instant, pace: &Pace) {
        let first = *self.first.get_or_insert(now);
        self.at = match wake {
            Wake::Now => now,
            Wake::Stirred | Wake::Look if self.soon => self.at,
            Wake::Stirred | Wake::Look => (now + pace.calm).min(first + pace.longest),
        };
        self.soon |= wake == Wake::Now;
        self.whole |= wake != Wake::Stirred;
    }

    fn done(&mut self, now: Instant, pace: &Pace) {
        *self = Self::began(now, pace);
    }

    /// Whether it goes though nothing a mirror goes by moved: asked so, or only its time came.
    fn goes_whole(&self) -> bool {
        self.whole || self.first.is_none()
    }

    // What was already asked for meanwhile stands.
    fn put_off(&mut self, now: Instant, pace: &Pace) {
        self.at = now + pace.busy;
    }
}

/// What a mirror goes by, so a task written or a view moved starts no round.
fn print(state: &State, book: Option<Vec<u8>>) -> Option<String> {
    use std::fmt::Write;
    state.mirrors().next()?;
    let mut said = String::new();
    for one in state.mirrors() {
        let _ = write!(said, "{}{}", one.name(), one.print());
    }
    for one in state.mirrors() {
        let keys = one.union.map(|union| union.own).unwrap_or_default();
        let kept = state.held_for(one.whose, OWN);
        for (slot, held) in kept.filter(|(slot, _)| keys.contains(&slot.key)) {
            let _ = write!(said, "{slot:?}{held:?}");
        }
    }
    let _ = write!(said, "{:?}{:?}{book:?}", state.docs, state.folders);
    Some(tisty_core::api::syncing::linked::printed(said.as_bytes()))
}

type Folders = BTreeMap<PathBuf, Vec<PathBuf>>;

/// What counts in a folder, by its way from there: some files, and all that is below some folders.
#[derive(Default)]
struct Counts {
    files: Vec<PathBuf>,
    open: Vec<PathBuf>,
}

impl Counts {
    fn hears(&self, at: &Path) -> bool {
        leads(at, &self.files) || self.open.iter().any(|folder| below(at, folder))
    }
}

type Counted = Arc<RwLock<Counts>>;

/// The folders listened to. Only the files of a mirror count there: whose folder it is may write in it without rest.
#[derive(Default)]
struct Ears(BTreeMap<PathBuf, (Counted, Watch)>);

impl Ears {
    fn listen(&mut self, mut files: Folders, mut open: Folders, says: &Sender<Wake>) {
        for root in open.keys() {
            files.entry(root.clone()).or_default();
        }
        self.0.retain(|root, _| files.contains_key(root));
        for (root, files) in files {
            let counts = Counts {
                files: inside(&root, files),
                open: inside(&root, open.remove(&root).unwrap_or_default()),
            };
            if let Some((counted, _)) = self.0.get(&root) {
                *counted.write().unwrap_or_else(PoisonError::into_inner) = counts;
                continue;
            }
            let Some(may) = awake(&root) else {
                continue;
            };
            let counted: Counted = Arc::new(RwLock::new(counts));
            let (counts, says) = (counted.clone(), says.clone());
            let heard = watch(
                &root,
                may,
                move |at| {
                    let counts = counts.read().unwrap_or_else(PoisonError::into_inner);
                    counts.hears(at)
                },
                move |_| {
                    let _ = says.send(Wake::Look);
                },
            );
            if let Ok(heard) = heard {
                self.0.insert(root, (counted, heard));
            }
        }
    }
}

fn inside(root: &Path, files: Vec<PathBuf>) -> Vec<PathBuf> {
    let told = files.iter().filter_map(|at| at.strip_prefix(root).ok());
    told.map(Path::to_path_buf).collect()
}

/// Whether it is one of the files, or a folder on the way to one, however the disk writes its letters and accents.
fn leads(at: &Path, files: &[PathBuf]) -> bool {
    let goes = |one: &PathBuf| {
        let mut parts = one.components();
        at.components().all(|name| {
            let same = |part: Component| same_name(&said(part), &said(name));
            parts.next().is_some_and(same)
        })
    };
    files.iter().any(goes)
}

/// Whether it is in that folder, or on the way to it, and none of what a program hides or has not ended.
fn below(at: &Path, folder: &Path) -> bool {
    let mut parts = at.components();
    for step in folder.components() {
        match parts.next() {
            None => return true,
            Some(part) if same_name(&said(part), &said(step)) => {}
            Some(_) => return false,
        }
    }
    parts.all(|part| found::counts(&said(part)))
}

fn said(part: Component<'_>) -> Cow<'_, str> {
    part.as_os_str().to_string_lossy()
}

pub fn begin(app: &tauri::AppHandle) {
    let (says, hears) = mpsc::channel();
    if !app.manage(Mirroring::heard_by(says.clone())) {
        return;
    }
    app.manage(Still::default());
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("mirrors".into())
        .spawn(move || going(&app, &hears, &says));
}

fn going(app: &tauri::AppHandle, hears: &Receiver<Wake>, says: &Sender<Wake>) {
    let session = app.state::<Mutex<Session>>();
    let forms = RefCell::new(Forms::default());
    let telling = RefCell::new(Telling::default());
    let around = Around {
        session: &session,
        pace: &PACE,
        crosses: &|| {
            crossing(app, &session, |one| {
                let crossed = one.goes();
                let data = held(&session).paths.data().to_owned();
                stopped::told((&data, one.machine), crossed, |said| {
                    let text = |lang: &str| crate::native::with(lang, said, &[]);
                    crate::plugins::running::notices::of_a_mirror(app, &whose().plugin, "", text)
                });
                if one.hooks(&|| crate::wiring::hooks_place(None).ok()) {
                    watches::moved(app, PROCESSES, Some(&whose().plugin));
                }
                crossed
            })
            .unwrap_or_default()
        },
        round: &|| rounded(app, &session, &forms),
        stands: &|now| stands(app, now),
        noted: &|| noted(app),
        shown: &|| {
            let _ = ToWindow::PluginMirrors.everywhere(app);
        },
        asked: &|| {
            let one = app.try_state::<Mirroring>();
            one.map(|one| one.who_waits()).unwrap_or_default()
        },
        moved: &|plugin| watches::moved(app, MIRROR, Some(plugin)),
        alone: &|did| {
            let mut telling = telling.borrow_mut();
            telling.go(did, |plugin, mirror, did| {
                crate::plugins::running::notices::of_a_mirror(app, plugin, mirror, |lang| {
                    did.said(lang)
                })
            })
        },
    };
    let mut going = Going::began(&PACE);
    while going.on(&around, hears, says) {}
}

/// What the thread has around it.
struct Around<'a> {
    session: &'a Mutex<Session>,
    pace: &'a Pace,
    /// Takes over what the old round of Agents still writes, before anything is looked at.
    crosses: &'a dyn Fn() -> Crossed,
    round: &'a dyn Fn() -> Ran,
    stands: &'a dyn Fn(Option<Stands>),
    noted: &'a dyn Fn(),
    /// The book says nothing of what only waits, and who shows it to the person has to look again.
    shown: &'a dyn Fn(),
    /// Who waits for the round that begins. One that comes meanwhile waits for the next.
    asked: &'a dyn Fn() -> Vec<Sender<Vec<Stood>>>,
    /// The files of that plugin no longer stand as they did.
    moved: &'a dyn Fn(&str),
    /// What they did by themselves, or nothing when it only comes again with what could not be told yet. Gives back when
    /// to come again.
    alone: &'a dyn Fn(Option<Alone>) -> Option<Duration>,
}

struct Going {
    due: Due,
    ears: Ears,
    /// What the mirrors went by the last time.
    last: Option<String>,
    /// What waited of each plugin the last time, or nothing before the first.
    waits: Option<Waits>,
    /// Who still waits, for the round that takes what a plugin turned after the one they asked for.
    asking: Vec<Sender<Vec<Stood>>>,
    /// The next round only takes what was turned after the last one.
    follows: bool,
    /// When the person can be told of what waits to be told.
    tells: Option<Instant>,
    crossed: Crossed,
}

impl Going {
    fn began(pace: &Pace) -> Self {
        Self {
            due: Due::began(Instant::now(), pace),
            ears: Ears::default(),
            last: None,
            waits: None,
            asking: Vec::new(),
            follows: false,
            tells: None,
            crossed: Crossed::default(),
        }
    }

    /// Waits for one word or for its time, and does what that asks. `false` once nobody is left to say one.
    fn on(&mut self, around: &Around<'_>, hears: &Receiver<Wake>, says: &Sender<Wake>) -> bool {
        let wait = self.due.at.saturating_duration_since(Instant::now());
        match hears.recv_timeout(wait) {
            Ok(wake) => self.due.woken(wake, Instant::now(), around.pace),
            Err(RecvTimeoutError::Timeout) => self.turn(around, says),
            Err(RecvTimeoutError::Disconnected) => return false,
        }
        true
    }

    fn rests(&mut self, around: &Around<'_>) {
        if self.tells.is_some_and(|tells| tells <= Instant::now()) {
            self.told(around, None);
        }
        self.due.done(Instant::now(), around.pace);
        if let Some(tells) = self.tells {
            self.due.at = self.due.at.min(tells);
        }
    }

    /// Those that stand still, with Agents once it could not take over for too long. Why Agents alone does comes after.
    fn still(&self, mut unready: BTreeSet<String>) -> Option<Stands> {
        let agents = || BTreeSet::from([whose().plugin]);
        if self.crossed == Crossed::Stuck {
            unready.append(&mut agents());
        }
        match self.crossed {
            _ if !unready.is_empty() => Some(Stands::Unready(unready)),
            Crossed::Denied => Some(Stands::Denied(agents())),
            Crossed::Anew => Some(Stands::Anew(agents())),
            Crossed::Settled | Crossed::Again | Crossed::Stuck => None,
        }
    }

    fn told(&mut self, around: &Around<'_>, did: Option<Alone>) {
        self.tells = (around.alone)(did).map(|wait| Instant::now() + wait);
    }

    fn turn(&mut self, around: &Around<'_>, says: &Sender<Wake>) {
        // Dropped with nothing said, they know that none could go.
        let waited = std::mem::take(&mut self.asking);
        let asked = (around.asked)();
        let tell = |stood: &[Stood]| {
            sent(&waited, stood);
            sent(&asked, stood);
        };
        // A store nobody can read now is no reason to stop: the round goes by what was read last.
        let _ = crate::session::caught_up(around.session);
        // The yes of the person, which ends that one, only stirs.
        if self.due.goes_whole() || self.crossed == Crossed::Anew {
            self.crossed = (around.crosses)();
        }
        let (state, home) = {
            let now = held(around.session);
            (now.state.clone(), now.paths.mirrors())
        };
        let now = print(&state, std::fs::read(home.join(turn::BOOK)).ok());
        drop(state);
        if now.is_none() || (now == self.last && !self.due.goes_whole()) {
            if now.is_none() {
                // What was cut halfway goes back though whoever wrote it is no longer here.
                if let Some(here) = tisty_core::machine::here() {
                    mended(&home, &here);
                }
                (around.stands)(self.still(BTreeSet::new()));
                self.told(around, Some(Alone::new()));
                self.ears.listen(Folders::new(), Folders::new(), says);
            }
            tell(&[]);
            self.last = now;
            self.rests(around);
            if self.crossed == Crossed::Again {
                self.due.put_off(Instant::now(), around.pace);
            }
            return;
        }
        let mut again = false;
        let mut soon = false;
        let ran = survived(
            || (around.round)(),
            channel::CLOUD,
            "a round of the mirrors broke halfway",
            &[],
        );
        match ran {
            Some(Ran::Busy) => {
                self.due.put_off(Instant::now(), around.pace);
                return;
            }
            Some(Ran::Done(told)) => {
                (around.stands)(self.still(told.unready.clone()));
                logged(&told);
                again = told.again;
                // Put off only once: a file somebody writes in without rest would keep them waiting for good.
                match again {
                    true => sent(&waited, &told.stood),
                    false => tell(&told.stood),
                }
                self.told(around, Some(told.alone));
                self.ears.listen(told.files, told.open, says);
                soon = told.soon;
                if told.noted {
                    (around.noted)();
                }
                let was = self.waits.take();
                if !told.noted && was.as_ref() != Some(&told.waits) {
                    (around.shown)();
                }
                for plugin in moved(was.as_ref(), &told.waits, &told.did) {
                    (around.moved)(plugin);
                }
                self.waits = Some(told.waits);
            }
            Some(Ran::Stuck(why)) => (around.stands)(Some(why.into())),
            Some(Ran::Nothing) => {
                tell(&[]);
                (around.stands)(self.still(BTreeSet::new()));
                self.told(around, Some(Alone::new()));
            }
            None => {}
        }
        self.last = now;
        self.rests(around);
        let followed = std::mem::replace(&mut self.follows, again);
        if again {
            // At once, before anybody writes in the file again. One that is written without rest gets no more than that.
            let wake = match followed && asked.is_empty() {
                true => Wake::Look,
                false => Wake::Now,
            };
            self.asking = asked;
            self.due.woken(wake, Instant::now(), around.pace);
        } else if soon || self.crossed == Crossed::Again {
            self.due.put_off(Instant::now(), around.pace);
        }
    }
}

fn sent(to: &[Sender<Vec<Stood>>], stood: &[Stood]) {
    for one in to {
        let _ = one.send(stood.to_vec());
    }
}

/// The plugins whose files stand another way than they did. The first time there is nothing to hold them to.
fn moved<'a>(
    was: Option<&'a Waits>,
    now: &'a Waits,
    did: &'a BTreeSet<String>,
) -> BTreeSet<&'a str> {
    let others = was.into_iter().flat_map(|was| {
        let all = was.keys().chain(now.keys());
        all.filter(|one| was.get(*one) != now.get(*one))
    });
    others.chain(did).map(String::as_str).collect()
}

fn logged(told: &Told) {
    let many = |which: fn(&Act) -> bool| told.stood.iter().filter(|one| which(&one.act)).count();
    let wrote = many(|act| matches!(act, Act::Write | Act::Weave | Act::Leave));
    let brought = many(|act| matches!(act, Act::Bring | Act::Weave));
    if wrote + brought == 0 {
        return;
    }
    let waits = many(|act| matches!(act, Act::Wait(_))) + told.held.len();
    let facts = [
        ("wrote", Fact::Count(wrote)),
        ("brought", Fact::Count(brought)),
        ("waits", Fact::Count(waits)),
    ];
    witness::note(channel::CLOUD, "the mirrors went round", &facts);
}

fn crossing<T>(
    app: &tauri::AppHandle,
    session: &Mutex<Session>,
    how: impl FnOnce(&Crossing<'_>) -> T,
) -> Option<T> {
    Some(how(&Crossing {
        session,
        machine: &tisty_core::machine::here()?,
        homes: &Homes::here()?,
        on: &|look| {
            on_this_computer(|on| look(on));
        },
        standing: &|whose| standing(app, session, whose),
        called: called(app),
        tries: &app.try_state::<Mirroring>()?.tries,
    }))
}

fn rounded(app: &tauri::AppHandle, session: &Mutex<Session>, forms: &RefCell<Forms>) -> Ran {
    let Some(machine) = tisty_core::machine::here() else {
        return Ran::Nothing;
    };
    let ran = turn::round(&Ground {
        session,
        machine: &machine,
        on: &|look| {
            on_this_computer(|on| look(on));
        },
        standing: &|whose| standing(app, session, whose),
        before: &|seen, home| {
            crossing(app, session, |one| one.before(seen, home))
                .unwrap_or_else(|| crossing::every(seen.state()))
        },
        wrote: &|stirred| wrote_in(app, stirred),
        forms,
        ask: &|one, piece| shape::ask(app, one.record, piece),
    });
    if matches!(&ran, Ran::Done(_)) {
        crossing(app, session, |one| one.after());
    }
    if matches!(&ran, Ran::Done(told) if told.born) {
        wrote_beyond(app);
    }
    ran
}

/// Open in this window, and still wanted by what is on the disk: another Tisty may have turned it off.
fn standing(app: &tauri::AppHandle, session: &Mutex<Session>, whose: &Whose) -> Option<Installed> {
    app.state::<Approved>().record(&whose.plugin)?;
    let (cache, community) = {
        let now = held(session);
        let community = crate::plugins::kept::community::community_on(&now);
        (now.paths.plugins(), community)
    };
    let record = crate::plugins::kept::wanted::wanted(&cache, community, &whose.plugin)?;
    let record = crate::plugins::running::open::record_now(&cache, &whose.plugin)
        .filter(|now| *now == record)?;
    (crate::plugins::kept::synced::whose(&record) == *whose).then_some(record)
}

#[cfg(test)]
#[path = "mirrors_test.rs"]
mod tests;
