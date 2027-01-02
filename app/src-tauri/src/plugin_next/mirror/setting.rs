//! What a plugin asks to keep the same: what it would do is worked out on a copy, shown to the person, and kept only if
//! all they said yes to still stands.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use jiff::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};
use tauri::Manager;
use tisty_core::State;
use tisty_core::api::syncing::mirror::{
    Act, Book, Due, Foreseen, Grant, Laid, Lands, Of, Piece, Spot, Thing as Kept, Union, Unset,
    Ways, Why, foresee, named as mirror_of, signed, unsigned,
};
use tisty_core::event::{Op, Whose};
use tisty_core::model::{DocId, FolderId};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::files::PlaceUse;
use tisty_plugin::calls::mirror::{
    FilePart, MirrorChange, MirrorDoes, MirrorSet, MirrorWay, MirrorsSet,
};
use tisty_plugin::calls::things::Outcome;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::MIRROR;
use ulid::Ulid;

use super::asked::part_of;
use super::here::{Ground, named};
use super::list::{Looked, says, thing, to, word_of};
use super::naming::{self, ShownScript};
use crate::plugin_next::live::moved;
use crate::plugins::door::mirrors::StandsNow;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::mirrors::Mirrored;
use crate::plugins::kept::placed::standing::{Here as Computer, on_this_computer, shown};
use crate::plugins::kept::synced::whose;
use crate::unfinished::Unfinished;
use crate::{Answer, Refusal, Session, held};

/// The one the log keeps the mirrors in, whose day is apart from what a plugin keeps for itself.
const DRAWER: &str = tisty_core::api::syncing::mirror::DRAWER;
/// How many changes one answer tells, and how many files the person is shown by name.
const MOST_TOLD: usize = 200;
/// It is in the log, and this computer could not write down the yes.
const HALF: &str = "mirrorsHalf";

/// What the person is being asked, by plugin.
#[derive(Default)]
pub struct Setting(Mutex<BTreeMap<String, Sheet>>);

impl Setting {
    fn sheets(&self) -> MutexGuard<'_, BTreeMap<String, Sheet>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub type Asked = Vec<(String, Union)>;

/// One question to the person, and all that has to stand as it was for their yes to count.
#[derive(Debug, Clone)]
struct Sheet {
    ticket: String,
    /// The plugin and all it may do when it asked.
    record: Installed,
    window: String,
    all: Asked,
    /// What each said before, or nothing when it is new.
    were: Vec<Option<String>>,
    /// Where each place was shown to lead.
    roots: BTreeMap<String, PathBuf>,
    /// Where in Tisty what each one brings goes, once the person chose it.
    lands: Landing,
}

type Landing = Vec<Option<Lands>>;

impl Sheet {
    /// With the folder the person chose for each, in their order. None at all is said for one that chose nothing.
    fn landing(mut self, chosen: Vec<Option<FolderId>>) -> Self {
        let chosen = chosen.into_iter().map(|folder| Some(Lands { folder }));
        let chosen = chosen.chain(std::iter::repeat(None));
        let all = self.all.iter().zip(chosen);
        self.lands = all
            .map(|((_, union), one)| one.filter(|_| union.only_comes()))
            .collect();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub sheet: String,
    pub mirrors: Vec<ShownMirror>,
    /// What there is to tell the plugin when nothing has to be asked: it only tried, or the person said yes to it before.
    pub done: Option<MirrorsSet>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMirror {
    pub way: MirrorWay,
    pub asks: Ways,
    pub first: bool,
    /// Its plugin writes the files in a form of its own, and not as the documents say.
    pub shaped: bool,
    pub of: ShownOf,
    /// How many documents it takes now, and how many files they are kept in.
    pub docs: usize,
    pub files: usize,
    pub places: Vec<ShownPlace>,
    pub some: Vec<ShownFile>,
    /// How many files are not among those.
    pub more: usize,
    /// What the person had said yes to by the same name.
    pub was: Option<ShownWas>,
    /// Whether the files that are new in its place become documents of its folder, now and later.
    pub new: bool,
    /// The folders of Tisty it may bring to, for one that brings what is not a document yet.
    pub lands: Option<ShownLands>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShownLands {
    pub folders: Vec<ShownFolder>,
    /// Whether it may leave them in no folder.
    pub root: bool,
    /// The one the person chose before.
    pub chosen: Option<Lands>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShownFolder {
    pub id: FolderId,
    /// Its name after those of the folders it is in.
    pub path: String,
}

/// Which documents, by what the person calls them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownOf {
    /// Nothing for one with no title.
    pub titles: Vec<Option<String>>,
    /// What the plugin keeps for itself, by its own names.
    pub own: Vec<String>,
    pub folder: Option<Called>,
    pub under: Option<Called>,
    pub kinds: Vec<String>,
    pub tags: Value,
    pub fields: Value,
    pub made_here: bool,
    /// Only those of some computers.
    pub computers: bool,
}

/// What limits a mirror, with its name or with none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Called {
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShownTarget {
    /// The file, with the names of what each document fills in.
    pub path: String,
    /// The words the plugin puts on top of every file.
    pub head: Option<String>,
    /// The only piece of the file it keeps.
    pub part: Option<FilePart>,
    /// Those that piece may call.
    pub scripts: Vec<ShownScript>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShownPlace {
    pub title: String,
    pub at: String,
    pub to: Vec<ShownTarget>,
    /// Of the files that come from it, when it is not of all.
    pub endings: Vec<String>,
    /// Whether the person had not said yes to it in this mirror.
    pub fresh: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownFile {
    pub title: Option<String>,
    pub at: String,
    pub part: Option<FilePart>,
    pub does: ShownDoes,
    /// Why it waits, in the person's words.
    pub said: Option<String>,
    /// Whether another program obeys it or runs it.
    pub taken: Option<PlaceUse>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ShownDoes {
    Makes,
    Changes,
    Adopts,
    Brings,
    Joins,
    Removes,
    Waits,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShownWas {
    pub docs: usize,
    /// The places it goes to no more. Nothing for one the person took back.
    pub gone: Vec<Option<ShownGone>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShownGone {
    pub title: String,
    pub at: String,
}

/// All that would come of it, with nothing written.
pub struct Tried {
    mirrors: Vec<ShownMirror>,
    changes: Vec<Told>,
    more: bool,
    roots: BTreeMap<String, PathBuf>,
    were: Vec<Option<String>>,
    lands: Landing,
    /// Whether the person already said yes on this computer to the very same.
    agreed: bool,
}

/// One change, and whether its file was there with no mirror keeping it and the plugin may not know of those: that is
/// told only once the person said yes.
pub struct Told {
    pub change: MirrorChange,
    hushed: bool,
}

/// What `mirror.set` looks up before the person is shown anything.
pub fn ask(
    session: &Mutex<Session>,
    setting: &Setting,
    record: &Installed,
    window: &str,
    asked: MirrorSet,
    tries: Tries<'_>,
) -> Result<Shown, Fault> {
    let looked = Looked::of(session);
    let all: Asked = asked
        .mirrors
        .into_iter()
        .map(|one| {
            let given = one.mirror.0.as_ref().map(|key| key.as_str().to_owned());
            let key = given.unwrap_or_else(|| Ulid::generate().to_string().to_lowercase());
            Ok((key, super::union(&looked, record, one)?))
        })
        .collect::<Result<_, Fault>>()?;
    let tried = tries(&looked, record, &all)?;
    let only = asked.r#try.0 == Some(true);
    if only || tried.agreed {
        let mirrors = match only {
            true => Vec::new(),
            false => all.into_iter().map(|(key, _)| key).collect(),
        };
        return Ok(Shown {
            sheet: String::new(),
            mirrors: Vec::new(),
            done: Some(done(mirrors, tried.changes, tried.more, only)),
        });
    }
    let ticket = Ulid::generate().to_string();
    let sheet = Sheet {
        ticket: ticket.clone(),
        record: record.clone(),
        window: window.to_owned(),
        all,
        were: tried.were,
        roots: tried.roots,
        lands: tried.lands,
    };
    setting.sheets().insert(record.id.clone(), sheet);
    Ok(Shown {
        sheet: ticket,
        mirrors: tried.mirrors,
        done: None,
    })
}

/// Looks at the places as they are now, apart so a test can say what is on the computer.
type Tries<'a> = &'a dyn Fn(&Looked, &Installed, &Asked) -> Result<Tried, Fault>;

pub fn on_this_one(looked: &Looked, record: &Installed, all: &Asked) -> Result<Tried, Fault> {
    on_this_computer(|on| tried(looked, on, record, all)).ok_or(Refused::Failed)?
}

fn done(mirrors: Vec<String>, changes: Vec<Told>, more: bool, only: bool) -> MirrorsSet {
    let all = changes.len();
    let told = changes.into_iter().filter(|one| !(only && one.hushed));
    let changes: Vec<_> = told.map(|one| one.change).collect();
    let more = more || changes.len() < all;
    MirrorsSet {
        answer: Outcome::Done,
        mirrors,
        changes,
        more,
    }
}

fn tried(
    looked: &Looked,
    on: &Computer<'_>,
    record: &Installed,
    all: &Asked,
) -> Result<Tried, Fault> {
    let now = Timestamp::now();
    let (state, by) = (&looked.state, whose(record));
    let ops = mirroring(state, &looked.here, now, record, all)?;
    let then = state.as_if(&looked.here, now, &ops);
    let before = looked.book()?;
    let names: Vec<String> = all.iter().map(|(key, _)| mirror_of(&by, key)).collect();
    let prints = prints(&then, &names);
    let were: Vec<_> = {
        let were = self::prints(state, &names);
        names.iter().map(|name| were.get(name).cloned()).collect()
    };
    let records = looked.records(record);
    // Those it goes to no more are named to the person too.
    let both = named(&then).into_iter().chain(named(state)).collect();
    let ground = Ground::of(on, &looked.paths, &records, both);
    let roots = roots(&ground, &by, all);
    // A yes from before is not enough by itself: another computer may have set something else meanwhile, or a place may
    // lead elsewhere now.
    let led = |name: &str, union: &Union, grant: &Grant| {
        reaches_all(grant, union, &roots, &|place| before.left_out(name, place))
    };
    let agreed = ops.is_empty()
        && names.iter().zip(all).all(|(name, (_, union))| {
            let grant = prints.get(name).and_then(|one| before.granted(name, one));
            let chosen = |grant: &Grant| {
                !union.only_comes()
                    || grant
                        .lands
                        .is_some_and(|one| StandsNow::of(record).brings_to(&then, one))
            };
            grant.is_some_and(|grant| led(name, union, grant) && chosen(grant))
        });
    let lands: Landing = (names.iter().zip(all))
        .map(|(name, (_, union))| {
            let was = before.lands_of(name).filter(|_| union.only_comes());
            was.filter(|one| StandsNow::of(record).brings_to(&then, *one))
        })
        .collect();
    let book = granted(before.clone(), &prints, &names, (all, &roots, &lands));
    let laid = ground.laid(&then, &looked.here, &book);
    let unions = all.iter().map(|(_, union)| union);
    let mine: BTreeMap<String, &Union> = names.iter().cloned().zip(unions).collect();
    let names = holds(record, super::DOCS);
    let told = |place: &str| ground.reads_all(&by, place);
    refused(&laid, &mine, (names, &told), &|union, place| {
        ground.gives(&by, place, union.ways)
    })?;
    let things: Vec<Kept<'_>> = laid.due.iter().map(|one| one.thing()).collect();
    let seen = foresee(&looked.home(), &book, &things);
    // That two go to one file tells that they say the same, so to who may not read them it is only shown to the person.
    if names && shares(&laid, &mine) {
        return Err(Refused::Full.into());
    }
    let mut mirrors = Vec::new();
    // Every document is read for it, so it is done once.
    let laid_before = std::cell::LazyCell::new(|| ground.laid(state, &looked.here, &before));
    for ((key, union), chosen) in all.iter().zip(&lands) {
        let name = mirror_of(&by, key);
        let old = state.mirrors().find(|one| one.name() == name);
        let was = old.and_then(|one| {
            let grant = before.granted(&name, &one.print())?;
            Some((one.union?, grant))
        });
        // What the person tightened before goes on, so it is what they are told.
        let kept = prints.get(&name).and_then(|one| book.granted(&name, one));
        let (asks, first) = kept.map_or((union.asks, union.first), |one| one.asks(union));
        let mut some = files(looked, &ground, &laid, &seen, (&book, &name));
        let there = some.iter().filter(|one| one.does != ShownDoes::Removes);
        let many = there.map(|one| &one.at).collect::<BTreeSet<_>>().len();
        let more = some.len().saturating_sub(MOST_TOLD);
        some.truncate(MOST_TOLD);
        mirrors.push(ShownMirror {
            way: way(union.ways),
            asks,
            first,
            shaped: union.shaped.is_some(),
            of: of(state, union),
            docs: laid.docs_of(&name, union, &then),
            files: many,
            places: places(
                (&ground, &looked.paths.plugins()),
                record,
                union,
                was.as_ref(),
            ),
            some,
            more,
            new: union.bears(),
            lands: (union.only_comes()).then(|| landing(&then, record, *chosen)),
            was: was.map(|was| ShownWas {
                docs: laid_before.docs_of(&name, &was.0, state),
                gone: gone(looked, record, &was.0, union),
            }),
        });
    }
    // Whoever may not read there is told that there may be more, whether there is anything or not.
    let hushed = all.iter().any(|(_, union)| {
        let mut to = union.to.iter();
        union.comes && to.any(|one| !told(&one.place))
    });
    let (changes, more) = match names {
        true => changes(looked, &ground, record, &laid, &seen, (&book, &mine)),
        false => unnamed(looked, &ground, record, &laid, &mine),
    };
    let more = more || hushed;
    Ok(Tried {
        mirrors,
        changes,
        more,
        roots,
        were,
        lands,
        agreed,
    })
}

fn landing(state: &State, record: &Installed, chosen: Option<Lands>) -> ShownLands {
    let path = |id: FolderId| {
        let mut names = Vec::new();
        let mut at = Some(id);
        while let Some(one) = at.and_then(|id| state.folders.get(&id)) {
            names.push(one.name.as_str());
            at = one.parent.filter(|_| names.len() <= state.folders.len());
        }
        names.reverse();
        names.join(" / ")
    };
    let open = |id: &FolderId| StandsNow::of(record).brings_to(state, Lands { folder: Some(*id) });
    let all = state.folders.keys().copied().filter(open);
    let mut folders: Vec<_> = (all.map(|id| ShownFolder { id, path: path(id) })).collect();
    folders.sort_by_cached_key(|one| (one.path.to_lowercase(), one.id));
    ShownLands {
        folders,
        root: StandsNow::of(record).brings_to(state, Lands::default()),
        chosen,
    }
}

fn mirroring(
    state: &State,
    here: &tisty_core::event::DeviceId,
    now: Timestamp,
    record: &Installed,
    all: &Asked,
) -> Result<Vec<Op>, Fault> {
    let asked = all
        .iter()
        .map(|(key, union)| (key.clone(), Some(union.clone())))
        .collect();
    state
        .mirroring(here, now, &whose(record), asked)
        .map_err(|why| match why {
            Unset::Kept(why) => crate::plugins::kept::stored::refused(why, now),
            why => super::asked::unset(&why),
        })
}

/// Where each of their places leads on this computer, for those that lead somewhere.
fn roots(ground: &Ground<'_>, by: &Whose, all: &Asked) -> BTreeMap<String, PathBuf> {
    let to = all.iter().flat_map(|(_, union)| &union.to);
    to.filter_map(|one| Some((one.place.clone(), ground.root(by, &one.place)?)))
        .collect()
}

/// The places of a mirror with no yes of the person in force on this computer, when its plugin setting it again as it is
/// would have them asked.
pub fn unagreed(
    looked: &Looked,
    ground: &Ground<'_>,
    record: &Installed,
    book: &Book,
    (key, print, union): (&str, &str, &Union),
) -> BTreeSet<String> {
    let (state, by) = (&looked.state, whose(record));
    let name = mirror_of(&by, key);
    let grant = book.granted(&name, print);
    let all = vec![(key.to_owned(), union.clone())];
    let roots = roots(ground, &by, &all);
    let lands = book.lands_of(&name).filter(|_| union.only_comes());
    let lands = lands.filter(|one| StandsNow::of(record).brings_to(state, *one));
    let agreed = |(place, root): (&String, &PathBuf)| {
        let chosen = |one: &Grant| one.lands.is_none() || lands.is_some();
        grant.is_some_and(|one| one.reaches(place, root) && chosen(one))
    };
    let lacks: BTreeSet<String> = (roots.iter().filter(|one| !agreed(*one)))
        .map(|(place, _)| place.clone())
        .collect();
    if lacks.is_empty() || !super::settable(looked, record, union) {
        return BTreeSet::new();
    }
    let prints = BTreeMap::from([(name.clone(), print.to_owned())]);
    let names = [name.clone()];
    let then = granted(book.clone(), &prints, &names, (&all, &roots, &vec![lands]));
    let laid = ground.laid(state, &looked.here, &then);
    let mine = BTreeMap::from([(name, union)]);
    let reads = holds(record, super::DOCS);
    let told = |place: &str| ground.reads_all(&by, place);
    let gives = |union: &Union, place: &str| ground.gives(&by, place, union.ways);
    let asks = refused(&laid, &mine, (reads, &told), &gives).is_ok();
    match asks && !(reads && shares(&laid, &mine)) {
        true => lacks,
        false => BTreeSet::new(),
    }
}

fn prints(state: &State, names: &[String]) -> BTreeMap<String, String> {
    let all = state.mirrors().map(|one| (one.name(), one.print()));
    all.filter(|(name, _)| names.contains(name)).collect()
}

/// Whether the yes was for where each of its places leads now. One the person left out of this computer leads nowhere.
fn reaches_all(
    grant: &Grant,
    union: &Union,
    roots: &BTreeMap<String, PathBuf>,
    left_out: &dyn Fn(&str) -> bool,
) -> bool {
    union.to.iter().all(|one| match roots.get(&one.place) {
        Some(root) => grant.reaches(&one.place, root),
        None => left_out(&one.place),
    })
}

/// The yes to each as it reads now, and to each of its places where it leads now.
fn granted(
    mut book: Book,
    prints: &BTreeMap<String, String>,
    names: &[String],
    (all, roots, lands): (&Asked, &BTreeMap<String, PathBuf>, &Landing),
) -> Book {
    for ((name, (_, union)), lands) in names.iter().zip(all).zip(lands) {
        let Some(print) = prints.get(name) else {
            continue;
        };
        // One said yes to already keeps what the person loosened in it, unless it leads elsewhere now.
        let had = book.granted(name, print).cloned();
        let had = had
            .filter(|grant| reaches_all(grant, union, roots, &|place| book.left_out(name, place)));
        let asking = match &had {
            Some(one) => one.asking,
            None => book.stricter(name, union),
        };
        let to = union.to.iter().map(|one| &one.place);
        let grant = Grant {
            said: print.clone(),
            hands: had.map(|one| one.hands).unwrap_or_default(),
            roots: to
                .filter_map(|place| Some((place.clone(), roots.get(place)?.clone())))
                .collect(),
            lands: *lands,
            asking,
        };
        book.grant(name, Some(grant));
    }
    book
}

/// What keeps the whole of it from being set. Of a filter, one document that cannot go only waits: its title may be any.
fn refused(
    laid: &Laid,
    mine: &BTreeMap<String, &Union>,
    (names, reads): (bool, &dyn Fn(&str) -> bool),
    gives: &dyn Fn(&Union, &str) -> Result<(), Why>,
) -> Result<(), Fault> {
    // One that the document names would tell what it says.
    let told = |union: &Union, place: &str| {
        let mut to = union.to.iter().filter(|one| one.place == place);
        names || to.all(|one| !one.at.contains('{'))
    };
    for (name, union) in mine {
        let out = |place: &str| {
            let mut all = laid.held.iter().filter(|one| one.why == Why::NotHere);
            all.any(|one| one.mirror == *name && one.place.as_deref() == Some(place))
        };
        if !union.to.is_empty() && union.to.iter().all(|one| out(&one.place)) {
            return Err(Refused::Missing.into());
        }
        // Going one way alone is for what is taken back later, and never what they are asked for.
        if (union.to.iter()).any(|one| gives(union, &one.place) == Err(Why::Unagreed)) {
            return Err(Refused::Missing.into());
        }
    }
    for one in &laid.due {
        let union = mine
            .get(&one.mirror)
            .filter(|_| one.short() != Ways::default());
        if union.is_some_and(|union| names_each(union) && told(union, &one.place)) {
            return Err(Refused::Unfit.into());
        }
    }
    for one in &laid.held {
        let Some((union, place)) = mine.get(&one.mirror).zip(one.place.as_ref()) else {
            continue;
        };
        if one.why == Why::NotHere {
            continue;
        }
        // What there is under a name, or how much, is nobody's to find out by asking: the person sees it, and says.
        let looked = matches!(
            one.why,
            Why::NoPlace | Why::Shut | Why::Barred | Why::Linked | Why::TooBig | Why::Failed
        );
        if union.comes && looked && one.doc.is_none() && !reads(place) {
            continue;
        }
        let why = match (one.why, one.doc.as_ref()) {
            (Why::NoPlace | Why::Moved | Why::Shut | Why::Failed, None) => Refused::Barred,
            (Why::TooBig, None) => Refused::TooBig,
            (_, None) => Refused::Missing,
            (Why::Barred | Why::Unagreed | Why::Astray | Why::Connects, Some(_))
                if names_each(union) && told(union, place) =>
            {
                Refused::Unfit
            }
            _ => continue,
        };
        return Err(why.into());
    }
    Ok(())
}

/// Whether it says each thing it takes by its name.
fn names_each(union: &Union) -> bool {
    !(union.of.docs.is_empty() && union.own.is_empty())
}

/// Whether some other mirror already takes a document to one of its files, or to the same piece of it. By the names
/// alone, whatever is there.
fn shares(laid: &Laid, mine: &BTreeMap<String, &Union>) -> bool {
    let (its, others): (Vec<&Due>, Vec<&Due>) =
        (laid.due.iter()).partition(|one| mine.contains_key(&one.mirror));
    let file = |one: &Due| Spot::from(one.at()).name();
    let (mut any, mut whole, mut spots) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for one in others {
        any.insert(file(one));
        match one.part() {
            Some(_) => spots.insert(one.thing().spot().name()),
            None => whole.insert(file(one)),
        };
    }
    its.into_iter().any(|one| match one.part() {
        Some(_) => whole.contains(&file(one)) || spots.contains(&one.thing().spot().name()),
        None => any.contains(&file(one)),
    })
}

/// Every file of one mirror as the person is shown it: first what another program obeys or runs, then what goes away and
/// what waits.
fn files(
    looked: &Looked,
    ground: &Ground<'_>,
    laid: &Laid,
    seen: &[Foreseen],
    (book, name): (&Book, &str),
) -> Vec<ShownFile> {
    let (now, left) = seen.split_at(laid.due.len());
    let due = laid.due.iter().zip(now);
    let due = due.filter(|(due, _)| due.mirror == name);
    let due = due.map(|(due, one)| (due.from().to_owned(), one));
    let left = left.iter().filter_map(|one| {
        let from = &book.row(one.spot())?.from;
        let (by, key, _) = unsigned(from)?;
        (mirror_of(&by, key) == name).then(|| (from.clone(), one))
    });
    let taken = |from: &str, at: &Path| {
        let (by, _, place) = unsigned(from)?;
        ground.taken(&by, place, at)
    };
    let mut all: Vec<_> = (due.chain(left))
        .map(|(from, one)| {
            let there = one.there.is_some();
            let spot = (one.at.as_path(), one.part.as_ref());
            let shown = file(looked, &one.doc, spot, one.act, there);
            (taken(&from, &one.at), shown)
        })
        .collect();
    let held = laid.held.iter().filter(|one| one.mirror == name);
    all.extend(held.filter_map(|one| {
        let (at, doc) = one.at.as_deref().zip(one.doc.as_ref())?;
        let from = signed(&one.mirror, one.place.as_deref()?);
        let spot = (at, one.part.as_ref());
        let shown = file(looked, &doc.to_string(), spot, Act::Wait(one.why), false);
        // Nothing is written there, so nobody obeys it.
        let taken = taken(&from, at).filter(|_| one.why == Why::Two);
        Some((taken, shown))
    }));
    let mut all: Vec<ShownFile> = all
        .into_iter()
        .map(|(taken, one)| ShownFile { taken, ..one })
        .collect();
    all.sort_by(|a, b| {
        let first = |one: &ShownFile| {
            let goes = match one.does {
                ShownDoes::Removes => 0,
                ShownDoes::Waits => 1,
                _ => 2,
            };
            (one.taken.is_none(), goes)
        };
        first(a).cmp(&first(b)).then_with(|| a.at.cmp(&b.at))
    });
    all
}

pub fn way(ways: Ways) -> MirrorWay {
    match (ways.out, ways.back) {
        (true, false) => MirrorWay::Out,
        (false, true) => MirrorWay::In,
        _ => MirrorWay::Both,
    }
}

pub fn of(state: &State, union: &Union) -> ShownOf {
    let of = &union.of;
    let title = |id: &DocId| state.docs.get(id)?.title.clone();
    let folder = |id| state.folders.get(id).map(|one| one.name.clone());
    ShownOf {
        titles: of.docs.iter().map(title).collect(),
        own: union.own.iter().cloned().collect(),
        folder: of.folder.as_ref().map(|id| Called { title: folder(id) }),
        under: of.parent.as_ref().map(|id| Called { title: title(id) }),
        kinds: of.kinds.iter().cloned().collect(),
        tags: json!(of.tags),
        fields: json!(of.fields),
        made_here: of.made_here,
        computers: !of.computers.is_empty(),
    }
}

fn places(
    (ground, home): (&Ground<'_>, &Path),
    record: &Installed,
    union: &Union,
    was: Option<&(Union, &Grant)>,
) -> Vec<ShownPlace> {
    let mut seen = BTreeSet::new();
    let all = union.to.iter().filter(|one| seen.insert(&one.place));
    all.filter_map(|one| {
        let (title, root) = ground.called(&whose(record), &one.place)?;
        let known = |(was, grant): &(Union, &Grant)| {
            was.to.iter().any(|old| old.place == one.place) && grant.reaches(&one.place, &root)
        };
        Some(ShownPlace {
            title,
            at: shown(&root),
            to: targets((home, record), union, &one.place),
            endings: match union.ways.back {
                true => ground.endings(&whose(record), &one.place),
                false => Vec::new(),
            },
            fresh: was.is_some_and(|was| !known(was)),
        })
    })
    .collect()
}

fn targets((home, record): (&Path, &Installed), union: &Union, place: &str) -> Vec<ShownTarget> {
    let all = union.to.iter().filter(|one| one.place == place);
    all.map(|one| ShownTarget {
        path: one.at.clone(),
        head: one.form.head.clone(),
        part: one.part.as_ref().and_then(part_of),
        scripts: naming::shown(home, record, &one.calls),
    })
    .collect()
}

// A plugin may have had a say in the name of a place, so it never goes without its path.
fn gone(looked: &Looked, record: &Installed, was: &Union, now: &Union) -> Vec<Option<ShownGone>> {
    let still: BTreeSet<&str> = now.to.iter().map(|one| one.place.as_str()).collect();
    let left: BTreeSet<&str> = (was.to.iter())
        .map(|one| one.place.as_str())
        .filter(|one| !still.contains(one))
        .collect();
    let given =
        crate::plugins::kept::placed::read(&looked.paths.private(), &record.id).unwrap_or_default();
    let named = |place: &str| {
        given.get(place).map(|one| ShownGone {
            title: one.title.clone(),
            at: shown(&one.at),
        })
    };
    left.into_iter().map(named).collect()
}

fn file(
    looked: &Looked,
    doc: &str,
    (at, part): (&Path, Option<&Piece>),
    act: Act,
    there: bool,
) -> ShownFile {
    let does = match act {
        Act::Write if !there => ShownDoes::Makes,
        Act::Write => ShownDoes::Changes,
        Act::Rest | Act::Note => ShownDoes::Adopts,
        Act::Bring => ShownDoes::Brings,
        Act::Weave => ShownDoes::Joins,
        Act::Leave => ShownDoes::Removes,
        Act::Wait(_) => ShownDoes::Waits,
    };
    let word = match act {
        Act::Wait(Why::Unagreed) => "notGiven",
        _ => word_of(act, part),
    };
    ShownFile {
        title: looked.titled(doc),
        at: shown(at),
        part: part.and_then(part_of),
        does,
        said: (does == ShownDoes::Waits).then(|| says(looked.lang, word)),
        taken: None,
    }
}

/// What is told to who may not read documents: that each waits in each place, the same whatever it says.
pub fn unnamed(
    looked: &Looked,
    ground: &Ground<'_>,
    record: &Installed,
    laid: &Laid,
    mine: &BTreeMap<String, &Union>,
) -> (Vec<Told>, bool) {
    let due = laid.due.iter();
    let due = due.map(|one| {
        (
            &one.mirror,
            (!one.is_new()).then_some(&one.id),
            one.place.as_str(),
        )
    });
    let held = laid.held.iter().filter_map(|one| {
        let (doc, place) = one.doc.as_ref().zip(one.place.as_deref())?;
        Some((
            &one.mirror,
            Some(doc).filter(|doc| !unborn(looked, doc)),
            place,
        ))
    });
    let all: BTreeSet<(Option<&Of>, &str)> = (due.chain(held))
        .filter(|(mirror, _, _)| mine.contains_key(*mirror))
        .map(|(_, doc, place)| (doc, place))
        .collect();
    let all: Vec<_> = (all.into_iter())
        .filter_map(|(doc, place)| {
            // A file that is no document yet is told as one more in its place.
            let of = match doc {
                Some(doc) => Some(thing(&looked.state, record, &doc.to_string())?),
                None => None,
            };
            let hushed = of.is_none() && !ground.reads_all(&whose(record), place);
            let change = MirrorChange {
                of,
                to: to(record, place, None, None)?,
                does: MirrorDoes::Wait,
            };
            Some(Told { change, hushed })
        })
        .collect();
    let more = all.len() > MOST_TOLD;
    (all.into_iter().take(MOST_TOLD).collect(), more)
}

/// What the plugin is told of it. What only a look at the file says is for who may read there: any other is told that it
/// waits, whatever is there, and never which ones Tisty had written.
pub fn changes(
    looked: &Looked,
    ground: &Ground<'_>,
    record: &Installed,
    laid: &Laid,
    seen: &[Foreseen],
    (book, mine): (&Book, &BTreeMap<String, &Union>),
) -> (Vec<Told>, bool) {
    let by = whose(record);
    let mut all = BTreeMap::new();
    let mut put =
        |spot: (&str, &Path, Option<&Piece>), (place, came): (&str, bool), does, there| {
            let (doc, at, part) = spot;
            let reads = ground.reads(&by, place, at);
            let does = match reads {
                true => does,
                false => Some(MirrorDoes::Wait),
            };
            let root = ground.root(&by, place);
            // What came may be where the plugin sees nothing, and then only its file is told.
            let of = thing(&looked.state, record, doc);
            let of = of.map(Some).or_else(|| came.then_some(None));
            let unkept = there && book.row(Spot::of(at, part, doc)).is_none();
            let hushed = unkept && reads && !ground.reads_all(&by, place);
            if let Some(((does, of), to)) =
                does.zip(of)
                    .zip(to(record, place, root.as_deref(), Some(at)))
            {
                let key = (
                    doc.to_owned(),
                    place.to_owned(),
                    at.to_owned(),
                    part.cloned(),
                );
                all.insert(
                    key,
                    Told {
                        change: MirrorChange { of, to, does },
                        hushed,
                    },
                );
            }
        };
    let (now, left) = seen.split_at(laid.due.len());
    for (due, one) in laid.due.iter().zip(now) {
        if mine.contains_key(&due.mirror) {
            let spot = (one.doc.as_str(), one.at.as_path(), one.part.as_ref());
            let does = match does(one) {
                Some(MirrorDoes::Change) if due.is_new() => Some(MirrorDoes::Create),
                does => does,
            };
            put(spot, (&due.place, due.came()), does, one.there.is_some());
        }
    }
    for one in &laid.held {
        let known = one.at.as_deref().zip(one.place.as_deref());
        let known = known.zip(one.doc.as_ref());
        if let Some(((at, place), doc)) = known.filter(|_| mine.contains_key(&one.mirror)) {
            let new = unborn(looked, doc);
            let doc = doc.to_string();
            let spot = (doc.as_str(), at, one.part.as_ref());
            put(spot, (place, new), Some(MirrorDoes::Wait), new);
        }
    }
    for one in left {
        let from = book.row(one.spot()).and_then(|row| unsigned(&row.from));
        if let Some((_, _, place)) = from.filter(|(of, key, place)| {
            mine.contains_key(&mirror_of(of, key)) && ground.reads(of, place, &one.at)
        }) {
            let spot = (one.doc.as_str(), one.at.as_path(), one.part.as_ref());
            put(spot, (place, false), does(one), false);
        }
    }
    let more = all.len() > MOST_TOLD;
    (all.into_values().take(MOST_TOLD).collect(), more)
}

/// Whether there is no document of it yet, as with a new file that waits.
fn unborn(looked: &Looked, one: &Of) -> bool {
    one.doc()
        .is_some_and(|id| !looked.state.docs.contains_key(&id))
}

fn does(one: &Foreseen) -> Option<MirrorDoes> {
    Some(match one.act {
        Act::Rest => return None,
        Act::Write if one.there.is_none() => MirrorDoes::Create,
        Act::Write | Act::Bring | Act::Weave => MirrorDoes::Change,
        Act::Note => MirrorDoes::Adopt,
        Act::Leave => MirrorDoes::Remove,
        Act::Wait(_) => MirrorDoes::Wait,
    })
}

/// The person's yes: to what this sheet showed them, and to nothing that changed since.
#[tauri::command(async)]
pub fn plugin_mirrored_yes(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    sheet: String,
    lands: Vec<Option<FolderId>>,
) -> Answer<MirrorsSet> {
    let record = || approved.record(&id).ok_or_else(|| Refusal::of("stopped"));
    let setting = app.state::<Setting>();
    let session = app.state::<Mutex<Session>>();
    let asked = setting
        .sheets()
        .get(&id)
        .filter(|one| one.ticket == sheet && one.window == window.label())
        .cloned()
        .ok_or_else(|| Refusal::of("stopped"))?
        .landing(lands);
    let record = record()?;
    let still = || approved.record(&id);
    // From the yes on it writes, and closing Tisty waits for that. It never waits for the question.
    let all = &crate::UNFINISHED;
    let told = agreed(
        (session.inner(), all),
        &asked,
        &record,
        &still,
        &on_this_one,
    );
    // Kept by half, it changed too.
    if told.as_ref().map_or_else(|why| why.code == HALF, |_| true) {
        moved(&app, MIRROR, Some(&id));
        crate::plugin_mirroring::noted(&app);
    }
    let told = told?;
    setting.sheets().remove(&id);
    Ok(told)
}

fn agreed(
    (session, unfinished): (&Mutex<Session>, &Unfinished),
    asked: &Sheet,
    record: &Installed,
    now: &dyn Fn() -> Option<Installed>,
    tries: Tries<'_>,
) -> Answer<MirrorsSet> {
    let _asked = unfinished.after();
    crate::plugins::kept::found::caught_up(session).map_err(|_| Refusal::of("unwritable"))?;
    let looked = Looked::of(session);
    if *record != asked.record {
        return Err(Refusal::of("stopped"));
    }
    let tried = tries(&looked, record, &asked.all).map_err(|why| {
        Refusal::of(match why.why {
            // What this computer keeps of them cannot be read: nothing changed, and asking again would not mend it.
            Refused::Failed => "unwritable",
            _ => "mirrorsChanged",
        })
    })?;
    if tried.were != asked.were || tried.roots != asked.roots {
        return Err(Refusal::of("mirrorsChanged"));
    }
    let names: Vec<String> = (asked.all.iter())
        .map(|(key, _)| mirror_of(&whose(record), key))
        .collect();
    let book = {
        let mut session = held(session);
        // The permissions and the plugin itself may have been taken back while all this was looked at.
        if now().as_ref() != Some(record) {
            return Err(Refusal::of("stopped"));
        }
        let were = prints(&session.state, &names);
        let same = names.iter().map(|name| were.get(name).cloned());
        if !same.eq(asked.were.iter().cloned()) {
            return Err(Refusal::of("mirrorsChanged"));
        }
        let mut lands = asked.all.iter().zip(&asked.lands);
        let lands = lands.all(|((_, union), one)| {
            !union.only_comes()
                || one.is_some_and(|one| StandsNow::of(record).brings_to(&session.state, one))
        });
        if !lands {
            return Err(Refusal::of("mirrorsChanged"));
        }
        let (at, by) = (Timestamp::now(), session.config.device_id.clone());
        mirroring(&session.state, &by, at, record, &asked.all)
            .and_then(|ops| {
                crate::plugins::kept::stored::keep(&mut session, record, DRAWER, at, ops)
            })
            .map_err(|why| {
                Refusal::of(match why.why {
                    Refused::Full => "mirrorsFull",
                    _ => "unwritable",
                })
            })?;
        prints(&session.state, &names)
    };
    // Cut before this, it is set and nothing moves: on this computer it still waits for a yes, and that is what is said.
    let half = || Refusal::of(HALF);
    let machine = looked.machine().ok_or_else(half)?;
    Book::change(&looked.home(), machine, |all| {
        *all = granted(
            std::mem::take(all),
            &book,
            &names,
            (&asked.all, &asked.roots, &asked.lands),
        );
    })
    .map_err(|_| half())?;
    let keys = asked.all.iter().map(|(key, _)| key.clone()).collect();
    Ok(done(keys, tried.changes, tried.more, false))
}

#[cfg(test)]
#[path = "setting_test.rs"]
pub(crate) mod tests;
