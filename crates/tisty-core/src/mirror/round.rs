//! One look at every document and its file, doing what each needs and saying what waits.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::book::{going, one_name};
use super::form::{blank, found, markdown};
use super::{
    Act, Answer, Book, Case, Drift, Endings, Finish, Form, Pause, Row, Shaped, Spot, Unread, Ways,
    Why, decide, weigh,
};
use super::{Comes, came, parted, shaped};
use crate::linked::{self, Fault, Origin, escapes, on_disk, path_key, printed, write_over};
use crate::pieces::{self, Against, Piece, connects_by_name, connects_by_words};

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
    let Ok(_going) = going(home) else {
        let waits = |one: &Thing| Stood {
            doc: one.doc.to_string(),
            at: one.at.clone(),
            part: one.part.cloned(),
            act: Act::Wait(Why::Moving),
        };
        return things.iter().map(waits).collect();
    };
    let before = book.clone();
    book.taken_up(home);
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
            act: turn.map_or(Act::Wait(Why::Two), |emptied| {
                stood(&mut round, book, one, emptied)
            }),
        })
        .collect();
    let left = left_behind(&mut round, book, things, &told);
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
}

impl Foreseen {
    pub fn spot(&self) -> Spot<'_> {
        Spot::of(&self.at, self.part.as_ref(), &self.doc)
    }
}

/// The same as `round`, with nothing written nor kept. Whether each may be done is for whoever asks to say.
pub fn foresee(home: &Path, book: &Book, things: &[Thing]) -> Vec<Foreseen> {
    let mut book = book.clone();
    book.resumed();
    let mut ahead = parted::Ahead::default();
    let mut seen: Vec<Foreseen> = things
        .iter()
        .zip(turns(&book, things))
        .map(|(one, turn)| {
            let meant = match turn {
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
            }
        })
        .collect();
    let acts: Vec<Act> = seen.iter().map(|one| one.act).collect();
    let left = behind(&book, things, &acts);
    seen.extend(left.into_iter().filter_map(|(row, one, _)| {
        let there = match (&row.part, escapes(one.root, &row.at)) {
            (Some(_), _) => parted::leaves(&mut ahead, &mut book, one.root, &row, ANY),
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
        })
    }));
    seen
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

    /// Notes a file and a document that say the same, with nothing written in the file.
    pub(super) fn keeps(
        &self,
        book: &mut Book,
        one: &Thing,
        words: &str,
        file: String,
        finish: Finish,
    ) -> Result<(), Why> {
        let row = row(book, one, words, file, finish, None);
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
}

pub(super) enum Does {
    Nothing,
    Note {
        file: Vec<u8>,
        finish: Finish,
    },
    Write {
        file: Vec<u8>,
        seen: Option<String>,
        finish: Finish,
    },
    Bring {
        words: String,
        now: Vec<u8>,
        file: Vec<u8>,
        finish: Finish,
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
        }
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
pub(super) fn agreed<'b>(
    book: &'b Book,
    one: &Thing,
    now: Option<&[u8]>,
) -> (Option<&'b Row>, Finish) {
    // Written from another document, the file is only what Tisty left there while nobody touched it since.
    let base = book
        .row(&one.at)
        // What came from a file is no word of Tisty's in it, so another document finds a stranger there.
        .filter(|row| !row.came)
        .filter(|row| row.doc == one.doc || now.is_some_and(|now| printed(now) == row.file));
    let finish = match (base, now) {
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
    let base = base.map(|row| shaped::anew(row, one, &print));
    let drift = weigh(base.as_ref(), &print, now);
    // Whoever wrote each part of it, nobody saw what they are together: one that has something run waits each time.
    let runs = does(&here) == Some(pieces::Does::Runs);
    let case = Case {
        ways: one.ways,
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
    let note = |file| Does::Note { file, finish };
    // Known by its print alone until now, and these are the words both sides agree on.
    let unsaid = || book.row(&one.at).is_some_and(|row| row.words.is_empty());
    let does = match judged {
        Act::Rest if unsaid() => Ok((judged, note(here))),
        Act::Rest => Ok((judged, Does::Nothing)),
        // The first time is the person's to say, even where only the ends of the lines would change.
        Act::Wait(_) if one.first && one.ways.out => Ok((judged, Does::Nothing)),
        Act::Wait(_) if only_finish(one, &drift).is_none() => Ok((judged, Does::Nothing)),
        Act::Note => Ok((judged, note(here))),
        Act::Write => writes(here, seen.clone(), finish),
        _ => comes(home, book, one, drift, judged),
    };
    let (act, does) = does.unwrap_or_else(|why| (Act::Wait(why), Does::Nothing));
    Meant {
        act,
        judged,
        does,
        here: Some(print),
        there: seen,
        lost: false,
        against: None,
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
            if let Does::Note { file, finish } = does {
                let _ = noted(round, book, one, &file, finish);
            }
            book.kept_by(&one.at, one.from);
            Ok(())
        }
        (_, Does::Nothing) => return meant.act,
        (_, Does::Note { file, finish }) => noted(round, book, one, &file, finish),
        (_, Does::Write { file, seen, finish }) => write(round, book, one, &file, seen, finish),
        (
            _,
            Does::Bring {
                words,
                now,
                file,
                finish,
            },
        ) => bring(round, book, one, &words, (&now, &file), finish),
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
    book.rows()
        .filter(|row| !row.came && !row.from.is_empty() && !in_use(row))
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
) -> Vec<Stood> {
    let acts: Vec<Act> = told.iter().map(|one| one.act).collect();
    behind(book, things, &acts)
        .into_iter()
        .filter_map(|(row, one, now)| {
            let took = match round.stands(one, &row.at) {
                Ok(()) => take(round.home, book, one.root, &row, &now, ANY),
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

/// Whether a file, or a piece of one, may be taken away. Asked only of one that would go, right before.
pub type LetsGo<'a> = &'a dyn Fn(&Row) -> Result<(), Why>;

/// For who was already asked.
const ANY: LetsGo<'static> = &|_| Ok(());

/// The same as `let_go` of each of these, with nothing written nor kept.
pub fn foresee_let_go(
    book: &Book,
    what: &[Pause],
    roots: &BTreeMap<String, PathBuf>,
    lets: LetsGo<'_>,
) -> Vec<Stood> {
    let mut book = book.clone();
    book.resumed();
    let (all, none) = (book.clone(), BTreeSet::new());
    let mut ahead = parted::Ahead::default();
    let each = what.iter().flat_map(|what| letting(&all, what, roots));
    gone_over(each.collect(), |one| {
        let there = one.root(&none).and_then(|root| match &one.row.part {
            Some(_) => parted::leaves(&mut ahead, &mut book, root, one.row, lets),
            None if escapes(root, &one.row.at) => Err(Why::Linked),
            None => let_as_left(&book, one.row, lets),
        });
        let act = match there {
            Ok(None) => return None,
            Ok(Some(_)) => Act::Leave,
            Err(why) => Act::Wait(why),
        };
        Some(left(one.row, act))
    })
}

/// Stops what the person let go of here, and takes away the files it left, those of before too. One somebody changed
/// since stays, and so does one whose folder, which `roots` gives by what `signed` says, is not here. What does not go
/// there any more, `goes` says, is not stopped: it would not come back if one day it did. `lets` says whether a file may
/// be taken away.
pub fn let_go(
    home: &Path,
    here: &str,
    (what, goes): (&Pause, bool),
    roots: &BTreeMap<String, PathBuf>,
    lets: LetsGo<'_>,
) -> Result<Vec<Stood>, Unread> {
    let _going = going(home)?;
    // Stopped first: cut halfway, nothing writes again what was just taken away.
    let mut book = Book::change(home, here, |book| {
        if goes {
            book.pause_aside(what.clone(), true);
        }
        book.clone()
    })?;
    let was = book.clone();
    book.taken_up(home);
    let untold = book.untold().filter(|row| what.holds(&row.from, &row.doc));
    let untold: Vec<Stood> = untold
        .map(|row| left(row, Act::Wait(Why::Moving)))
        .collect();
    let mut went = BTreeSet::new();
    let known = book.clone();
    let mut told = gone_over(letting(&known, what, roots), |one| {
        one.taken(home, &mut book, &mut went, lets)
    });
    told.extend(untold);
    if book != was {
        let failed = |why: Fault| Unread::Io(why.to_string());
        book.settle(home, &was).map_err(failed)?;
    }
    Ok(told)
}

/// A piece that keeps another from opening its file goes once that one is gone, so those are gone over again.
fn gone_over<'a>(
    mut all: Vec<Letting<'a>>,
    mut take: impl FnMut(&Letting<'a>) -> Option<Stood>,
) -> Vec<Stood> {
    let mut told = Vec::new();
    loop {
        let many = all.len();
        let mut waits = Vec::new();
        all.retain(|one| match take(one) {
            Some(stood) if stood.act == Act::Wait(Why::Runs) => {
                waits.push(stood);
                true
            }
            stood => {
                told.extend(stood);
                false
            }
        });
        if all.len() == many || all.is_empty() {
            told.extend(waits);
            return told;
        }
    }
}

/// One file to let go of, as its folder was before the first of them went.
struct Letting<'a> {
    row: &'a Row,
    root: Option<&'a Path>,
    /// How many files the folder had, once none is left.
    gone: usize,
    there: bool,
}

fn letting<'a>(
    book: &'a Book,
    what: &Pause,
    roots: &'a BTreeMap<String, PathBuf>,
) -> Vec<Letting<'a>> {
    let gone: BTreeMap<&Path, usize> = roots
        .values()
        .map(|root| (root.as_path(), emptied(book, root)))
        .collect();
    book.rows()
        .filter(|row| !row.came && what.holds(&row.from, &row.doc))
        .map(|row| {
            let root = roots.get(&row.from).map(PathBuf::as_path);
            Letting {
                row,
                root: root.filter(|root| root.is_dir() && row.at.starts_with(root)),
                gone: root.map_or(0, |root| gone[root]),
                there: row.at.exists(),
            }
        })
        .collect()
}

impl Letting<'_> {
    /// The folder it is in, once it is there to be looked at. `went` are the files taken away so far: the book may know
    /// one by two names, or by several pieces.
    fn root(&self, went: &BTreeSet<String>) -> Result<&Path, Why> {
        let at = &self.row.at;
        match (self.root, self.gone) {
            // The only file it had: thrown away, or on a disk that is not here.
            (Some(_), 1) => Err(Why::Gone),
            // It was there a moment ago: forgotten now, nobody would keep it once its disk is back.
            (Some(_), 0) if self.there && !went.contains(&one_name(at)) && !at.exists() => {
                Err(Why::NoPlace)
            }
            (Some(root), 0) => Ok(root),
            _ => Err(Why::NoPlace),
        }
    }

    fn taken(
        &self,
        home: &Path,
        book: &mut Book,
        went: &mut BTreeSet<String>,
        lets: LetsGo<'_>,
    ) -> Option<Stood> {
        let at = &self.row.at;
        let name = one_name(at);
        let root = self.root(went);
        let took = root.and_then(|root| take(home, book, root, self.row, &[], lets));
        let act = match took {
            Ok(true) => Act::Leave,
            Ok(false) => return None,
            Err(why) => Act::Wait(why),
        };
        if act == Act::Leave && !at.exists() {
            went.insert(name);
        }
        Some(left(self.row, act))
    }
}

fn left(row: &Row, act: Act) -> Stood {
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
fn as_left(book: &Book, at: &Path) -> Result<Option<String>, Why> {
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

fn let_as_left(book: &Book, row: &Row, lets: LetsGo<'_>) -> Result<Option<String>, Why> {
    let print = as_left(book, &row.at)?;
    print.map(|print| lets(row).map(|()| print)).transpose()
}

fn take(
    home: &Path,
    book: &mut Book,
    root: &Path,
    row: &Row,
    now: &[&Path],
    lets: LetsGo<'_>,
) -> Result<bool, Why> {
    match row.part {
        Some(_) => parted::take_away(home, book, root, row, lets),
        None => take_away(home, book, root, row, now, lets),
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
    lets: LetsGo<'_>,
) -> Result<bool, Why> {
    let at = row.at.as_path();
    let print = let_as_left(book, row, lets)?;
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
fn emptied(book: &Book, root: &Path) -> usize {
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
        shaped: one.shaped.is_some(),
        part: None,
    }
}

fn noted<D: Desk>(
    round: &Round<'_, D>,
    book: &mut Book,
    one: &Thing,
    file: &[u8],
    finish: Finish,
) -> Result<(), Why> {
    round.keeps(book, one, one.words, printed(file), finish)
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
            return Ok((Act::Note, Does::Note { file: now, finish }));
        }
        // Words that are there already need nobody's yes to end their lines another way.
        let here = one.form.written(one.words, plain).map_err(|_| Why::Unfit)?;
        return writes(here, Some(printed(&now)), plain);
    }
    if theirs.len() as u64 > crate::docs::BODY_AT_MOST {
        return Err(Why::TooBig);
    }
    if covered(&now) {
        return Err(Why::Covered);
    }
    if crate::agent::secret_in(&now).is_some() {
        return Err(Why::Secret);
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
    let does = Does::Bring {
        words,
        now,
        file,
        finish,
    };
    Ok((act, does))
}

fn bring<D: Desk>(
    round: &mut Round<'_, D>,
    book: &mut Book,
    one: &Thing,
    words: &str,
    (now, file): (&[u8], &[u8]),
    finish: Finish,
) -> Result<(), Why> {
    let home = round.home;
    round.stands(one, &one.at)?;
    round.desk.bring(one.doc, one.words, words)?;
    let there = printed(now);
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
