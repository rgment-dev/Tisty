//! A file of a folder outside that is a document of its own. It only comes in: nothing here writes, moves or takes away
//! a file.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ulid::Ulid;

use super::book::one_name;
use super::born;
use super::form::{blank, fenced};
use super::keys::about;
use super::round::{Does, Meant, Round, looked, only_in, reached};
use super::shaped::{on_disk, shows_none};
use super::union::{Due, Held, Here, Laid, Set, Target, Union, signed, words};
use super::{Act, Book, Case, Desk, Drift, Finish, Foreseen, Form, Grant, Row, Thing, Ways, Why};
use super::{Answer, Gives, Shaped, Side, Sides, Waiting, decide, weigh};
use crate::docs::{BODY_AT_MOST, settled};
use crate::event::Whose;
use crate::linked::{escapes, path_key, printed};
use crate::model::{DocId, FolderId, Kept};
use crate::pieces::{self, connects_by_name, connects_by_words, does};
use crate::veiled::{self, Hides, Seal, veiled};

/// A file somebody may still be writing is left for the next look.
const SETTLES: Duration = Duration::from_secs(2);
/// The same on every computer, so that what is told apart is only the file.
const BORN_MS: u64 = 1_767_225_600_000;
/// What reads as it is written. Any other text is a block of code under its name.
const AS_WRITTEN: &[&str] = &["md", "markdown", "mdc", "txt", "text", "log"];

/// The folder of Tisty that what comes goes to, as the person chose it on this computer. With none, it is in no folder.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lands {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<FolderId>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Texts {
    pub files: Vec<PathBuf>,
    /// Whether there are more than are brought.
    pub more: bool,
}

/// What only this computer can tell of the folders a union brings from.
pub trait Outside {
    /// The files with words below a folder of a place that come from it, always in one order.
    fn texts(&self, whose: &Whose, place: &str, root: &Path, inside: &str) -> Result<Texts, Why>;
    /// Whether whoever set the union may put new documents there.
    fn takes(&self, whose: &Whose, lands: Lands) -> bool;
    /// Whether it may go on with one that came.
    fn keeps(&self, whose: &Whose, kept: &Kept) -> bool;
    /// Whether a new document of a union that goes both ways would be made in the folder of that union.
    fn bears(&self) -> bool {
        false
    }
    /// What hides the secrets of a file, with marks of its own.
    fn seal(&self, about: String) -> Option<Seal>;
}

/// What a thing that only comes in is read with.
#[derive(Debug, Clone, Copy)]
pub struct Comes<'a> {
    pub seal: &'a Seal,
    /// There is no document of it yet.
    pub new: bool,
    /// It has the name of what another document was made of.
    pub alike: bool,
    /// The print of a file whose document goes back to it, as it was when that was told. None when it only comes in.
    pub goes_back: Option<&'a str>,
}

/// The same, as it is laid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Coming {
    pub(super) seal: Seal,
    pub(super) new: bool,
    pub(super) alike: bool,
    pub(super) goes_back: Option<String>,
}

impl Coming {
    pub(super) fn told(&self) -> Comes<'_> {
        Comes {
            seal: &self.seal,
            new: self.new,
            alike: self.alike,
            goes_back: self.goes_back.as_deref(),
        }
    }
}

/// Which document a file is, the same each time it is looked at: known by it, what came once does not come again though
/// all this computer remembers were lost. `key` tells apart the documents of a file that is several.
pub fn born_of(from: &str, computer: &str, inside: &str, key: Option<&str>) -> DocId {
    let mut print = Sha256::new();
    print.update(b"tisty.came.v1\0");
    let name = one_name(Path::new(inside));
    for one in [from, computer, &name].into_iter().chain(key) {
        print.update((one.len() as u64).to_be_bytes());
        print.update(one.as_bytes());
    }
    let print: [u8; 32] = print.finalize().into();
    let mut said = [0; 16];
    said.copy_from_slice(&print[..16]);
    Ulid::from_parts(BORN_MS, u128::from_be_bytes(said))
}

/// The document a file reads as, with its secrets under a mark.
pub fn words_of(at: &Path, bytes: &[u8], seal: &Seal) -> Result<String, Why> {
    let name = at.file_name().unwrap_or_default().to_string_lossy();
    let text = veiled::text_of(bytes).filter(|text| !text.contains('\0'));
    let shown = veiled(&text.ok_or(Why::Unfit)?, Hides::of(&name), seal).text;
    if seal.hides() && veiled::says_more(bytes, Some(&shown), &|| false) != Some(false) {
        return Err(Why::Showing);
    }
    // Read as it was written: with two bytes for a letter, one with no words does not look empty.
    if blank(&shown) {
        return Err(Why::Emptied);
    }
    let shown = shown.replace("\r\n", "\n");
    let ending = at.extension().map(|one| one.to_string_lossy());
    let ending = ending.unwrap_or_default().to_lowercase();
    let whole = match ending.is_empty() || AS_WRITTEN.contains(&&*ending) {
        true => shown,
        false => {
            let name = veiled(&name, Hides::Known, seal).text;
            format!("# {name}\n\n{}", fenced(&shown, &ending))
        }
    };
    let whole = settled(&whole);
    match whole.len() as u64 > BODY_AT_MOST {
        true => Err(Why::TooBig),
        false => Ok(whole),
    }
}

/// Whether somebody wrote it a moment ago, and may not have ended.
pub fn settling(at: &Path) -> bool {
    let wrote = std::fs::metadata(at).and_then(|told| told.modified());
    // One of tomorrow tells nothing of when it was written.
    wrote.is_ok_and(|wrote| wrote.elapsed().is_ok_and(|ago| ago < SETTLES))
}

fn stamp(at: &Path) -> Option<(u64, SystemTime)> {
    let told = std::fs::metadata(at).ok()?;
    Some((told.len(), told.modified().ok()?))
}

/// What `look` finds in its file, once nobody is writing it.
fn calm<T>(
    one: &Thing,
    look: impl FnOnce(&Thing) -> Result<Option<T>, Why>,
) -> Result<Option<T>, Why> {
    let before = stamp(&one.at);
    let now = look(one)?;
    if now.is_some() && (settling(&one.at) || stamp(&one.at) != before) {
        return Err(Why::Moving);
    }
    // A link put in its place while it was read would have given the words of another file.
    match escapes(one.root, &one.at) {
        true => Err(Why::Linked),
        false => Ok(now),
    }
}

/// Whether it connects a program to an agent, by its name or by what it says. No yes lets one of those in.
fn connects(one: &Thing, file: &[u8]) -> bool {
    let says = |file: &[u8]| {
        connects_by_words(&one.at, file) || does(&one.at, file) == Some(pieces::Does::Connects)
    };
    // Whatever way its letters were written, it is what comes of them that is judged.
    connects_by_name(one.root, &one.at)
        || says(file)
        || veiled::text_of(file).is_some_and(|text| says(text.as_bytes()))
}

/// Whether they say the same, however each computer numbered what it hid.
fn same(one: &str, other: &str) -> bool {
    settled(&veiled::unnumbered(one)) == settled(&veiled::unnumbered(other))
}

fn said(words: &str) -> String {
    printed(settled(words).as_bytes())
}

/// What is known of its file the last time. What was agreed under another form is read again.
fn base(book: &Book, one: &Thing, now: Option<&[u8]>) -> Option<Row> {
    let row = book.row(&one.at);
    let row = row.filter(|row| row.came && row.doc == one.doc)?.clone();
    Some(match row.shaped == one.shaped.is_some() {
        true => one.uncovered(row, now),
        false => Row {
            file: String::new(),
            ..row
        },
    })
}

fn judged(book: &Book, one: &Thing, drift: &Drift, here: &str, there: Option<&str>) -> Act {
    let case = Case {
        ways: one.ways,
        asks: one.asks,
        runs: false,
        others: false,
        elsewhere: false,
        first: false,
        blank: false,
        seen: there,
        answer: book.answered(&one.at),
    };
    decide(drift, here, &case)
}

/// Whether the person said to keep the file with both sides as they are.
fn says_yes(book: &Book, one: &Thing, here: &str, there: Option<&str>) -> bool {
    let yes =
        |one: &Answer| one.keep == Side::File && one.here == here && one.there.as_deref() == there;
    book.answered(&one.at).is_some_and(yes)
}

/// What is to be done with one that comes in, with nothing done yet.
pub(super) fn meant(book: &Book, one: &Thing, comes: Comes<'_>) -> Meant {
    if let Some(shaped) = one.shaped {
        return formed(book, one, comes, shaped);
    }
    let now = match calm(one, looked) {
        Ok(now) => now,
        Err(why) => return Meant::waits(why),
    };
    let there = now.as_deref().map(printed);
    if now.as_deref().is_some_and(|now| connects(one, now)) {
        return Meant {
            there,
            ..Meant::waits(Why::Connects)
        };
    }
    let here = said(one.words);
    let base = base(book, one, now.as_deref()).filter(|_| !comes.new);
    let hidden = one.hidden(base.as_ref(), now.as_deref());
    let drift = match (comes.new, now.clone()) {
        (true, None) => return Meant::only(Act::Rest),
        (true, Some(now)) => Drift::File { now },
        (false, now) => weigh(base.as_ref(), &here, now),
    };
    let judged = judged(book, one, &drift, &here, there.as_deref());
    let (act, does) = match (drift, now) {
        (Drift::Same | Drift::Doc | Drift::Gone, _) | (_, None) => (judged, Does::Nothing),
        (_, Some(now)) => {
            let yes = says_yes(book, one, &here, there.as_deref());
            let does = reads(one, comes, judged, brings(one, comes, &now, yes));
            only_in(does, now, hidden)
        }
    };
    Meant {
        act,
        judged,
        does,
        here: Some(here),
        there,
        lost: false,
        against: None,
        bare: false,
        moved: Side::File,
    }
}

/// The same of one whose words only its plugin can give. A long one is told by its print alone.
fn formed(book: &Book, one: &Thing, comes: Comes<'_>, shaped: Shaped<'_>) -> Meant {
    let now = calm(one, |one| reached(one).and_then(|()| on_disk(one)));
    let now = match now {
        Ok(now) => now,
        Err(why) => return Meant::waits(why),
    };
    let Some((there, text)) = now else {
        let act = match (comes.new, base(book, one, None)) {
            (true, _) => Act::Rest,
            (false, None) => Act::Wait(Why::OnlyBack),
            (false, Some(_)) => Act::Wait(Why::Gone),
        };
        return Meant::only(act);
    };
    let connects = match &text {
        Some(text) => connects(one, text),
        None => connects_by_name(one.root, &one.at),
    };
    if connects {
        return Meant {
            there: Some(there),
            ..Meant::waits(Why::Connects)
        };
    }
    let here = said(one.words);
    let base = base(book, one, text.as_deref());
    // A long one says something, whatever it is.
    let now = text.clone().unwrap_or_else(|| b"-".to_vec());
    let drift = match &base {
        _ if comes.new => Drift::File { now },
        None => Drift::Stranger { now },
        Some(base) => match (base.said == here, base.file == there) {
            (true, true) => Drift::Same,
            _ if base.apart => Drift::Both { now },
            (false, true) => Drift::Doc,
            (true, false) => Drift::File { now },
            (false, false) => Drift::Both { now },
        },
    };
    let mut judged = judged(book, one, &drift, &here, Some(&there));
    let mut bare = false;
    if judged == Act::Bring {
        // Before its plugin is asked for a document that may not say so.
        match one.bares(text.as_deref()) {
            Ok(so) => bare = so,
            Err(why) => judged = Act::Wait(why),
        }
    }
    let (act, does) = match drift {
        Drift::Same | Drift::Doc => (judged, Does::Nothing),
        _ => {
            let yes = says_yes(book, one, &here, Some(&there));
            let given = given(one, shaped, (&there, bare), yes);
            let given = given.map(|(words, hid)| (words, Finish::default(), hid));
            reads(one, comes, judged, given)
        }
    };
    Meant {
        act,
        judged,
        does,
        here: Some(here),
        there: Some(there),
        lost: false,
        against: None,
        bare,
        moved: Side::File,
    }
}

/// What its plugin gave for it, while both are as they were then, and how many passwords of the file it does not say.
fn given(
    one: &Thing,
    shaped: Shaped<'_>,
    (there, bare): (&str, bool),
    yes: bool,
) -> Result<(String, usize), Why> {
    let here = printed(one.words.as_bytes());
    let formed = shaped.formed.filter(|formed| {
        formed.here == here && formed.there.as_deref() == Some(there) && formed.bare == bare
    });
    let formed = formed.ok_or(Why::Moving)?;
    let Gives::Words(words) = formed.gives.as_ref().map_err(|why| *why)? else {
        return Err(Why::Moving);
    };
    let words = settled(words);
    if words.len() as u64 > BODY_AT_MOST {
        return Err(Why::TooBig);
    }
    if formed.hid > 0 && !bare && one.left_out() {
        return Err(Why::Secret);
    }
    shows_none(&words, bare)?;
    match blank(&words) && !yes {
        true => Err(Why::Emptied),
        false => Ok((words, formed.hid)),
    }
}

/// The same, or what is known of it while its plugin gave nothing yet.
pub(super) fn foreseen(book: &Book, one: &Thing, comes: Comes<'_>) -> Meant {
    let meant = meant(book, one, comes);
    match one.shaped.is_some_and(|one| one.formed.is_none()) {
        true => Meant {
            act: meant.judged,
            ..meant
        },
        false => meant,
    }
}

/// The file moved, or nobody knows since when it says so. With the very words of its document there is nothing to ask.
fn reads(
    one: &Thing,
    comes: Comes<'_>,
    judged: Act,
    brings: Result<(String, Finish, usize), Why>,
) -> (Act, Does) {
    let (now, file) = (Vec::new(), Vec::new());
    match brings {
        // Noted each time, or the next change of the file would find nothing to weigh it against.
        Ok((words, finish, hid))
            if !comes.new && (judged == Act::Note || same(&words, one.words)) =>
        {
            (Act::Note, Does::Note { file, finish, hid })
        }
        Ok((words, finish, hid)) if judged == Act::Bring => {
            let does = Does::Bring {
                words,
                now,
                file,
                finish,
                hid,
            };
            (judged, does)
        }
        // One that could not come in anyway is nothing to ask about.
        Err(why) if judged == Act::Bring || (comes.new && judged == Act::Wait(Why::Asks)) => {
            (Act::Wait(why), Does::Nothing)
        }
        _ if comes.alike && judged == Act::Wait(Why::Asks) => {
            (Act::Wait(Why::Alike), Does::Nothing)
        }
        _ => (judged, Does::Nothing),
    }
}

/// What its document is to say, and how many passwords it has under a mark. One left with no words empties it only with
/// the person's `yes`.
fn brings(
    one: &Thing,
    comes: Comes<'_>,
    now: &[u8],
    yes: bool,
) -> Result<(String, Finish, usize), Why> {
    if let Some(goes_back) = comes.goes_back {
        return born::brings(one, goes_back, now);
    }
    let read = |seal: &Seal| match words_of(&one.at, now, seal) {
        Err(Why::Emptied) if yes => Ok(settled("")),
        told => told,
    };
    let (words, hid) = match (read(comes.seal), one.keys_in(now, one.hides())) {
        (Err(why), _) if why != Why::Showing => return Err(why),
        (Ok(words), Ok(many)) if many == 0 || one.keys.is_none() => (words, many),
        (Err(why), Ok(0)) => {
            one.comes_whole(now, one.hides(), why)?;
            (read(&Seal::open())?, 0)
        }
        (words, many) => match one.comes_in(now, one.hides()) {
            Ok(Some((_, many))) => (words?, many),
            Ok(None) => (read(&Seal::open())?, 0),
            // Its document came so from another computer, and there is nothing to bring.
            Err(Why::Keys)
                if !comes.new && words.as_ref().is_ok_and(|words| same(words, one.words)) =>
            {
                (words?, many?)
            }
            Err(why) => return Err(why),
        },
    };
    Ok((words, Finish::default(), hid))
}

/// What the person is shown that it brings. Until its passwords may come in they read covered, and are asked about after.
/// What no mark covers is shown as the person has it.
fn shown(one: &Thing, comes: Comes<'_>, now: &[u8]) -> Option<String> {
    let covered = || {
        let unsaid = Thing {
            keys: None,
            calling: None,
            ..one.clone()
        };
        brings(&unsaid, comes, now, true)
    };
    match brings(one, comes, now, true).or_else(|_| covered()) {
        Ok((words, ..)) => Some(words),
        Err(why) if why.of_keys() && comes.goes_back.is_none() => {
            words_of(&one.at, now, &Seal::open()).ok()
        }
        Err(_) => None,
    }
}

/// Both sides, for the person to choose, with the secrets of the file covered as they would come in.
pub(super) fn sides(one: &Thing, comes: Comes<'_>, there: &[u8]) -> Option<Sides> {
    let brings = shown(one, comes, there)?;
    Some(Sides {
        here: settled(one.words).into_bytes(),
        there: brings.clone().into_bytes(),
        brings: Some(brings),
        runs: false,
    })
}

/// What a yes would bring in, or nothing when either side is no longer as it was `seen`.
pub(super) fn waiting(
    one: &Thing,
    comes: Comes<'_>,
    now: &[u8],
    seen: &Foreseen,
) -> Option<Waiting> {
    let same = Some(said(one.words)) == seen.here && Some(printed(now)) == seen.there;
    let will = shown(one, comes, now).filter(|_| same)?;
    // What a new one says before its file has a word is nobody's yet.
    let was = if comes.new { "" } else { one.words };
    Some(Waiting {
        keep: Side::File,
        was: Some(was.as_bytes().to_vec()),
        will: will.into_bytes(),
        runs: Vec::new(),
        whys: vec![if comes.alike { Why::Alike } else { Why::Asks }],
    })
}

pub(super) fn stood<D: Desk>(
    round: &mut Round<'_, D>,
    book: &mut Book,
    one: &Thing,
    comes: Comes<'_>,
) -> Act {
    let meant = meant(book, one, comes);
    let (there, bare) = (meant.there.unwrap_or_default(), meant.bare);
    match meant.does {
        Does::Note { hid, .. } => followed(book, one, row(one, one.words, there, (hid, bare))),
        Does::Bring {
            words, finish, hid, ..
        } => {
            let brought = round
                .stands(one, &one.at)
                .and_then(|()| round.bring(one, &words));
            if comes.goes_back.is_some() {
                let kept = brought
                    .and_then(|()| round.keeps(book, one, &words, there, (finish, hid, bare)));
                return kept.map_or_else(Act::Wait, |()| meant.act);
            }
            if let Err(why) = brought {
                return Act::Wait(why);
            }
            followed(book, one, row(one, &words, there, (hid, bare)));
        }
        Does::Nothing => {}
        Does::Write { .. } => return Act::Wait(Why::Failed),
    }
    if matches!(meant.act, Act::Rest | Act::Note) {
        book.kept_by(&one.at, one.from);
    }
    meant.act
}

/// Known by where its file is now, and by where it was no more.
fn followed(book: &mut Book, one: &Thing, row: Row) {
    let of_it = |row: &&Row| row.came && row.doc == one.doc && row.from == one.from;
    let left = book.rows().filter(of_it).filter(|row| is_gone(&row.at));
    let left: Vec<PathBuf> = left.map(|row| row.at.clone()).collect();
    for at in left {
        book.forget(&*at);
    }
    book.lay(row);
}

pub(super) fn is_gone(at: &Path) -> bool {
    std::fs::symlink_metadata(at).is_err_and(|why| why.kind() == std::io::ErrorKind::NotFound)
}

fn row(one: &Thing, words: &str, file: String, (hid, bare): (usize, bool)) -> Row {
    Row {
        at: one.at.clone(),
        doc: one.doc.to_owned(),
        from: one.from.to_owned(),
        said: said(words),
        file,
        before: Vec::new(),
        words: String::new(),
        finish: Finish::default(),
        came: true,
        hid,
        dropped: bare && hid > 0,
        shaped: one.shaped.is_some(),
        apart: false,
        part: None,
    }
}

/// Every file that comes in by a union, after all that go out: a new one that another keeps is not for it to take.
pub(super) fn due(here: &Here<'_>, book: &Book, laid: &mut Laid) {
    let alive = here.state.mirrors().flat_map(|one| {
        let name = one.name();
        let to = one.union.into_iter().flat_map(|union| union.to);
        to.map(move |to| signed(&name, &to.place))
    });
    let alive: BTreeSet<String> = alive.collect();
    let brought = book.rows().filter(|row| row.came);
    let brought: BTreeSet<&str> = brought.map(|row| row.doc.as_str()).collect();
    // A file that a living document came from goes on being its own, and one that would go over it waits.
    let own = |row: &Row| {
        let doc = row.doc.parse().ok();
        row.came
            && alive.contains(&row.from)
            && doc.is_some_and(|id| here.state.docs.contains_key(&id))
    };
    let over = |one: &Due| book.row(&one.at).is_some_and(own);
    let (over, due): (Vec<_>, Vec<_>) = std::mem::take(&mut laid.due).into_iter().partition(over);
    laid.due = due;
    laid.held.extend(over.into_iter().map(|one| Held {
        mirror: one.mirror,
        place: Some(one.place),
        doc: Some(one.id),
        at: Some(one.at),
        part: one.part,
        why: Why::Two,
    }));
    let going = laid.due.iter().map(|one| path_key(one.at()));
    let pieces = book.rows().filter(|row| row.part.is_some());
    let mut taken: BTreeSet<String> = going.chain(pieces.map(|row| path_key(&row.at))).collect();
    for set in here.state.mirrors() {
        let Some(union) = set.union.as_ref().filter(|one| one.only_comes()) else {
            continue;
        };
        let mirror = set.name();
        let Some(grant) = book.granted(&mirror, &set.print()) else {
            laid.held.push(held(&mirror, None, Why::Unagreed));
            continue;
        };
        for target in &union.to {
            let bringing = Bringing {
                here,
                book,
                set: &set,
                union,
                mirror: &mirror,
                from: signed(&mirror, &target.place),
                place: &target.place,
                asks: grant.asks(union).0,
                alive: &alive,
                brought: &brought,
            };
            bringing.lay(target, grant, laid, &mut taken);
        }
    }
}

pub(super) fn held(mirror: &str, place: Option<&str>, why: Why) -> Held {
    Held {
        mirror: mirror.to_owned(),
        place: place.map(str::to_owned),
        doc: None,
        at: None,
        part: None,
        why,
    }
}

/// One folder that one union brings from.
struct Bringing<'a> {
    here: &'a Here<'a>,
    book: &'a Book,
    set: &'a Set<'a>,
    union: &'a Union,
    mirror: &'a str,
    from: String,
    place: &'a str,
    asks: Ways,
    /// What signs the files of every mirror in each of its places.
    alive: &'a BTreeSet<String>,
    /// The documents that came from some file.
    brought: &'a BTreeSet<&'a str>,
}

impl Bringing<'_> {
    fn lay(&self, target: &Target, grant: &Grant, laid: &mut Laid, taken: &mut BTreeSet<String>) {
        let waits = |why| held(self.mirror, Some(self.place), why);
        let (whose, ways) = (self.set.whose, self.union.ways);
        let place = match (self.here.places)(whose, self.place, ways) {
            Ok(place) => place,
            Err(why) => return laid.held.push(waits(why)),
        };
        let root = place.root;
        if !grant.reaches(self.place, &root) {
            return laid.held.push(waits(Why::Unagreed));
        }
        laid.looked.insert(self.from.clone(), root.clone());
        let folder = match target.at.is_empty() {
            true => root.clone(),
            false => root.join(&target.at),
        };
        if !place.plain {
            let open = laid.open.entry(root.clone()).or_default();
            open.push(folder.clone());
        }
        // While it is being asked nobody chose one yet, and then nothing is brought.
        let lands = (grant.lands).is_none_or(|one| self.here.outside.takes(whose, one));
        if !lands {
            laid.held.push(waits(Why::Unagreed));
        }
        let texts = (self.here.outside).texts(whose, self.place, &root, &target.at);
        let texts = texts.unwrap_or_else(|why| {
            laid.held.push(waits(why));
            Texts::default()
        });
        if texts.more {
            laid.held.push(waits(Why::TooBig));
        }
        let came = |row: &&Row| row.came && row.from == self.from && row.at.starts_with(&folder);
        let came: Vec<&Row> = self.book.rows().filter(came).collect();
        let known: BTreeSet<String> = came.iter().map(|row| path_key(&row.at)).collect();
        let fresh = texts.files.into_iter();
        let fresh = fresh.filter(|at| lands || known.contains(&path_key(at)));
        let mut all: BTreeMap<String, PathBuf> =
            (came.iter().map(|row| row.at.clone()).chain(fresh))
                .map(|at| (path_key(&at), at))
                .collect();
        let renamed = self.renamed(&root, &all);
        for (_, was) in renamed.values() {
            all.remove(was);
        }
        for (key, at) in all {
            if taken.contains(&key) {
                continue;
            }
            match self.one(&root, at, renamed.get(&key).map(|(doc, _)| *doc)) {
                Some(Ok(due)) => {
                    taken.insert(key);
                    laid.due.push(due);
                }
                Some(Err(held)) => laid.held.push(held),
                None => {}
            }
        }
    }

    /// The files that only have another name now, each with its document and where it was: what they say is what a file
    /// that is gone said.
    fn renamed(
        &self,
        root: &Path,
        all: &BTreeMap<String, PathBuf>,
    ) -> BTreeMap<String, (DocId, String)> {
        let fresh: Vec<_> = (all.iter())
            .filter(|(_, at)| self.book.row(at.as_path()).is_none())
            .collect();
        if fresh.is_empty() {
            return BTreeMap::new();
        }
        let gone = self.book.rows().filter(|row| {
            row.came && row.from == self.from && row.at.starts_with(root) && is_gone(&row.at)
        });
        let mut gone: Vec<&Row> = gone.collect();
        let mut found = BTreeMap::new();
        for (key, at) in fresh {
            if gone.is_empty() {
                break;
            }
            if escapes(root, at) || crate::holes::a_hole(at) {
                continue;
            }
            let now = match self.union.shaped {
                Some(_) => crate::attach::fingerprint_of(at).ok(),
                None => {
                    let now = crate::linked::on_disk(at).ok().flatten();
                    now.as_deref().map(printed)
                }
            };
            let Some(now) = now else {
                continue;
            };
            let Some(nth) = gone.iter().position(|row| row.file == now) else {
                continue;
            };
            let was = gone.remove(nth);
            if let Ok(doc) = was.doc.parse() {
                found.insert(key.clone(), (doc, path_key(&was.at)));
            }
        }
        found
    }

    /// Nothing for one that is not for it to bring: another mirror keeps the file, or the person deleted its document.
    fn one(&self, root: &Path, at: PathBuf, renamed: Option<DocId>) -> Option<Result<Due, Held>> {
        let state = self.here.state;
        let row = self.book.row(&at);
        let of_another = |row: &&Row| row.from != self.from && self.alive.contains(&row.from);
        if row.as_ref().is_some_and(of_another) {
            return None;
        }
        let inside = at.strip_prefix(root).ok()?.to_string_lossy();
        let seal = (self.here.outside).seal(about(&self.from, &at));
        let Some(seal) = seal else {
            return Some(Err(Held {
                at: Some(at.clone()),
                ..held(self.mirror, Some(self.place), Why::Failed)
            }));
        };
        let id = match (row, renamed) {
            (Some(row), _) => row.doc.parse::<DocId>().ok()?,
            (None, Some(id)) => id,
            (None, None) => self.born(root, &at, &inside, &seal),
        };
        let kept = state.docs.get(&id);
        if kept.is_none() && (state.trash.contains_key(&id) || state.is_erased(id)) {
            return None;
        }
        let waits = |why| {
            Some(Err(Held {
                doc: Some(id.into()),
                at: Some(at.clone()),
                ..held(self.mirror, Some(self.place), why)
            }))
        };
        if let Some(kept) = kept {
            if state.held_away(kept) {
                return waits(Why::Archived);
            }
            if !self.here.outside.keeps(self.set.whose, kept) {
                return waits(Why::Unagreed);
            }
        }
        let ways = self.union.ways;
        if let Err(why) = (self.here.lets)(self.set.whose, self.place, &at, ways) {
            return kept.and_then(|_| waits(why));
        }
        let body: Rc<str> = match kept.map(|kept| words(self.here.root, &kept.file)) {
            Some(Ok(body)) => body,
            Some(Err(why)) => return waits(why),
            None => "".into(),
        };
        let doc = id.to_string();
        Some(Ok(Due {
            mirror: self.mirror.to_owned(),
            from: self.from.clone(),
            place: self.place.to_owned(),
            id: id.into(),
            words: body,
            root: root.to_owned(),
            form: Form::default(),
            ways,
            short: Ways::default(),
            asks: self.asks,
            others: false,
            elsewhere: false,
            first: false,
            born: Finish::default(),
            plain: false,
            paused: self.book.paused(self.mirror, &doc, self.place),
            partly: false,
            keys: self.here.keys.clone(),
            earlier: self.here.earlier.clone(),
            part: None,
            lines: Vec::new(),
            comes: Some(Coming {
                seal,
                new: kept.is_none(),
                alike: false,
                goes_back: None,
            }),
            shaped: self.union.shaped.clone(),
            at,
            doc,
        }))
    }

    /// The document of a file nobody knows here. A folder that two computers share has the same files in both, and so has
    /// one that was moved: with the very words of one that came from there, it is the same.
    fn born(&self, root: &Path, at: &Path, inside: &str, seal: &Seal) -> DocId {
        let (state, here) = (self.here.state, &self.here.computer.0);
        let of = |computer: &str| born_of(&self.from, computer, inside, None);
        let known = |id: &DocId| {
            let thrown = || state.trash.get(id).map(|one| &one.kept);
            state.docs.get(id).or_else(thrown)
        };
        let own = of(here);
        // It came from another file by the same way in, when the place led to another folder.
        let moved = self.brought.contains(own.to_string().as_str());
        if !moved && (known(&own).is_some() || state.is_erased(own)) {
            return own;
        }
        let new = match moved {
            true => of(&format!("{here}\0{}", path_key(root))),
            false => own,
        };
        let others = state.devices.iter().filter(|one| one.0 != *here);
        let others = others.map(|one| of(&one.0));
        let all = moved.then_some(own).into_iter().chain(others);
        let all: Vec<_> = all.filter_map(|id| Some((id, known(&id)?))).collect();
        if all.is_empty() || escapes(root, at) || crate::holes::a_hole(at) {
            return new;
        }
        // Only its plugin can tell what it says. Taken for the same, the person chooses if it says something else.
        if self.union.shaped.is_some() {
            return all.first().map_or(new, |(id, _)| *id);
        }
        let now = crate::linked::on_disk(at).ok().flatten();
        let Some(now) = now.and_then(|now| words_of(at, &now, seal).ok()) else {
            return new;
        };
        let says = |kept: &Kept| match words(self.here.root, &kept.file) {
            Ok(body) => same(&body, &now),
            Err(_) => kept.print.as_deref() == Some(said(&now).as_str()),
        };
        let found = all.into_iter().find(|(_, kept)| says(kept));
        found.map_or(new, |(id, _)| id)
    }
}

#[cfg(test)]
#[path = "came_test.rs"]
mod tests;
