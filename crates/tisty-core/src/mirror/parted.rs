//! One piece of a file whose rest is somebody else's. It only goes out, and nothing here writes, reads back nor takes
//! away the file whole: a way that means to has to come by `round`, which sends a piece here first.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::book::{Bare, Begun, Parted, one_name, text_of};
use super::form::blank;
use super::round::{Round, Unnoted, away, covered, said, went};
use super::{Act, Book, Case, Desk, Drift, Finish, Row, Thing, Why, decide};
use crate::linked::{self, Fault, escapes, on_disk, path_key, printed, write_over};
use crate::pieces::{Against, Found, Kind, Left, Piece, Refused, Says, Unfit, wordless};

struct Look<'a> {
    piece: &'a Piece,
    text: String,
    /// The print of the whole file, which is what the write is held to.
    file: Option<String>,
    words: String,
}

/// What a piece needs, with nothing written yet.
struct Judged {
    act: Act,
    /// The file as it would read, and what to remember, where something is to be done.
    will: Option<(String, Row)>,
    /// Whose what Tisty left there is from now on, when another document still says it.
    heir: Option<String>,
}

pub(super) fn stood<D: Desk>(
    round: &mut Round<'_, D>,
    book: &mut Book,
    one: &Thing,
    piece: &Piece,
    now: Option<Vec<u8>>,
    emptied: usize,
) -> Act {
    let done = seen(one, piece, now).and_then(|look| {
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

fn seen<'a>(one: &Thing, piece: &'a Piece, now: Option<Vec<u8>>) -> Result<Look<'a>, Why> {
    let file = now.as_deref().map(printed);
    let text = String::from_utf8(now.unwrap_or_default()).map_err(|_| Why::Unfit)?;
    let words = one.form.written(one.words, Finish::default());
    let words = words.map(String::from_utf8).map_err(|_| Why::Unfit)?;
    let words = words.map_err(|_| Why::Unfit)?;
    if blank(&words) {
        return Err(Why::Blank);
    }
    Ok(Look {
        piece,
        text,
        file,
        // The blanks that open the first line may be what makes it code.
        words: words.trim_end().trim_start_matches(['\r', '\n']).to_owned(),
    })
}

fn judged(book: &Book, one: &Thing, look: &Look<'_>, emptied: usize) -> Result<Judged, Why> {
    if book.halfway(&one.at) {
        return Err(Why::Moving);
    }
    let here = printed(look.words.as_bytes());
    if away(book, one, emptied, &here) {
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
    let case = Case {
        ways: one.ways,
        asks: one.asks,
        others: one.others,
        elsewhere: one.elsewhere,
        first: one.first,
        blank: false,
        seen: there.as_deref(),
        answer: book.answered(one.spot()),
    };
    let act = decide(&drift, &here, &case);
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
            });
        }
        (Act::Bring | Act::Weave | Act::Leave, ..) => return Err(Why::Failed),
    };
    let (text, left) = put(one, look, left.as_ref())?;
    Ok(Judged {
        act,
        will: Some((text, kept(one, look, left))),
        heir,
    })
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
        part: Some(Parted {
            piece: look.piece.clone(),
            left,
        }),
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
    // Only the piece: a mark the person has elsewhere in the file is theirs.
    if covered(look.words.as_bytes()) {
        return Err(Why::Covered);
    }
    round.stands(one)?;
    if let Some(heir) = heir {
        book.handed(&one.spot().key(), &heir);
        book.said(round.home, &path_key(&one.at));
    }
    let here = row.said.clone();
    let file = printed(text.as_bytes());
    let bare = Bare {
        was: match book.bare(&one.at) {
            Some(bare) => bare.was.clone(),
            None => look.file.clone(),
        },
        now: match book.bare(&one.at) {
            Some(bare) if Some(&bare.now) != look.file.as_ref() => String::new(),
            _ => file.clone(),
        },
    };
    let begun = Begun {
        at: one.at.clone(),
        key: one.spot().key(),
        row: Some(row),
        file: Some(file),
        bare: Some(bare),
    };
    book.begin(round.home, begun, &look.text)
        .map_err(|_| Why::Failed)?;
    round.lands(one, text.as_bytes(), &look.file, &here)?;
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

/// Takes the piece out of its file, which keeps all the rest, and forgets it. Whether there was one to take. One that
/// was there before Tisty stays.
pub(super) fn take_away(home: &Path, book: &mut Book, root: &Path, row: &Row) -> Result<bool, Why> {
    let (file, key) = (row.at.as_path(), row.spot().key());
    if crate::holes::a_hole(file) {
        return Err(Why::Away);
    }
    if escapes(root, file) {
        return Err(Why::Linked);
    }
    if book.halfway(file) {
        return Err(Why::Moving);
    }
    // Another piece of the file may have left it something to undo since.
    let Some(row) = book.row(row.spot()).cloned() else {
        return Ok(false);
    };
    let was = on_disk(file).map_err(|why| said(&why))?;
    let (Some(part), Some(was)) = (&row.part, was) else {
        book.gone(&key);
        return Ok(false);
    };
    if part.left.made.is_none() {
        book.gone(&key);
        return Ok(false);
    }
    let print = printed(&was);
    let text = String::from_utf8(was).map_err(|_| Why::Behind)?;
    let now = match part.piece.take(file, &text, &part.left) {
        Ok(now) => now,
        // One of a list is known by what it says, so a changed one looks gone too.
        Err(Refused::Gone) if part.piece.kind != Kind::Item => {
            book.gone(&key);
            return Ok(false);
        }
        Err(_) => return Err(Why::Behind),
    };
    if let Some(heir) = heir_of(book, &row) {
        book.handed(&key, &heir);
        return Ok(false);
    }
    let ours = |row: &Row| left_of(row).is_some_and(|left| left.made.is_some());
    let last = !book.beside(&row).any(ours);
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
        row: None,
        file: after.clone(),
        bare: bare.filter(|_| !last).map(|bare| Bare {
            now: after.filter(|_| untouched).unwrap_or_default(),
            ..bare
        }),
    };
    book.begin(home, begun, &text).map_err(|_| Why::Failed)?;
    let seen = Some(print);
    let took = match &will {
        None => linked::remove(home, &mut Unnoted, root, file, Some(&seen)).map(|_| ()),
        Some(now) => write_over(home, file, now.as_bytes(), Some(&seen)),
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
mod tests;
