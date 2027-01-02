//! A line or an item the person wrote, taken out of its file or given back to it, over the very change they are shown.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use jiff::Timestamp;
use serde::Serialize;
use serde_json::Value;
use tauri::Manager;
use tisty_core::Paths;
use tisty_core::api::sharing::veiled::VeilKey;
use tisty_core::api::syncing::aside::{self, Why, runs};
use tisty_core::api::syncing::linked::printed;
use tisty_core::api::syncing::mirror::Book;
use tisty_core::api::syncing::pieces::Piece;
use tisty_core::event::Whose;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::files::{PlaceKind, PlaceState, PlaceUse};
use tisty_plugin::calls::mirror::aside::{FileSetAside, MOST_ASIDE};
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::calls::{Fault, Refused, json as said};
use tisty_plugin::closed::{self, Shut};
use tisty_plugin::placed::Placed;
use tisty_plugin::watching::FILES;
use ulid::Ulid;

use super::changed::{Looked, asked_in_part};
use crate::answers::agents_sync::{Line, too_long};
use crate::plugins::Pass;
use crate::plugins::asking::called::Called;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::placed;
use crate::plugins::kept::placed::reading::{Unasked, covered_as_read, looking, reached};
use crate::plugins::kept::placed::standing::{Here, shown as written};
use crate::plugins::kept::plain::plain_to_see;
use crate::plugins::kept::set_aside::{
    Now, all_of, awake, copies, inside_of, one_at_a_time, one_of, refused, thing,
};
use crate::plugins::kept::watches::moved;
use crate::{Answer, Refusal, Session};

pub mod own;

/// What stays around a change in a file too long to compare whole.
const AROUND: usize = 40;

/// What each plugin waits for the person to say yes to, in each window that asks.
static WAITING: Mutex<Waits> = Mutex::new(BTreeMap::new());

type Waits = BTreeMap<(String, String), Sheet>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    place: String,
    inside: String,
    root: PathBuf,
    at: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    Out {
        piece: Piece,
        says: String,
    },
    Back {
        id: String,
    },
    /// Kept no more, and its file stays as it is.
    Forget {
        id: String,
    },
}

/// One question to the person, and all that has to come out the same for their yes to count.
#[derive(Clone)]
struct Sheet {
    ticket: String,
    pass: Arc<Pass>,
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

/// What the wish comes to, with nothing written. Nothing when the file says it again, so there is nothing to give back.
type Worked = Option<(Spot, aside::Asked)>;

/// This computer, and what it would ask the person about before it lets Tisty in.
struct On<'a> {
    here: &'a Here<'a>,
    unasked: Unasked<'a>,
}

pub fn asks(
    asked: &Called<'_>,
    now: &Now,
    wish: Wish,
    (place, inside): (&str, &str),
) -> Result<Shown, Fault> {
    let worked = work(now, asked.pass, &wish, (place, inside))?;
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
    let does = does(&wish, &change);
    let looked = match &wish {
        Wish::Forget { .. } => asked_to_lose(&ticket, does, &spot.at, &change.said).with_veils(),
        Wish::Out { .. } | Wish::Back { .. } => seen(&ticket, does, &spot.at, &change),
    };
    let sheet = Sheet {
        ticket: ticket.clone(),
        pass: Arc::new(asked.pass.also(Method::Next(asked.door))?),
        wish,
        spot,
        change,
    };
    let window = (asked.pass.id().to_owned(), asked.label.to_owned());
    waiting().insert(window, sheet);
    Ok(Shown {
        sheet: ticket,
        looked: Some(looked),
        done: None,
    })
}

fn work(
    now: &Now,
    pass: &Pass,
    wish: &Wish,
    (place, inside): (&str, &str),
) -> Result<Worked, Refused> {
    let private = now.paths.private();
    if let Wish::Forget { id } = wish {
        return losing(&now.paths, pass, id).map(Some);
    }
    let given = placed(pass, &private, place)?;
    let book = now.book()?;
    looking(&private, &given, |here, unasked| {
        let on = On { here, unasked };
        worked_out((&now.paths, &book), pass, &on, &given, (wish, inside))
    })
}

/// One the person gave for good: what is given for one time is only read.
fn placed(pass: &Pass, private: &Path, place: &str) -> Result<Placed, Refused> {
    let all = placed::read(private, pass.id())?;
    all.get(place).cloned().ok_or(Refused::Missing)
}

fn worked_out(
    (paths, book): (&Paths, &Book),
    pass: &Pass,
    on: &On<'_>,
    given: &Placed,
    (wish, inside): (&Wish, &str),
) -> Result<Worked, Refused> {
    let by = pass.whose();
    let home = paths.asides();
    let one = match wish {
        Wish::Back { id } => Some(aside::one(&home, id, &awake).map_err(refused)?),
        Wish::Out { .. } | Wish::Forget { .. } => None,
    };
    let piece = match (wish, &one) {
        (Wish::Out { piece, .. }, _) => piece,
        (_, Some(one)) if one.whose == by && one.place == given.id => &one.piece,
        _ => return Err(Refused::Missing),
    };
    let spot = spot(pass, on, given, (piece, inside))?;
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
                covered_as_read(&key, (pass.id(), &spot.place, inside), text)
            })
            .map_err(refused)?
        }
        _ => return Err(Refused::Failed),
    };
    Ok(Some((spot, change)))
}

/// Neither its file nor its place is asked for: one that is gone is why there is no giving it back.
fn losing(paths: &Paths, pass: &Pass, id: &str) -> Result<(Spot, aside::Asked), Refused> {
    let one = one_of(paths, &pass.whose(), id)?;
    pass.needs(takes(&one.at, &one.piece).0)?;
    let inside = inside_of(&one).ok_or(Refused::Missing)?;
    let key = VeilKey::here(&paths.private()).map_err(|_| Refused::Failed)?;
    let from = (pass.id(), one.place.as_str(), inside.as_str());
    let says = one.covered(|text| covered_as_read(&key, from, text));
    let change = aside::Asked::lost(says.ok_or(Refused::Unfit)?);
    let spot = Spot {
        place: one.place,
        inside,
        root: one.root,
        at: one.at,
    };
    Ok((spot, change))
}

/// The permission a piece needs, and what its place has to be given for.
fn takes(at: &Path, piece: &Piece) -> (&'static str, PlaceUse) {
    match runs(at, piece) || closed::written(at) == Some(Shut::Runs) {
        true => ("mirror.runnable", PlaceUse::Runnable),
        false => ("mirror.obeyed", PlaceUse::Obeyed),
    }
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
    pass: &Pass,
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
    let (permission, takes) = takes(&at, piece);
    pass.needs(permission)?;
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

fn told_back(place: &str, inside: &str) -> Result<Settled, Refused> {
    Ok(Settled {
        answer: Outcome::Done,
        things: vec![thing(place, inside)?],
        print: None,
        review: None,
    })
}

fn does(wish: &Wish, change: &aside::Asked) -> &'static str {
    match wish {
        Wish::Out { .. } => "asides",
        Wish::Back { .. } if change.there => "gives",
        Wish::Back { .. } => "givesElsewhere",
        Wish::Forget { .. } => "forgets",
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

/// Words that are lost and nothing takes their place: there is nothing to compare, so all of them are shown.
fn asked_to_lose(ticket: &str, does: &'static str, at: &Path, words: &str) -> Looked {
    let words = words.as_bytes();
    let mut looked = asked_in_part(ticket, does, at, None, (Some(words), None));
    if let Looked::Ask { lines, cut, .. } = &mut looked {
        let all = plain_to_see(words);
        let line = |text: &str| Line {
            side: "tisty",
            text: text.to_owned(),
        };
        *lines = String::from_utf8_lossy(&all).lines().map(line).collect();
        *cut = false;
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

fn waiting() -> MutexGuard<'static, Waits> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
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
    let session = app.state::<Mutex<Session>>();
    let pass = asked.pass.anew(&approved, &session);
    let pass = pass.map_err(|_| stopped())?;
    let still = || asked.pass.stands(&approved) && pass.stands(&approved);
    let now = Now::of(&session);
    let _asked = crate::UNFINISHED.after();
    let spot = (asked.spot.place.as_str(), asked.spot.inside.as_str());
    let work = || work(&now, &pass, &asked.wish, spot);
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
    let _one = one_at_a_time();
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
            let by = asked.pass.whose();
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
        Wish::Forget { id } => {
            aside::forget(&home, id).map_err(not_written)?;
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
pub mod tests;
