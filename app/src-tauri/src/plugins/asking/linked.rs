use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use serde_json::Value;
use tisty_core::api::syncing::linked as files;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::linked::{MOST_CHANGES, MOST_THERE_BYTES, MOST_TOGETHER_BYTES};
use tisty_plugin::calls::{Refused, text_arg};
use tisty_plugin::targets::{self, Bases};

use crate::answers::agents_sync::too_long;
use crate::plugin_bridge::words::Words;
use crate::plugins::Pass;
use crate::plugins::asking::changed::{Looked, asked_for, refused};
use crate::plugins::kept::bases::{linked_on_the_way, with_bases_here};
use crate::plugins::kept::linked_book::{self, Book};
use crate::plugins::kept::os_folders::Doors;

/// What a plugin asks for, of one file. Never the bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    /// A document's words there.
    Write { doc: String },
    /// The file it wrote taken away.
    Remove,
    /// What the file says now, into the document it was written from.
    Take,
    /// One of the copies kept of it, back over it.
    Restore { n: u64 },
    /// The file left as it stands, and no longer the plugin's.
    Loose,
}

impl Wish {
    fn method(&self) -> Method {
        match self {
            Self::Write { .. } | Self::Remove => Method::LinkedPropose,
            Self::Take | Self::Restore { .. } | Self::Loose => Method::LinkedResolve,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    path: String,
    wish: Wish,
}

// A change as the person is shown it. Their yes holds for this one alone: worked out again, it must come out the same.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Change {
    asked: Asked,
    spot: Spot,
    /// The document whose words go there or come back.
    doc: Option<String>,
    /// Whether the plugin wrote it before, with a yes.
    led: bool,
    /// What the file holds now, or None when there is none.
    disk: Option<Vec<u8>>,
    /// What changes: the file itself, or the document when its file is taken.
    was: Option<Vec<u8>>,
    will: Option<Vec<u8>>,
}

impl Change {
    fn does(&self) -> &'static str {
        match (&self.asked.wish, &self.was, &self.will) {
            (Wish::Take, _, _) => "takes",
            (Wish::Restore { .. }, _, _) => "restores",
            (_, was, will) if was == will => "adopts",
            (_, _, None) => "removes",
            (_, None, Some(_)) => "makes",
            (_, Some(_), Some(_)) => "changes",
        }
    }

    fn weight(&self) -> (usize, usize) {
        let long = |bytes: &Option<Vec<u8>>| bytes.as_ref().map_or(0, Vec::len);
        let there = long(&self.disk).max(long(&self.was));
        match self.asked.wish {
            Wish::Write { .. } => (long(&self.will), there),
            _ => (0, there.max(long(&self.will))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Among {
    path: String,
    #[serde(flatten)]
    looked: Told,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Told {
    Looked(Looked),
    Refused { kind: &'static str, why: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Spot {
    root: PathBuf,
    at: PathBuf,
}

static WAITING: Mutex<BTreeMap<String, Vec<(String, Change)>>> = Mutex::new(BTreeMap::new());
static WRITING: Mutex<()> = Mutex::new(());

pub fn changes(
    args: &Value,
    one: fn(&Value) -> Result<Asked, Refused>,
) -> Result<Vec<Asked>, Refused> {
    only(args, &["changes"])?;
    let all = args["changes"].as_array().ok_or(Refused::Invalid)?;
    if all.is_empty() || all.len() > MOST_CHANGES {
        return Err(Refused::Invalid);
    }
    let all: Vec<Asked> = all.iter().map(one).collect::<Result<_, _>>()?;
    let paths: BTreeSet<&str> = all.iter().map(|one| one.path.as_str()).collect();
    match paths.len() == all.len() {
        true => Ok(all),
        false => Err(Refused::Invalid),
    }
}

fn only(args: &Value, known: &[&str]) -> Result<(), Refused> {
    let all = args.as_object().ok_or(Refused::Invalid)?;
    match all.keys().all(|key| known.contains(&key.as_str())) {
        true => Ok(()),
        false => Err(Refused::Invalid),
    }
}

pub fn asked(args: &Value) -> Result<Asked, Refused> {
    only(args, &["path", "do", "doc"])?;
    let path = text_arg(args, "path")?.ok_or(Refused::Invalid)?.to_owned();
    let wish = match (text_arg(args, "do")?, text_arg(args, "doc")?) {
        (Some("write"), Some(doc)) => Wish::Write {
            doc: doc.to_owned(),
        },
        (Some("delete"), None) => Wish::Remove,
        _ => return Err(Refused::Invalid),
    };
    Ok(Asked { path, wish })
}

pub fn resolving(args: &Value) -> Result<Asked, Refused> {
    only(args, &["path", "keep", "copy"])?;
    let path = text_arg(args, "path")?.ok_or(Refused::Invalid)?.to_owned();
    let copy = &args["copy"];
    let wish = match text_arg(args, "keep")? {
        Some("file") if copy.is_null() => Wish::Take,
        Some("neither") if copy.is_null() => Wish::Loose,
        Some("copy") => Wish::Restore {
            n: copy.as_u64().ok_or(Refused::Invalid)?,
        },
        _ => return Err(Refused::Invalid),
    };
    Ok(Asked { path, wish })
}

/// What the window shows the person before anything is written. The plugin is never given this.
pub fn look(pass: &Pass, words: &Words<'_>, asked: Asked) -> Result<Looked, Refused> {
    with_bases_here(|bases| look_in(pass, words, asked, bases))
}

fn look_in(
    pass: &Pass,
    words: &Words<'_>,
    asked: Asked,
    bases: &Bases<'_>,
) -> Result<Looked, Refused> {
    let (looked, waits) = looked_at(pass, words, asked, bases)?;
    if let Some(change) = waits {
        wait(pass, vec![change]);
    }
    Ok(looked)
}

pub fn look_together(
    pass: &Pass,
    words: &Words<'_>,
    all: Vec<Asked>,
    stopped: &dyn Fn() -> bool,
) -> Result<Vec<Among>, Refused> {
    with_bases_here(|bases| look_together_in(pass, words, all, bases, stopped))
}

fn look_together_in(
    pass: &Pass,
    words: &Words<'_>,
    all: Vec<Asked>,
    bases: &Bases<'_>,
    stopped: &dyn Fn() -> bool,
) -> Result<Vec<Among>, Refused> {
    for one in &all {
        placed(pass, one, bases)?;
    }
    let mut waits = Vec::new();
    let mut own = 0;
    let mut told = Vec::with_capacity(all.len());
    for one in all {
        if stopped() {
            return Err(Refused::Cancelled);
        }
        let path = one.path.clone();
        let looked = looked_at(pass, words, one, bases).and_then(|(looked, change)| {
            if let Some(change) = change {
                let (brought, there) = change.1.weight();
                if there > MOST_THERE_BYTES {
                    return Err(Refused::Unfit);
                }
                if own + brought > MOST_TOGETHER_BYTES {
                    return Err(Refused::TooBig);
                }
                own += brought;
                waits.push(change);
            }
            Ok(looked)
        });
        told.push(Among {
            path,
            looked: match looked {
                Ok(looked) => Told::Looked(looked),
                Err(why) => Told::Refused {
                    kind: "refused",
                    why: why.code(),
                },
            },
        });
    }
    wait(pass, waits);
    Ok(told)
}

fn wait(pass: &Pass, changes: Vec<(String, Change)>) {
    WAITING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(pass.id().to_owned(), changes);
}

fn looked_at(
    pass: &Pass,
    words: &Words<'_>,
    asked: Asked,
    bases: &Bases<'_>,
) -> Result<(Looked, Option<(String, Change)>), Refused> {
    if asked.wish == Wish::Loose {
        let_go(pass, words, &asked, bases)?;
        return Ok((Looked::Settled, None));
    }
    let change = worked_out(pass, words, asked, bases, true)?;
    // One that already says so and is not the plugin's is asked for too: to answer at once would tell it what is there.
    if change.was == change.will && change.led {
        settled(pass, words, &change)?;
        return Ok((Looked::Settled, None));
    }
    // Too much of the plugin's own words is said so; too much in the file, or in a copy of it, is not.
    let own = matches!(change.asked.wish, Wish::Write { .. });
    if own && change.will.as_deref().is_some_and(too_long) {
        return Err(Refused::TooBig);
    }
    let title = match &change.asked.wish {
        Wish::Write { doc } => words.title(doc),
        Wish::Take => change.doc.as_deref().and_then(|doc| words.title(doc)),
        _ => None,
    };
    let ticket = ulid::Ulid::generate().to_string();
    let looked = asked_for(
        &ticket,
        change.does(),
        &change.spot.at,
        title,
        (change.was.as_deref(), change.will.as_deref()),
    )?;
    Ok((looked, Some((ticket, change))))
}

/// The person said yes to what that ticket showed. Everything is judged again, and anything that moved refuses.
/// Whether a document changed, for the window to read it again.
pub fn write(
    plugin: &str,
    let_in: LetIn<'_>,
    words: &Words<'_>,
    ticket: &str,
) -> Result<bool, Refused> {
    with_bases_here(|bases| write_in((plugin, let_in), words, ticket, bases))
}

/// The door, that lets the plugin in to the call that made what waits, or not any more.
pub type LetIn<'a> = &'a dyn Fn(Method) -> Result<Pass, Refused>;

fn write_in(
    (id, let_in): (&str, LetIn<'_>),
    words: &Words<'_>,
    ticket: &str,
    bases: &Bases<'_>,
) -> Result<bool, Refused> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let waiting = || WAITING.lock().unwrap_or_else(PoisonError::into_inner);
    let shown = waiting()
        .get(id)
        .and_then(|all| all.iter().find(|(one, _)| one == ticket))
        .map(|(_, change)| change.clone())
        .ok_or(Refused::Missing)?;
    let takes = shown.asked.wish == Wish::Take;
    let done = let_in(shown.asked.wish.method()).and_then(|pass| {
        match worked_out(&pass, words, shown.asked.clone(), bases, false)? == shown {
            true => put(&pass, words, &shown),
            false => Err(Refused::Changed),
        }
    });
    // A file held for a moment by another program: the same yes may be given again.
    if done != Err(Refused::Failed)
        && let Some(all) = waiting().get_mut(id)
    {
        all.retain(|(one, _)| one != ticket);
    }
    done.map(|()| takes)
}

/// A plugin taken away leaves its files and the copies of what they replaced, but is no longer their author, and what
/// it had waiting for a yes is gone.
pub fn disown(private: &Path, plugin: &str) {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    WAITING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(plugin);
    linked_book::disown(private, plugin);
}

// `hushed` for the look, which the plugin hears of: whatever is wrong with the file there is told in one same word.
fn worked_out(
    pass: &Pass,
    words: &Words<'_>,
    asked: Asked,
    bases: &Bases<'_>,
    hushed: bool,
) -> Result<Change, Refused> {
    let (folder, book) = book(pass, words)?;
    let (base, at) = placed(pass, &asked, bases)?;
    let within = at.parent().unwrap_or(&at);
    if let Some(lacks) = Doors::here(&words.paths().private()).lacking(bases.home, within) {
        return Err(Refused::Lacks(lacks));
    }
    let led = book.doc(&at).is_some();
    let doc = match &asked.wish {
        Wish::Write { doc } => Some(doc.clone()),
        // Any other file was never the plugin's: it may neither take it away nor learn of it, so the disk is not read.
        _ => Some(book.doc(&at).ok_or(Refused::Unfit)?.to_owned()),
    };
    let spot = spot(pass, (base, at), &book, bases)?;
    let disk = files::on_disk(&spot.at).map_err(|why| match hushed {
        true => Refused::Unfit,
        false => refused(why),
    })?;
    let named = doc.as_deref().unwrap_or_default();
    let (was, will) = match &asked.wish {
        Wish::Write { doc } => (disk.clone(), Some(words.wanted(doc, &spot.at)?)),
        Wish::Remove | Wish::Loose => (disk.clone(), None),
        Wish::Restore { n } => {
            let written = book.spelled(&spot.at).ok_or(Refused::Unfit)?;
            let copy = files::read_kept(&folder, written, *n).map_err(refused)?;
            (disk.clone(), Some(copy))
        }
        Wish::Take => {
            let now = disk.as_deref().ok_or(Refused::Unfit)?;
            let (was, will) = words.taken(named, now)?;
            (Some(was), Some(will))
        }
    };
    Ok(Change {
        asked,
        spot,
        doc,
        led,
        disk,
        was,
        will,
    })
}

// Nothing on disk is read or touched, so it goes even when the file now is a link or too large.
fn let_go(pass: &Pass, words: &Words<'_>, asked: &Asked, bases: &Bases<'_>) -> Result<(), Refused> {
    let (_, at) = placed(pass, asked, bases)?;
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let (folder, mut book) = book(pass, words)?;
    if book.doc(&at).is_none() {
        return Err(Refused::Unfit);
    }
    book.drop(&at);
    book.save(&folder).map_err(|_| Refused::Failed)
}

fn placed(pass: &Pass, asked: &Asked, bases: &Bases<'_>) -> Result<(PathBuf, PathBuf), Refused> {
    pass.needs(asked.wish.method().permission())?;
    let (base, at) = targets::unspelled(&asked.path, bases).ok_or(Refused::Invalid)?;
    if !targets::allows(&pass.linked(), &at, bases) {
        return Err(Refused::Unapproved);
    }
    Ok((base, at))
}

fn spot(
    pass: &Pass,
    named: (PathBuf, PathBuf),
    book: &Book,
    bases: &Bases<'_>,
) -> Result<Spot, Refused> {
    // A file already written keeps the spelling it was written under: its copies are shelved by it.
    let (base, at) = book
        .spelled(&named.1)
        .and_then(|old| targets::spelled(&pass.linked(), old, bases))
        .and_then(|said| targets::unspelled(&said, bases))
        .unwrap_or(named);
    let root = app_folder(base.clone(), &at, bases);
    if linked_on_the_way(&base, &at, bases) || files::escapes(&root, &at) {
        return Err(Refused::Unfit);
    }
    Ok(Spot { root, at })
}

// Under the home, the first folder is the app's own: an emptied folder goes only below it.
fn app_folder(base: PathBuf, at: &Path, bases: &Bases<'_>) -> PathBuf {
    if bases.home != Some(base.as_path()) {
        return base;
    }
    let first = at
        .strip_prefix(&base)
        .ok()
        .and_then(|rest| rest.components().next())
        .map(|step| base.join(step));
    first.filter(|one| one != at).unwrap_or(base)
}

fn book(pass: &Pass, words: &Words<'_>) -> Result<(PathBuf, Book), Refused> {
    let folder = linked_book::folder(&words.paths().private(), pass.id());
    // Without a name for this computer its book could never be told from another's.
    let here = tisty_core::machine::here().ok_or(Refused::Failed)?;
    let book = Book::open(&folder, &here);
    Ok((folder, book))
}

fn settled(pass: &Pass, words: &Words<'_>, change: &Change) -> Result<(), Refused> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let (folder, mut book) = book(pass, words)?;
    // One that already said so without the plugin is not its file: nobody said yes to that.
    if book.doc(&change.spot.at).is_none() {
        return Ok(());
    }
    noted(&mut book, change);
    book.save(&folder).map_err(|_| Refused::Failed)
}

// A copy put back leaves the book as it was: the file then stands as one changed outside, which it is.
fn noted(book: &mut Book, change: &Change) {
    let at = &change.spot.at;
    let doc = change.doc.as_deref().unwrap_or_default();
    match (&change.asked.wish, &change.will, &change.disk) {
        (Wish::Write { .. }, Some(bytes), _) | (Wish::Take, _, Some(bytes)) => {
            book.note(at, bytes, doc);
        }
        (Wish::Restore { .. }, _, _) => {}
        _ => book.drop(at),
    }
}

fn put(pass: &Pass, words: &Words<'_>, change: &Change) -> Result<(), Refused> {
    let (folder, mut book) = book(pass, words)?;
    let Spot { root, at } = &change.spot;
    let seen = change.disk.as_deref().map(files::printed);
    match (&change.asked.wish, &change.will) {
        (Wish::Take, Some(body)) => {
            let was = change.was.as_deref().unwrap_or_default();
            words.take(change.doc.as_deref().unwrap_or_default(), was, body)?;
        }
        // Only the plugin's word over it is new.
        (_, Some(_)) if change.was == change.will => {}
        (_, Some(bytes)) => {
            files::write_over(&folder, at, bytes, Some(&seen)).map_err(refused)?;
        }
        (_, None) => {
            files::remove(&folder, &mut book, root, at, Some(&seen)).map_err(refused)?;
        }
    }
    noted(&mut book, change);
    // The file is as the person said already: a book left behind only makes the next look settle it.
    if book.save(&folder).is_err() {
        tisty_core::witness::warn(
            tisty_core::witness::channel::WINDOW,
            "a plugin's file was written but its book could not be kept",
            &[],
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "linked_test.rs"]
mod tests;

#[cfg(test)]
#[path = "linked_resolved_test.rs"]
mod resolving;

#[cfg(test)]
#[path = "linked_together_test.rs"]
mod several;
