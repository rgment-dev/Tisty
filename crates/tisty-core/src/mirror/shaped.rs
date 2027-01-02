//! A document and a file whose form only their plugin knows. What one turns into on the other side is asked before the
//! round, which looks it up and wakes nobody: each side is told by its own print, for no form joins the two.

use std::io::ErrorKind;

use super::form::blank;
use super::round::{Meant, Round, away, covered, reached, row, said, turns, went};
use super::{Act, Book, Case, Desk, Drift, Finish, Row, Side, Thing, Why, came, decide};
use crate::docs::{BODY_AT_MOST, READ_AT_MOST, settled};
use crate::linked::printed;
use crate::pieces::{self, connects_by_name, connects_by_words, holds_settings};
use crate::shaping::{Cut, LARGEST};
use crate::veiled::{Hides, unnumbered};

/// What the plugin gave for a document and its file. It holds only while both still have these prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formed {
    pub there: Option<String>,
    /// That of the words of the document.
    pub here: String,
    /// Whether the passwords of the file were given to it as they are.
    pub bare: bool,
    /// How many of those the document would not say.
    pub hid: usize,
    pub gives: Result<Gives, Why>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gives {
    /// What the document is to say.
    Words(String),
    /// What the file is to say.
    File(Vec<u8>),
}

#[derive(Debug, Clone, Copy)]
pub struct Shaped<'a> {
    pub cut: &'a Cut,
    /// Not turned yet, it waits for the next round.
    pub formed: Option<&'a Formed>,
}

/// One that has to be turned before a round can do anything with it.
#[derive(Debug, Clone)]
pub struct Unformed<'a> {
    pub thing: &'a Thing<'a>,
    /// The side the other one is made from.
    pub from: Side,
    pub here: String,
    pub there: Option<String>,
    /// Whether the passwords of the file are to be given as they are.
    pub bare: bool,
}

impl Unformed<'_> {
    /// Whether its plugin may still be given the passwords of that side, if it was to be: those of the file may be others
    /// now, or the person may have said another thing.
    pub fn stands(&self) -> bool {
        let same = || match on_disk(self.thing) {
            Ok(Some((print, text))) => {
                self.there.as_ref() == Some(&print) && self.thing.bares(text.as_deref()) == Ok(true)
            }
            _ => false,
        };
        match self.from {
            Side::Doc => self.thing.lets_out(self.thing.words.as_bytes()).is_ok(),
            Side::File => !self.bare || same(),
        }
    }
}

enum Does<'a> {
    Nothing,
    /// With how many passwords of the file its document does not say.
    Note(usize),
    Write(&'a [u8]),
    Bring(String, usize),
}

/// Those a round would write or bring now, and the files Tisty never wrote, which may say the same already.
pub fn unformed<'a>(book: &Book, things: &'a [Thing<'a>]) -> Vec<Unformed<'a>> {
    let turns = things.iter().zip(turns(book, things));
    turns
        .filter_map(|(thing, turn)| {
            thing.shaped?;
            let emptied = turn?;
            let (meant, act) = match thing.comes {
                Some(comes) => {
                    let meant = came::meant(book, thing, comes);
                    let act = meant.judged;
                    (meant, act)
                }
                None => {
                    let meant = meant(book, thing, emptied);
                    let act = meant.act;
                    (meant, act)
                }
            };
            let from = source(thing, act)?;
            // Only to compare it with a file that is there already, its plugin would read what nobody let out.
            if from == Side::Doc && thing.lets_out(thing.words.as_bytes()).is_err() {
                return None;
            }
            Some(Unformed {
                thing,
                from,
                here: meant.here?,
                there: meant.there,
                bare: meant.bare,
            })
        })
        .collect()
}

fn source(one: &Thing, act: Act) -> Option<Side> {
    match act {
        Act::Write => Some(Side::Doc),
        Act::Bring => Some(Side::File),
        Act::Wait(Why::Stranger) if one.ways.out => Some(Side::Doc),
        Act::Wait(Why::Stranger) => Some(Side::File),
        _ => None,
    }
}

/// The print of a file, and all it says unless it is a long one.
pub(super) type Seen = (String, Option<Vec<u8>>);

pub(super) fn on_disk(one: &Thing) -> Result<Option<Seen>, Why> {
    let long = match std::fs::metadata(&one.at) {
        // A pipe would keep whoever reads it waiting for good.
        Ok(meta) if !meta.is_file() => return Err(Why::Failed),
        Ok(meta) => meta.len(),
        Err(why) if why.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Why::Failed),
    };
    if long <= READ_AT_MOST {
        let now = crate::linked::on_disk(&one.at).map_err(|why| said(&why))?;
        return Ok(now.map(|now| (printed(&now), Some(now))));
    }
    // Nobody looks through all of it here, so one that could connect a program does not pass.
    if long > LARGEST || holds_settings(&one.at) {
        return Err(Why::TooBig);
    }
    let print = crate::attach::fingerprint_of(&one.at).map_err(|_| Why::Failed)?;
    Ok(Some((print, None)))
}

/// What a round would do, before any look at what the plugin gave.
pub(super) fn meant(book: &Book, one: &Thing, emptied: usize) -> Meant {
    let now = match reached(one).and_then(|()| on_disk(one)) {
        Ok(now) => now,
        Err(why) => return Meant::waits(why),
    };
    let (there, text) = now.map_or((None, None), |(print, text)| (Some(print), text));
    let here = printed(one.words.as_bytes());
    let told = |act, lost| Meant {
        here: Some(here.clone()),
        there: there.clone(),
        lost,
        // Only what comes in waits for a yes each time: what goes out cannot be shown.
        moved: Side::File,
        ..Meant::only(act)
    };
    let connects = |text: &[u8]| {
        connects_by_words(&one.at, text)
            || pieces::does(&one.at, text) == Some(pieces::Does::Connects)
    };
    if connects_by_name(one.root, &one.at) || text.as_deref().is_some_and(connects) {
        return told(Act::Wait(Why::Connects), false);
    }
    if away(book, one, emptied, &here) {
        return told(Act::Wait(Why::NoPlace), true);
    }
    let stays = one.over(book, there.as_deref(), text.as_deref());
    let base = book
        .row(&one.at)
        .filter(|row| !row.came)
        .filter(|row| row.doc == one.doc || (!row.only_in() && there.as_ref() == Some(&row.file)))
        .map(|row| anew(row, one, &here))
        .map(|row| one.uncovered(row, text.as_deref()));
    // A long one says something, whatever it is.
    let now = text.clone().unwrap_or_else(|| b"-".to_vec());
    let drift = drift(base.as_ref(), &here, there.as_deref(), now);
    let case = Case {
        ways: one.ways_with(book, base.as_ref(), there.is_some()),
        asks: one.asks,
        runs: false,
        others: one.others,
        elsewhere: one.elsewhere,
        first: one.first,
        blank: blank(one.words),
        seen: there.as_deref(),
        answer: book.answered(&one.at),
    };
    let act = match decide(&drift, &here, &case) {
        // Of what both said last there is only the print of the file, and nothing to join them by.
        Act::Weave => Act::Wait(Why::Both),
        // A yes shows the words of the document, and what its plugin made of them would be what runs.
        Act::Write | Act::Wait(Why::Others | Why::Elsewhere | Why::First | Why::Asks)
            if one.asks.out =>
        {
            Act::Wait(Why::Unshaped)
        }
        Act::Write if let Some(why) = stays => Act::Wait(why),
        // Before its plugin is asked for a file that may not be written.
        Act::Write => (one.lets_out(one.words.as_bytes())).map_or_else(Act::Wait, |()| Act::Write),
        Act::Bring => match one.bares(text.as_deref()) {
            Ok(bare) => {
                return Meant {
                    bare,
                    ..told(Act::Bring, false)
                };
            }
            Err(why) => Act::Wait(why),
        },
        act => one.told(act),
    };
    told(act, false)
}

fn drift(base: Option<&Row>, here: &str, there: Option<&str>, now: Vec<u8>) -> Drift {
    let (base, there) = match (base, there) {
        (None, None) => return Drift::New,
        (Some(_), None) => return Drift::Gone,
        (None, Some(_)) => return Drift::Stranger { now },
        (Some(base), Some(there)) => (base, there),
    };
    match (base.words == here, base.file == there) {
        (true, true) => Drift::Same,
        _ if base.apart => Drift::Both { now },
        (false, true) => Drift::Doc,
        _ if base.before.iter().any(|one| one == there) => Drift::Older { now },
        (true, false) => Drift::File { now },
        (false, false) => Drift::Both { now },
    }
}

/// What was agreed under another form is made again, from the document where it may go out.
pub(super) fn anew(row: &Row, one: &Thing, here: &str) -> Row {
    let row = row.clone();
    match (row.shaped == one.shaped.is_some(), one.ways.out) {
        (true, _) => row,
        (false, true) => Row {
            said: String::new(),
            words: String::new(),
            ..row
        },
        (false, false) => Row {
            said: here.to_owned(),
            words: here.to_owned(),
            file: String::new(),
            before: Vec::new(),
            ..row
        },
    }
}

fn does<'a>(book: &Book, one: &Thing<'a>, meant: &Meant) -> Result<(Act, Does<'a>), Why> {
    let from = match (source(one, meant.act), meant.act) {
        (Some(from), _) => from,
        (None, Act::Wait(why)) => return Err(why),
        (None, act) => return Ok((act, Does::Nothing)),
    };
    let formed = one.shaped.and_then(|one| one.formed);
    let formed = formed.filter(|formed| {
        meant.here.as_ref() == Some(&formed.here)
            && meant.there == formed.there
            && meant.bare == formed.bare
    });
    let hid = formed.map_or(0, |formed| formed.hid);
    let stranger = meant.act == Act::Wait(Why::Stranger);
    let gives = match formed.map(|one| &one.gives) {
        _ if stranger && !matches!(formed, Some(Formed { gives: Ok(_), .. })) => {
            return Err(Why::Stranger);
        }
        None => return Err(Why::Moving),
        Some(gives) => gives.as_ref().map_err(|why| *why)?,
    };
    match (gives, from) {
        (Gives::File(file), Side::Doc) if meant.there.as_ref() == Some(&printed(file)) => Ok((
            Act::Note,
            // It came whole from the document, but for a password its plugin put there.
            Does::Note(one.lacks(file, Hides::Known)),
        )),
        (Gives::Words(words), Side::File) if settled(words) == settled(one.words) => {
            Ok((Act::Note, Does::Note(hid)))
        }
        _ if stranger => Err(Why::Stranger),
        (Gives::File(file), Side::Doc) => {
            match pieces::does(&one.at, file) {
                Some(pieces::Does::Connects) => return Err(Why::Connects),
                // A yes is to the words of the document, and nobody was shown what its plugin made of them.
                Some(pieces::Does::Runs) => return Err(Why::Unshaped),
                None if connects_by_words(&one.at, file) => return Err(Why::Connects),
                None => {}
            }
            if covered(file) {
                return Err(Why::Covered);
            }
            // Of what the document says they were told, and of nothing its plugin put there.
            if one.adds(file) {
                return Err(Why::Secret);
            }
            Ok((Act::Write, Does::Write(file)))
        }
        (Gives::Words(words), Side::File) => {
            let words = settled(words);
            if words.len() as u64 > BODY_AT_MOST {
                return Err(Why::TooBig);
            }
            if hid > 0 && !meant.bare && one.left_out() {
                return Err(Why::Secret);
            }
            shows_none(&words, meant.bare)?;
            let yes = book.answered(&one.at).is_some_and(|yes| {
                Some(&yes.here) == meant.here.as_ref() && yes.there == meant.there
            });
            // The file says something, and what came of it nothing: more often a form nobody knew than a person's wish.
            match blank(&words) && !yes {
                true => Err(Why::Emptied),
                false => Ok((Act::Bring, Does::Bring(words, hid))),
            }
        }
        // Turned the other way, as when a way was closed since.
        _ => Err(Why::Moving),
    }
}

/// What its plugin made of a file whose passwords it got covered says none of them.
pub(super) fn shows_none(words: &str, bare: bool) -> Result<(), Why> {
    // The number of a mark reads as a password too.
    match !bare && crate::agent::secret_in(unnumbered(words).as_bytes()).is_some() {
        true => Err(Why::Secret),
        false => Ok(()),
    }
}

/// The same `stood` would do, or what is known of it while the plugin gave nothing yet.
pub(super) fn foreseen(book: &Book, one: &Thing, emptied: usize) -> Meant {
    let meant = meant(book, one, emptied);
    if one.shaped.is_none_or(|one| one.formed.is_none()) {
        return meant;
    }
    let act = match does(book, one, &meant) {
        Ok((act, _)) => act,
        Err(why) => Act::Wait(why),
    };
    Meant { act, ..meant }
}

pub(super) fn stood<D: Desk>(
    round: &mut Round<'_, D>,
    book: &mut Book,
    one: &Thing,
    emptied: usize,
) -> Act {
    let meant = meant(book, one, emptied);
    let done = does(book, one, &meant).and_then(|(act, does)| {
        let there = meant.there.clone().unwrap_or_default();
        match does {
            Does::Nothing => book.kept_by(&one.at, one.from),
            Does::Note(hid) => noted(round, book, one, (one.words, hid, meant.bare), there, None)?,
            Does::Write(file) => {
                let here = printed(one.words.as_bytes());
                round.stands(one, &one.at)?;
                round.lands(one, file, &meant.there, &here)?;
                let was = book.row(&one.at).filter(|row| row.doc == one.doc);
                let was = was.map(|row| row.file.clone());
                let covered = [was, meant.there.clone()].into_iter().flatten();
                noted(
                    round,
                    book,
                    one,
                    (one.words, 0, false),
                    printed(file),
                    covered,
                )?;
            }
            Does::Bring(words, hid) => {
                round.stands(one, &one.at)?;
                round.desk.bring(one.doc, one.words, &words)?;
                noted(round, book, one, (&words, hid, meant.bare), there, None)?;
            }
        }
        went(book, one, meant.act);
        Ok(act)
    });
    done.unwrap_or_else(Act::Wait)
}

fn noted<D: Desk>(
    round: &Round<'_, D>,
    book: &mut Book,
    one: &Thing,
    (words, hid, bare): (&str, usize, bool),
    file: String,
    covered: impl IntoIterator<Item = String>,
) -> Result<(), Why> {
    let row = Row {
        hid,
        dropped: bare && hid > 0,
        ..row(book, one, words, file, Finish::default(), covered)
    };
    let kept = book.agree(round.home, row, words);
    kept.map_err(|why| said(&why))?;
    round.agrees(one)
}

#[cfg(test)]
#[path = "shaped_test.rs"]
mod tests;
