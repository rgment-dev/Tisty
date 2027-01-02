//! One piece of a file whose rest is somebody else's. It only goes out, and nothing here writes, reads back nor takes
//! away the file whole: a way that means to has to come by `round`, which sends a piece here first.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;

use super::book::{Bare, Begun, Parted, one_name, text_of};
use super::form::blank;
use super::letting::LetsGo;
use super::round::{Meant, Round, Unnoted, away, covered, nobody_tells, said, went};
use super::{Act, Book, Case, Desk, Drift, Finish, Row, Thing, Why, decide};
use crate::linked::{self, Fault, escapes, on_disk, path_key, printed};
use crate::pieces::{self, Against, Found, Kind, Left, Piece, Refused, Says, Unfit, wordless};

struct Look<'a> {
    piece: &'a Piece,
    /// What the file says, without what the piece takes the place of.
    text: String,
    /// The same with it, where there is some, or why it cannot go.
    earlier: Result<Option<String>, Why>,
    /// The print of the whole file, which is what the write is held to.
    file: Option<String>,
    words: String,
    /// Whether a program would run something once the piece is there that it did not before.
    runs: Result<bool, Why>,
    /// What a yes to it names: its words, and each line that would run for them, whoever wrote it.
    yes: String,
}

/// What a piece needs, with nothing written yet.
struct Judged {
    act: Act,
    /// The file as it would read, and what to remember, where something is to be done.
    will: Option<(String, Row)>,
    /// Whose what Tisty left there is from now on, when another document still says it.
    heir: Option<String>,
    /// The print of what is there.
    there: Option<String>,
}

/// What the pieces foreseen so far would leave in each file: the next one of the same file finds it there.
#[derive(Default)]
pub(super) struct Ahead(BTreeMap<String, Vec<u8>>);

impl Ahead {
    pub(super) fn text(&self, file: &Path) -> Option<String> {
        let text = self.0.get(&path_key(file))?;
        String::from_utf8(text.clone()).ok()
    }

    fn read(&self, file: &Path, now: Option<Vec<u8>>) -> Option<Vec<u8>> {
        self.0.get(&path_key(file)).cloned().or(now)
    }
}

/// What `stood` would do, done only to `ahead` and to a book nobody keeps.
pub(super) fn meant(
    ahead: &mut Ahead,
    book: &mut Book,
    one: &Thing,
    piece: &Piece,
    now: Option<Vec<u8>>,
    emptied: usize,
) -> Meant {
    let look = match seen(book, one, piece, ahead.read(&one.at, now)) {
        Ok(look) => look,
        Err(why) => return Meant::waits(why),
    };
    let lost = away(book, one, emptied, &look.yes);
    let left = book.row(one.spot()).and_then(left_of);
    let found = piece.find(&one.at, &look.text, left, &look.words);
    let against = found.ok().and_then(|found| found.against);
    let judged = judged(book, one, &look, emptied);
    let stays = match &judged {
        Ok(judged) if judged.act == Act::Write => goes(one, &look).err(),
        _ => None,
    };
    let (act, there) = match (judged, stays) {
        (Ok(judged), Some(why)) => (Act::Wait(why), judged.there),
        (Ok(judged), None) => {
            if let Some(heir) = &judged.heir {
                book.handed(&one.spot().key(), heir);
            }
            if let Some((text, row)) = judged.will {
                if judged.act == Act::Write {
                    ahead.0.insert(path_key(&one.at), text.into_bytes());
                }
                book.lay(row);
            }
            (judged.act, judged.there)
        }
        (Err(why), _) => (Act::Wait(why), None),
    };
    Meant {
        here: Some(look.yes),
        there,
        lost,
        against,
        bare: false,
        ..Meant::only(act)
    }
}

pub(super) fn stood<D: Desk>(
    round: &mut Round<'_, D>,
    book: &mut Book,
    one: &Thing,
    piece: &Piece,
    now: Option<Vec<u8>>,
    emptied: usize,
) -> Act {
    let done = seen(book, one, piece, now).and_then(|look| {
        let judged = judged(book, one, &look, emptied)?;
        match (judged.act, judged.will) {
            (Act::Rest, _) => book.kept_by(one.spot(), one.from),
            (Act::Note, Some((_, row))) => book.lay(row),
            (Act::Write, Some((text, row))) => {
                write(round, book, one, &look, &text, row, judged.heir)?;
            }
            (act, _) => return Ok(act),
        }
        went(book, one, judged.act);
        Ok(judged.act)
    });
    done.unwrap_or_else(Act::Wait)
}

fn seen<'a>(
    book: &Book,
    one: &Thing,
    piece: &'a Piece,
    now: Option<Vec<u8>>,
) -> Result<Look<'a>, Why> {
    let file = now.as_deref().map(printed);
    let text = String::from_utf8(now.unwrap_or_default()).map_err(|_| Why::Unfit)?;
    let words = one.form.written(one.words, Finish::default());
    let words = words.map(String::from_utf8).map_err(|_| Why::Unfit)?;
    let words = words.map_err(|_| Why::Unfit)?;
    if blank(&words) {
        return Err(Why::Blank);
    }
    let (text, earlier) = match one.without_earlier(&text) {
        Ok(Some(without)) => (without, Ok(Some(text))),
        Ok(None) => (text, Ok(None)),
        Err(why) => (text, Err(why)),
    };
    // The blanks that open the first line may be what makes it code.
    let words = words.trim_end().trim_start_matches(['\r', '\n']);
    let mut look = Look {
        piece,
        text,
        earlier,
        file,
        words: words.to_owned(),
        runs: Ok(false),
        yes: printed(words.as_bytes()),
    };
    let left = book.row(one.spot()).and_then(left_of);
    look.runs = has_run(one, &look, left);
    if look.runs == Ok(true) {
        let will = once_said(one, &look, left).unwrap_or_default();
        let lines = said_at(&will, pieces::new_in(&one.at, &look.text, &will));
        look.yes = printed(format!("runs\n{lines}\n\n{words}").as_bytes());
    }
    Ok(look)
}

fn judged(book: &Book, one: &Thing, look: &Look<'_>, emptied: usize) -> Result<Judged, Why> {
    if book.halfway(&one.at) {
        return Err(Why::Moving);
    }
    let here = printed(look.words.as_bytes());
    if away(book, one, emptied, &look.yes) {
        return Err(Why::NoPlace);
    }
    let row = book.row(one.spot());
    let left = row.and_then(left_of);
    let found = (look.piece)
        .find(&one.at, &look.text, left, &look.words)
        .map_err(why)?;
    if let Some(Against::Repeated | Against::Covered) = found.against {
        return Err(Why::Repeated);
    }
    let there = found.said.as_deref().map(|one| printed(one.as_bytes()));
    let known = row.filter(|row| row.doc == one.doc);
    let drift = match found.says {
        Says::AsWords => {
            let (_, now) = put(one, look, left)?;
            match known.is_some_and(|row| row.said == here && left_of(row) == Some(&now)) {
                true => Drift::Same,
                false => Drift::Agreed,
            }
        }
        _ => drifted(&found, row, known, &here),
    };
    let runs = look.runs?;
    let case = Case {
        ways: one.ways,
        asks: one.asks,
        runs,
        others: one.others,
        elsewhere: one.elsewhere,
        first: one.first,
        blank: false,
        seen: there.as_deref(),
        answer: book.answered(one.spot()),
    };
    let act = decide(&drift, &look.yes, &case);
    let act = match (act, &look.earlier) {
        // The person said yes to it already, and what it takes the place of calls the same script.
        (Act::Rest | Act::Note, Ok(Some(_))) if one.ways.out && one.free() => Act::Write,
        (Act::Rest | Act::Note, Err(_)) if !(one.ways.out && one.free()) => act,
        (_, Err(why)) => return Err(*why),
        (_, Ok(_)) => act,
    };
    let heir = row.filter(|_| act == Act::Write && found.says == Says::AsLeft);
    let heir = heir.and_then(|row| heir_of(book, row));
    let left = match (act, &found.said, left) {
        (Act::Note, _, left) => left.cloned(),
        (Act::Write, ..) if heir.is_some() => None,
        // The person saw what somebody made of it, and said to write over it.
        (Act::Write, Some(now), Some(left)) => Some(Left {
            said: now.clone(),
            made: left.made.clone(),
        }),
        (Act::Write, ..) => None,
        (Act::Rest | Act::Wait(_), ..) => {
            return Ok(Judged {
                act,
                will: None,
                heir: None,
                there,
            });
        }
        (Act::Bring | Act::Weave | Act::Leave, ..) => return Err(Why::Failed),
    };
    let (text, left) = put(one, look, left.as_ref())?;
    // Also over what somebody made of it: a yes to those words opens no connection.
    new_runs(&one.at, &look.text, &text)?;
    Ok(Judged {
        act,
        will: Some((text, kept(one, look, left))),
        heir,
        there,
    })
}

/// A file as it is and as it would be with the piece in it.
pub(super) struct Whole {
    pub was: Option<String>,
    pub will: String,
    /// The lines a program would run that it does not run now.
    pub runs: Vec<Range<usize>>,
    /// The prints `foresee` gives of the piece.
    pub here: String,
    pub there: Option<String>,
}

/// For the person to see it before they say yes to it, with nothing written.
pub(super) fn whole(
    book: &Book,
    one: &Thing,
    piece: &Piece,
    now: Option<Vec<u8>>,
) -> Option<Whole> {
    let look = seen(book, one, piece, now).ok()?;
    let left = book.row(one.spot()).and_then(left_of);
    let found = (look.piece)
        .find(&one.at, &look.text, left, &look.words)
        .ok()?;
    let will = once_said(one, &look, left)?;
    let runs = match look.runs {
        Ok(true) => pieces::new_in(&one.at, &look.text, &will),
        _ => Vec::new(),
    };
    let was = look.earlier.ok().flatten().unwrap_or(look.text);
    Some(Whole {
        was: look.file.is_some().then_some(was),
        will,
        runs,
        here: look.yes,
        there: found.said.map(|one| printed(one.as_bytes())),
    })
}

fn has_run(one: &Thing, look: &Look<'_>, left: Option<&Left>) -> Result<bool, Why> {
    match once_said(one, look, left) {
        Some(text) => new_runs(&one.at, &look.text, &text),
        // Whatever stops it from being put is told by who judges it.
        None => Ok(false),
    }
}

fn once_said(one: &Thing, look: &Look<'_>, left: Option<&Left>) -> Option<String> {
    // As a yes over what somebody made of it, or took away, would put it.
    let over = || {
        let found = (look.piece).find(&one.at, &look.text, left, &look.words);
        let left = found.ok()?.said.zip(left).map(|(said, left)| Left {
            said,
            made: left.made.clone(),
        });
        put(one, look, left.as_ref()).ok()
    };
    let put = put(one, look, left).ok().or_else(over);
    put.map(|(text, _)| text)
}

fn said_at(text: &str, lines: Vec<Range<usize>>) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let all: Vec<&str> = text.split('\n').collect();
    let said: Vec<&str> = (lines.into_iter().flatten())
        .map(|nth| all[nth])
        .filter(|line| !line.trim().is_empty())
        .collect();
    said.join("\n")
}

fn new_runs(file: &Path, was: &str, now: &str) -> Result<bool, Why> {
    match pieces::adds(file, was, now) {
        Some(pieces::Does::Connects) => Err(Why::Connects),
        adds => Ok(adds.is_some()),
    }
}

fn left_of(row: &Row) -> Option<&Left> {
    row.part.as_ref().map(|part| &part.left)
}

fn drifted(found: &Found, row: Option<&Row>, known: Option<&Row>, here: &str) -> Drift {
    let now = || found.said.clone().unwrap_or_default().into_bytes();
    let ours = row
        .and_then(left_of)
        .is_some_and(|left| left.made.is_some());
    match (found.says, known) {
        (Says::Nothing, Some(_)) => Drift::Gone,
        (Says::Nothing, None) => Drift::New,
        // It was there before Tisty, which took note of it and no more.
        (Says::AsLeft, _) if !ours => Drift::Stranger { now: now() },
        // What was agreed is forgotten, as when a backup came back, so nobody knows which of the two is newer.
        (Says::AsLeft, Some(row)) if row.said.is_empty() => Drift::Both { now: now() },
        (Says::AsLeft, _) => Drift::Doc,
        (_, Some(row)) if row.said == here => Drift::File { now: now() },
        (_, Some(_)) => Drift::Both { now: now() },
        (_, None) => Drift::Stranger { now: now() },
    }
}

fn put(one: &Thing, look: &Look<'_>, left: Option<&Left>) -> Result<(String, Left), Why> {
    (look.piece)
        .put(&one.at, &look.text, left, &look.words)
        .map_err(|refused| match refused {
            Refused::Unfit(unfit) => why(unfit),
            Refused::Against(Against::Repeated | Against::Covered) => Why::Repeated,
            Refused::Against(Against::Foreign | Against::Covers)
            | Refused::NotOurs
            | Refused::Edited => Why::Stranger,
            Refused::Gone => Why::Gone,
        })
}

fn why(unfit: Unfit) -> Why {
    match unfit {
        Unfit::Connects => Why::Connects,
        _ => Why::Unfit,
    }
}

fn kept(one: &Thing, look: &Look<'_>, left: Left) -> Row {
    let file = printed(left.said.as_bytes());
    Row {
        at: one.at.clone(),
        doc: one.doc.to_string(),
        from: one.from.to_string(),
        said: printed(look.words.as_bytes()),
        file,
        before: Vec::new(),
        words: String::new(),
        finish: Finish::default(),
        came: false,
        hid: 0,
        dropped: false,
        apart: false,
        shaped: false,
        part: Some(Parted {
            piece: look.piece.clone(),
            left,
        }),
    }
}

/// Only the piece is looked at: a mark or a password the person has elsewhere in the file is theirs.
fn goes(one: &Thing, look: &Look<'_>) -> Result<(), Why> {
    match covered(look.words.as_bytes()) {
        true => Err(Why::Covered),
        false => one.lets_out(look.words.as_bytes()),
    }
}

fn write<D: Desk>(
    round: &mut Round<'_, D>,
    book: &mut Book,
    one: &Thing,
    look: &Look<'_>,
    text: &str,
    row: Row,
    heir: Option<String>,
) -> Result<(), Why> {
    goes(one, look)?;
    round.stands(one, &one.at)?;
    if let Some(heir) = heir {
        book.handed(&one.spot().key(), &heir);
        book.said(round.home, &path_key(&one.at));
    }
    let file = printed(text.as_bytes());
    let bare = Bare {
        was: match book.bare(&one.at) {
            Some(bare) => bare.was.clone(),
            None => look.file.clone(),
        },
        now: match book.bare(&one.at) {
            Some(bare) if Some(&bare.now) != look.file.as_ref() => String::new(),
            // What it was before called the script too, so the file never goes back to that.
            _ if matches!(look.earlier, Ok(Some(_))) => String::new(),
            _ => file.clone(),
        },
    };
    let begun = Begun {
        at: one.at.clone(),
        key: one.spot().key(),
        also: Vec::new(),
        row: Some(row),
        file: Some(file),
        bare: Some(bare),
    };
    book.begin(round.home, begun, &look.text)
        .map_err(|_| Why::Failed)?;
    round.lands(one, text.as_bytes(), &look.file, &look.yes)?;
    book.ended(round.home, &one.at);
    Ok(())
}

/// Another document that found it there and says the same, so it is that one's from now on.
fn heir_of(book: &Book, row: &Row) -> Option<String> {
    let mine = row.part.as_ref()?;
    let same = |other: &&Row| {
        other.part.as_ref().is_some_and(|there| {
            there.left.made.is_none()
                && there.left.said == mine.left.said
                && (there.piece.kind, there.piece.name()) == (mine.piece.kind, mine.piece.name())
        })
    };
    let heir = book.beside(row).find(same);
    heir.map(|heir| heir.spot().key())
}

enum Taking {
    /// There is none of Tisty's to take.
    Nothing,
    /// Another document still says it, so it stays for that one.
    Handed(String),
    Out {
        was: String,
        now: String,
    },
}

fn reached(book: &Book, root: &Path, file: &Path) -> Result<(), Why> {
    if crate::holes::a_hole(file) {
        return Err(Why::Away);
    }
    if escapes(root, file) {
        return Err(Why::Linked);
    }
    if book.halfway(file) {
        return Err(Why::Moving);
    }
    Ok(())
}

/// What taking the piece out of its file would leave. One that was there before Tisty stays.
fn taking(book: &Book, root: &Path, row: &Row, ahead: &Ahead) -> Result<Taking, Why> {
    let file = row.at.as_path();
    reached(book, root, file)?;
    let was = ahead.read(file, on_disk(file).map_err(|why| said(&why))?);
    let (Some(part), Some(was)) = (&row.part, was) else {
        return Ok(Taking::Nothing);
    };
    if part.left.made.is_none() {
        return Ok(Taking::Nothing);
    }
    let was = String::from_utf8(was).map_err(|_| Why::Behind)?;
    let now = match part.piece.take(file, &was, &part.left) {
        Ok(now) => now,
        // One of a list is known by what it says, so a changed one looks gone too.
        Err(Refused::Gone) if part.piece.kind != Kind::Item => return Ok(Taking::Nothing),
        Err(_) => return Err(Why::Behind),
    };
    if let Some(heir) = heir_of(book, row) {
        return Ok(Taking::Handed(heir));
    }
    // Without the line over it, what was only words may be a header.
    match new_runs(file, &was, &now)? {
        true => Err(Why::Runs),
        false => Ok(Taking::Out { was, now }),
    }
}

/// Takes the piece out only in `ahead` and in a book that is not kept yet. The print of what its file read before it,
/// or nothing where there was none to take.
pub(super) fn leaves(
    ahead: &mut Ahead,
    book: &mut Book,
    root: &Path,
    row: &Row,
    lets: LetsGo<'_>,
) -> Result<Option<String>, Why> {
    let key = row.spot().key();
    let Some(row) = book.row(row.spot()).cloned() else {
        return reached(book, root, &row.at).map(|()| None);
    };
    match taking(book, root, &row, ahead)? {
        Taking::Nothing => book.gone(&key),
        Taking::Handed(heir) => book.handed(&key, &heir),
        Taking::Out { was, now } => {
            lets(&row)?;
            ahead.0.insert(path_key(&row.at), now.into_bytes());
            book.gone(&key);
            return Ok(Some(printed(was.as_bytes())));
        }
    }
    Ok(None)
}

/// Whether Tisty put it there.
pub(super) fn ours(row: &Row) -> bool {
    left_of(row).is_some_and(|left| left.made.is_some())
}

/// How a file ends without the pieces of `keys`, which leave `now` in it, and what to note before that. `last` when no
/// other is left there that Tisty put.
pub(super) fn ending(
    home: &Path,
    book: &Book,
    (file, print): (&Path, &str),
    (key, also): (String, Vec<String>),
    now: String,
    last: bool,
) -> (Option<String>, Begun) {
    let bare = book.bare(file).cloned();
    let untouched = bare.as_ref().is_some_and(|bare| bare.now == print);
    let will = match &bare {
        Some(Bare { was: None, .. }) if last && (untouched || wordless(file, &now)) => None,
        // Nobody else wrote it since the first piece, so it goes back to what it was.
        Some(Bare { was: Some(was), .. }) if last && untouched => {
            Some(text_of(home, was).unwrap_or(now))
        }
        _ => Some(now),
    };
    let after = will.as_ref().map(|now| printed(now.as_bytes()));
    let begun = Begun {
        at: file.to_path_buf(),
        key,
        also,
        row: None,
        file: after.clone(),
        bare: bare.filter(|_| !last).map(|bare| Bare {
            now: after.filter(|_| untouched).unwrap_or_default(),
            ..bare
        }),
    };
    (will, begun)
}

/// Takes the piece out of its file, which keeps all the rest, and forgets it. Whether there was one to take.
pub(super) fn take_away(home: &Path, book: &mut Book, root: &Path, row: &Row) -> Result<bool, Why> {
    let (file, key) = (row.at.as_path(), row.spot().key());
    // Another piece of the file may have left it something to undo since.
    let Some(row) = book.row(row.spot()).cloned() else {
        reached(book, root, file)?;
        return Ok(false);
    };
    let (text, now) = match taking(book, root, &row, &Ahead::default())? {
        Taking::Nothing => {
            book.gone(&key);
            return Ok(false);
        }
        Taking::Handed(heir) => {
            book.handed(&key, &heir);
            return Ok(false);
        }
        Taking::Out { was, now } => (was, now),
    };
    let print = printed(text.as_bytes());
    let last = !book.beside(&row).any(ours);
    let (will, begun) = ending(home, book, (file, &print), (key, Vec::new()), now, last);
    book.begin(home, begun, &text).map_err(|_| Why::Failed)?;
    let seen = Some(print);
    let took = match &will {
        None => linked::remove(home, &mut Unnoted, root, file, Some(&seen))
            .map(|_| nobody_tells(home, file)),
        Some(now) => {
            let docs = linked::said_from(home, file).flatten();
            linked::write_from(home, file, now.as_bytes(), Some(&seen), &docs)
        }
    };
    took.map_err(|why| match why {
        Fault::Changed => Why::Behind,
        why => said(&why),
    })?;
    book.ended(home, file);
    Ok(true)
}

/// The things that wait because their file is wanted whole by some and in pieces by others. Whoever has it already
/// keeps it, and one that waits for the person, or is paused, takes it from nobody.
pub(super) fn crowded(book: &Book, things: &[Thing]) -> BTreeSet<usize> {
    let mut files: BTreeMap<String, Vec<(usize, &Thing)>> = BTreeMap::new();
    for (nth, one) in things.iter().enumerate() {
        files.entry(one_name(&one.at)).or_default().push((nth, one));
    }
    let holds = |one: &Thing| book.row(one.spot()).is_some_and(|row| row.doc == one.doc);
    let mut waits = BTreeSet::new();
    for all in files.into_values() {
        let (parts, wholes): (Vec<_>, Vec<_>) =
            all.into_iter().partition(|(_, one)| one.part.is_some());
        let whole = wholes.iter().any(|(_, one)| holds(one));
        let part = !whole && parts.iter().any(|(_, one)| holds(one));
        let wants = |side: &[(usize, &Thing)]| side.iter().any(|(_, one)| one.free());
        if part || !whole && wants(&parts) {
            waits.extend(wholes.iter().map(|(nth, _)| *nth));
        }
        if whole || !part && wants(&wholes) {
            waits.extend(parts.iter().map(|(nth, _)| *nth));
        }
    }
    waits
}

/// Whether some thing still has that piece, by whatever way it spells the file, or has the whole of it.
pub(super) fn in_use(things: &[Thing], row: &Row) -> bool {
    let (spot, file) = (row.spot().name(), path_key(&row.at));
    things.iter().any(|one| match one.part {
        Some(_) => one.spot().name() == spot,
        None => path_key(&one.at) == file,
    })
}

#[cfg(test)]
#[path = "parted_test.rs"]
pub(super) mod tests;
