//! One look at every document and its file, doing what each needs and saying what waits.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::batch::held;
use super::book::{going, one_name};
use super::form::{blank, found, markdown};
use super::keys::any_seal;
use super::{
    Act, Answer, Book, Case, Drift, Endings, Finish, Form, Row, Shaped, Side, Spot, Ways, Why,
    decide, weigh,
};
use super::{Calling, Comes, Keys, came, parted, shaped};
use crate::linked::{self, Fault, Origin, escapes, on_disk, path_key, printed, write_over};
use crate::pieces::{self, Against, Kind, Piece, connects_by_name, connects_by_words};
use crate::veiled::{Hides, Seal, unnumbered, veiled};

/// One document with the file it goes to.
#[derive(Debug, Clone)]
pub struct Thing<'a> {
    /// Who keeps it so, by the name its words are signed with.
    pub from: &'a str,
    pub doc: &'a str,
    pub words: &'a str,
    pub root: &'a Path,
    pub at: PathBuf,
    pub form: &'a Form,
    pub ways: Ways,
    /// Those it would go too, once whoever keeps it may again.
    pub short: Ways,
    pub asks: Ways,
    pub others: bool,
    pub elsewhere: bool,
    pub first: bool,
    pub paused: bool,
    /// Another file of this document in this place could not even be looked at.
    pub partly: bool,
    /// What the file is like when there is none yet.
    pub born: Finish,
    /// Whatever the file is like, what goes to it ends its lines with `\n` and has no byte order mark.
    pub plain: bool,
    /// Only this piece of the file, whose rest stays as it is. It only goes out.
    pub part: Option<&'a Piece>,
    /// It has no other way than in, or is no document yet.
    pub comes: Option<Comes<'a>>,
    /// Its plugin says what each side turns into, and not `form`.
    pub shaped: Option<Shaped<'a>>,
    /// What the person said of the passwords it would take out. With nobody to tell it, those wait.
    pub keys: Option<&'a dyn Keys>,
    /// The scripts its piece calls, which something in the file may call already.
    pub calling: Option<Calling<'a>>,
}

impl Thing<'_> {
    pub fn spot(&self) -> Spot<'_> {
        Spot::of(&self.at, self.part, self.doc)
    }

    pub(super) fn told(&self, act: Act) -> Act {
        match act {
            Act::Wait(Why::OnlyBack) if self.short.out => Act::Wait(Why::NotOut),
            Act::Wait(Why::OnlyOut) if self.short.back => Act::Wait(Why::NotBack),
            act => act,
        }
    }

    /// Nothing of the person's holds it.
    pub(super) fn free(&self) -> bool {
        !(self.paused || self.others || self.elsewhere || self.first)
    }
}

/// Who writes the words that come back into the document.
pub trait Desk {
    /// `words` come from outside, so they pass what any such write does: they may not make the document one of another
    /// kind, which is `Barred`. One that no longer reads as `was` is left alone, and is `Moving`.
    fn bring(&mut self, doc: &str, was: &str, words: &str) -> Result<(), Why>;

    /// What the copies of a file it went to name it by, to tell of them only to who may read it.
    fn named(&self, _doc: &str) -> Option<String> {
        None
    }

    /// Asked right before each write and each word brought: what let it be may have been taken back since it was laid.
    /// `at` is where it is written, with no link from its folder on.
    fn stands(&mut self, _from: &str, _doc: &str, _at: &Path) -> Result<(), Why> {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stood {
    pub doc: String,
    pub at: PathBuf,
    pub part: Option<Piece>,
    /// What was done; a wait says why.
    pub act: Act,
}

/// One for each thing, in their order, and after them one for each file left behind. What the person said has to be on
/// the disk by then, with `Book::change`: what they say while it goes on is heard before each write.
pub fn round(home: &Path, book: &mut Book, things: &[Thing], desk: &mut impl Desk) -> Vec<Stood> {
    let Ok(going) = going(home, book.here()) else {
        let waits = |one: &Thing| Stood {
            doc: one.doc.to_string(),
            at: one.at.clone(),
            part: one.part.cloned(),
            act: Act::Wait(Why::Moving),
        };
        return things.iter().map(waits).collect();
    };
    for at in &going.left {
        book.forget(at);
    }
    let before = book.clone();
    book.taken_up(home);
    let held = held(home);
    let turns = turns(book, things);
    let mut round = Round {
        home,
        was: &before,
        desk,
    };
    let mut told: Vec<Stood> = things
        .iter()
        .zip(turns)
        .map(|(one, turn)| Stood {
            doc: one.doc.to_string(),
            at: one.at.clone(),
            part: one.part.cloned(),
            act: match turn {
                _ if halfway(&held, &one.at) => Act::Wait(Why::NoPlace),
                Some(emptied) => stood(&mut round, book, one, emptied),
                None => Act::Wait(Why::Two),
            },
        })
        .collect();
    let left = left_behind(&mut round, book, things, &told, &held);
    told.extend(left);
    // Lost, it costs nothing: both sides already say the same, and the next round notes it.
    if *book != before && book.settle(home, &before).is_err() {
        crate::witness::warn(
            crate::witness::channel::STORE,
            "mirrored files were written but the book could not be kept",
            &[],
        );
    }
    told
}

/// What a round would do, and what it would ask about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Foreseen {
    pub doc: String,
    pub at: PathBuf,
    pub part: Option<Piece>,
    pub act: Act,
    /// The prints an `Answer` names: what would be in the file, or in the piece, and what is there now.
    pub here: Option<String>,
    pub there: Option<String>,
    /// Its folder lost all it had, so a yes to it has to say `anew`.
    pub lost: bool,
    /// What else holds the piece.
    pub against: Option<Against>,
    /// Which side a yes to it keeps, when a yes is all it lacks.
    pub keeps: Option<Side>,
}

impl Foreseen {
    pub fn spot(&self) -> Spot<'_> {
        Spot::of(&self.at, self.part.as_ref(), &self.doc)
    }
}

/// The same as `round`, with nothing written nor kept. Whether each may be done is for whoever asks to say.
pub fn foresee(home: &Path, book: &Book, things: &[Thing]) -> Vec<Foreseen> {
    let mut book = book.clone();
    let held = held(home);
    book.resumed(&held);
    let mut ahead = parted::Ahead::default();
    let mut seen: Vec<Foreseen> = things
        .iter()
        .zip(turns(&book, things))
        .map(|(one, turn)| {
            let meant = match turn {
                _ if halfway(&held, &one.at) => Meant::waits(Why::NoPlace),
                Some(emptied) => match one.part {
                    Some(piece) => match looked(one) {
                        Ok(now) => parted::meant(&mut ahead, &mut book, one, piece, now, emptied),
                        Err(why) => Meant::waits(why),
                    },
                    None => match one.comes {
                        Some(comes) => came::foreseen(&book, one, comes),
                        None if one.shaped.is_some() => shaped::foreseen(&book, one, emptied),
                        None => meant(home, &book, one, emptied),
                    },
                },
                None => Meant::waits(Why::Two),
            };
            Foreseen {
                doc: one.doc.to_string(),
                at: one.at.clone(),
                part: one.part.cloned(),
                act: meant.act,
                here: meant.here,
                there: meant.there,
                lost: meant.lost,
                against: meant.against,
                keeps: keeps(one, meant.act, meant.moved),
            }
        })
        .collect();
    let acts: Vec<Act> = seen.iter().map(|one| one.act).collect();
    let left = behind(&book, things, &acts, &held);
    seen.extend(left.into_iter().filter_map(|(row, one, _)| {
        let there = match (&row.part, escapes(one.root, &row.at)) {
            (Some(_), _) => parted::leaves(&mut ahead, &mut book, one.root, &row, &|_| Ok(())),
            (None, true) => Err(Why::Linked),
            (None, false) => as_left(&book, &row.at),
        };
        let act = match &there {
            Ok(None) => return None,
            Ok(Some(_)) => Act::Leave,
            Err(why) => Act::Wait(*why),
        };
        Some(Foreseen {
            doc: row.doc,
            at: row.at,
            part: row.part.map(|part| part.piece),
            act,
            here: None,
            there: there.ok().flatten(),
            lost: false,
            against: None,
            keeps: None,
        })
    }));
    seen
}

/// It has yet to go back to a folder that is not here, so nobody writes it, nor says anything by it.
fn halfway(held: &BTreeSet<String>, at: &Path) -> bool {
    held.contains(&path_key(at))
}

/// For each thing, how many files its folder lost once none is left, or nothing when its file is for another one.
pub(super) fn turns(book: &Book, things: &[Thing]) -> Vec<Option<usize>> {
    let mut to: BTreeMap<String, usize> = BTreeMap::new();
    for one in things {
        *to.entry(one.spot().name()).or_default() += 1;
    }
    let roots: BTreeSet<&Path> = things.iter().map(|one| one.root).collect();
    let emptied: BTreeMap<&Path, usize> = roots
        .into_iter()
        .map(|root| (root, emptied(book, root)))
        .collect();
    let free: BTreeMap<String, Free> = to
        .iter()
        .filter(|(_, many)| **many > 1)
        .map(|(at, _)| (at.clone(), free(book, things, at)))
        .collect();
    let crowded = parted::crowded(book, things);
    let mut taken = BTreeSet::new();
    let turn = |(nth, one): (usize, &Thing)| {
        let at = one.spot().name();
        // It may come twice too, from two unions, and only the first of them writes.
        let other = match free.get(&at) {
            Some(Free::To(doc, from)) => {
                *doc != one.doc || from.is_some_and(|from| from != one.from) || !taken.insert(at)
            }
            Some(Free::Nobody) => true,
            None => false,
        };
        (!other && !crowded.contains(&nth)).then(|| emptied[one.root])
    };
    things.iter().enumerate().map(turn).collect()
}

enum Free<'a> {
    /// The document that may go to a file several name, and the one of its unions that takes it there.
    To(&'a str, Option<&'a str>),
    Nobody,
}

/// The one the person chose, or the only one that would write: one that waits for them, or is paused, takes the file
/// from nobody.
fn free<'a>(book: &Book, things: &[Thing<'a>], at: &str) -> Free<'a> {
    let all: Vec<&Thing<'a>> = things
        .iter()
        .filter(|one| one.spot().name() == at)
        .collect();
    let goes = |one: &&&Thing<'a>| {
        // Kept by a union that takes it there no more, the file is still its document's.
        let theirs = |row: &Row| {
            let mut others = all.iter();
            row.from != one.from && others.any(|it| it.doc == row.doc && it.from == row.from)
        };
        let mine = |row: &Row| row.doc == one.doc && !theirs(row);
        book.row(one.spot()).is_some_and(mine) || one.free()
    };
    let going: Vec<&&Thing<'a>> = all.iter().filter(goes).collect();
    let docs = going.iter().map(|one| one.doc);
    let chosen = all.first().and_then(|one| book.chosen(one.spot(), docs));
    let chosen = chosen.and_then(|doc| all.iter().find(|one| one.doc == doc));
    match (chosen, going.as_slice()) {
        (Some(one), _) => Free::To(one.doc, None),
        (None, [one]) => Free::To(one.doc, Some(one.from)),
        _ => Free::Nobody,
    }
}

pub(super) struct Round<'a, D> {
    pub(super) home: &'a Path,
    was: &'a Book,
    pub(super) desk: &'a mut D,
}

impl<D: Desk> Round<'_, D> {
    pub(super) fn stands(&mut self, one: &Thing, at: &Path) -> Result<(), Why> {
        let now = Book::open(self.home, self.was.here()).map_err(|_| Why::Failed)?;
        match now.stopped(self.was, one.from, one.doc, one.spot()) {
            Some(why) => Err(why),
            None => self.desk.stands(one.from, one.doc, at),
        }
    }

    pub(super) fn bring(&mut self, one: &Thing, words: &str) -> Result<(), Why> {
        self.desk.bring(one.doc, one.words, words)
    }

    /// The last look before a file is written, once every word it takes is known.
    fn put(&mut self, one: &Thing, file: &[u8], seen: &Option<String>) -> Result<(), Why> {
        if covered(file) {
            return Err(Why::Covered);
        }
        self.stands(one, &one.at)?;
        self.lands(one, file, seen, &printed(file))
    }

    /// `here` is the print of what the document leaves there.
    pub(super) fn lands(
        &mut self,
        one: &Thing,
        file: &[u8],
        seen: &Option<String>,
        here: &str,
    ) -> Result<(), Why> {
        // The disk may have gone since the round began, and a new file is what would not notice.
        if !one.root.is_dir() {
            return Err(Why::NoPlace);
        }
        if seen.is_none() && away(self.was, one, emptied(self.was, one.root), here) {
            return Err(Why::NoPlace);
        }
        if escapes(one.root, &one.at) {
            return Err(Why::Linked);
        }
        let docs = self.origin(one, seen.is_some()).map_err(|why| said(&why))?;
        linked::write_from(self.home, &one.at, file, Some(seen), &docs).map_err(|why| said(&why))
    }

    /// Which documents the file comes from once it is written, having said so of what is `there` when nobody had.
    fn origin(&self, one: &Thing, there: bool) -> Result<Origin, Fault> {
        let mut was = linked::said_from(self.home, &one.at).filter(|_| there);
        if there && was.is_none() {
            let key = path_key(&one.at);
            if self.was.files().all(|at| path_key(at) != key) {
                was = Some(Some(BTreeSet::new()));
                linked::say_or_drop(self.home, &one.at, &Some(BTreeSet::new()))?;
            }
        }
        Ok(match one.part {
            None => self.comes(one),
            // The rest of the file stays, with all it came from.
            Some(_) => was
                .unwrap_or_else(|| (!there).then(BTreeSet::new))
                .and_then(|was| Some(&was | &self.comes(one)?)),
        })
    }

    /// What its plugin made of it may say more than the document does, and nobody can tell from where.
    fn comes(&self, one: &Thing) -> Origin {
        let named = self.desk.named(one.doc).filter(|_| one.shaped.is_none());
        named.map(|one| BTreeSet::from([one]))
    }

    /// Notes a file and a document that say the same, but for `hid` passwords, with nothing written in the file.
    pub(super) fn keeps(
        &self,
        book: &mut Book,
        one: &Thing,
        words: &str,
        file: String,
        (finish, hid, bare): (Finish, usize, bool),
    ) -> Result<(), Why> {
        let left = match hid {
            0 => file.clone(),
            _ => {
                let here = one.form.written(words, finish);
                printed(&here.map_err(|_| Why::Unfit)?)
            }
        };
        let row = Row {
            said: left,
            hid,
            dropped: bare && hid > 0,
            ..row(book, one, words, file, finish, None)
        };
        book.agree(self.home, row, words)
            .map_err(|why| said(&why))?;
        self.agrees(one)
    }

    /// The file says from now on what the document does, with no write.
    pub(super) fn agrees(&self, one: &Thing) -> Result<(), Why> {
        let (now, said_now) = (self.comes(one), linked::said_from(self.home, &one.at));
        match said_now.unwrap_or_default() == now {
            true => Ok(()),
            false => linked::say_or_drop(self.home, &one.at, &now).map_err(|why| said(&why)),
        }
    }
}

pub(super) fn covered(file: &[u8]) -> bool {
    std::str::from_utf8(file).is_ok_and(crate::veiled::holds_a_mark)
}

/// Whether the folder lost all it had, `emptied` files, with no yes to make it anew with these very words.
pub(super) fn away(book: &Book, one: &Thing, emptied: usize, print: &str) -> bool {
    // The only file of a folder can be thrown away by itself; one never written has nothing to say that it is here.
    let alone = usize::from(book.row(one.spot()).is_some());
    let anew = |said: &Answer| said.anew && said.here == print;
    emptied > alone && !book.answered(one.spot()).is_some_and(anew)
}

/// What is to be done with one file, with nothing done yet.
pub(super) struct Meant {
    pub(super) act: Act,
    /// What `decide` said, before a look at the words that would come in.
    pub(super) judged: Act,
    pub(super) does: Does,
    pub(super) here: Option<String>,
    pub(super) there: Option<String>,
    pub(super) lost: bool,
    pub(super) against: Option<Against>,
    /// Whether its plugin is to turn the passwords of the file as they are.
    pub(super) bare: bool,
    /// Which side says something new.
    pub(super) moved: Side,
}

pub(super) enum Does {
    Nothing,
    Note {
        file: Vec<u8>,
        finish: Finish,
        /// How many passwords the document has under a mark and the file as they are.
        hid: usize,
    },
    Write {
        file: Vec<u8>,
        seen: Option<String>,
        finish: Finish,
    },
    Bring {
        words: String,
        now: Vec<u8>,
        /// What is left in the file, which stays as it was when some are `hid`.
        file: Vec<u8>,
        finish: Finish,
        hid: usize,
    },
}

impl Meant {
    pub(super) fn waits(why: Why) -> Self {
        Self::only(Act::Wait(why))
    }

    /// Said, with nothing here to do it.
    pub(super) fn only(act: Act) -> Self {
        Self {
            act,
            judged: act,
            does: Does::Nothing,
            here: None,
            there: None,
            lost: false,
            against: None,
            bare: false,
            moved: Side::Doc,
        }
    }
}

fn keeps(one: &Thing, act: Act, moved: Side) -> Option<Side> {
    // What a form of its plugin would leave there cannot be shown, and nothing that only comes is written back.
    // One of a list is known by what it says, so a changed one looks gone too.
    let item = one.part.is_some_and(|part| part.kind == Kind::Item);
    let back = one.ways.out && one.shaped.is_none() && one.comes.is_none() && !item;
    match act {
        Act::Wait(Why::Gone) if back => Some(Side::Doc),
        Act::Wait(Why::Others | Why::Elsewhere | Why::First | Why::Runs) => Some(Side::Doc),
        Act::Wait(Why::Alike) => Some(Side::File),
        Act::Wait(Why::Asks) => Some(moved),
        _ => None,
    }
}

/// Whether its file may be looked at now.
pub(super) fn reached(one: &Thing) -> Result<(), Why> {
    if one.paused {
        return Err(Why::Paused);
    }
    if !one.root.is_dir() {
        return Err(Why::NoPlace);
    }
    if escapes(one.root, &one.at) {
        return Err(Why::Linked);
    }
    if crate::holes::a_hole(&one.at) {
        return Err(Why::Away);
    }
    Ok(())
}

/// What its file says now, once it may be looked at.
pub(super) fn looked(one: &Thing) -> Result<Option<Vec<u8>>, Why> {
    reached(one)?;
    on_disk(&one.at).map_err(|why| said(&why))
}

/// What was last known of its file, and how what goes to it ends its lines.
pub(super) fn agreed(book: &Book, one: &Thing, now: Option<&[u8]>) -> (Option<Row>, Finish) {
    // Written from another document, the file is only what Tisty left there while nobody touched it since.
    let base = book
        .row(&one.at)
        // What came from a file is no word of Tisty's in it, so another document finds a stranger there.
        .filter(|row| !row.came)
        .filter(|row| {
            let left = |now| !row.only_in() && printed(now) == row.file;
            row.doc == one.doc || now.is_some_and(left)
        })
        .map(|row| one.uncovered(row.clone(), now));
    let finish = match (&base, now) {
        // Never written, it ends its lines its own way.
        (Some(row), _) if row.hid > 0 => return (base.clone(), row.finish),
        (Some(row), _) => row.finish,
        (None, Some(now)) => found(one.form, now),
        (None, None) => one.born,
    };
    (base, made_plain(one, finish))
}

fn meant(home: &Path, book: &Book, one: &Thing, emptied: usize) -> Meant {
    let now = match looked(one) {
        Ok(now) => now,
        Err(why) => return Meant::waits(why),
    };
    let seen = now.as_deref().map(printed);
    let (base, finish) = agreed(book, one, now.as_deref());
    let Ok(here) = one.form.written(one.words, finish) else {
        return Meant {
            there: seen,
            ..Meant::waits(Why::Unfit)
        };
    };
    let does = |file: &[u8]| pieces::does(&one.at, file);
    let connects = |file: &[u8]| {
        connects_by_words(&one.at, file) || does(file) == Some(pieces::Does::Connects)
    };
    let known = connects_by_name(one.root, &one.at) || connects(&here);
    if known || now.as_deref().is_some_and(connects) {
        return Meant {
            there: seen,
            ..Meant::waits(Why::Connects)
        };
    }
    let print = printed(&here);
    if away(book, one, emptied, &print) {
        return Meant {
            here: Some(print),
            there: seen,
            lost: true,
            ..Meant::waits(Why::NoPlace)
        };
    }
    let base = base.map(|row| shaped::anew(&row, one, &print));
    let ways = one.ways_with(book, base.as_ref(), now.is_some());
    let hidden = one.hidden(base.as_ref(), now.as_deref());
    let left = now.clone().filter(|_| hidden > 0);
    let drift = weigh(base.as_ref(), &print, now);
    let moved = match drift {
        Drift::File { .. } => Side::File,
        _ => Side::Doc,
    };
    // Whoever wrote each part of it, nobody saw what they are together: one that has something run waits each time.
    let runs = does(&here) == Some(pieces::Does::Runs);
    let case = Case {
        ways,
        asks: one.asks,
        runs,
        others: one.others,
        elsewhere: one.elsewhere,
        first: one.first,
        blank: std::str::from_utf8(&here).is_ok_and(blank),
        seen: seen.as_deref(),
        answer: book.answered(&one.at),
    };
    let judged = one.told(decide(&drift, &print, &case));
    let note = |file| Does::Note {
        file,
        finish,
        hid: 0,
    };
    // Known by its print alone until now, and these are the words both sides agree on.
    let unsaid = || book.row(&one.at).is_some_and(|row| row.words.is_empty());
    let does = match judged {
        Act::Rest if unsaid() => Ok((judged, note(here))),
        Act::Rest => Ok((judged, Does::Nothing)),
        Act::Wait(Why::Stranger | Why::Both)
            if let Some(does) = covers(home, book, one, &drift) =>
        {
            Ok((Act::Note, does))
        }
        // The first time is the person's to say, even where only the ends of the lines would change.
        Act::Wait(_) if one.first && ways.out => Ok((judged, Does::Nothing)),
        Act::Wait(_) if only_finish(one, &drift).is_none() => Ok((judged, Does::Nothing)),
        Act::Note => Ok((judged, note(here))),
        Act::Write => writes(here, seen.clone(), finish).and_then(|(act, does)| {
            if let Does::Write { file, .. } = &does {
                one.lets_out(file)?;
            }
            Ok((act, does))
        }),
        _ => comes(home, book, one, drift, judged),
    };
    let (act, does) = does.unwrap_or_else(|why| (Act::Wait(why), Does::Nothing));
    let (act, does) = only_in((act, does), left.unwrap_or_default(), hidden);
    Meant {
        act,
        judged,
        does,
        here: Some(print),
        there: seen,
        lost: false,
        against: None,
        bare: false,
        moved,
    }
}

fn stood<D: Desk>(round: &mut Round<'_, D>, book: &mut Book, one: &Thing, emptied: usize) -> Act {
    if let Some(piece) = one.part {
        return match looked(one) {
            Ok(now) => parted::stood(round, book, one, piece, now, emptied),
            Err(why) => Act::Wait(why),
        };
    }
    if let Some(comes) = one.comes {
        return came::stood(round, book, one, comes);
    }
    if one.shaped.is_some() {
        return shaped::stood(round, book, one, emptied);
    }
    let home = round.home;
    let meant = meant(home, book, one, emptied);
    let done = match (meant.act, meant.does) {
        (Act::Rest, does) => {
            if let Does::Note { file, finish, hid } = does {
                let _ = noted(round, book, one, &file, (finish, hid));
            }
            book.kept_by(&one.at, one.from);
            Ok(())
        }
        (_, Does::Nothing) => return meant.act,
        (_, Does::Note { file, finish, hid }) => noted(round, book, one, &file, (finish, hid)),
        (_, Does::Write { file, seen, finish }) => write(round, book, one, &file, seen, finish),
        (
            _,
            Does::Bring {
                words,
                now,
                file,
                finish,
                hid,
            },
        ) => bring(round, book, one, &words, (&now, &file), (finish, hid)),
    };
    match done {
        Ok(()) => {
            went(book, one, meant.judged);
            meant.act
        }
        Err(why) => Act::Wait(why),
    }
}

/// Notes that the document was let out. `act` is what was judged: to end the lines of a file another way is a write too,
/// and nobody said yes to it.
pub(super) fn went(book: &mut Book, one: &Thing, act: Act) {
    let yes = match act {
        Act::Write => true,
        // A first time that came to this was said yes to.
        Act::Rest | Act::Note => one.first || !one.elsewhere,
        // Words that only came in are no yes to let the document out.
        _ => !one.first && !one.elsewhere,
    };
    if one.ways.out && yes {
        book.came_by(one.from, one.doc);
    }
}

// A document whose fields or title changed goes to another file. The one it leaves is taken away only once every file
// it has now is in its place, so that it is never nowhere.
fn behind<'t>(
    book: &Book,
    things: &'t [Thing<'t>],
    acts: &[Act],
    held: &BTreeSet<String>,
) -> Vec<(Row, &'t Thing<'t>, Vec<&'t Path>)> {
    let mut now: BTreeMap<(&str, &str), Vec<(&Thing, Act)>> = BTreeMap::new();
    for (one, act) in things.iter().zip(acts) {
        let files = now.entry((one.from, one.doc)).or_default();
        files.push((one, *act));
    }
    // The same document may have spelled its file another way before, and some disks keep both.
    let mut keys = BTreeSet::new();
    let mut names: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for one in things {
        keys.insert(path_key(&one.at));
        names.entry(one_name(&one.at)).or_default().insert(one.doc);
    }
    let in_use = |row: &Row| match row.part {
        Some(_) => parted::in_use(things, row),
        None => {
            keys.contains(&path_key(&row.at))
                || (names.get(&one_name(&row.at)))
                    .is_some_and(|docs| docs.iter().any(|doc| *doc != row.doc))
        }
    };
    let waits = book.rows().filter(|row| halfway(held, &row.at));
    let waits: BTreeSet<(&str, &str)> = waits.map(|row| (&*row.from, &*row.doc)).collect();
    book.rows()
        .filter(|row| !row.only_in() && !row.from.is_empty() && !in_use(row))
        .filter(|row| !waits.contains(&(&*row.from, &*row.doc)))
        .filter_map(|row| {
            let files = now.get(&(row.from.as_str(), row.doc.as_str()))?;
            let settled = |(one, act): &(&Thing, Act)| {
                one.ways.out && !one.paused && !one.partly && !matches!(act, Act::Wait(_))
            };
            let (one, _) = files.first()?;
            (files.iter().all(settled) && row.at.starts_with(one.root)).then(|| {
                let at = files.iter().map(|(one, _)| one.at.as_path());
                (row.clone(), *one, at.collect())
            })
        })
        .collect()
}

fn left_behind<D: Desk>(
    round: &mut Round<'_, D>,
    book: &mut Book,
    things: &[Thing],
    told: &[Stood],
    held: &BTreeSet<String>,
) -> Vec<Stood> {
    let acts: Vec<Act> = told.iter().map(|one| one.act).collect();
    behind(book, things, &acts, held)
        .into_iter()
        .filter_map(|(row, one, now)| {
            let took = match round.stands(one, &row.at) {
                Ok(()) => take(round.home, book, one.root, &row, &now),
                Err(why) => Err(why),
            };
            let act = match took {
                Ok(true) => Act::Leave,
                Ok(false) => return None,
                Err(why) => Act::Wait(why),
            };
            Some(left(&row, act))
        })
        .collect()
}

pub(super) fn left(row: &Row, act: Act) -> Stood {
    Stood {
        doc: row.doc.clone(),
        at: row.at.clone(),
        part: row.part.as_ref().map(|part| part.piece.clone()),
        act,
    }
}

pub(super) struct Unnoted;

impl linked::Book for Unnoted {
    fn written(&self, _: &Path) -> Option<&str> {
        None
    }

    fn settle(&mut self, _: &Path, _: &[u8]) {}

    fn forget(&mut self, _: &Path) {}
}

/// The print of a file nobody changed since Tisty left it, or nothing where there is none.
pub(super) fn as_left(book: &Book, at: &Path) -> Result<Option<String>, Why> {
    if crate::holes::a_hole(at) {
        return Err(Why::Away);
    }
    let was = on_disk(at).map_err(|why| said(&why))?;
    let print = was.as_deref().map(printed);
    match print.is_some() && book.row(at).map(|row| &row.file) != print.as_ref() {
        true => Err(Why::Behind),
        false => Ok(print),
    }
}

fn take(home: &Path, book: &mut Book, root: &Path, row: &Row, now: &[&Path]) -> Result<bool, Why> {
    match row.part {
        Some(_) => parted::take_away(home, book, root, row),
        None => take_away(home, book, root, row, now),
    }
}

/// Takes away a file that is as Tisty left it, with a copy kept, and forgets it. Whether there was one to take. `now`
/// are the files its document has.
fn take_away(
    home: &Path,
    book: &mut Book,
    root: &Path,
    row: &Row,
    now: &[&Path],
) -> Result<bool, Why> {
    let at = row.at.as_path();
    let print = as_left(book, at)?;
    let there: Result<Vec<_>, Fault> = now.iter().map(|one| on_disk(one)).collect();
    let there = there.map_err(|why| said(&why))?;
    let took = linked::remove(home, &mut Unnoted, root, at, Some(&print));
    let took = took.map_err(|why| match why {
        Fault::Changed => Why::Behind,
        why => said(&why),
    })?;
    // Two names a disk takes for one, as an accent written in two ways, were the same file all along.
    for (one, there) in now.iter().zip(there) {
        if let Some(there) = there.filter(|_| !one.exists()) {
            write_over(home, one, &there, Some(&None)).map_err(|why| said(&why))?;
        }
    }
    book.forget(at);
    let key = path_key(at);
    if took && now.iter().all(|one| path_key(one) != key) {
        nobody_tells(home, at);
    }
    Ok(took)
}

/// What is there next, if anything, may be of anybody.
pub(super) fn nobody_tells(home: &Path, at: &Path) {
    if linked::said_from(home, at).is_some() {
        let _ = linked::say_or_drop(home, at, &None);
    }
}

// How many files a folder had, once none is left: a disk that is not here, or a folder somebody is moving.
pub(super) fn emptied(book: &Book, root: &Path) -> usize {
    let all = book.files().filter(|at| at.starts_with(root));
    // Several pieces of one file are one file.
    let all: BTreeMap<String, &Path> = all.map(|at| (path_key(at), at)).collect();
    match all.values().any(|at| at.exists()) {
        true => 0,
        false => all.len(),
    }
}

pub(super) fn said(why: &Fault) -> Why {
    match why {
        Fault::TooBig => Why::TooBig,
        Fault::Linked => Why::Linked,
        Fault::Changed => Why::Moving,
        Fault::NoSuchBackup | Fault::Io(_) => Why::Failed,
    }
}

// Nothing is written where only the way back is on, so there the file is taken as it is.
fn made_plain(one: &Thing, finish: Finish) -> Finish {
    match one.plain && one.ways.out {
        true => Finish {
            endings: Endings::Lf,
            bom: false,
            ..finish
        },
        false => finish,
    }
}

// Saved with other line endings, a file says no new word: whatever way is off, there is nothing to ask.
fn only_finish(one: &Thing, drift: &Drift) -> Option<Finish> {
    let now = match drift {
        Drift::File { now } | Drift::Older { now } => now,
        // Its own endings are not kept where every file is plain, so with the same words it is no stranger.
        Drift::Stranger { now } if one.plain => now,
        _ => return None,
    };
    let (words, finish) = one.form.brought(one.words, now).ok()?;
    (words == crate::docs::settled(one.words)).then_some(finish)
}

// Enough to know a folder that a slow cloud or an old copy took back, and few enough to look through.
const MOST_BEFORE: usize = 8;

/// `covered` is what the file held before Tisty wrote it, when it did, the last one at the end.
pub(super) fn row(
    book: &Book,
    one: &Thing,
    words: &str,
    file: String,
    finish: Finish,
    covered: impl IntoIterator<Item = String>,
) -> Row {
    let was = book.row(&one.at).filter(|row| row.doc == one.doc);
    let mut before: Vec<String> = was.map(|row| row.before.clone()).unwrap_or_default();
    for one in covered {
        before.retain(|was| *was != one);
        before.push(one);
    }
    before.retain(|one| *one != file);
    before.drain(..before.len().saturating_sub(MOST_BEFORE));
    Row {
        at: one.at.clone(),
        doc: one.doc.to_string(),
        from: one.from.to_string(),
        said: file.clone(),
        before,
        file,
        words: printed(words.as_bytes()),
        finish,
        came: false,
        hid: 0,
        dropped: false,
        apart: false,
        shaped: one.shaped.is_some(),
        part: None,
    }
}

fn noted<D: Desk>(
    round: &Round<'_, D>,
    book: &mut Book,
    one: &Thing,
    file: &[u8],
    how: (Finish, usize),
) -> Result<(), Why> {
    let (finish, hid) = how;
    round.keeps(book, one, one.words, printed(file), (finish, hid, false))
}

fn write<D: Desk>(
    round: &mut Round<'_, D>,
    book: &mut Book,
    one: &Thing,
    here: &[u8],
    seen: Option<String>,
    finish: Finish,
) -> Result<(), Why> {
    round.put(one, here, &seen)?;
    // What Tisty left there too: gone or covered since, a slow cloud may still bring it back.
    let was = book.row(&one.at).filter(|row| row.doc == one.doc);
    let covered = [was.map(|row| row.file.clone()), seen];
    let row = row(
        book,
        one,
        one.words,
        printed(here),
        finish,
        covered.into_iter().flatten(),
    );
    book.agree(round.home, row, one.words)
        .map_err(|why| said(&why))
}

fn writes(file: Vec<u8>, seen: Option<String>, finish: Finish) -> Result<(Act, Does), Why> {
    match covered(&file) {
        true => Err(Why::Covered),
        false => Ok((Act::Write, Does::Write { file, seen, finish })),
    }
}

fn comes(
    home: &Path,
    book: &Book,
    one: &Thing,
    drift: Drift,
    act: Act,
) -> Result<(Act, Does), Why> {
    let (Drift::File { now }
    | Drift::Both { now }
    | Drift::Stranger { now }
    | Drift::Older { now }) = drift
    else {
        return Err(Why::Failed);
    };
    let base = book.words(home, &one.at);
    let from = match (act, &base) {
        (Act::Weave, Some(base)) => base.as_str(),
        _ => one.words,
    };
    let (theirs, finish) = one.form.brought(from, &now).map_err(|_| Why::Unfit)?;
    if theirs == crate::docs::settled(one.words) {
        let plain = made_plain(one, finish);
        if plain == finish {
            return Ok((
                Act::Note,
                Does::Note {
                    file: now,
                    finish,
                    hid: 0,
                },
            ));
        }
        // Words that are there already need nobody's yes to end their lines another way.
        let here = one.form.written(one.words, plain).map_err(|_| Why::Unfit)?;
        return writes(here, Some(printed(&now)), plain);
    }
    if theirs.len() as u64 > crate::docs::BODY_AT_MOST {
        return Err(Why::TooBig);
    }
    let hides = one.hides_since(book.row(&one.at));
    if covered(&now) {
        one.comes_whole(&now, hides, Why::Marked)?;
        // It is not written: its marks are the ones that were there.
        return match act {
            Act::Weave => Err(Why::Both),
            _ => {
                let does = Does::Bring {
                    words: theirs,
                    file: now.clone(),
                    now,
                    finish,
                    hid: 0,
                };
                Ok((act, does))
            }
        };
    }
    if let Some((says, hid)) = let_in(one, &now, hides)? {
        let (words, _) = (one.form.brought(from, &says)).map_err(|_| Why::Unfit)?;
        return match act {
            _ if words.len() as u64 > crate::docs::BODY_AT_MOST => Err(Why::TooBig),
            _ if unnumbered(&words) == unnumbered(&crate::docs::settled(one.words)) => {
                let file = now;
                Ok((Act::Note, Does::Note { file, finish, hid }))
            }
            // The file would not get what the document says, so there is no joining them.
            Act::Weave => Err(Why::Both),
            _ => {
                let does = Does::Bring {
                    words,
                    file: now.clone(),
                    now,
                    finish,
                    hid,
                };
                Ok((act, does))
            }
        };
    }
    let words = match act {
        Act::Weave => {
            // The join goes by paragraphs, and a table of commas or a script is not made of them.
            let base = base
                .as_deref()
                .filter(|_| markdown(&one.at))
                .ok_or(Why::Both)?;
            crate::merge::merged(base, one.words, &theirs).ok_or(Why::Both)?
        }
        _ => theirs,
    };
    let finish = made_plain(one, finish);
    let file = one.form.written(&words, finish).map_err(|_| Why::Unfit)?;
    if covered(&file) {
        return Err(Why::Covered);
    }
    // Made of both, it says what neither did alone.
    if act == Act::Weave && pieces::does(&one.at, &file).is_some() {
        return Err(Why::Both);
    }
    // Before any of it is brought: the document never takes in what its file then would not.
    if act == Act::Weave {
        one.lets_out(&file)?;
    }
    let does = Does::Bring {
        words,
        now,
        file,
        finish,
        hid: 0,
    };
    Ok((act, does))
}

/// The same, of a file that says `now` and is not to be written while some of its passwords are `hidden`.
pub(super) fn only_in((act, does): (Act, Does), now: Vec<u8>, hidden: usize) -> (Act, Does) {
    let noted = |finish| Does::Note {
        file: now,
        finish,
        hid: hidden,
    };
    match does {
        _ if hidden == 0 => (act, does),
        Does::Note { finish, .. } => (act, noted(finish)),
        Does::Write { finish, .. } => (Act::Note, noted(finish)),
        Does::Bring {
            words,
            now,
            file,
            finish,
            ..
        } => {
            let does = Does::Bring {
                words,
                now,
                file,
                finish,
                hid: hidden,
            };
            (act, does)
        }
        does => (act, does),
    }
}

/// What a file says with its passwords covered, and how many they are. None when it comes in as it is.
pub(super) fn let_in(
    one: &Thing,
    now: &[u8],
    hides: Hides,
) -> Result<Option<(Vec<u8>, usize)>, Why> {
    let text = std::str::from_utf8(now).map_err(|_| Why::Unfit)?;
    let cover = |seal: &Seal| veiled(text, hides, seal).text.into_bytes();
    match one.comes_in(now, hides) {
        Ok(comes) => Ok(comes.map(|(seal, many)| (cover(&seal), many))),
        Err(Why::Keys) => {
            let covered = cover(&any_seal());
            // Its document came so from another computer, and there is nothing to bring.
            match has(one, &covered) {
                true => Ok(Some((covered, one.keys_in(now, hides)?))),
                false => Err(Why::Keys),
            }
        }
        Err(why) => Err(why),
    }
}

/// What a file would bring to its document. One that cannot come in is told as it is.
pub(super) fn as_it_comes<'a>(book: &Book, one: &Thing, now: &'a [u8]) -> Cow<'a, [u8]> {
    match let_in(one, now, one.hides_since(book.row(&one.at))) {
        Ok(Some((says, _))) => Cow::Owned(says),
        _ => Cow::Borrowed(now),
    }
}

fn has(one: &Thing, says: &[u8]) -> bool {
    let words = one.form.brought(one.words, says);
    words.is_ok_and(|(words, _)| unnumbered(&words) == unnumbered(&crate::docs::settled(one.words)))
}

/// Nobody knows a file here whose document says the very same, with its passwords covered.
fn covers(home: &Path, book: &Book, one: &Thing, drift: &Drift) -> Option<Does> {
    match comes(home, book, one, drift.clone(), Act::Bring) {
        Ok((Act::Note, does @ Does::Note { hid: 1.., .. })) => Some(does),
        _ => None,
    }
}

fn bring<D: Desk>(
    round: &mut Round<'_, D>,
    book: &mut Book,
    one: &Thing,
    words: &str,
    (now, file): (&[u8], &[u8]),
    (finish, hid): (Finish, usize),
) -> Result<(), Why> {
    let home = round.home;
    round.stands(one, &one.at)?;
    round.desk.bring(one.doc, one.words, words)?;
    let there = printed(now);
    if hid > 0 {
        return round.keeps(book, one, words, there, (finish, hid, false));
    }
    // The document has it already: cut here, the file is what is behind, and the next round sends it.
    if file != now {
        let brought = row(book, one, words, there.clone(), finish, None);
        book.agree(home, brought, words).map_err(|why| said(&why))?;
        round.put(one, file, &Some(there.clone()))?;
    }
    let covered = (file != now).then_some(there);
    let row = row(book, one, words, printed(file), finish, covered);
    book.agree(home, row, words).map_err(|why| said(&why))?;
    round.agrees(one)
}

#[cfg(test)]
#[path = "round_test.rs"]
pub(crate) mod tests;
