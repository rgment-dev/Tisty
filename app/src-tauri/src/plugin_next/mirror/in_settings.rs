//! What Settings shows of the mirrors a plugin keeps on this computer. It is the person who reads it, so nothing is held
//! back as it is from the plugin.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::json;
use tisty_core::api::syncing::mirror::{
    self, Act, Book, Foreseen, Laid, Of, Pause, Set, Thing as Kept, Union, Ways, Why, foresee,
    named as mirror_of, unsigned,
};
use tisty_core::event::Whose;
use tisty_plugin::calls::files::{PlaceState, PlaceUse};
use tisty_plugin::calls::mirror::{MirrorPause, MirrorState, MirrorWay};
use tisty_plugin::calls::things::Outcome;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::placed::Places;
use tisty_plugin::record::Installed;
use tisty_plugin::watching::MIRROR;

use super::clashes;
use super::here::{Ground, named};
use super::keys::{self, KeysHere};
use super::leeway::{self, Leeway};
use super::list::{Looked, Stands, says, stands, stands_there, weight};
use super::pausing::{self, Who};
use super::setting::{ShownOf, of, way};
use super::unborn;
use crate::answers::agents_switched::{self, LetGo};
use crate::plugin_next::live::moved;
use crate::plugins::door::mirrors::{StandsNow, as_it_stands};
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::placed::standing::{on_this_computer, shown};
use crate::plugins::kept::synced::whose;
use crate::{Answer, Refusal, Session, held};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptMirror {
    pub mirror: String,
    /// Nothing for one set by a newer Tisty, which this one does not read.
    pub what: Option<KeptWhat>,
    /// How it stands, in the person's words.
    pub said: String,
    /// Whether something of it waits for the person or cannot go on.
    pub waits: bool,
    /// How many of its files stand so, and how many it has.
    pub like: usize,
    pub files: usize,
    /// What waits for the person to decide, each by what names it to the window.
    pub reviews: Vec<String>,
    /// Whether how it stands is told of those.
    pub decides: bool,
    /// How many are not brought again, as the person took their document away.
    pub let_go: usize,
    /// How many passwords came in covered, whose files only come in since.
    pub covered: usize,
    /// Those files of which the person said nothing, each by what names it to the window.
    pub covers: Vec<String>,
    /// Who paused all of it, both when both did.
    pub paused: Vec<By>,
    /// What stands still of it apart.
    pub parts: Vec<KeptPart>,
    /// How much it asks, once the person said yes to it on this computer.
    pub leeway: Option<Leeway>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeptWhat {
    pub way: MirrorWay,
    pub of: ShownOf,
    /// It brings the files of its places, and `of` says nothing.
    pub comes: bool,
    /// The files that are new in its place become documents of its folder.
    pub new: bool,
    /// Nothing while none is looked for, as with the plugin off or its folder not here.
    pub docs: Option<usize>,
    pub places: Vec<KeptPlace>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptPlace {
    pub place: String,
    /// Nothing until the person chooses it on this computer.
    pub chosen: Option<Chosen>,
    /// The person said that it does not go on this computer.
    pub not_here: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Chosen {
    pub title: String,
    pub at: String,
    /// Whether it is still where the person said, as the round that writes there takes it.
    pub state: PlaceState,
    /// Whether files were let in from it, so which ones is known without its plugin.
    pub brings: bool,
    /// Of the files that come from it, when it is not of all.
    pub endings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum By {
    Person,
    Plugin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeptPart {
    pub doc: Option<KeptDoc>,
    pub place: Option<String>,
    pub by: Vec<By>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeptDoc {
    pub doc: String,
    pub title: Option<String>,
}

pub(super) fn kept(
    looked: &Looked,
    ground: &Ground<'_>,
    record: &Installed,
    given: &Places,
    book: &Book,
) -> Vec<KeptMirror> {
    let (state, by) = (&looked.state, whose(record));
    let laid = ground.laid(state, &looked.here, book);
    let things: Vec<Kept<'_>> = laid.due.iter().map(|one| one.thing()).collect();
    let seen = foresee(&looked.home(), book, &things);
    let files = Files {
        laid: &laid,
        seen: &seen,
        book,
        keys: ground.keys(),
    };
    let mine = state.mirrors().filter(|set| *set.whose == by);
    mine.map(|set| {
        let name = set.name();
        let union = set.union.as_ref();
        let new = |one: &Pause| unborn::found(&laid, one);
        let mut pauses = pauses(looked, &set, (book, &new));
        let paused = pauses.remove(&(None, None)).unwrap_or_default();
        let title = |doc: &str, place: &Option<String>| {
            let at = new(&Pause {
                mirror: name.clone(),
                doc: Some(doc.to_owned()),
                place: place.clone(),
            })?;
            Some(unborn::called(
                ground,
                &StandsNow::of(record),
                place.as_deref()?,
                at,
            ))
        };
        let parts = parts(looked, union, (pauses, &title));
        let places =
            union.map(|union| places(union, (given, ground), &|place| book.left_out(&name, place)));
        let nowhere = (places.as_ref()).is_some_and(|all| all.iter().all(|one| one.not_here));
        let stood = match (union, paused.as_slice()) {
            (None, _) => Stood::whole(Act::Wait(Why::Unread)),
            (_, [By::Person, ..]) => Stood::word("paused"),
            (_, [By::Plugin, ..]) => Stood::word("pausedByIt"),
            _ if nowhere => Stood::whole(Act::Wait(Why::NotHere)),
            _ => files.stood(&name),
        };
        let asked = match paused.is_empty() {
            true => files.asked(&name),
            false => Vec::new(),
        };
        let (covered, covers) = files.covered(&name);
        let mut said = says(looked.lang, stood.word);
        if paused.len() > 1 {
            said = format!("{said} {}", says(looked.lang, "pausedByIt"));
        }
        let lacks = union.into_iter().flat_map(|one| short(ground, &by, one));
        for (_, short) in lacks.filter(|(said, _)| *said != stood.word) {
            said = format!("{said} {}", says(looked.lang, short));
        }
        KeptMirror {
            mirror: set.key.to_owned(),
            what: union.map(|union| KeptWhat {
                way: way(union.ways),
                of: of(state, union),
                comes: union.only_comes(),
                new: union.bears(),
                docs: looks(&laid, &name, union).then(|| laid.docs_of(&name, union, state)),
                places: places.unwrap_or_default(),
            }),
            said,
            waits: stood.waits,
            like: stood.like,
            files: stood.files,
            decides: asked.iter().any(|(_, word)| *word == stood.word),
            reviews: asked.into_iter().map(|(review, _)| review).collect(),
            let_go: laid.let_go.get(&name).copied().unwrap_or_default(),
            covered,
            covers,
            paused,
            parts,
            leeway: union.and_then(|union| {
                let grant = book.granted(&name, &set.print())?;
                Some(leeway::of(&by, set.key, union, grant))
            }),
        }
    })
    .collect()
}

/// Whether its documents are looked for: it is let go here, and to one of its places at least.
fn looks(laid: &Laid, name: &str, union: &Union) -> bool {
    let whole = laid.held.iter().filter(|one| one.doc.is_none());
    let shut: BTreeSet<Option<&str>> = whole
        .filter(|one| one.mirror == name)
        .map(|one| one.place.as_deref())
        .collect();
    let mut to = union.to.iter();
    !shut.contains(&None) && to.any(|one| !shut.contains(&Some(one.place.as_str())))
}

fn places(
    union: &Union,
    (given, ground): (&Places, &Ground<'_>),
    out: &dyn Fn(&str) -> bool,
) -> Vec<KeptPlace> {
    let all: BTreeSet<&str> = union.to.iter().map(|one| one.place.as_str()).collect();
    all.into_iter()
        .map(|place| KeptPlace {
            place: place.to_owned(),
            not_here: given.get(place).is_none() && out(place),
            chosen: given.get(place).map(|one| Chosen {
                title: one.title.clone(),
                at: shown(&one.at),
                state: ground.computer().stands(one).state,
                brings: one.uses.contains(&PlaceUse::In),
                endings: match union.ways.back {
                    true => one.endings.clone(),
                    false => Vec::new(),
                },
            }),
        })
        .collect()
}

/// The ways one of its places lacks a permission for: what a file that waits for it says by itself, and what is added to
/// any other.
fn short(ground: &Ground<'_>, by: &Whose, union: &Union) -> Vec<(&'static str, &'static str)> {
    let all = union.to.iter();
    let all: Vec<Ways> = all
        .map(|to| ground.short(by, &to.place, union.ways))
        .collect();
    let out = all
        .iter()
        .any(|one| one.out)
        .then_some(("notOut", "outOff"));
    let back = all
        .iter()
        .any(|one| one.back)
        .then_some(("notBack", "backOff"));
    out.into_iter().chain(back).collect()
}

type Pauses = BTreeMap<(Option<String>, Option<String>), Vec<By>>;

/// The new file a pause is of, if it is of one.
type NewOf<'a, 'b> = &'b dyn Fn(&Pause) -> Option<&'a Path>;

/// Each with all who said it, as the person lets go on what both paused at once.
fn pauses(looked: &Looked, set: &Set<'_>, (book, new): (&Book, NewOf<'_, '_>)) -> Pauses {
    let mut all = Pauses::new();
    for (one, person) in book.pauses_of(&set.name()) {
        let Pause { doc, place, .. } = one;
        let by = match person {
            true => By::Person,
            false => By::Plugin,
        };
        let doc = match doc {
            // One that is gone has nothing left to go on.
            Some(doc) if Of::key_in(doc, set.whose).is_some() => Some(doc.clone()),
            Some(doc) => match doc.parse().ok().and_then(|id| looked.state.docs.get(&id)) {
                Some(kept) => Some(kept.file.clone()),
                None if new(one).is_some() => Some(doc.clone()),
                None => continue,
            },
            None => None,
        };
        all.entry((doc, place.clone())).or_default().push(by);
    }
    all
}

type Titled<'a> = &'a dyn Fn(&str, &Option<String>) -> Option<String>;

/// `new` is how a file with no document is called.
fn parts(
    looked: &Looked,
    union: Option<&Union>,
    (pauses, new): (Pauses, Titled<'_>),
) -> Vec<KeptPart> {
    let goes = |place: &str| {
        let mut to = union.into_iter().flat_map(|union| &union.to);
        to.any(|one| one.place == place)
    };
    pauses
        .into_iter()
        .filter(|((_, place), _)| place.as_deref().is_none_or(goes))
        .map(|((doc, place), by)| KeptPart {
            doc: doc.map(|doc| KeptDoc {
                title: match Of::key_of(&doc) {
                    Some(key) => Some(key.to_owned()),
                    None => match doc_named(&looked.state, &doc) {
                        Some(kept) => kept.title.clone(),
                        None => new(&doc, &place),
                    },
                },
                doc,
            }),
            place,
            by,
        })
        .collect()
}

struct Stood {
    word: &'static str,
    waits: bool,
    like: usize,
    files: usize,
}

impl Stood {
    fn word(word: &'static str) -> Self {
        Self {
            word,
            waits: false,
            like: 0,
            files: 0,
        }
    }

    fn whole(act: Act) -> Self {
        let (state, word) = stands(act);
        Self {
            waits: waits(state),
            ..Self::word(word)
        }
    }
}

fn waits(state: MirrorState) -> bool {
    use MirrorState as State;
    !matches!(state, State::InStep | State::Paused | State::ToWrite)
}

struct Files<'a> {
    laid: &'a Laid,
    seen: &'a [Foreseen],
    book: &'a Book,
    keys: &'a KeysHere,
}

impl Files<'_> {
    /// How the file that most needs the person stands, and how many stand like it. What was paused or put away apart is
    /// told only when there is nothing else.
    fn stood(&self, name: &str) -> Stood {
        let told = self.told(name);
        let first = |((state, _), _): &&(Stands, bool)| match state {
            MirrorState::Paused => None,
            state => Some(weight(*state)),
        };
        let Some(&((state, word), file)) = told.iter().max_by_key(first) else {
            return Stood::word("nothing");
        };
        let files = || told.iter().filter(|(_, file)| *file);
        let (like, all) = match file {
            true => (
                files().filter(|((_, one), _)| *one == word).count(),
                files().count(),
            ),
            // It is of a whole folder, whatever its files are.
            false => (0, 0),
        };
        Stood {
            word,
            waits: waits(state),
            like,
            files: all,
        }
    }

    /// What waits for the person to decide, by what names it, and the word it stands by.
    fn asked(&self, name: &str) -> Vec<(String, &'static str)> {
        let all = self.laid.due.iter().zip(self.seen);
        all.filter(|(due, _)| due.mirror == name)
            .filter(|(due, seen)| {
                mirror::waits(seen) || keys::waits(seen) || (!due.is_new() && clashes::waits(seen))
            })
            .map(|(due, seen)| (clashes::name(due.from(), seen), stands_there(seen).1))
            .collect()
    }

    fn covered(&self, name: &str) -> (usize, Vec<String>) {
        let all = self.laid.due.iter().zip(self.seen);
        let all = all.filter(|(due, _)| due.mirror == name);
        let (mut many, mut unsaid) = (0, Vec::new());
        for (due, seen) in all {
            let one = due.thing();
            many += keys::covered(self.book, &one);
            let name = clashes::name(due.from(), seen);
            if keys::stands_covered(self.book, &one, seen) && self.keys.told_nothing(&name) {
                unsaid.push(name);
            }
        }
        (many, unsaid)
    }

    /// Each with whether it is of one file alone.
    fn told(&self, name: &str) -> Vec<(Stands, bool)> {
        let (laid, book) = (self.laid, self.book);
        let (now, left) = self.seen.split_at(laid.due.len());
        let due = laid.due.iter().zip(now);
        let due = due.filter(|(due, _)| due.mirror == name);
        let held = laid.held.iter().filter(|one| one.mirror == name);
        let mut once = BTreeSet::new();
        let left = left.iter().filter_map(|one| book.row(one.spot()));
        let left = left.chain(laid.left(book)).filter(|row| {
            let of = unsigned(&row.from).map(|(by, key, _)| mirror_of(&by, key));
            of.as_deref() == Some(name) && once.insert(row.spot().key())
        });
        let whose = |(told, word): Stands, doc: Option<String>, place: Option<&str>| {
            let one = Pause {
                mirror: name.to_owned(),
                doc,
                place: place.map(str::to_owned),
            };
            match word {
                "paused" if !book.paused_by_person(&one) => (told, "pausedByIt"),
                _ => (told, word),
            }
        };
        let due = due.map(|(due, seen)| {
            let doc = Some(seen.doc.clone());
            (whose(stands_there(seen), doc, Some(&due.place)), true)
        });
        let held = held.map(|one| {
            let doc = one.doc.as_ref().map(|id| id.to_string());
            let stands = whose(stands(Act::Wait(one.why)), doc, one.place.as_deref());
            (stands, one.doc.is_some())
        });
        let left = left.map(|_| (stands(Act::Wait(Why::Behind)), true));
        due.chain(held).chain(left).collect()
    }
}

pub(super) fn record_of(session: &Mutex<Session>, id: &str) -> Answer<Installed> {
    let plugins = held(session).paths.plugins();
    tisty_plugin::approved::record(&plugins, id).ok_or_else(|| Refusal::of("gone"))
}

fn told(session: &Mutex<Session>, id: &str) -> Answer<Vec<KeptMirror>> {
    told_of(session, &record_of(session, id)?, Looked::wanted)
}

pub(crate) fn told_of(
    session: &Mutex<Session>,
    record: &Installed,
    wanted: impl FnOnce(&Looked) -> Vec<Installed>,
) -> Answer<Vec<KeptMirror>> {
    let unread = || Refusal::of("unwritable");
    crate::session::caught_up(session).map_err(|_| unread())?;
    let looked = Looked::of(session);
    let by = whose(record);
    // Looking at the folders takes a while, and most plugins keep nothing.
    if !looked.state.mirrors().any(|set| *set.whose == by) {
        return Ok(Vec::new());
    }
    let book = looked.book().map_err(|_| unread())?;
    let given = crate::plugins::kept::placed::read(&looked.paths.private(), &record.id)
        .map_err(|_| unread())?;
    let records = wanted(&looked);
    let all = on_this_computer(|on| {
        let ground = Ground::of(
            on,
            &looked.paths,
            (as_it_stands, &records),
            named(&looked.state),
        );
        kept(&looked, &ground, record, &given, &book)
    });
    all.ok_or_else(unread)
}

/// The mirrors of one plugin and how each stands here, for its settings.
#[tauri::command(async)]
pub fn plugin_mirrors_kept(
    window: tauri::WebviewWindow,
    id: String,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Vec<KeptMirror>> {
    crate::plugins::running::setup::main_or_its_own(&window, &id)?;
    told(&session, &id)
}

/// What of a mirror: all of it, or one document or one place alone.
#[derive(Debug, serde::Deserialize)]
pub struct Part {
    pub(super) mirror: String,
    pub(super) doc: Option<String>,
    pub(super) place: Option<String>,
}

/// Whether it is as they said, and no other pause holds it still.
pub(crate) fn says_so(
    session: &Mutex<Session>,
    record: &Installed,
    what: Part,
    paused: bool,
) -> Answer<bool> {
    let plugin = &StandsNow::of(record);
    if let Some(one) = unborn::left(&Looked::of(session), plugin, &what) {
        return unborn::leave(session, plugin, (one, paused));
    }
    let mut asked = json!({ "mirror": what.mirror, "paused": paused });
    if let Some(doc) = what.doc {
        asked["of"] = match Of::key_in(&doc, &whose(record)) {
            Some(key) => json!({ "own": key }),
            None => json!({ "doc": doc }),
        };
    }
    if let Some(place) = what.place {
        asked["place"] = place.into();
    }
    let asked: MirrorPause = serde_json::from_value(asked).map_err(|_| Refusal::of("gone"))?;
    let done = pausing::pause(session, plugin, &asked, Who::Person);
    done.map(|told| told == Outcome::Done)
        .map_err(|why| unkept(&why))
}

pub(super) fn unkept(why: &Fault) -> Refusal {
    Refusal::of(match why.why {
        Refused::Missing => "gone",
        _ => "unwritable",
    })
}

/// The person pauses it or lets it go on, on this computer alone.
#[tauri::command(async)]
pub fn plugin_mirror_pause(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    what: Part,
    paused: bool,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<bool> {
    crate::plugins::running::setup::main_or_its_own(&window, &id)?;
    let record = record_of(&session, &id)?;
    crate::session::caught_up(&session).map_err(|_| Refusal::of("unwritable"))?;
    let (mirror, place) = (what.mirror.clone(), what.place.clone());
    let so = says_so(&session, &record, what, paused)?;
    let (mirror, place) = (Some(mirror.as_str()), place.as_deref());
    let switched = match paused {
        true => Ok(()),
        false => agents_switched::resumed(&app, &session, &id, &LetGo { mirror, place }),
    };
    moved(&app, MIRROR, Some(&id));
    crate::plugins::kept::mirrors::waking::noted(&app);
    switched.map(|()| so)
}

#[cfg(test)]
#[path = "in_settings_test.rs"]
mod tests;
