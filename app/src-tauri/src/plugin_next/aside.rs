//! A line or an item the person wrote, taken out of its file or given back to it, over the very change they are shown.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use jiff::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};
use tauri::Manager;
use tisty_core::Paths;
use tisty_core::api::sharing::veiled::VeilKey;
use tisty_core::api::syncing::aside::{self, Aside, Why, runs};
use tisty_core::api::syncing::linked::{Fault as Trouble, printed};
use tisty_core::api::syncing::mirror::Book;
use tisty_core::api::syncing::pieces::{Kind, Piece, Refused as Unfit};
use tisty_core::event::Whose;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::files::{PlaceKind, PlaceState, PlaceUse};
use tisty_plugin::calls::mirror::aside::{
    AsideCard, AsideKind, AsidePart, FileSetAside, FilesListAside, FilesPutBack, FilesSetAside,
    MOST_ASIDE,
};
use tisty_plugin::calls::things::{Outcome, Settled, Thing};
use tisty_plugin::calls::{Cause, Fault, Listed, Refused, json as said, read};
use tisty_plugin::closed::{self, Shut};
use tisty_plugin::placed::Placed;
use tisty_plugin::record::Installed;
use tisty_plugin::watching::FILES;
use ulid::Ulid;

use super::Asked;
use super::live::moved;
use crate::answers::agents_sync::too_long;
use crate::plugin_bridge::lacks;
use crate::plugins::asking::changed::{Looked, asked_in_part};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::placed;
use crate::plugins::kept::placed::reading::{Unasked, covered_as_read, looking, reached};
use crate::plugins::kept::placed::standing::{Here, on_this_computer, shown as written};
use crate::plugins::kept::synced::whose;
use crate::{Answer, Refusal, Session, held};

pub mod own;

/// How many letters one page of what is set aside says, so that the window can take it.
const PAGE: usize = 1_000_000;
const MOST_ON_A_PAGE: usize = 50;
/// What stays around a change in a file too long to compare whole.
const AROUND: usize = 40;

/// What each plugin waits for the person to say yes to, in each window that asks.
static WAITING: Mutex<Waits> = Mutex::new(BTreeMap::new());
/// Two yeses at once would each find the file as the other had not left it yet.
static WRITING: Mutex<()> = Mutex::new(());

type Waits = BTreeMap<(String, String), Sheet>;

/// Where the pieces are kept and what the mirrors wrote, let go of the session while a file is looked at.
struct Now {
    paths: Paths,
}

impl Now {
    fn of(session: &Mutex<Session>) -> Self {
        Self {
            paths: held(session).paths.clone(),
        }
    }

    fn book(&self) -> Result<Book, Refused> {
        // By the machine and not by the name in the settings, which goes along when they are copied to another one.
        let machine = tisty_core::machine::here().ok_or(Refused::Failed)?;
        Book::open(&self.paths.mirrors(), &machine).map_err(|_| Refused::Failed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Spot {
    place: String,
    inside: String,
    root: PathBuf,
    at: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Wish {
    Out { piece: Piece, says: String },
    Back { id: String },
}

/// One question to the person, and all that has to come out the same for their yes to count.
#[derive(Debug, Clone)]
struct Sheet {
    ticket: String,
    record: Installed,
    wish: Wish,
    spot: Spot,
    change: aside::Asked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub sheet: String,
    pub looked: Option<Looked>,
    /// What the plugin is told when nothing has to be asked.
    pub done: Option<Value>,
}

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    let session = asked.app.state::<Mutex<Session>>();
    let now = Now::of(&session);
    match asked.door.name {
        "files.setAside" => {
            let args = read::<FilesSetAside>(asked.args)?;
            let (place, inside) = place_of(&args.of)?;
            let wish = Wish::Out {
                piece: piece_of(&args.part),
                says: args.says.as_str().to_owned(),
            };
            Ok(said(&asks(asked, &now, wish, (place, inside))?)?)
        }
        "files.putBack" => {
            let args = read::<FilesPutBack>(asked.args)?;
            let one = own(&now.paths, asked.record, args.aside.as_str())?;
            let inside = inside_of(&one).ok_or(Refused::Missing)?;
            let wish = Wish::Back { id: one.id.clone() };
            let shown = asks(asked, &now, wish, (&one.place, &inside))?;
            if shown.done.is_some() {
                moved(asked.app, FILES, Some(&asked.record.id));
            }
            Ok(said(&shown)?)
        }
        "files.listAside" => {
            let args = read::<FilesListAside>(asked.args)?;
            let after = args.after.0.as_ref().map(|one| one.as_str());
            let reads = |place: &str| {
                let needs = |id| placed::granted(asked.record, id);
                let whose = (asked.record.id.as_str(), &needs as placed::Needs<'_>);
                placed::to_read(asked.app, asked.label, whose, place).is_ok()
            };
            Ok(said(&list(&now.paths, asked.record, after, &reads)?)?)
        }
        _ => Err(Refused::Unknown.into()),
    }
}

/// What the wish comes to, with nothing written. Nothing when the file says it again, so there is nothing to give back.
type Worked = Option<(Spot, aside::Asked)>;

/// This computer, and what it would ask the person about before it lets Tisty in.
struct On<'a> {
    here: &'a Here<'a>,
    unasked: Unasked<'a>,
}

fn asks(
    asked: &Asked<'_>,
    now: &Now,
    wish: Wish,
    (place, inside): (&str, &str),
) -> Result<Shown, Fault> {
    let worked = work(now, asked.record, &wish, (place, inside))?;
    let (spot, change) = match worked {
        Some(worked) => worked,
        None => {
            let Wish::Back { id } = &wish else {
                return Err(Refused::Failed.into());
            };
            aside::forget(&now.paths.asides(), id).map_err(refused)?;
            return Ok(Shown {
                sheet: String::new(),
                looked: None,
                done: Some(said(&told_back(place, inside)?)?),
            });
        }
    };
    let ticket = Ulid::generate().to_string();
    let looked = seen(&ticket, does(&wish, &change), &spot.at, &change);
    let sheet = Sheet {
        ticket: ticket.clone(),
        record: asked.record.clone(),
        wish,
        spot,
        change,
    };
    let window = (asked.record.id.clone(), asked.label.to_owned());
    waiting().insert(window, sheet);
    Ok(Shown {
        sheet: ticket,
        looked: Some(looked),
        done: None,
    })
}

fn work(
    now: &Now,
    record: &Installed,
    wish: &Wish,
    (place, inside): (&str, &str),
) -> Result<Worked, Refused> {
    let private = now.paths.private();
    let given = placed(record, &private, place)?;
    let book = now.book()?;
    looking(&private, &given, |here, unasked| {
        let on = On { here, unasked };
        worked_out((&now.paths, &book), record, &on, &given, (wish, inside))
    })
}

/// One the person gave for good: what is given for one time is only read.
fn placed(record: &Installed, private: &Path, place: &str) -> Result<Placed, Refused> {
    let all = placed::read(private, &record.id)?;
    all.get(place).cloned().ok_or(Refused::Missing)
}

fn worked_out(
    (paths, book): (&Paths, &Book),
    record: &Installed,
    on: &On<'_>,
    given: &Placed,
    (wish, inside): (&Wish, &str),
) -> Result<Worked, Refused> {
    let by = whose(record);
    let home = paths.asides();
    let one = match wish {
        Wish::Back { id } => Some(aside::one(&home, id, &awake).map_err(refused)?),
        Wish::Out { .. } => None,
    };
    let piece = match (wish, &one) {
        (Wish::Out { piece, .. }, _) => piece,
        (_, Some(one)) if one.whose == by && one.place == given.id => &one.piece,
        _ => return Err(Refused::Missing),
    };
    let spot = spot(record, on, given, (piece, inside))?;
    let change = match (wish, &one) {
        (Wish::Back { .. }, Some(one)) => {
            // The place may lead elsewhere since: what came from one file goes back to no other.
            if one.at != spot.at || one.root != spot.root {
                return Err(Refused::Missing);
            }
            match aside::back(book, one) {
                Err(Why::Already) => return Ok(None),
                told => told.map_err(refused)?,
            }
        }
        (Wish::Out { piece, says }, _) => {
            if all_of(&home, &by)?.len() >= MOST_ASIDE {
                return Err(Refused::Full);
            }
            let key = VeilKey::here(&paths.private()).map_err(|_| Refused::Failed)?;
            let from = from(&by, &spot, piece);
            aside::asked(book, from, says, |text| {
                covered_as_read(&key, (&record.id, &spot.place, inside), text)
            })
            .map_err(refused)?
        }
        _ => return Err(Refused::Failed),
    };
    Ok(Some((spot, change)))
}

fn from<'a>(whose: &'a Whose, spot: &'a Spot, piece: &'a Piece) -> aside::From<'a> {
    aside::From {
        whose,
        place: &spot.place,
        root: &spot.root,
        at: &spot.at,
        piece,
    }
}

/// Where the file is, once the plugin holds what that piece takes and the person gave the place for it.
fn spot(
    record: &Installed,
    on: &On<'_>,
    given: &Placed,
    (piece, inside): (&Piece, &str),
) -> Result<Spot, Refused> {
    let stood = on.here.stands(given);
    // Read as before, but written in no more until the person chooses it again.
    if stood.state == PlaceState::Moved {
        return Err(Refused::Missing);
    }
    let at = reached(on.here, given, Some(inside), on.unasked)?;
    let root = PathBuf::from(written(&stood.real.ok_or(Refused::Missing)?));
    // As it is written everywhere else, or the same file would be two for the mirrors.
    let at = PathBuf::from(written(&at));
    let (permission, takes) = match runs(&at, piece) || closed::written(&at) == Some(Shut::Runs) {
        true => ("mirror.runnable", PlaceUse::Runnable),
        false => ("mirror.obeyed", PlaceUse::Obeyed),
    };
    if !holds(record, permission) {
        return Err(lacks::of(record, permission));
    }
    match given.kind == PlaceKind::Folder && given.uses.contains(&takes) {
        true => Ok(Spot {
            place: given.id.clone(),
            inside: inside.to_owned(),
            root,
            at,
        }),
        false => Err(Refused::Unapproved),
    }
}

/// Whether a look at the file would not start a Linux that is off.
fn awake(at: &Path) -> bool {
    on_this_computer(|here| matches!(here.into(at), Ok(None | Some((_, true))))).unwrap_or(false)
}

fn place_of(of: &Thing) -> Result<(&str, &str), Refused> {
    match of {
        Thing::Place {
            place,
            file: Some(file),
            version: None,
        } => Ok((place.as_str(), file.as_str())),
        _ => Err(Refused::Unfit),
    }
}

fn piece_of(part: &AsidePart) -> Piece {
    Piece {
        kind: match part.kind {
            AsideKind::Line => Kind::Line,
            AsideKind::Item => Kind::Item,
        },
        at: part.at.as_str().to_owned(),
    }
}

fn inside_of(one: &Aside) -> Option<String> {
    let within = one.at.strip_prefix(&one.root).ok()?;
    let steps: Option<Vec<&str>> = within.iter().map(|step| step.to_str()).collect();
    Some(steps?.join("/"))
}

fn thing(place: &str, inside: &str) -> Result<Thing, Refused> {
    serde_json::from_value(json!({ "place": place, "file": inside })).map_err(|_| Refused::Failed)
}

fn told_back(place: &str, inside: &str) -> Result<Settled, Refused> {
    Ok(Settled {
        answer: Outcome::Done,
        things: vec![thing(place, inside)?],
        print: None,
        review: None,
    })
}

fn own(paths: &Paths, record: &Installed, id: &str) -> Result<Aside, Refused> {
    let one = aside::one(&paths.asides(), id, &awake).map_err(refused)?;
    // Another plugin's is not there for this one.
    match one.whose == whose(record) {
        true => Ok(one),
        false => Err(Refused::Missing),
    }
}

/// Those a plugin set aside, the oldest first. One that this Tisty cannot read is the person's to look at, not its.
fn all_of(home: &Path, by: &Whose) -> Result<Vec<Aside>, Refused> {
    let all = aside::all(home, &awake).map_err(refused)?;
    let own = all.into_iter().flatten().filter(|one| one.whose == *by);
    Ok(own.collect())
}

fn list(
    paths: &Paths,
    record: &Installed,
    after: Option<&str>,
    reads: &dyn Fn(&str) -> bool,
) -> Result<Listed<AsideCard>, Refused> {
    let mut left = all_of(&paths.asides(), &whose(record))?;
    // By the name and not by the place in the list: some may have gone back meanwhile.
    left.retain(|one| after.is_none_or(|after| one.id.as_str() > after));
    let key = VeilKey::here(&paths.private()).map_err(|_| Refused::Failed)?;
    let (mut items, mut long) = (Vec::new(), 0);
    let mut last: Option<String> = None;
    for one in left {
        let Some(card) = card(&key, record, &one, reads) else {
            continue;
        };
        let more = card.says.as_ref().map_or(0, String::len);
        if !items.is_empty() && (long + more > PAGE || items.len() >= MOST_ON_A_PAGE) {
            return Ok(Listed { items, next: last });
        }
        long += more;
        last = Some(one.id);
        items.push(card);
    }
    Ok(Listed { items, next: None })
}

fn card(
    key: &VeilKey,
    record: &Installed,
    one: &Aside,
    reads: &dyn Fn(&str) -> bool,
) -> Option<AsideCard> {
    let inside = inside_of(one)?;
    let of = thing(&one.place, &inside).ok()?;
    let says = reads(&one.place)
        .then(|| one.covered(|text| covered_as_read(key, (&record.id, &one.place, &inside), text)));
    let kind = match one.piece.kind {
        Kind::Line => "line",
        _ => "item",
    };
    Some(AsideCard {
        aside: one.id.clone(),
        of,
        part: serde_json::from_value(json!({ "kind": kind, "at": one.piece.at })).ok()?,
        says: says.flatten(),
        aside_at: one.when.to_string(),
        // The window says it, in the person's language.
        aside_said: String::new(),
    })
}

fn does(wish: &Wish, change: &aside::Asked) -> &'static str {
    match wish {
        Wish::Out { .. } => "asides",
        Wish::Back { .. } if change.there => "gives",
        Wish::Back { .. } => "givesElsewhere",
    }
}

/// The change alone, with some lines around it when the file is too long to compare whole.
fn seen(ticket: &str, does: &'static str, at: &Path, change: &aside::Asked) -> Looked {
    let (was, now) = (change.was.as_str(), change.now.as_str());
    // Of the whole of it, or a yes would hold for a file that changed far from what is shown.
    let whole = printed(
        [at.to_string_lossy().as_ref(), was, now]
            .join("\0")
            .as_bytes(),
    );
    let (was, now) = match too_long(was.as_bytes()) || too_long(now.as_bytes()) {
        true => around(was, now),
        false => (was.to_owned(), now.to_owned()),
    };
    let sides = (Some(was.as_bytes()), Some(now.as_bytes()));
    let mut looked = asked_in_part(ticket, does, at, None, sides).with_veils();
    if let Looked::Ask { print, .. } = &mut looked {
        *print = whole;
    }
    looked
}

fn around(was: &str, now: &str) -> (String, String) {
    let (was, now): (Vec<&str>, Vec<&str>) = (
        was.split_inclusive('\n').collect(),
        now.split_inclusive('\n').collect(),
    );
    let same = |(a, b): &(&&str, &&str)| a == b;
    let head = was.iter().zip(&now).take_while(same).count();
    let tail = (was[head..].iter().rev())
        .zip(now[head..].iter().rev())
        .take_while(same)
        .count();
    let part = |all: &[&str]| {
        let ends = (all.len() - tail + AROUND).min(all.len());
        all[head.saturating_sub(AROUND)..ends].concat()
    };
    (part(&was), part(&now))
}

fn locked<T>(one: &'static Mutex<T>) -> MutexGuard<'static, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

fn waiting() -> MutexGuard<'static, Waits> {
    locked(&WAITING)
}

/// The files as they were before each piece went out or back.
fn copies(paths: &Paths) -> PathBuf {
    paths.asides().join("before")
}

// Another may have been asked for there while this one was written.
fn answered(asks: &(String, String), ticket: &str) {
    let mut all = waiting();
    if all.get(asks).is_some_and(|one| one.ticket == ticket) {
        all.remove(asks);
    }
}

/// What a plugin taken away had waiting for a yes is gone. What it took out stays: it is the person's.
pub fn disown(plugin: &str) {
    waiting().retain(|(id, _), _| id != plugin);
}

fn refused(why: Why) -> Refused {
    match why {
        Why::Refused(Unfit::Gone) | Why::Fault(Trouble::Changed) => Refused::Changed,
        Why::Refused(_) | Why::Kept => Refused::Unfit,
        Why::NotText => Refused::For(Cause::NotText),
        Why::Away => Refused::Behind,
        Why::NoPlace | Why::Missing => Refused::Missing,
        Why::Fault(Trouble::Linked) => Refused::For(Cause::Link),
        Why::Fault(Trouble::TooBig) => Refused::Unfit,
        Why::Already | Why::Unread | Why::Fault(_) => Refused::Failed,
    }
}

/// The person's yes: to the change that sheet showed them, and to no other.
#[tauri::command(async)]
pub fn plugin_aside_yes(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    sheet: String,
) -> Answer<Value> {
    let stopped = || Refusal::of("stopped");
    let asks = (id.clone(), window.label().to_owned());
    let asked = waiting()
        .get(&asks)
        .filter(|one| one.ticket == sheet)
        .cloned()
        .ok_or_else(stopped)?;
    let still = || approved.record(&id).as_ref() == Some(&asked.record);
    if !still() {
        return Err(stopped());
    }
    let now = Now::of(&app.state::<Mutex<Session>>());
    let _asked = crate::UNFINISHED.after();
    let spot = (asked.spot.place.as_str(), asked.spot.inside.as_str());
    let work = || work(&now, &asked.record, &asked.wish, spot);
    let told = agreed(&now.paths, &asked, &work, &still)?;
    answered(&asks, &sheet);
    moved(&app, FILES, Some(&id));
    Ok(told)
}

fn agreed(
    paths: &Paths,
    asked: &Sheet,
    work: &dyn Fn() -> Result<Worked, Refused>,
    still: &dyn Fn() -> bool,
) -> Answer<Value> {
    let _one = locked(&WRITING);
    let changed = || Refusal::of("pieceChanged");
    let change = match work().map_err(|why| not_done(&why))? {
        Some((spot, change)) if spot == asked.spot && change == asked.change => change,
        _ => return Err(changed()),
    };
    // The permissions and the plugin itself may have been taken back while the file was looked at.
    if !still() {
        return Err(Refusal::of("stopped"));
    }
    let (home, spot) = (paths.asides(), &asked.spot);
    let copies = copies(paths);
    let not_written = |why| not_done(&refused(why));
    let told = match &asked.wish {
        Wish::Out { piece, .. } => {
            let by = whose(&asked.record);
            let from = from(&by, spot, piece);
            let one = aside::set_aside(&home, &copies, from, change, Timestamp::now())
                .map_err(not_written)?;
            said(&FileSetAside {
                answer: Outcome::Done,
                aside: Some(one.id),
            })
        }
        Wish::Back { id } => {
            let one = aside::one(&home, id, &awake).map_err(not_written)?;
            aside::put_back(&home, &copies, &one, &change).map_err(not_written)?;
            told_back(&spot.place, &spot.inside).and_then(|told| said(&told))
        }
    };
    told.map_err(|_| Refusal::of("pieceUnwritten"))
}

fn not_done(why: &Refused) -> Refusal {
    Refusal::of(match why {
        Refused::Full => "pieceFull",
        Refused::Failed | Refused::Barred => "pieceUnwritten",
        Refused::Missing | Refused::Behind | Refused::NotRunning => "pieceAway",
        Refused::Unfit => "pieceUnfit",
        _ => "pieceChanged",
    })
}

#[cfg(test)]
#[path = "aside_test.rs"]
mod tests;
