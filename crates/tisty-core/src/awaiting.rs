//! What somebody proposes and waits for the person to decide, kept on this computer alone. Nothing here writes a document:
//! it says what a yes would leave there, and only of what the person was shown.
mod calls;
mod landing;
mod listed;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use ulid::Ulid;

pub use calls::{Called, Calling};
pub use landing::{Landing, Lands, NotLanded, Shown, landing, lands};
pub use listed::{After, By, Kind, Name, Page, Waits, listed, of_agents};

use calls::{ARGS, CALL};
use landing::agreed;

use crate::docs::print_of_text;
use crate::event::{Thing, Whose};
use crate::merge::Pick;
use crate::model::DocId;
use crate::paths::Paths;
use crate::store::write_atomic;
use crate::text::TITLE_AT_MOST;
use crate::{Error, Result};

/// Of one plugin, in all it has waiting.
pub const MOST: usize = 500;
pub const ROOM: u64 = 32 * 1024 * 1024;
pub const LONGEST: usize = 1024 * 1024;
pub const LONGEST_WHY: usize = 200;
const LONGEST_ENTRY: usize = 1_000;

const CARD: &str = "json";
const WORDS: &str = "text";
const BASE: &str = "base";
const ENDED: &str = "ended";
// The words are written before the card, so words this young may still be waiting for theirs.
const UNCLAIMED: SignedDuration = SignedDuration::from_hours(24);
// Whoever proposed it asks how it ended on its next round; one that never asks again is let go.
const UNASKED: SignedDuration = SignedDuration::from_hours(24 * 90);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    #[serde(skip)]
    pub id: Ulid,
    pub by: Whose,
    /// The document or the entry it would change, or the folder something new goes in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<Thing>,
    /// What it would be called, by its own words.
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    pub at: Timestamp,
    pub print: String,
    /// Names what it was written over; none for something new.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    pub bytes: u64,
    /// Names the words the last yes was about to leave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreed: Option<String>,
    /// The permission it came under, when Tisty laid it here for the plugin; none when the plugin proposed it itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<String>,
    /// What another program does with the file its words go to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken: Option<Taken>,
    /// Whoever proposed it was removed: it can only be left, though another comes under that id.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub left: bool,
}

impl Card {
    pub fn is_of(&self, by: &Whose) -> bool {
        !self.left && self.by == *by
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Taken {
    Obeyed,
    Run,
}

/// How something that waited ended, for whoever laid it here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Became {
    Waits,
    Taken,
    Left,
    /// It was taken back, its words were lost, or it never was theirs.
    Gone,
}

#[derive(Debug, Serialize, Deserialize)]
struct Ended {
    by: Whose,
    took: bool,
    at: Timestamp,
    /// The document its yes made, when that is not named after what waited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    made: Option<DocId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub card: Card,
    pub text: String,
    pub base: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    pub by: &'a Whose,
    pub of: Option<&'a Thing>,
    pub text: &'a str,
    /// What the thing says now, and none for something new.
    pub now: Option<&'a str>,
    /// Names what the plugin had read of it; none when it may not read it, and then it is never told what that says.
    pub read: Option<&'a str>,
    pub why: Option<&'a str>,
    pub at: Timestamp,
    pub through: Option<&'a str>,
    pub taken: Option<Taken>,
    /// One of its own that this comes in place of.
    pub instead: Option<Ulid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proposed {
    As(Ulid),
    /// It says so already: there is nothing to decide.
    Same,
    /// It no longer says what the plugin had read.
    Changed,
    TooLong,
    Full,
    /// No proposal can be about that.
    Unfit,
}

pub struct Shelf {
    folder: PathBuf,
}

// Counting what waits and adding to it is one turn, or two at once would both find room.
fn turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn new_in(of: Option<&Thing>) -> Option<bool> {
    match of {
        None | Some(Thing::Folder(_)) => Some(true),
        Some(Thing::Doc(_)) => Some(false),
        Some(Thing::Entry(_, entry)) => (1..=LONGEST_ENTRY).contains(&entry.len()).then_some(false),
        Some(Thing::Task(_) | Thing::Unknown(_)) => None,
    }
}

impl Shelf {
    pub fn of(paths: &Paths) -> Self {
        Self {
            folder: paths.proposals(),
        }
    }

    fn at(&self, id: Ulid, part: &str) -> PathBuf {
        self.folder.join(format!("{id}.{part}"))
    }

    pub fn propose(&self, asked: &Asked<'_>) -> Result<Proposed> {
        let base = match (new_in(asked.of), asked.now, asked.read) {
            (Some(true), None, None) => None,
            (Some(false), Some(now), Some(read)) if print_of_text(now) == read => Some(now),
            (Some(false), Some(_), Some(_)) => return Ok(Proposed::Changed),
            (Some(false), Some(now), None) => Some(now),
            _ => return Ok(Proposed::Unfit),
        };
        let blind = base.is_some() && asked.read.is_none();
        if base == Some(asked.text) && !blind {
            return Ok(Proposed::Same);
        }
        if asked.text.len() > LONGEST {
            return Ok(Proposed::TooLong);
        }
        let card = Card {
            id: Ulid::generate(),
            by: asked.by.clone(),
            of: asked.of.cloned(),
            title: title_of(asked.text),
            why: asked
                .why
                .map(|one| crate::text::plain_line(one, LONGEST_WHY))
                .filter(|one| !one.is_empty()),
            at: asked.at,
            print: print_of_text(asked.text),
            base: base.map(print_of_text),
            // Counted for who may not read it, its length would show in when there is no more room.
            bytes: (asked.text.len() + base.filter(|_| !blind).map_or(0, str::len)) as u64,
            agreed: None,
            through: asked.through.map(str::to_owned),
            taken: asked.taken,
            left: false,
        };
        let _turn = turn();
        let mine: Vec<Card> = self
            .cards()?
            .into_iter()
            .filter(|one| one.is_of(&card.by))
            .collect();
        // To who may not read it, the same name again says nothing of whether it changed meanwhile.
        let again = |one: &&Card| {
            (&one.of, &one.print, &one.through) == (&card.of, &card.print, &card.through)
                && (blind || one.base == card.base)
        };
        // One whose words are lost or altered can never be decided, so the same words sent again take its place.
        let (had, broken): (Vec<_>, Vec<_>) = mine
            .iter()
            .filter(again)
            .partition(|one| self.read(one.id).is_some());
        let instead = mine.iter().find(|one| Some(one.id) == asked.instead);
        if let Some(had) = had.first() {
            if let Some(old) = instead.filter(|old| old.id != had.id) {
                self.taken_out(old.id)?;
            }
            return Ok(Proposed::As(had.id));
        }
        let goes = |one: &Card| broken.iter().chain(&instead).any(|gone| gone.id == one.id);
        let left = mine.iter().filter(|one| !goes(one));
        let calls = self.calls()?;
        let calls = calls.iter().filter(|one| one.by == card.by);
        let (many, weighs) = left
            .map(|one| one.bytes)
            .chain(calls.map(|one| one.bytes))
            .fold((0, 0_u64), |(many, weighs), one| {
                (many + 1, weighs.saturating_add(one))
            });
        if many >= MOST || weighs.saturating_add(card.bytes) > ROOM {
            return Ok(Proposed::Full);
        }
        for one in &broken {
            self.taken_out(one.id)?;
        }
        self.laid(&card, asked.text, base).inspect_err(|_| {
            self.emptied(card.id);
        })?;
        // Last, so one is always waiting: cut short here, both are.
        if let Some(old) = instead {
            self.taken_out(old.id)?;
        }
        Ok(Proposed::As(card.id))
    }

    // The card goes last: until it is there nothing waits.
    fn laid(&self, card: &Card, text: &str, base: Option<&str>) -> Result<()> {
        std::fs::create_dir_all(&self.folder)?;
        let _ = crate::paths::ours_alone(&self.folder);
        write_atomic(&self.at(card.id, WORDS), text.as_bytes())?;
        if let Some(base) = base {
            write_atomic(&self.at(card.id, BASE), base.as_bytes())?;
        }
        self.carded(card)
    }

    fn carded(&self, card: &Card) -> Result<()> {
        let said = serde_json::to_vec(card).map_err(|e| Error::Io(std::io::Error::other(e)))?;
        write_atomic(&self.at(card.id, CARD), &said)
    }

    /// All that waits, in no order. One that cannot be read is left out and stays on the disk.
    pub fn cards(&self) -> Result<Vec<Card>> {
        let found = self.files()?;
        Ok(found
            .into_iter()
            .filter(|(_, part, _)| part == CARD)
            .filter_map(|(id, _, at)| card_at(id, &at))
            .collect())
    }

    fn files(&self) -> Result<Vec<(Ulid, String, PathBuf)>> {
        let all = match std::fs::read_dir(&self.folder) {
            Ok(all) => all,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let named = |at: PathBuf| {
            let (id, part) = at.file_name()?.to_str()?.split_once('.')?;
            // An id has one way to be written: any other names a file nobody here made.
            let read = Ulid::from_string(id)
                .ok()
                .filter(|one| one.to_string() == id)?;
            Some((read, part.to_string(), at))
        };
        Ok(all.flatten().filter_map(|one| named(one.path())).collect())
    }

    /// None when it is not there, or when its words are not the ones its card names.
    pub fn read(&self, id: Ulid) -> Option<Proposal> {
        let card = card_at(id, &self.at(id, CARD))?;
        let whole = |part: &str, print: &str| {
            std::fs::read_to_string(self.at(id, part))
                .ok()
                .filter(|said| print_of_text(said) == print)
        };
        let text = whole(WORDS, &card.print)?;
        let base = match &card.base {
            Some(print) => Some(whole(BASE, print)?),
            None => None,
        };
        Some(Proposal { card, text, base })
    }

    /// The words to write, only when they are the ones the person saw over what they saw, and noted before they are handed
    /// over. Whoever writes them still checks that the thing says `over` as it writes, and settles it after. Cut short
    /// between the two, something new is agreed to again: named after the proposal, it is still made once.
    pub fn agree(
        &self,
        id: Ulid,
        now: Option<&str>,
        picks: &[Pick],
        shown: Shown<'_>,
    ) -> Result<std::result::Result<Lands, NotLanded>> {
        let _turn = turn();
        let Some(mut proposal) = self.read(id) else {
            return Ok(Err(NotLanded::Settled));
        };
        let lands = match agreed(&proposal, now, picks, shown) {
            Ok(lands) => lands,
            Err(why) => return Ok(Err(why)),
        };
        proposal.card.agreed = Some(print_of_text(&lands.text));
        self.carded(&proposal.card)?;
        Ok(Ok(lands))
    }

    /// Whoever proposed it takes it back; nobody else's is touched.
    pub fn take_back(&self, id: Ulid, by: &Whose) -> Result<bool> {
        let _turn = turn();
        match self.whose(id)? {
            Some(whose) if whose == *by => self.taken_out(id),
            _ => Ok(false),
        }
    }

    /// The person decided it. It says how it ended for whoever laid it, until they have heard or nobody asked for long.
    pub fn settle(&self, id: Ulid, took: bool) -> Result<bool> {
        self.settled(id, took, None)
    }

    /// The same of a yes that made that document.
    pub fn settle_made(&self, id: Ulid, made: DocId) -> Result<bool> {
        self.settled(id, true, Some(made))
    }

    fn settled(&self, id: Ulid, took: bool, made: Option<DocId>) -> Result<bool> {
        let _turn = turn();
        if let Some(by) = self.whose(id)? {
            let ended = Ended {
                by,
                took,
                at: Timestamp::now(),
                made,
            };
            let said =
                serde_json::to_vec(&ended).map_err(|e| Error::Io(std::io::Error::other(e)))?;
            write_atomic(&self.at(id, ENDED), &said)?;
        }
        self.taken_out(id)
    }

    /// How it ended, asked by whoever laid it.
    pub fn became(&self, id: Ulid, by: &Whose) -> Result<Became> {
        let _turn = turn();
        if self.whose(id)?.is_some_and(|whose| whose == *by) {
            return Ok(Became::Waits);
        }
        let ended = self.ended(id)?.filter(|one| one.by == *by);
        Ok(match ended {
            Some(ended) if ended.took => Became::Taken,
            Some(_) => Became::Left,
            None => Became::Gone,
        })
    }

    /// The document its yes made, asked by whoever laid it.
    pub fn made(&self, id: Ulid, by: &Whose) -> Result<Option<DocId>> {
        let _turn = turn();
        let ended = self.ended(id)?.filter(|one| one.by == *by && one.took);
        Ok(ended.and_then(|one| one.made))
    }

    /// Whoever laid it knows by now how it ended.
    pub fn heard(&self, id: Ulid, by: &Whose) -> Result<()> {
        let _turn = turn();
        match self.ended(id)?.filter(|one| one.by == *by) {
            Some(_) => Ok(std::fs::remove_file(self.at(id, ENDED))?),
            None => Ok(()),
        }
    }

    /// Whose it is, words or a call.
    fn whose(&self, id: Ulid) -> Result<Option<Whose>> {
        let card: Option<Card> = there(&self.at(id, CARD))?;
        match card {
            Some(card) => Ok((!card.left).then_some(card.by)),
            None => Ok(there::<Called>(&self.at(id, CALL))?.map(|one| one.by)),
        }
    }

    fn ended(&self, id: Ulid) -> Result<Option<Ended>> {
        there(&self.at(id, ENDED))
    }

    /// How many of its proposals nobody has decided.
    pub fn undecided(&self, by: &Whose) -> Result<usize> {
        Ok(self.cards()?.iter().filter(|one| one.is_of(by)).count())
    }

    /// It was removed: what it proposed stays for the person to leave, and whoever comes under its id hears of none.
    pub fn left_by(&self, by: &Whose) -> Result<usize> {
        let _turn = turn();
        for (id, part, _) in self.files()? {
            if part == ENDED && self.ended(id)?.is_some_and(|one| one.by == *by) {
                std::fs::remove_file(self.at(id, ENDED))?;
            }
        }
        let mut many = 0;
        for card in self.cards()?.into_iter().filter(|one| one.is_of(by)) {
            self.carded(&Card { left: true, ..card })?;
            many += 1;
        }
        // A call is made by whoever left it, so with nobody to make it nothing waits.
        let calls = self.calls()?.into_iter().filter(|one| one.by == *by);
        Ok(many + self.all_out(calls.map(|one| one.id).collect())?)
    }

    /// Takes out what is about something deleted for good, what lost the words it proposed, and words no card claims.
    pub fn swept(&self, now: Timestamp, erased: impl Fn(Ulid) -> bool) -> Result<usize> {
        let _turn = turn();
        let files = self.files()?;
        let claimed: Vec<Ulid> = files
            .iter()
            .filter(|(_, part, _)| part == CARD || part == CALL)
            .map(|(id, _, _)| *id)
            .collect();
        let over = |id: Ulid, part: &str| match part {
            // One that cannot be read now may be later.
            ENDED => self
                .ended(id)
                .is_ok_and(|one| one.is_none_or(|one| now.duration_since(one.at) > UNASKED)),
            _ => older(id, now),
        };
        for (_, _, at) in files
            .iter()
            .filter(|(id, part, _)| !claimed.contains(id) && over(*id, part))
        {
            let _ = std::fs::remove_file(at);
        }
        let over = |card: &Card| {
            card.of
                .as_ref()
                .and_then(Thing::anchor)
                .is_some_and(&erased)
        };
        let gone = self
            .cards()?
            .into_iter()
            .filter(|one| over(one) || self.wordless(one));
        let gone: Vec<Ulid> = gone.map(|one| one.id).collect();
        // It is all or nothing, so one of its documents gone for good leaves nothing to decide.
        let lost = |one: &Called| one.docs.keys().chain(&one.folder).any(|id| erased(*id));
        let calls = self.calls()?.into_iter().filter(lost).map(|one| one.id);
        self.all_out(gone.into_iter().chain(calls).collect())
    }

    // Words that cannot be read now may be read later; only those surely gone or altered count.
    fn wordless(&self, card: &Card) -> bool {
        let lost = |part: &str, print: &str| match std::fs::read(self.at(card.id, part)) {
            Ok(said) => crate::docs::print_of_bytes(&said) != print,
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        };
        lost(WORDS, &card.print) || card.base.as_ref().is_some_and(|print| lost(BASE, print))
    }

    fn all_out(&self, ids: Vec<Ulid>) -> Result<usize> {
        ids.into_iter()
            .try_fold(0, |all, id| Ok(all + usize::from(self.taken_out(id)?)))
    }

    // The card goes first: words left without one wait for nobody, and the next walk takes them.
    fn taken_out(&self, id: Ulid) -> Result<bool> {
        let mut out = false;
        for part in [CARD, CALL] {
            match std::fs::remove_file(self.at(id, part)) {
                Ok(()) => out = true,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
        if out {
            self.emptied(id);
        }
        Ok(out)
    }

    fn emptied(&self, id: Ulid) {
        for part in [WORDS, BASE, ARGS] {
            let _ = std::fs::remove_file(self.at(id, part));
        }
    }
}

// Cut to its length, a secret in it would no longer look like one: it is covered before.
fn title_of(text: &str) -> String {
    let said = crate::docs::titled(text);
    match said.chars().count() < TITLE_AT_MOST {
        true => said,
        false => crate::docs::titled(&crate::agent::veiled_text(text)),
    }
}

/// None when it is not there or says nothing; a file that is there and does not open is told as that.
fn there<T: serde::de::DeserializeOwned>(at: &Path) -> Result<Option<T>> {
    match std::fs::read(at) {
        Ok(said) => Ok(serde_json::from_slice(&said).ok()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn card_at(id: Ulid, at: &Path) -> Option<Card> {
    let said = std::fs::read(at).ok()?;
    let card: Card = serde_json::from_slice(&said).ok()?;
    Some(Card { id, ..card })
}

fn older(id: Ulid, now: Timestamp) -> bool {
    i64::try_from(id.timestamp_ms())
        .ok()
        .and_then(|made| Timestamp::from_millisecond(made).ok())
        .is_some_and(|made| now.duration_since(made) > UNCLAIMED)
}

#[cfg(test)]
#[path = "awaiting_test.rs"]
mod tests;
