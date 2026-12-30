//! What is kept the same with what, as it travels: which documents, to which files and in which ways. Where a place is
//! and what the person let out are each computer's own, so nothing of that is said here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tisty_markdown::front;

use super::owned::{Of, Owned};
use super::route::{Astray, asked, laid};
use super::{Book, Born, Finish, Form, Grant, Row, Shape, Thing, Ways, Why};
use crate::cache::Cache;
use crate::event::{DeviceId, Op, Whose};
use crate::linked::{path_key, printed};
use crate::model::{DocId, Hand, Kept};
use crate::plugin_data::{self, Gone, Refused, Slot};
use crate::selecting::{Selected, Selection, Sight, Wanted};
use crate::{Error, State};

pub const DRAWER: &str = "mirror";
pub const MOST_AT_ONCE: usize = 50;
pub const MOST_TARGETS: usize = 20;
const LONGEST_KEY: usize = 64;
const LONGEST_FIELD: usize = 64;
// In bytes, with room left in a name for what the pattern puts around it.
const LONGEST_TITLE: usize = 160;
const TITLE: &str = "title";
const ID: &str = "id";
const LOOSE: &str = "loose:";

/// One written by a later Tisty that asks for more is not read at all: read in part, it would write something else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Union {
    pub of: Selection,
    /// Keys of what the plugin that set it keeps for itself. They only go out.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub own: BTreeSet<String>,
    pub to: Vec<Target>,
    pub ways: Ways,
    /// The ways in which the person is asked each time.
    #[serde(default, skip_serializing_if = "Ways::none")]
    pub asks: Ways,
    /// Words that were last the person's on another computer wait on this one each time.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub elsewhere: bool,
    /// Each document waits, once on each computer, before it first goes out. That yes is for every place of the union.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub first: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub born: Option<Born>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// The name of a folder, which each computer finds for itself.
    pub place: String,
    /// The file inside it, from the parts the selection took, `{title}`, `{id}`, and any field by its name.
    pub at: String,
    /// What the header of a document says for it to come here. Whole words, with no parts to take.
    #[serde(default, skip_serializing_if = "Wanted::is_empty")]
    pub when: Wanted,
    #[serde(default)]
    pub form: Shape,
}

impl Target {
    fn takes(&self, body: &str) -> bool {
        self.when.is_empty() || self.when.caught(&front::fields(body)).is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unset {
    Key,
    /// The same one twice, or two targets for one file.
    Twice,
    TooMany,
    /// It asks for nothing, so it would take every document.
    Everything,
    /// Telling which goes first says nothing about a file.
    Head,
    /// A part of the selection takes the name of one that is always there.
    Part(String),
    Targets,
    /// The fixed words of a target say how its lines end, which each file says for itself.
    Endings,
    NoWay,
    /// What a plugin keeps for itself takes nothing back.
    OnlyOut,
    /// Nothing says how a new file is, or two words say it.
    Born,
    At(Astray),
    Kept(Refused),
}

impl Union {
    // One that says nothing takes every document, so with keys of its own alone nobody looks for any.
    fn picks(&self) -> bool {
        self.own.is_empty() || self.of != Selection::default()
    }

    pub fn fits(&self) -> Result<(), Unset> {
        let of = &self.of;
        if !(self.own.iter()).all(|key| plugin_data::key_ok(key)) {
            return Err(Unset::Key);
        }
        if !self.own.is_empty() && self.ways.back {
            return Err(Unset::OnlyOut);
        }
        if self.picks()
            && of.docs.is_empty()
            && of.folder.is_none()
            && of.parent.is_none()
            && of.kinds.is_empty()
            && of.tags.is_empty()
            && of.fields.is_empty()
        {
            return Err(Unset::Everything);
        }
        if !of.head.is_empty() {
            return Err(Unset::Head);
        }
        if !(self.ways.out || self.ways.back) {
            return Err(Unset::NoWay);
        }
        if self.born.as_ref().is_some_and(|one| !one.fits()) {
            return Err(Unset::Born);
        }
        if !(1..=MOST_TARGETS).contains(&self.to.len()) {
            return Err(Unset::Targets);
        }
        let taken: BTreeSet<&str> = of.fields.names().collect();
        if let Some(one) = [TITLE, ID].into_iter().find(|one| taken.contains(one)) {
            return Err(Unset::Part(one.to_owned()));
        }
        let mut files = BTreeSet::new();
        for one in &self.to {
            if one.place.is_empty() || one.place.len() > LONGEST_KEY {
                return Err(Unset::Targets);
            }
            if !files.insert((&one.place, one.at.to_lowercase())) {
                return Err(Unset::Twice);
            }
            if (one.form.head.as_deref()).is_some_and(|head| head.contains('\r')) {
                return Err(Unset::Endings);
            }
            if let Some(part) = one.when.names().next() {
                return Err(Unset::Part(part.to_owned()));
            }
            let mut parts = BTreeMap::new();
            for name in asked(&one.at).map_err(Unset::At)? {
                if !(taken.contains(name.as_str()) || a_field(&name)) {
                    return Err(Unset::At(Astray::Without(name)));
                }
                parts.insert(name, "a".to_owned());
            }
            laid(&one.at, &parts).map_err(Unset::At)?;
        }
        Ok(())
    }
}

/// Who set it and by what name, the same on every computer. One installed by hand never passes for the published one.
pub fn named(whose: &Whose, key: &str) -> String {
    let loose = if whose.loose { LOOSE } else { "" };
    format!("{loose}{}/{key}", whose.plugin)
}

/// How words that come back from a place are signed. They may go out there again, and to no other place on their own.
pub fn signed(mirror: &str, place: &str) -> String {
    format!("{mirror}/{place}")
}

/// Who set it, the name of the union and the place, out of what `signed` says.
pub fn unsigned(from: &str) -> Option<(Whose, &str, &str)> {
    let (loose, rest) = match from.strip_prefix(LOOSE) {
        Some(rest) => (true, rest),
        None => (false, from),
    };
    let (plugin, rest) = rest.split_once('/')?;
    let (key, place) = rest.split_once('/')?;
    let plugin = plugin.to_owned();
    Some((Whose { plugin, loose }, key, place))
}

fn a_field(name: &str) -> bool {
    (1..=LONGEST_FIELD).contains(&name.chars().count())
        && name.trim() == name
        && !name.contains([':', '#'])
        && !name.chars().any(char::is_control)
}

fn key_ok(key: &str) -> bool {
    (1..=LONGEST_KEY).contains(&key.len())
        && key
            .bytes()
            .all(|one| one.is_ascii_alphanumeric() || matches!(one, b'-' | b'_' | b'.'))
}

/// One that is set, or `None` where this Tisty cannot read what it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Set<'a> {
    pub whose: &'a Whose,
    pub key: &'a str,
    pub union: Option<Union>,
    gone: Option<&'a Gone>,
}

impl Set<'_> {
    pub fn name(&self) -> String {
        named(self.whose, self.key)
    }

    /// What the person says yes to on each computer. Changed, or taken away and set again, it is asked again. Who set
    /// it does not count: two computers that set the same before they meet both go on.
    pub fn print(&self) -> String {
        let said = serde_json::json!([self.union, self.gone]);
        printed(said.to_string().as_bytes())
    }
}

impl State {
    /// What leaves these set, or let go where nothing is said, all of them or none.
    pub fn mirroring(
        &self,
        by: &DeviceId,
        now: Timestamp,
        whose: &Whose,
        unions: Vec<(String, Option<Union>)>,
    ) -> Result<Vec<Op>, Unset> {
        if unions.len() > MOST_AT_ONCE {
            return Err(Unset::TooMany);
        }
        let mut seen = BTreeSet::new();
        let mut asked = Vec::new();
        for (key, union) in unions {
            if !key_ok(&key) {
                return Err(Unset::Key);
            }
            if !seen.insert(key.clone()) {
                return Err(Unset::Twice);
            }
            let value = match &union {
                Some(union) => {
                    union.fits()?;
                    let said = serde_json::to_value(union);
                    Some(said.map_err(|_| Unset::Kept(Refused::Invalid))?)
                }
                None => None,
            };
            asked.push((Slot { of: None, key }, value));
        }
        self.keeping(by, now, whose, DRAWER, asked)
            .map_err(Unset::Kept)
    }

    pub fn mirrors(&self) -> impl Iterator<Item = Set<'_>> {
        self.plugin_data
            .drawers
            .iter()
            .filter(|((_, drawer), _)| drawer == DRAWER)
            .flat_map(move |((whose, _), all)| {
                all.iter()
                    .filter(|(slot, _)| slot.of.is_none())
                    .map(move |(slot, held)| Set {
                        whose,
                        key: &slot.key,
                        // The log takes whatever another computer wrote, so it is judged again here.
                        union: serde_json::from_value::<Union>(held.value.clone())
                            .ok()
                            .filter(|one| key_ok(&slot.key) && one.fits().is_ok()),
                        gone: self.plugin_data.last_gone(whose, DRAWER, slot),
                    })
            })
    }
}

/// What a plugin keeps for itself under a key, or `None` when it keeps nothing there.
pub type Owns<'a> = &'a dyn Fn(&Whose, &str) -> Result<Option<Owned>, Why>;

/// Whether a file of a place, given by whose it is, the place and the whole path, may go those ways.
pub type Lets<'a> = &'a dyn Fn(&Whose, &str, &Path, Ways) -> Result<(), Why>;

/// This computer as it is now, never as it was when a union was set.
pub struct Here<'a> {
    pub state: &'a State,
    pub root: &'a Path,
    pub cache: Option<&'a Cache>,
    pub computer: &'a DeviceId,
    /// Which documents whoever set the union may take, in the ways it goes.
    pub reaches: &'a dyn Fn(&Whose, &Kept, Ways) -> bool,
    pub owned: Owns<'a>,
    /// The folder a place is here, links followed, or why nothing may go those ways in it.
    pub places: &'a dyn Fn(&Whose, &str, Ways) -> Result<Place, Why>,
    /// Why one file of a place may not be kept, by where it ends up.
    pub lets: Lets<'a>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub root: PathBuf,
    /// Every file in it ends its lines with `\n` and has no byte order mark, whatever was there.
    pub plain: bool,
}

/// One document and one file to look at. It owns what `Thing` borrows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub mirror: String,
    from: String,
    pub place: String,
    pub id: Of,
    doc: String,
    words: Rc<str>,
    root: PathBuf,
    at: PathBuf,
    form: Form,
    ways: Ways,
    asks: Ways,
    others: bool,
    elsewhere: bool,
    first: bool,
    born: Finish,
    plain: bool,
    paused: bool,
    partly: bool,
}

impl Due {
    pub fn at(&self) -> &Path {
        &self.at
    }

    /// What signs it: the mirror and the place.
    pub fn from(&self) -> &str {
        &self.from
    }

    /// The folder its place is here.
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn thing(&self) -> Thing<'_> {
        Thing {
            from: &self.from,
            doc: &self.doc,
            words: &self.words,
            root: &self.root,
            at: self.at.clone(),
            form: &self.form,
            ways: self.ways,
            asks: self.asks,
            others: self.others,
            elsewhere: self.elsewhere,
            first: self.first,
            born: self.born,
            plain: self.plain,
            paused: self.paused,
            partly: self.partly,
        }
    }
}

/// What cannot even be looked at: a whole union, one of its places, or one of the things it takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub mirror: String,
    pub place: Option<String>,
    pub doc: Option<Of>,
    pub why: Why,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Laid {
    pub due: Vec<Due>,
    /// None of these left its selection: what is known of their files stays as it is.
    pub held: Vec<Held>,
    /// The folder each place led to, for those that could be looked at.
    looked: BTreeMap<String, PathBuf>,
}

impl Laid {
    /// Files kept for a document that is in its union no more, or is nowhere, and those of a folder its place led to
    /// before. They stay until the person says.
    pub fn left<'b>(&self, book: &'b Book) -> Vec<&'b Row> {
        let mut known: BTreeSet<(String, String)> = BTreeSet::new();
        for one in &self.due {
            known.insert((one.from.clone(), one.doc.clone()));
        }
        for one in &self.held {
            let Some(doc) = &one.doc else { continue };
            for from in self.looked.keys() {
                let place = from
                    .strip_prefix(&one.mirror)
                    .and_then(|rest| rest.strip_prefix('/'));
                if place.is_some_and(|place| one.place.as_deref().is_none_or(|one| one == place)) {
                    known.insert((from.clone(), doc.to_string()));
                }
            }
        }
        book.rows()
            .filter(|row| {
                self.looked.get(&row.from).is_some_and(|root| {
                    !known.contains(&(row.from.clone(), row.doc.clone())) || !within(root, &row.at)
                })
            })
            .collect()
    }
}

fn within_union(from: &str, mirror: &str) -> bool {
    let place = from.strip_prefix(mirror);
    place.is_some_and(|rest| rest.starts_with('/'))
}

fn within(root: &Path, at: &Path) -> bool {
    Path::new(&path_key(at)).starts_with(path_key(root))
}

/// Every union of every plugin at once, in one order everywhere, so that two that name one file are seen together.
pub fn due(here: &Here<'_>, book: &Book) -> Laid {
    let mut laid = Laid::default();
    let mut read = BTreeMap::new();
    for set in here.state.mirrors() {
        let mirror = set.name();
        let held = |place: Option<&str>, doc, why| Held {
            mirror: mirror.clone(),
            place: place.map(str::to_owned),
            doc,
            why,
        };
        let Some(union) = &set.union else {
            laid.held.push(held(None, None, Why::Unread));
            continue;
        };
        let Some(grant) = book.granted(&mirror, &set.print()) else {
            laid.held.push(held(None, None, Why::Unagreed));
            continue;
        };
        let sight = Sight {
            state: here.state,
            root: here.root,
            cache: here.cache,
            computer: here.computer,
            reaches: &|kept| (here.reaches)(set.whose, kept, union.ways),
        };
        let selected = match union.picks() {
            true => union.of.over(&sight),
            false => Selected::default(),
        };
        let unread = selected.unread.iter();
        laid.held
            .extend(unread.map(|kept| held(None, Some(kept.id.into()), Why::Away)));
        let mut taken = Vec::new();
        let filed: BTreeSet<&str> = book
            .rows()
            .filter(|row| within_union(&row.from, &mirror))
            .map(|row| row.doc.as_str())
            .collect();
        for one in &selected.picked {
            if here.state.held_away(one.kept) {
                if filed.contains(one.kept.id.to_string().as_str()) {
                    laid.held
                        .push(held(None, Some(one.kept.id.into()), Why::Archived));
                }
                continue;
            }
            let body = read
                .entry(one.kept.id)
                .or_insert_with(|| words(here.root, &one.kept.file));
            // The words that go out say where they go: a header read before them may be of others.
            let parts = body.clone().and_then(|body| {
                let parts = union
                    .of
                    .parts(here.state, one.kept, &body)
                    .ok_or(Why::Moving)?;
                Ok((body, parts))
            });
            match parts {
                Ok((words, parts)) => taken.push(Taking {
                    of: one.kept.id.into(),
                    words,
                    parts,
                    by: By::Doc(one.kept),
                }),
                Err(why) => laid.held.push(held(None, Some(one.kept.id.into()), why)),
            }
        }
        for key in &union.own {
            let of = Of::own(set.whose, key);
            match (here.owned)(set.whose, key) {
                Ok(Some(one)) => taken.push(Taking {
                    of,
                    words: one.words().into(),
                    parts: BTreeMap::new(),
                    by: By::Plugin {
                        hand: Hand::Plugin(set.whose.plugin.clone()),
                        here: one.by.as_ref().is_none_or(|by| by == here.computer),
                    },
                }),
                Ok(None) => {}
                Err(why) => laid.held.push(held(None, Some(of), why)),
            }
        }
        for target in &union.to {
            let place = target.place.as_str();
            let Place { root, plain } = match (here.places)(set.whose, place, union.ways) {
                Ok(place) => place,
                Err(why) => {
                    laid.held.push(held(Some(place), None, why));
                    continue;
                }
            };
            let from = signed(&mirror, place);
            let sign = Hand::Mirror(from.clone());
            laid.looked.insert(from.clone(), root.clone());
            for one in &taken {
                let body = &one.words;
                if !target.takes(body) {
                    continue;
                }
                let Ok(at) = routed(target, one) else {
                    let of = Some(one.of.clone());
                    laid.held.push(held(Some(place), of, Why::Astray));
                    continue;
                };
                let to = root.join(&at);
                if let Err(why) = (here.lets)(set.whose, place, &to, union.ways) {
                    let of = Some(one.of.clone());
                    laid.held.push(held(Some(place), of, why));
                    continue;
                }
                let doc = one.of.to_string();
                let been = book.been(&mirror, &doc);
                let for_one = |kept| union.of.for_one_computer(here.state, kept, body);
                laid.due.push(Due {
                    mirror: mirror.clone(),
                    from: from.clone(),
                    place: place.to_owned(),
                    id: one.of.clone(),
                    words: body.clone(),
                    form: target.form.of(&at),
                    at: to,
                    root: root.clone(),
                    ways: union.ways,
                    asks: union.asks,
                    // Let out here once, it goes on; what is for one computer waits each time.
                    elsewhere: union.elsewhere
                        && !one.by.here(here.computer)
                        && (!been || matches!(one.by, By::Doc(kept) if for_one(kept))),
                    first: union.first && !been,
                    born: (union.born.as_ref())
                        .map_or_else(Finish::default, |one| one.finish(body)),
                    plain,
                    others: match &one.by {
                        By::Doc(kept) => others(here.state, &union.of, kept, body, &sign, grant),
                        By::Plugin { hand, .. } => !grant.hands.contains(hand),
                    },
                    paused: book.paused(&mirror, &doc, place),
                    partly: false,
                    doc,
                });
            }
        }
    }
    let seen: BTreeSet<String> = laid.due.iter().map(|one| one.doc.clone()).collect();
    let (taken, due): (Vec<_>, Vec<_>) = std::mem::take(&mut laid.due)
        .into_iter()
        .partition(|one| of_another(here, book, &seen, one));
    laid.held.extend(taken.into_iter().map(|one| Held {
        mirror: one.mirror,
        place: Some(one.place),
        doc: Some(one.id),
        why: Why::Two,
    }));
    laid.due = due;
    let held = laid.held.iter().filter_map(|one| {
        let from = signed(&one.mirror, one.place.as_deref()?);
        Some((from, one.doc.clone()?))
    });
    let held: BTreeSet<(String, Of)> = held.collect();
    for one in &mut laid.due {
        one.partly = held.contains(&(one.from.clone(), one.id.clone()));
    }
    laid
}

// The file is another document's, which is still there and nobody could look at now: not seen, it did not let it go.
fn of_another(here: &Here<'_>, book: &Book, seen: &BTreeSet<String>, one: &Due) -> bool {
    let chosen = book.chosen(&one.at, []);
    let wrote = book.row(&one.at).map(|row| row.doc.as_str());
    chosen != Some(one.doc.as_str())
        && [chosen, wrote]
            .into_iter()
            .flatten()
            .filter(|other| *other != one.doc && !seen.contains(*other))
            .any(|other| match other.parse::<DocId>() {
                Ok(id) => here.state.docs.contains_key(&id),
                Err(_) => still_owned(here, other),
            })
}

fn still_owned(here: &Here<'_>, said: &str) -> bool {
    let kept = |set: Set<'_>| {
        let key = Of::key_of(said, set.whose);
        key.is_some_and(|key| !matches!((here.owned)(set.whose, key), Ok(None)))
    };
    here.state.mirrors().any(kept)
}

/// One thing a union takes, with its words as they are now.
struct Taking<'a> {
    of: Of,
    words: Rc<str>,
    parts: BTreeMap<String, String>,
    by: By<'a>,
}

/// Whose words they are.
enum By<'a> {
    Doc(&'a Kept),
    Plugin { hand: Hand, here: bool },
}

impl By<'_> {
    fn here(&self, computer: &DeviceId) -> bool {
        match self {
            Self::Doc(kept) => words_here(kept, computer),
            Self::Plugin { here, .. } => *here,
        }
    }
}

// One that does not open waits: taken for empty, it would empty its file.
fn words(root: &Path, file: &str) -> Result<Rc<str>, Why> {
    let at = crate::docs::resolve(root, file).map_err(|_| Why::Failed)?;
    if crate::holes::a_hole(&at) {
        return Err(Why::Away);
    }
    match crate::docs::read(root, file) {
        Ok(body) => Ok(body.into()),
        Err(Error::DocumentTooBig { .. }) => Err(Why::TooBig),
        Err(_) => Err(Why::Failed),
    }
}

fn routed(target: &Target, one: &Taking<'_>) -> Result<PathBuf, Astray> {
    let body = &one.words;
    let mut parts = one.parts.clone();
    let (title, id) = match &one.of {
        Of::Doc(id) => (as_a_name(&crate::docs::titled(body)), id.to_string()),
        Of::Own { key, .. } => (as_a_name(key), as_a_name(key)),
    };
    parts.insert(TITLE.to_owned(), title);
    parts.insert(ID.to_owned(), id);
    let missing = asked(&target.at)?;
    for name in missing
        .iter()
        .filter(|one| !parts.contains_key(*one))
        .collect::<Vec<_>>()
    {
        // Said twice, nobody can tell which one was meant.
        let said = front::fields(body)
            .into_iter()
            .filter(|one| one.key.eq_ignore_ascii_case(name))
            .flat_map(|one| one.values)
            .collect::<Vec<_>>();
        let [one] = said.as_slice() else {
            return Err(Astray::Without(name.clone()));
        };
        parts.insert(name.clone(), one.clone());
    }
    laid(&target.at, &parts)
}

// A title says what it likes, and a name on the disk cannot.
fn as_a_name(title: &str) -> String {
    let said: String = title
        .chars()
        .filter(|one| !one.is_control() && !crate::agents::disguises(*one))
        .map(|one| {
            if "/\\:*?\"<>|".contains(one) {
                '-'
            } else {
                one
            }
        })
        .collect();
    let said = said.trim_start();
    let cut = said.floor_char_boundary(LONGEST_TITLE);
    said[..cut].trim_end_matches(['.', ' ']).to_owned()
}

// Approved whole, they are of the computer where that was; otherwise of the one that wrote them.
fn words_here(kept: &Kept, here: &DeviceId) -> bool {
    let by = match kept.agreed.is_some() && kept.agreed == kept.print {
        true => kept.agreed_by.as_ref(),
        false => kept.wrote_by.as_ref(),
    };
    by == Some(here)
}

/// Whether something in it, or its being there, is not the person's nor let out by them. What an earlier Tisty took as
/// approved still is.
fn others(
    state: &State,
    of: &Selection,
    kept: &Kept,
    body: &str,
    sign: &Hand,
    grant: &Grant,
) -> bool {
    let told = kept.print.as_deref() == Some(crate::docs::print_of_text(body).as_str());
    let let_out = |one: &Hand| *one == Hand::Earlier || one == sign || grant.hands.contains(one);
    let placed = crate::agents::placed_by_person(state, kept);
    !told || !placed || !kept.hands.iter().all(let_out) || unknowing(state, of, kept, body)
}

/// An earlier Tisty that does not know what is for one computer may have written such words anew before it took them
/// as approved.
fn unknowing(state: &State, of: &Selection, kept: &Kept, body: &str) -> bool {
    kept.hands.contains(&Hand::Earlier)
        && !kept.agreed_knowing
        && of.for_one_computer(state, kept, body)
}

#[cfg(test)]
#[path = "union_test.rs"]
mod tests;
