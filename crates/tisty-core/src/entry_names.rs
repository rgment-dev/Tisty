//! The id an entry of a document goes by. It is read from what the entry already says of itself, so two computers
//! give it the same one unasked and nothing is written in the person's words. What changes that is told in the log.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::entries::{By, Entry, Piece, PieceKind, entries};
use crate::entries_changed::{At, unblank};
use crate::entries_placed::{From, Placed};
use crate::event::Entered;
use crate::{Error, Result};

/// Where an id leads now, by the key of the entry that has it, or none once that entry went. Only what
/// cannot be read from the document itself is here.
pub type Names = BTreeMap<String, Option<String>>;

// Past these an entry put back is a new one, but its id is still never given again.
const GONE_AT_MOST: usize = 200;
const SEEN: &str = "entries-seen";
const DIGITS: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Entry,
    Words,
    Signed,
    Note,
}

/// One entry or piece, told apart without a word of what it says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Mark {
    kind: Kind,
    /// What it is called, the same for all that share a name.
    called: String,
    /// Which of those that share it, from 1.
    nth: usize,
    /// What it says under its name, or nothing when it says nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    says: String,
    /// Its first line, where the name leaves out part of it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    head: String,
}

impl Mark {
    fn key(&self) -> String {
        match self.nth {
            1 => self.called.clone(),
            nth => short(&format!("{}|{nth}", self.called)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Held {
    /// Every id this computer gave it, the one it is shown by first.
    ids: Vec<String>,
    #[serde(flatten)]
    mark: Mark,
}

/// What a document's entries were the last time their ids were asked for here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    print: String,
    by: By,
    held: Vec<Held>,
    gone: Vec<Gone>,
}

/// What went, or was told to lead nowhere. One put back with its words is the same one again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Gone {
    #[serde(flatten)]
    was: Held,
    /// Missed only since these very words, where another computer may still know which one it became.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    unsure: bool,
}

impl Gone {
    /// Of ids the log leads nowhere: with nothing said of what they were, nothing brings them back.
    fn told(ids: Vec<String>) -> Self {
        let mark = Mark {
            kind: Kind::Entry,
            called: String::new(),
            nth: 1,
            says: String::new(),
            head: String::new(),
        };
        Self {
            was: Held { ids, mark },
            unsure: false,
        }
    }
}

impl Seen {
    pub fn by(&self) -> By {
        self.by
    }

    pub fn is_of(&self, body: &str) -> bool {
        self.print == crate::docs::print_of_text(body)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub at: At,
    pub id: String,
    /// Names what this entry says, heading and all, whatever the rest of the document says.
    pub print: String,
    pub ids: Vec<String>,
    key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub named: Vec<Named>,
    /// What the log has to be told for every id already given to go on leading to its entry.
    pub news: Option<Entered>,
    /// What to keep once the log holds the news, or none when the log tells of other words than these.
    pub seen: Option<Seen>,
    names: Names,
}

impl Reading {
    /// The entry that id leads to, or none rather than another one.
    pub fn found(&self, id: &str) -> Option<&Named> {
        let given = self
            .named
            .iter()
            .find(|one| one.ids.iter().any(|had| had == id));
        given.or_else(|| {
            let led = leads(&self.names, id)?;
            self.named.iter().find(|one| one.key == led)
        })
    }

    pub fn of(&self, at: At) -> Option<&Named> {
        self.named.iter().find(|one| one.at == at)
    }
}

// Nothing said of an id is an id that still is its entry's own key.
fn leads<'a>(names: &'a Names, id: &'a str) -> Option<&'a str> {
    match names.get(id) {
        Some(led) => led.as_deref(),
        None => Some(id),
    }
}

/// What the log holds of a document's entries: where ids lead in the words of that print, and in no others.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Led {
    #[serde(default)]
    pub print: String,
    #[serde(default)]
    pub names: Names,
}

impl Led {
    pub fn is_empty(&self) -> bool {
        self.print.is_empty()
    }

    /// Whole every time, so what two computers told at once is never mixed into what neither of them meant.
    pub(crate) fn told(&mut self, d: &Entered) {
        match (&d.names, &d.still) {
            (Some(names), _) => self.names.clone_from(names),
            (None, Some(still)) if *still == summed(&self.names) => {}
            _ => return,
        }
        self.print.clone_from(&d.print);
    }

    fn is_told_of(&self, print: &str) -> bool {
        self.is_empty() || self.print == print
    }

    fn news(&self, names: &Names, print: &str) -> Option<Entered> {
        let print = print.to_owned();
        match *names == self.names {
            true if names.is_empty() || self.is_told_of(&print) => None,
            true => Some(Entered {
                print,
                names: None,
                still: Some(summed(names)),
            }),
            false => Some(Entered {
                print,
                names: Some(names.clone()),
                still: None,
            }),
        }
    }
}

/// Names one text cut in one way: cut in another, the same keys lead to other entries.
/// Names what the entry there says in those words, as asking for it by its id does.
pub fn print_at(body: &str, by: By, at: At) -> Option<String> {
    let lines: Vec<&str> = body.lines().collect();
    let all = marked(&entries(body, by), &lines, by);
    let one = all.into_iter().find(|one| one.at == at)?;
    Some(one.print)
}

/// Where the entry that print names is in those words.
pub fn place_of(body: &str, by: By, print: &str) -> Option<At> {
    let lines: Vec<&str> = body.lines().collect();
    let all = marked(&entries(body, by), &lines, by);
    Some(all.into_iter().find(|one| one.print == print)?.at)
}

fn cut(print: &str, by: By) -> String {
    short(&format!("{print}|{by:?}"))
}

fn summed(names: &Names) -> String {
    short(&serde_json::to_string(names).unwrap_or_default())
}

/// The entries of a document by their ids, for whoever asks. `latest` is the print of its last words in the log:
/// while those are not here yet nothing is told, and what is not known for sure leads nowhere.
pub fn named(
    body: &str,
    by: By,
    log: &Led,
    latest: Option<&str>,
    before: Option<&Seen>,
) -> Reading {
    let level = latest.is_none_or(|print| print == crate::docs::print_of_text(body));
    read(body, by, log, (before, None), level)
}

/// What whoever changed a document knows of its entries, so nobody has to guess afterwards which one is which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    was: String,
    now: String,
    pairs: Vec<(usize, usize)>,
    fresh: Vec<usize>,
    back: Vec<(String, usize)>,
}

impl Known {
    /// `gone` holds the ids of those taken out once, by the place each had then.
    pub fn of(was: &str, by: By, placed: &Placed, gone: &[(At, Vec<String>)]) -> Self {
        let places = |body: &str| -> Vec<At> {
            let lines: Vec<&str> = body.lines().collect();
            let all = marked(&entries(body, by), &lines, by).into_iter();
            all.map(|one| one.at).collect()
        };
        let (before, after) = (places(was), places(&placed.whole));
        let nth = |all: &[At], at: At| all.iter().position(|one| *one == at);
        let print = crate::docs::print_of_text;
        let mut known = Self {
            was: print(was),
            now: print(&placed.whole),
            pairs: Vec::new(),
            fresh: Vec::new(),
            back: Vec::new(),
        };
        for (from, at) in &placed.from {
            let Some(to) = nth(&after, *at) else {
                continue;
            };
            match from {
                From::Here(at) => known.pairs.extend(nth(&before, *at).map(|one| (one, to))),
                From::New => known.fresh.push(to),
                From::Back(at) => {
                    let ids = gone.iter().filter(|(one, _)| one == at);
                    let ids = ids.flat_map(|(_, ids)| ids.iter().cloned());
                    known.back.extend(ids.map(|id| (id, to)));
                }
            }
        }
        known
    }
}

/// The same for a body the log is about to be told of as the last one.
pub fn telling(body: &str, by: By, log: &Led, before: Option<&Seen>) -> Reading {
    telling_known(body, by, log, before, None)
}

pub fn telling_known(
    body: &str,
    by: By,
    log: &Led,
    before: Option<&Seen>,
    known: Option<&Known>,
) -> Reading {
    let known = known.filter(|one| {
        let was = before.is_some_and(|before| before.print == one.was && before.by == by);
        was && one.now == crate::docs::print_of_text(body)
    });
    read(body, by, log, (before, known), true)
}

fn read(
    body: &str,
    by: By,
    log: &Led,
    (before, known): (Option<&Seen>, Option<&Known>),
    settled: bool,
) -> Reading {
    let lines: Vec<&str> = body.lines().collect();
    let now = marked(&entries(body, by), &lines, by);
    let print = crate::docs::print_of_text(body);
    let told_of = cut(&print, by);
    let marks: Vec<&Mark> = now.iter().map(|one| &one.mark).collect();
    let mut given = before.map_or_else(
        || {
            let mut then = Given::none(&marks);
            if !log.is_told_of(&told_of) {
                then.presume(&log.names, &marks);
            }
            then
        },
        |before| {
            let mut then = Given::of(before);
            let same = before
                .held
                .iter()
                .map(|one| &one.mark)
                .eq(marks.iter().copied());
            if before.print == print && before.by == by && same {
                return then;
            }
            if log.is_told_of(&cut(&before.print, before.by)) {
                then.agree(&log.names);
            }
            let was: Vec<&Mark> = before.held.iter().map(|one| &one.mark).collect();
            let mut then = then.carried(&was, &marks, known);
            if !log.is_told_of(&told_of) {
                then.presume(&log.names, &marks);
            }
            then
        },
    );
    if log.is_told_of(&told_of) {
        if !log.is_empty() {
            given.doubt(&log.names);
        }
        given.agree(&log.names);
    }
    let names = given.names();

    let news = settled.then(|| log.news(&names, &told_of)).flatten();
    let Given {
        ids, keys, gone, ..
    } = given;
    let held = ids.iter().zip(&now).map(|(ids, one)| Held {
        ids: ids.clone(),
        mark: one.mark.clone(),
    });
    let seen = settled.then(|| Seen {
        print,
        by,
        held: held.collect(),
        gone,
    });
    let named = now
        .into_iter()
        .zip(ids)
        .zip(keys)
        .map(|((one, ids), key)| Named {
            at: one.at,
            id: ids[0].clone(),
            print: one.print,
            ids,
            key,
        });
    Reading {
        named: named.collect(),
        news,
        seen,
        names,
    }
}

/// The ids of the entries of one body, by their place in it.
struct Given {
    ids: Vec<Vec<String>>,
    keys: Vec<String>,
    /// The latest last.
    gone: Vec<Gone>,
    /// The ids the log speaks of in these same words: what is denied of them has to be told too.
    heard: BTreeSet<String>,
    /// The ids taken to an entry that says other words, which whoever saw it change may deny by not telling them.
    guessed: BTreeSet<String>,
}

impl Given {
    fn none(marks: &[&Mark]) -> Self {
        Self {
            ids: vec![Vec::new(); marks.len()],
            keys: marks.iter().map(|one| one.key()).collect(),
            gone: Vec::new(),
            heard: BTreeSet::new(),
            guessed: BTreeSet::new(),
        }
    }

    fn of(seen: &Seen) -> Self {
        Self {
            ids: seen.held.iter().map(|one| one.ids.clone()).collect(),
            keys: seen.held.iter().map(|one| one.mark.key()).collect(),
            gone: seen.gone.clone(),
            heard: BTreeSet::new(),
            guessed: BTreeSet::new(),
        }
    }

    /// Every id goes with its entry to the body that came after.
    fn carried(self, was: &[&Mark], now: &[&Mark], known: Option<&Known>) -> Self {
        let mut then = Self::none(now);
        let went: Vec<&Mark> = self.gone.iter().map(|one| &one.was.mark).collect();
        let mut pairs = Pairs::default();
        let mut back = vec![None; went.len()];
        if let Some(known) = known {
            for (from, to) in &known.pairs {
                pairs.join(*from, *to);
            }
            pairs.taken.extend(&known.fresh);
            for (nth, one) in self.gone.iter().enumerate() {
                let its = |(id, _): &&(String, usize)| one.was.ids.contains(id);
                back[nth] = known.back.iter().find(its).map(|(_, at)| *at);
                pairs.taken.extend(back[nth]);
            }
        }
        let (pairs, back) = paired(was, &went, now, (pairs, back));
        for (at, one) in back.into_iter().zip(self.gone) {
            match at {
                Some(at) => then.ids[at].extend(one.was.ids),
                None => then.gone.push(Gone {
                    unsure: false,
                    ..one
                }),
            }
        }
        for (nth, ids) in self.ids.into_iter().enumerate() {
            match pairs.to.get(&nth) {
                Some(at) => {
                    if was[nth].says != now[*at].says {
                        then.guessed.extend(ids.iter().cloned());
                    }
                    then.ids[*at].extend(ids);
                }
                None => then.gone.push(Gone {
                    was: Held {
                        ids,
                        mark: was[nth].clone(),
                    },
                    unsure: true,
                }),
            }
        }
        let past = then.gone.len().saturating_sub(GONE_AT_MOST);
        let spent: Vec<String> = then
            .gone
            .drain(..past)
            .flat_map(|one| one.was.ids)
            .collect();
        if !spent.is_empty() {
            then.gone.insert(0, Gone::told(spent));
        }
        then
    }

    // Told of older words: what leads nowhere still does, and of the rest only a name no other shares is trusted.
    fn presume(&mut self, names: &Names, marks: &[&Mark]) {
        let mut shared: HashMap<(Kind, String), usize> = HashMap::new();
        for one in marks {
            *shared.entry(called(one)).or_default() += 1;
        }
        let alone: HashMap<String, usize> = marks
            .iter()
            .enumerate()
            .filter(|(_, one)| shared[&called(one)] == 1)
            .map(|(at, one)| (one.key(), at))
            .collect();
        let gone = self.gone.iter().flat_map(|one| &one.was.ids);
        let mut known: BTreeSet<String> = gone.cloned().collect();
        for ids in &mut self.ids {
            ids.retain(|id| !matches!(names.get(id), Some(None)));
            known.extend(ids.iter().cloned());
        }
        for (id, key) in names.iter().filter(|(id, _)| !known.contains(*id)) {
            match key.as_ref().and_then(|key| alone.get(key)) {
                Some(at) => self.ids[*at].push(id.clone()),
                None => self.gone.push(Gone::told(vec![id.clone()])),
            }
        }
    }

    fn doubt(&mut self, names: &Names) {
        for (ids, key) in self.ids.iter_mut().zip(&self.keys) {
            let denied =
                |id: &mut String| id != key && self.guessed.contains(id) && !names.contains_key(id);
            let denied: Vec<String> = ids.extract_if(.., denied).collect();
            if !denied.is_empty() {
                self.gone.push(Gone::told(denied));
            }
        }
    }

    /// Takes in what another computer told of this same body. An id goes from unsaid to an entry and from there to
    /// none, never back, so two that disagree come to rest: no entry is better than a wrong one.
    fn agree(&mut self, names: &Names) {
        self.heard = names.keys().cloned().collect();
        let places: HashMap<String, usize> = self
            .keys
            .iter()
            .enumerate()
            .rev()
            .map(|(at, key)| (key.clone(), at))
            .collect();
        let place = |key: &Option<String>| key.as_ref().and_then(|key| places.get(key).copied());
        let mut spent: BTreeSet<String> = BTreeSet::new();
        for one in &mut self.gone {
            if one.unsure {
                let ids = &mut one.was.ids;
                ids.retain(|id| names.get(id).and_then(place).is_none());
            }
            spent.extend(one.was.ids.iter().cloned());
        }
        self.gone.retain(|one| !one.was.ids.is_empty());
        for ids in &mut self.ids {
            ids.retain(|id| !names.contains_key(id));
        }
        for (id, key) in names.iter().filter(|(id, _)| !spent.contains(*id)) {
            match place(key) {
                Some(at) => self.ids[at].push(id.clone()),
                None => self.gone.push(Gone::told(vec![id.clone()])),
            }
        }
    }

    /// What the log has to say of them, once every entry has an id: only what the words cannot tell by themselves.
    fn names(&mut self) -> Names {
        let keys: BTreeSet<&String> = self.keys.iter().collect();
        let mut names: Names = self
            .gone
            .iter()
            .flat_map(|one| &one.was.ids)
            .filter(|id| keys.contains(id) || self.heard.contains(*id))
            .map(|id| (id.clone(), None))
            .collect();
        let mut used: BTreeSet<String> = self
            .gone
            .iter()
            .flat_map(|one| one.was.ids.clone())
            .collect();
        used.extend(self.ids.iter().flatten().cloned());
        for (ids, key) in self.ids.iter_mut().zip(&self.keys) {
            if ids.is_empty() {
                let id = match used.contains(key) {
                    false => key.clone(),
                    true => unused(key, |one| used.contains(one) || keys.contains(one)),
                };
                used.insert(id.clone());
                ids.push(id);
            }
            let apart = ids.iter().filter(|id| *id != key);
            names.extend(apart.map(|id| (id.clone(), Some(key.clone()))));
        }
        names
    }
}

/// Whether it is written as an id is, whatever it leads to.
pub fn is_id(said: &str) -> bool {
    let digits = said.strip_prefix('e').map(str::as_bytes);
    digits.is_some_and(|all| all.len() == 9 && all.iter().all(|one| DIGITS.contains(one)))
}

fn unused(key: &str, taken: impl Fn(&String) -> bool) -> String {
    (1..)
        .map(|nth| short(&format!("{key}|another|{nth}")))
        .find(|one| !taken(one))
        .unwrap_or_else(|| key.to_owned())
}

#[derive(Default)]
struct Pairs {
    to: HashMap<usize, usize>,
    taken: BTreeSet<usize>,
}

impl Pairs {
    fn join(&mut self, from: usize, to: usize) {
        self.to.insert(from, to);
        self.taken.insert(to);
    }

    fn loose(&self, from: usize, to: usize) -> bool {
        !self.to.contains_key(&from) && !self.taken.contains(&to)
    }
}

fn grouped<K: Ord>(all: &[&Mark], by: impl Fn(&Mark) -> K) -> BTreeMap<K, Vec<usize>> {
    let mut groups: BTreeMap<K, Vec<usize>> = BTreeMap::new();
    for (at, one) in all.iter().enumerate() {
        groups.entry(by(one)).or_default().push(at);
    }
    groups
}

/// Which of the entries now each one before is, and each one that went. Whatever leaves a doubt is no pair.
fn paired(
    was: &[&Mark],
    went: &[&Mark],
    now: &[&Mark],
    (mut pairs, mut back): (Pairs, Vec<Option<usize>>),
) -> (Pairs, Vec<Option<usize>>) {
    let sides = (Sides::of(was), Sides::of(now));
    in_place(was, now, &mut pairs);
    as_they_were(was, now, &mut pairs);
    by_words(was, now, &mut pairs);
    twins(was, now, &sides, &mut pairs);
    by_place(was, now, &mut pairs);
    put_back(was, went, now, &mut pairs, &mut back);
    by_name(was, now, &sides, &mut pairs);
    by_place(was, now, &mut pairs);
    (pairs, back)
}

/// The ones before and after each, of its own kind.
struct Sides {
    first: HashMap<Kind, usize>,
    last: HashMap<Kind, usize>,
    prev: Vec<Option<usize>>,
    next: Vec<Option<usize>>,
}

impl Sides {
    fn of(all: &[&Mark]) -> Self {
        let mut first = HashMap::new();
        let mut last: HashMap<Kind, usize> = HashMap::new();
        let mut prev = vec![None; all.len()];
        let mut next = vec![None; all.len()];
        for (at, one) in all.iter().enumerate() {
            first.entry(one.kind).or_insert(at);
            prev[at] = last.insert(one.kind, at);
            if let Some(before) = prev[at] {
                next[before] = Some(at);
            }
        }
        Self {
            first,
            last,
            prev,
            next,
        }
    }
}

type Around = (Sides, Sides);

// Whether what stood before it still does, and what stood after it.
fn beside((was, now): &Around, from: usize, to: usize, pairs: &Pairs) -> (bool, bool) {
    let same = |one: Option<usize>, other: Option<usize>| match (one, other) {
        (Some(one), Some(other)) => pairs.to.get(&one) == Some(&other),
        (one, other) => one.is_none() && other.is_none(),
    };
    (
        same(was.prev[from], now.prev[to]),
        same(was.next[from], now.next[to]),
    )
}

fn put_back(
    was: &[&Mark],
    went: &[&Mark],
    now: &[&Mark],
    pairs: &mut Pairs,
    back: &mut [Option<usize>],
) {
    // One that may be what is left of some just alike is none that came back.
    let doubted: BTreeSet<usize> = loose(was, now, pairs)
        .into_iter()
        .flat_map(|(_, to)| to)
        .collect();
    let mut open: HashMap<(Kind, &str, &str), Vec<usize>> = HashMap::new();
    for (at, one) in now.iter().enumerate().rev() {
        if !pairs.taken.contains(&at) && !doubted.contains(&at) && !one.says.is_empty() {
            let key = (one.kind, one.called.as_str(), one.says.as_str());
            open.entry(key).or_default().push(at);
        }
    }
    for (nth, one) in went.iter().enumerate().rev() {
        if back[nth].is_some() {
            continue;
        }
        let key = (one.kind, one.called.as_str(), one.says.as_str());
        back[nth] = open.get_mut(&key).and_then(Vec::pop);
        pairs.taken.extend(back[nth]);
    }
}

fn called(one: &Mark) -> (Kind, String) {
    (one.kind, one.called.clone())
}

fn alike(one: &Mark, other: &Mark) -> bool {
    one.says == other.says && one.head == other.head
}

fn whole(one: &Mark) -> ((Kind, String), String, String) {
    (called(one), one.says.clone(), one.head.clone())
}

// Where at most one of them all says something else or goes by another name, the others are where they were; and
// the same among those that share a name.
fn in_place(was: &[&Mark], now: &[&Mark], pairs: &mut Pairs) {
    let same = |one: &Mark, other: &Mark| one.called == other.called && alike(one, other);
    let kinds = grouped(now, |one| one.kind);
    for (kind, from) in grouped(was, |one| one.kind) {
        all_but_one(
            &from,
            kinds.get(&kind),
            |one, at| same(was[one], now[at]),
            pairs,
        );
    }
    let names = grouped(now, called);
    for (name, from) in grouped(was, called) {
        all_but_one(
            &from,
            names.get(&name),
            |one, at| alike(was[one], now[at]),
            pairs,
        );
    }
}

fn all_but_one(
    from: &[usize],
    to: Option<&Vec<usize>>,
    same: impl Fn(usize, usize) -> bool,
    pairs: &mut Pairs,
) {
    let Some(to) = to.filter(|to| to.len() == from.len()) else {
        return;
    };
    let both = from.iter().zip(to);
    let (still, other): (Vec<_>, Vec<_>) = both.partition(|(one, at)| same(**one, **at));
    if other.len() <= 1 {
        for (one, at) in still
            .into_iter()
            .filter(|(one, at)| pairs.loose(**one, **at))
            .collect::<Vec<_>>()
        {
            pairs.join(*one, *at);
        }
    }
}

fn as_they_were(was: &[&Mark], now: &[&Mark], pairs: &mut Pairs) {
    for (from, to) in loose(was, now, pairs) {
        if from.len() == to.len() {
            for (from, to) in from.into_iter().zip(to) {
                pairs.join(from, to);
            }
        }
    }
}

// Alike in every word, and more or fewer than before: what stands around tells which is which.
fn twins(was: &[&Mark], now: &[&Mark], sides: &Around, pairs: &mut Pairs) {
    for (from, to) in loose(was, now, pairs) {
        let (first, last) = (&sides.1.first, &sides.1.last);
        let kind = was[from[0]].kind;
        let after = |one: usize, pairs: &Pairs| {
            across(&sides.0.prev, &sides.1.next, first.get(&kind), one, pairs)
        };
        let before = |one: usize, pairs: &Pairs| {
            across(&sides.0.next, &sides.1.prev, last.get(&kind), one, pairs)
        };
        let fits =
            |at: &usize, pairs: &Pairs| to.binary_search(at).is_ok() && !pairs.taken.contains(at);
        // Those that stood together, between the same two as now and as many.
        for run in from.chunk_by(|one, other| sides.0.next[*one] == Some(*other)) {
            let Some(start) = after(run[0], pairs) else {
                continue;
            };
            let along = std::iter::successors(Some(start), |at| sides.1.next[*at]);
            let held: Vec<usize> = along
                .take(run.len())
                .take_while(|at| fits(at, pairs))
                .collect();
            if held.len() == run.len() && before(run[run.len() - 1], pairs) == held.last().copied()
            {
                for (one, at) in run.iter().zip(held) {
                    pairs.join(*one, at);
                }
            }
        }
        if from.len() >= to.len() {
            continue;
        }
        // One copied is the first of the two: until a word changes, either is as good.
        for one in from
            .iter()
            .filter(|one| !pairs.to.contains_key(one))
            .collect::<Vec<_>>()
        {
            let near = [after(*one, pairs), before(*one, pairs)];
            let mut near = near.into_iter().flatten().filter(|at| fits(at, pairs));
            if let (Some(at), None) = (near.next(), near.next()) {
                pairs.join(*one, at);
            }
        }
        let from = from.iter().filter(|one| !pairs.to.contains_key(one));
        let to = to.iter().filter(|at| !pairs.taken.contains(at));
        let rest: Vec<(usize, usize)> = from.copied().zip(to.copied()).collect();
        for (one, at) in rest {
            pairs.join(one, at);
        }
    }
}

// Where it stands now by the one it stood next to, or by the end of the document when it stood there.
fn across(
    was: &[Option<usize>],
    now: &[Option<usize>],
    end: Option<&usize>,
    one: usize,
    pairs: &Pairs,
) -> Option<usize> {
    match was[one] {
        Some(by) => now[*pairs.to.get(&by)?],
        None => end.copied(),
    }
}

// Those of the same name and words that have no pair yet, before and now.
fn loose(was: &[&Mark], now: &[&Mark], pairs: &Pairs) -> Vec<(Vec<usize>, Vec<usize>)> {
    let mut has = grouped(now, whole);
    let all = grouped(was, whole).into_iter();
    all.filter_map(|(one, mut from)| {
        let mut to = has.remove(&one)?;
        from.retain(|one| !pairs.to.contains_key(one));
        to.retain(|at| !pairs.taken.contains(at));
        Some((from, to)).filter(|(from, to)| !from.is_empty() && !to.is_empty())
    })
    .collect()
}

// The one of its name that says something else, still beside one it stood beside. With two of them changed, or
// with it somewhere else, which is which would be a guess.
fn by_name(was: &[&Mark], now: &[&Mark], sides: &Around, pairs: &mut Pairs) {
    let has = grouped(now, called);
    let mut changed: Vec<(usize, usize)> = Vec::new();
    for (name, from) in grouped(was, called) {
        let Some(to) = has.get(&name).filter(|to| to.len() == from.len()) else {
            continue;
        };
        let mut left = from.iter().filter(|one| !pairs.to.contains_key(one));
        let mut open = to.iter().filter(|one| !pairs.taken.contains(one));
        if let (Some(one), None, Some(at), None) =
            (left.next(), left.next(), open.next(), open.next())
            && was[*one].nth == now[*at].nth
        {
            changed.push((*one, *at));
        }
    }
    changed.sort_unstable();
    loop {
        let before = pairs.taken.len();
        for (one, at) in changed.iter().chain(changed.iter().rev()) {
            if pairs.loose(*one, *at) && beside(sides, *one, *at, pairs) != (false, false) {
                pairs.join(*one, *at);
            }
        }
        if pairs.taken.len() == before {
            return;
        }
    }
}

// Under another name, but the only one that says those words before and now.
fn by_words(was: &[&Mark], now: &[&Mark], pairs: &mut Pairs) {
    let says = |one: &Mark| (one.kind, one.says.clone());
    let has = grouped(now, says);
    for (words, from) in grouped(was, says) {
        if let ([from], Some([to])) = (from.as_slice(), has.get(&words).map(Vec::as_slice))
            && !words.1.is_empty()
            && pairs.loose(*from, *to)
        {
            pairs.join(*from, *to);
        }
    }
}

// Under another name, with the same words, where every other one stands as it stood.
fn by_place(was: &[&Mark], now: &[&Mark], pairs: &mut Pairs) {
    let has = grouped(now, |one| one.kind);
    for (kind, from) in grouped(was, |one| one.kind) {
        let Some(to) = has.get(&kind).filter(|to| to.len() == from.len()) else {
            continue;
        };
        let mut odd = from
            .iter()
            .zip(to)
            .filter(|(from, to)| pairs.to.get(*from) != Some(*to));
        if let (Some((from, to)), None) = (odd.next(), odd.next())
            && was[*from].says == now[*to].says
            && pairs.loose(*from, *to)
        {
            pairs.join(*from, *to);
        }
    }
}

struct Marked {
    at: At,
    mark: Mark,
    print: String,
}

const NAMELESS: &str = "n|";

fn marked(all: &[Entry], lines: &[&str], by: By) -> Vec<Marked> {
    let mut seen: HashMap<(Kind, String), usize> = HashMap::new();
    let mut found = Vec::new();
    let mut mark = |at: At, kind: Kind, name: &str, says: &[&str], whole: &[&str]| {
        let headed = kind == Kind::Note || name.starts_with("d|");
        let head = whole.first().filter(|_| headed && kind != Kind::Words);
        let said = head.and_then(|one| tisty_markdown::idea_words(one));
        let called = short(name);
        let nth = seen.entry((kind, called.clone())).or_insert(0);
        *nth += 1;
        found.push(Marked {
            at,
            mark: Mark {
                kind,
                called,
                nth: *nth,
                says: match (says.is_empty(), said) {
                    (true, Some(said)) if name == NAMELESS && !said.is_empty() => short(said),
                    (true, _) => String::new(),
                    (false, _) => short(&says.join("\n")),
                },
                head: head.map(|one| short(one.trim())).unwrap_or_default(),
            },
            print: crate::docs::print_of_text(&whole.join("\n")),
        });
    };
    for (nth, entry) in all.iter().enumerate() {
        let at = At {
            entry: nth,
            piece: None,
        };
        let whole = unblank(&lines[entry.lines.clone()]);
        if by == By::Notes && entry.heading.is_some() {
            let says = whole.get(1..).unwrap_or_default();
            mark(at, Kind::Note, &note_name(whole), says, whole);
            continue;
        }
        let name = match (entry.day, &entry.heading) {
            (Some(day), _) => format!("d|{day}"),
            (None, Some(said)) => format!("h|{said}"),
            (None, None) => "o|".to_owned(),
        };
        let says = unblank(&lines[entry.words..entry.lines.end]);
        mark(at, Kind::Entry, &name, says, whole);
        for (nth, piece) in entry.pieces.iter().enumerate() {
            let at = At {
                piece: Some(nth),
                ..at
            };
            let whole = &lines[piece.lines.clone()];
            let (kind, named, says) = piece_name(piece, &name, whole);
            mark(at, kind, &named, says, whole);
        }
    }
    found
}

fn piece_name<'a, 'b>(
    piece: &Piece,
    under: &str,
    whole: &'b [&'a str],
) -> (Kind, String, &'b [&'a str]) {
    match piece.kind {
        PieceKind::Words => (Kind::Words, format!("w|{under}"), whole),
        PieceKind::Note => (Kind::Note, note_name(whole), &whole[1..]),
        PieceKind::Signed => {
            let at = piece.at.as_deref().unwrap_or_default();
            let via = piece.via.as_deref().unwrap_or_default();
            (Kind::Signed, format!("s|{at}|{via}"), &whole[1..])
        }
    }
}

// A note is named by its minute and colour, as `brainstorm::free_slot` deals them. With no minute it has no name.
fn note_name(whole: &[&str]) -> String {
    let head = whole
        .first()
        .and_then(|one| tisty_markdown::idea_words(one));
    let parts = head.map(tisty_markdown::idea_parts).unwrap_or_default();
    match parts.when {
        Some(when) => format!("{NAMELESS}{when}|{}", parts.hue.unwrap_or_default()),
        None => NAMELESS.to_owned(),
    }
}

// A letter first, so it is never taken for the place an entry has among the others.
fn short(said: &str) -> String {
    let sum = Sha256::digest(said.as_bytes());
    let digits = (0..9).map(|nth| {
        let (byte, bit) = (nth * 5 / 8, nth * 5 % 8);
        let two = u16::from_be_bytes([sum[byte], sum[byte + 1]]);
        char::from(DIGITS[usize::from(two >> (11 - bit) & 31)])
    });
    std::iter::once('e').chain(digits).collect()
}

/// What was last seen here of a document whose entries somebody asked for, or none when nobody did.
pub fn seen(data: &Path, file: &str) -> Option<Seen> {
    let at = crate::docs::resolve(&data.join(SEEN), file).ok()?;
    serde_json::from_slice(&std::fs::read(at).ok()?).ok()
}

/// Kept only once the log holds the news, or the next reading would take them for told.
pub fn keep(data: &Path, file: &str, seen: &Seen) -> Result<()> {
    let said = serde_json::to_vec(seen).map_err(|e| Error::Io(std::io::Error::other(e)))?;
    crate::docs::kept_aside(&data.join(SEEN), file, &said)
}

pub(crate) fn forget(data: &Path, file: &str) {
    if let Ok(at) = crate::docs::resolve(&data.join(SEEN), file) {
        let _ = std::fs::remove_file(at);
    }
}

#[cfg(test)]
#[path = "entry_names_test.rs"]
mod tests;
