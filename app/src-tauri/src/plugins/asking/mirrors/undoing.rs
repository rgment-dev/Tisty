//! A mirror a plugin asks to undo, or only the files of some things or of one place: which would go, which stay and why is
//! shown to the person, and nothing moves unless they say yes to that very thing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::Manager;
use tisty_core::State;
use tisty_core::api::syncing::linked;
use tisty_core::api::syncing::mirror::{
    Act, Agreed, Book, Halted, LetsGo, Pause, Row, Stood, Unread, Ways, Why, foresee_let_go,
    let_go_agreed, named as mirror_of, signed, unsigned,
};
use tisty_core::api::syncing::pieces::Piece;
use tisty_core::event::Whose;
use tisty_core::model::DocId;
use tisty_plugin::calls::files::PlaceUse;
use tisty_plugin::calls::mirror::{MirrorDrop, MirrorDropOf};
use tisty_plugin::calls::things::{Outcome, Settled, Thing};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::MIRROR;
use ulid::Ulid;

use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::mirrors::here::{Ground, named};
use crate::plugins::kept::mirrors::list::{Looked, says, standing_of};
use crate::plugins::kept::mirrors::pausing::Who;
use crate::plugins::kept::mirrors::{AsItAsked, DOCS, Mirrored};
use crate::plugins::kept::placed::standing::{Here as Computer, on_this_computer, shown};
use crate::plugins::kept::watches::moved;
use crate::{Answer, Refusal, Session};

pub(crate) const OUT: &str = "mirror.out";
pub(super) const GOES: Ways = Ways {
    out: true,
    back: false,
};
/// How many of the files that stay are shown by name. Every one that goes is.
const MOST_STAY: usize = 200;
/// While a round goes through the files, before it is said that somebody is at them.
const TRIES: usize = 50;
const BETWEEN: Duration = Duration::from_millis(100);

/// What the person is being asked, by plugin.
#[derive(Default)]
pub struct Undoing(Mutex<BTreeMap<String, Sheet>>);

impl Undoing {
    fn sheets(&self) -> MutexGuard<'_, BTreeMap<String, Sheet>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Debug, Clone)]
struct Sheet {
    ticket: String,
    plugin: AsItAsked,
    window: String,
    who: Who,
    /// When it was asked for, and not when all of it was found.
    since: Instant,
    what: What,
    plan: Plan,
}

/// What it asks, once each part of it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
struct What {
    key: String,
    remove: bool,
    /// Those things alone, or none when it is not about any in particular.
    docs: BTreeSet<DocId>,
    place: Option<String>,
}

impl What {
    /// Whether the mirror goes, and not only some of its files.
    fn is_whole(&self) -> bool {
        self.docs.is_empty() && self.place.is_none()
    }

    /// The things that leave the mirror with their files as they are.
    fn released(&self, mirror: &str) -> Vec<Pause> {
        let docs = self.docs.iter().filter(|_| !self.remove);
        docs.map(|doc| Pause {
            mirror: mirror.to_owned(),
            doc: Some(doc.to_string()),
            place: self.place.clone(),
        })
        .collect()
    }
}

/// All that would come of it, with nothing done.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Plan {
    /// What the mirror says.
    print: String,
    docs: usize,
    places: Vec<ShownPlace>,
    /// What stops, and whether it still goes there.
    parts: Vec<(Pause, bool)>,
    roots: BTreeMap<String, PathBuf>,
    stood: Vec<Stood>,
    /// What another program obeys or runs.
    taken: BTreeMap<One, PlaceUse>,
    /// Whether the plugin may know how each file that keeps the others from going stands.
    reads: bool,
}

/// Whether it is there and cannot go. One that is gone already leaves nothing to take.
fn keeps(one: &Stood) -> bool {
    !matches!(one.act, Act::Leave | Act::Wait(Why::Gone))
}

/// The place whose folder has it.
pub(super) fn place_in<'a>(roots: &'a BTreeMap<String, PathBuf>, at: &Path) -> Option<&'a str> {
    let has = roots.iter().filter(|(_, root)| at.starts_with(root));
    let (from, _) = has.max_by_key(|(_, root)| root.components().count())?;
    Some(unsigned(from)?.2)
}

/// One file or one piece of it, by its document, where it is and what the piece is.
pub(super) type One = (String, PathBuf, Option<Piece>);

pub(super) fn of_row(row: &Row) -> One {
    let part = row.part.as_ref().map(|one| one.piece.clone());
    (row.doc.clone(), row.at.clone(), part)
}

pub(super) fn of_stood(one: &Stood) -> One {
    (one.doc.clone(), one.at.clone(), one.part.clone())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub sheet: String,
    pub whole: bool,
    pub removes: bool,
    /// One of several cannot go, so none does and there is nothing to say yes to.
    pub halts: bool,
    /// Which things alone, by their titles: nothing inside for one with none.
    pub of: Vec<Titled>,
    pub docs: usize,
    pub places: Vec<ShownPlace>,
    /// How many files go, and how many pieces. A file with nothing else in it goes with its piece.
    pub goes: usize,
    pub pieces: usize,
    /// How many files that are there stay, also those that only lose some of their pieces.
    pub stays: usize,
    pub some: Vec<ShownFile>,
    /// How many files that stay are not among those.
    pub more: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Titled {
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShownPlace {
    pub title: String,
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShownFile {
    pub title: Option<String>,
    pub at: String,
    /// The only piece of it that would go.
    pub part: Option<String>,
    /// Why it stays, in the person's words. Nothing for one that goes.
    pub stays: Option<String>,
    pub taken: Option<PlaceUse>,
}

/// Looks at the places as they are now, apart so a test can say what is on the computer.
pub type Looks<'a> = &'a dyn Fn(&mut dyn FnMut(&Computer<'_>)) -> bool;

pub fn on_this_one(look: &mut dyn FnMut(&Computer<'_>)) -> bool {
    on_this_computer(|on| look(on)).is_some()
}

pub(super) fn over<T>(
    looks: Looks<'_>,
    look: impl FnOnce(&Computer<'_>) -> T,
) -> Result<T, Refused> {
    let (mut look, mut told) = (Some(look), None);
    looks(&mut |on| told = look.take().map(|look| look(on)));
    told.ok_or(Refused::Failed)
}

/// What `mirror.drop` looks up before the person is shown anything.
pub fn ask(
    session: &Mutex<Session>,
    undoing: &Undoing,
    plugin: &dyn Mirrored,
    (window, who): (&str, Who),
    asked: &MirrorDrop,
    looks: Looks<'_>,
) -> Result<Shown, Fault> {
    let since = Instant::now();
    let looked = Looked::of(session);
    // Its mirrors may have been set on another computer, where it talked with an agent.
    plugin
        .store()
        .heard(&looked.paths.private(), &looked.state)?;
    let what = found(&looked, plugin, asked)?;
    let plan = over(looks, |on| planned(&looked, on, plugin, &what))??;
    // Several go all or none, so the person is not asked for what cannot be done.
    let halts = what.docs.len() > 1 && plan.stood.iter().any(keeps);
    if halts && plan.reads {
        return Err(Refused::Unfit.into());
    }
    let ticket = Ulid::generate().to_string();
    let told = told(&looked, ticket.clone(), (&what, &plan), halts);
    // Refused at once, one that may not read the files would know that somebody changed them. The person closes it.
    if halts {
        return Ok(told);
    }
    let sheet = Sheet {
        ticket,
        plugin: plugin.as_it_asked(),
        window: window.to_owned(),
        who,
        since,
        what,
        plan,
    };
    let mut sheets = undoing.sheets();
    // A slower one from before does not take the place of what the person sees now.
    if (sheets.get(plugin.id())).is_none_or(|one| one.since <= since) {
        sheets.insert(plugin.id().to_owned(), sheet);
    }
    Ok(told)
}

/// One of another plugin is answered as one that is not there, and so is a thing it does not reach.
fn found(looked: &Looked, plugin: &dyn Mirrored, asked: &MirrorDrop) -> Result<What, Fault> {
    let (state, by, key) = (&looked.state, plugin.whose(), asked.mirror.as_str());
    let mut all = state.mirrors();
    let set = all.find(|one| *one.whose == by && one.key == key);
    let union = set.and_then(|one| one.union).ok_or(Refused::Missing)?;
    let remove = asked.remove.0 == Some(true);
    let docs = match &asked.of.0 {
        None => BTreeSet::new(),
        Some(MirrorDropOf::One(one)) => [doc_of(state, plugin, one)?].into(),
        Some(MirrorDropOf::Several(all)) => {
            let docs = all.iter().map(|one| doc_of(state, plugin, one));
            let docs: BTreeSet<DocId> = docs.collect::<Result<_, _>>()?;
            // Taken for nothing in particular, it would be all of the mirror.
            if docs.is_empty() {
                return Err(Fault::invalid("of"));
            }
            docs
        }
    };
    let place = asked.place.0.as_ref().map(|one| one.as_str().to_owned());
    if let Some(place) = &place
        && !union.to.iter().any(|to| to.place == *place)
    {
        return Err(Refused::Missing.into());
    }
    let what = What {
        key: key.to_owned(),
        remove,
        docs,
        place,
    };
    if !remove && what.docs.is_empty() && !what.is_whole() {
        return Err(Fault::invalid("remove"));
    }
    if remove && !plugin.holds(OUT) {
        return Err(plugin.lacks(OUT).into());
    }
    // What it only brings is somebody else's, and Tisty never wrote it.
    match remove && !union.ways.out {
        true => Err(Refused::Unfit.into()),
        false => Ok(what),
    }
}

fn doc_of(state: &State, plugin: &dyn Mirrored, one: &Thing) -> Result<DocId, Fault> {
    let Thing::Doc {
        doc,
        entry: None,
        version: None,
    } = one
    else {
        return Err(Fault::invalid("of"));
    };
    let kept = doc_named(state, doc.as_str());
    let kept = kept.filter(|kept| plugin.knows_of(state, kept));
    Ok(kept.ok_or(Refused::Missing)?.id)
}

/// The places its files are in, also those it goes to no more.
fn places(looked: &Looked, by: &Whose, what: &What) -> Result<BTreeSet<String>, Refused> {
    let book = looked.book()?;
    let left = book.rows().filter_map(|row| unsigned(&row.from));
    let left = left.filter(|(one, key, _)| one == by && *key == what.key);
    let left = left.map(|(_, _, place)| place.to_owned());
    let mut sets = looked.state.mirrors();
    let set = sets.find(|one| one.whose == by && one.key == what.key);
    let to = set
        .and_then(|one| one.union)
        .map(|one| one.to)
        .unwrap_or_default();
    let all = to.into_iter().map(|one| one.place).chain(left);
    Ok(all
        .filter(|one| what.place.as_ref().is_none_or(|place| place == one))
        .collect())
}

/// This computer as it is now, with those places too.
fn ground<'a>(
    looked: &'a Looked,
    on: &'a Computer<'a>,
    (plugin, others): (&'a dyn Mirrored, &'a [Installed]),
    places: &BTreeSet<String>,
) -> Ground<'a> {
    let mut all = named(&looked.state);
    all.extend(places.iter().map(|place| (plugin.whose(), place.clone())));
    Ground::asked_by(on, &looked.paths, (plugin, others), all)
}

fn planned(
    looked: &Looked,
    on: &Computer<'_>,
    plugin: &dyn Mirrored,
    what: &What,
) -> Result<Plan, Refused> {
    let (state, by, book) = (&looked.state, plugin.whose(), looked.book()?);
    let mut sets = state.mirrors();
    let set = sets.find(|one| *one.whose == by && one.key == what.key);
    let set = set.ok_or(Refused::Missing)?;
    let (name, print) = (set.name(), set.print());
    let places = places(looked, &by, what)?;
    let others = looked.others(plugin.id());
    let ground = ground(looked, on, (plugin, &others), &places);
    let laid = ground.laid(state, &looked.here, &book);
    let due = laid.due.iter().filter(|one| one.mirror == name);
    let docs = due
        .clone()
        .map(|one| &one.id)
        .collect::<BTreeSet<_>>()
        .len();

    let still = |doc: DocId, place: &str| {
        let mut held = laid.held.iter().filter(|one| one.mirror == name);
        due.clone().any(|one| one.id == doc && one.place == place)
            || held.any(|one| {
                one.doc.as_ref().is_some_and(|one| *one == doc)
                    && one.place.as_deref().is_none_or(|one| one == place)
            })
    };
    let there = |doc: &DocId| {
        let id = doc.to_string();
        places.iter().any(|place| {
            let from = signed(&name, place);
            still(*doc, place) || book.rows().any(|row| row.doc == id && row.from == from)
        })
    };
    // Not agreed to here, or with its folder away, no document of it is told of.
    let untold = laid.held.iter().any(|one| {
        let here = one.place.as_ref().is_none_or(|one| places.contains(one));
        one.mirror == name && one.doc.is_none() && one.at.is_none() && here
    });
    let taken = match (untold, &set.union) {
        (true, Some(union)) => {
            crate::plugins::kept::mirrors::kept::takes(looked, plugin, union, &what.docs)
        }
        _ => BTreeSet::new(),
    };
    let in_it = |doc: &DocId| taken.contains(doc) || there(doc);
    if !what.remove && !what.docs.iter().all(in_it) {
        return Err(Refused::Missing);
    }
    let goes_to = |place: &str| {
        let union = set.union.as_ref();
        union.is_some_and(|union| union.to.iter().any(|to| to.place == place))
    };
    let pause = |doc: Option<&DocId>, place: Option<&String>| Pause {
        mirror: name.clone(),
        doc: doc.map(ToString::to_string),
        place: place.cloned(),
    };
    let parts: Vec<(Pause, bool)> = if !what.remove {
        Vec::new()
    } else if what.is_whole() {
        vec![(pause(None, None), true)]
    } else if what.docs.is_empty() {
        let each = places.iter();
        each.map(|place| (pause(None, Some(place)), goes_to(place)))
            .collect()
    } else {
        let each = (what.docs.iter()).flat_map(|doc| places.iter().map(move |place| (doc, place)));
        each.map(|(doc, place)| (pause(Some(doc), Some(place)), still(*doc, place)))
            .collect()
    };
    let roots = roots(&ground, &by, &name, &places);
    let pauses: Vec<Pause> = parts.iter().map(|(one, _)| one.clone()).collect();
    let lets = |row: &Row| ground.stands(state, &row.from, &row.at, GOES);
    let stood = foresee_let_go(&looked.home(), &book, &pauses, &roots, &lets);
    let shown_now: BTreeSet<One> = stood.iter().map(of_stood).collect();
    let taken = book.rows().filter_map(|row| {
        let one = Some(of_row(row)).filter(|one| shown_now.contains(one))?;
        let (_, _, place) = unsigned(&row.from)?;
        Some((one, ground.taken(&by, place, &row.at)?))
    });
    let may_read = |one: &Stood| {
        let place = place_in(&roots, &one.at);
        plugin.holds(DOCS) && place.is_some_and(|place| ground.reads(&by, place, &one.at))
    };
    let reads = stood.iter().filter(|one| keeps(one)).all(may_read);
    let named = |place: &String| {
        let (title, root) = ground.called(&by, place)?;
        let at = shown(&root);
        Some(ShownPlace { title, at })
    };
    Ok(Plan {
        print,
        docs,
        places: places.iter().filter_map(named).collect(),
        taken: taken.collect(),
        reads,
        parts,
        roots,
        stood,
    })
}

/// The folders that are here. Whether it may take anything away from one is asked for each file.
pub(super) fn roots(
    ground: &Ground<'_>,
    by: &Whose,
    mirror: &str,
    places: &BTreeSet<String>,
) -> BTreeMap<String, PathBuf> {
    let there = |place: &String| Some((signed(mirror, place), ground.root(by, place)?));
    places.iter().filter_map(there).collect()
}

fn told(looked: &Looked, sheet: String, (what, plan): (&What, &Plan), halts: bool) -> Shown {
    let stays = |act: Act| {
        let word = match act {
            Act::Wait(Why::Behind) => "changedSince",
            Act::Wait(Why::Unagreed) => "notGiven",
            Act::Wait(Why::Moving) => "leftHalfway",
            Act::Wait(Why::Unread | Why::Failed) => "unreadNow",
            Act::Wait(_) => standing_of(act),
            _ => return None,
        };
        Some(says(looked.lang, word))
    };
    let leaves = |one: &&Stood| one.act == Act::Leave;
    let (goes, left): (Vec<_>, Vec<_>) = plan.stood.iter().partition(leaves);
    let goes = if halts { Vec::new() } else { goes };
    let some = goes.iter().chain(left.iter().take(MOST_STAY));
    let some = some.map(|one| ShownFile {
        title: looked.titled(&one.doc),
        at: shown(&one.at),
        part: one.part.as_ref().map(|part| part.at.clone()),
        stays: stays(one.act),
        taken: plan.taken.get(&of_stood(one)).copied(),
    });
    Shown {
        sheet,
        whole: what.is_whole(),
        removes: what.remove,
        halts,
        of: (what.docs.iter())
            .map(|doc| Titled {
                title: looked.titled(&doc.to_string()),
            })
            .collect(),
        docs: plan.docs,
        places: plan.places.clone(),
        some: some.collect(),
        goes: goes.iter().filter(|one| one.part.is_none()).count(),
        pieces: goes.iter().filter(|one| one.part.is_some()).count(),
        stays: (left.iter().filter(|one| keeps(one)).map(|one| &one.at))
            .collect::<BTreeSet<_>>()
            .len(),
        more: left.len().saturating_sub(MOST_STAY),
    }
}

/// The person's yes: to what this sheet showed them, and to nothing that changed since.
#[tauri::command(async)]
pub fn plugin_undone_yes(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    sheet: String,
) -> Answer<Settled> {
    let still = || approved.record(&id);
    let asked = (&*id, &*sheet, window.label());
    said_yes(&app, &app.state::<Undoing>(), asked, &still)
}

/// `now` is the plugin as it is by then, or nothing when it may not go on.
pub(crate) fn said_yes(
    app: &tauri::AppHandle,
    undoing: &Undoing,
    (id, sheet, window): (&str, &str, &str),
    now: &dyn Fn() -> Option<Installed>,
) -> Answer<Settled> {
    let session = app.state::<Mutex<Session>>();
    let asked = undoing
        .sheets()
        .get(id)
        .filter(|one| one.ticket == sheet && one.window == window)
        .cloned()
        .ok_or_else(|| Refusal::of("stopped"))?;
    // From the yes on it writes, and closing Tisty waits for that. It never waits for the question.
    let _asked = crate::UNFINISHED.after();
    let told = undone(&session, &asked, now, &on_this_one);
    // Stopped halfway, some of it moved too.
    moved(app, MIRROR, Some(id));
    crate::plugins::kept::mirrors::waking::noted(app);
    let told = told?;
    undoing.sheets().remove(id);
    Ok(told)
}

fn undone(
    session: &Mutex<Session>,
    asked: &Sheet,
    now: &dyn Fn() -> Option<Installed>,
    looks: Looks<'_>,
) -> Answer<Settled> {
    crate::plugins::kept::found::caught_up(session).map_err(|_| Refusal::of("unwritable"))?;
    let looked = Looked::of(session);
    let what = &asked.what;
    let stopped = || Refusal::of("stopped");
    let gone = over(looks, |on| {
        let was = asked.plugin.as_it_was();
        let plan = planned(&looked, on, &*was, what);
        if !plan.is_ok_and(|plan| plan == asked.plan) {
            return Err(Refusal::of("undoneChanged"));
        }
        // The permissions and the plugin itself may have been taken back while all this was looked at.
        let record = now().ok_or_else(stopped)?;
        let plugin = asked.plugin.goes_on(&record).ok_or_else(stopped)?;
        taken(&looked, on, &*plugin, asked)?;
        drop(plugin);
        Ok(record)
    });
    let record = gone.map_err(|_| Refusal::of("unwritable"))??;
    let plugin = &*asked.plugin.goes_on(&record).ok_or_else(stopped)?;
    // The files go first, with the mirror paused: cut in between, nothing writes them again.
    if what.is_whole() {
        crate::plugins::kept::mirrors::dropping::drop(session, plugin, &what.key)
            .map_err(|_| Refusal::of("unwritable"))?;
    }
    let released = what.released(&mirror_of(&plugin.whose(), &what.key));
    if !released.is_empty() {
        crate::plugins::kept::mirrors::pausing::release(session, plugin, &released)
            .map_err(|_| Refusal::of("unwritable"))?;
    }
    Ok(crate::plugins::kept::mirrors::settled(Outcome::Done))
}

/// What the person could not take away whole stands still by their word, so its plugin does not let it go on.
fn stays_still(looked: &Looked, by: &Whose, asked: &Sheet) -> Answer<()> {
    let machine = looked.machine().ok_or_else(|| Refusal::of("unwritable"))?;
    let what = Pause {
        mirror: mirror_of(by, &asked.what.key),
        doc: None,
        place: None,
    };
    Book::change(&looked.home(), machine, |book| book.pause(what, true))
        .map_err(|_| Refusal::of("unwritable"))
}

fn taken(looked: &Looked, on: &Computer<'_>, plugin: &dyn Mirrored, asked: &Sheet) -> Answer<()> {
    let told = goes(looked, on, plugin, asked);
    let half = matches!(&told, Err(why) if why.code == "undoneHalf");
    if half && asked.who == Who::Person {
        stays_still(looked, &plugin.whose(), asked)?;
    }
    told
}

fn goes(looked: &Looked, on: &Computer<'_>, plugin: &dyn Mirrored, asked: &Sheet) -> Answer<()> {
    let plan = &asked.plan;
    let machine = looked.machine().ok_or_else(|| Refusal::of("unwritable"))?;
    let (home, others, by) = (looked.home(), looked.others(plugin.id()), plugin.whose());
    let (goes, stays): (Vec<_>, Vec<_>) =
        (plan.stood.iter()).partition(|one| one.act == Act::Leave);
    let goes: BTreeSet<One> = goes.into_iter().map(of_stood).collect();
    let stays: BTreeSet<One> = stays.into_iter().map(of_stood).collect();
    // Asked again of the computer for each file, right before it is taken away.
    let lets = |row: &Row| {
        // A round may have written it after the person looked.
        if !goes.contains(&of_row(row)) {
            return Err(Why::Moving);
        }
        let (_, _, place) = unsigned(&row.from).ok_or(Why::Unread)?;
        let ground = Ground::asked_by(
            on,
            &looked.paths,
            (plugin, &others),
            [(by.clone(), place.to_owned())].into(),
        );
        ground.stands(&looked.state, &row.from, &row.at, GOES)
    };
    let as_shown = |told: &[Stood]| {
        (told.iter()).all(|one| one.act == Act::Leave || stays.contains(&of_stood(one)))
    };
    // Things asked for by name go all or none. Of a whole mirror or a place, what can go does.
    let agreed = |told: &[Stood]| asked.what.docs.is_empty() || as_shown(told);
    let here = (&*home, machine);
    let told = patiently(here, &plan.parts, &plan.roots, &lets, &agreed).map_err(refused)?;
    // The mirror stays, paused: undone, nobody would keep what could not go.
    match as_shown(&told) {
        true => Ok(()),
        false => Err(Refusal::of("undoneHalf")),
    }
}

/// Waits a little for a round that is going through the files.
pub(super) fn patiently(
    (home, machine): (&Path, &str),
    parts: &[(Pause, bool)],
    roots: &BTreeMap<String, PathBuf>,
    lets: LetsGo<'_>,
    agreed: Agreed<'_>,
) -> Result<Vec<Stood>, Halted> {
    let goes = || let_go_agreed(home, machine, parts, roots, lets, agreed);
    let mut told = goes();
    for _ in 0..TRIES {
        if !matches!(told, Err(Halted::Unread(Unread::Busy))) {
            break;
        }
        std::thread::sleep(BETWEEN);
        told = goes();
    }
    told
}

pub(super) fn refused(why: Halted) -> Refusal {
    Refusal::of(match why {
        Halted::Unread(Unread::Busy) => "mirrorsBusy",
        // Some could not go back yet, and do as soon as they can.
        Halted::Stopped(one) if one.left => "undoneHalf",
        Halted::Stopped(one) if one.why == linked::Fault::Changed => "undoneChanged",
        Halted::Changed => "undoneChanged",
        _ => "unwritable",
    })
}

#[cfg(test)]
#[path = "undoing_test.rs"]
pub(crate) mod tests;
