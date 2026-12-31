//! What the files and the documents of a mirror turn into, asked of its plugin before a round so that the round only
//! looks it up: asking takes long, and nothing may be held meanwhile.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::json;
use tisty_core::api::documents::docs::BODY_AT_MOST;
use tisty_core::api::sharing::veiled::{Hides, Seal, holds_a_mark, missing, veiled};
use tisty_core::api::syncing::linked::printed;
use tisty_core::api::syncing::mirror::{self, Formed, Gives};
use tisty_core::api::syncing::shaping::{self, Cut, Look, One, Why};
use tisty_plugin::calls::mirror::{MirrorShape, ShapeInto, Shaped};
use tisty_plugin::calls::things::{Fields, Thing};
use tisty_plugin::record::Installed;

use super::super::filing;
use super::shape::Unshaped;

/// How much is turned in one go. What is left waits for the next, so thousands of files never stand in memory at once.
const MOST_HELD: usize = 32 * 1024 * 1024;
/// How long it goes on asking in one go, so a slow plugin never keeps the mirrors of the others waiting for long.
const LONGEST: Duration = Duration::from_secs(30);
/// How long one file may take, all its pieces together. Nothing else moves meanwhile.
const LONGEST_ONE: Duration = Duration::from_secs(60);
/// One that never answers in time is asked this many times, and not again until something changes.
const MOST_TRIES: u8 = 3;

/// A document and its file, whose form only the plugin knows, when one of the two moved.
pub struct Wanted<'a> {
    /// Who keeps it so, by the name its words are signed with.
    pub from: &'a str,
    /// Its plugin as it is now: another version may turn it into something else.
    pub record: &'a Installed,
    pub mirror: &'a str,
    pub place: &'a str,
    /// By its path in the place, with `/`.
    pub file: String,
    pub root: &'a Path,
    pub at: PathBuf,
    pub doc: &'a str,
    /// What the round knows its document by.
    pub id: &'a str,
    pub words: &'a str,
    /// The print of its file when the round read what the person says of its passwords.
    pub there: Option<String>,
    pub into: ShapeInto,
    pub cut: &'a Cut,
    /// One that hides nothing when the person said that its passwords come as they are.
    pub seal: Seal,
}

/// Why it has no shape now. Only that file waits.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Trouble {
    Read(Why),
    /// It holds a mark over a secret, which would take the place of the real one in the file.
    Covered,
    Shape(Unshaped),
}

impl From<Why> for Trouble {
    fn from(why: Why) -> Self {
        Self::Read(why)
    }
}

impl Trouble {
    /// Why its file waits, as a round says it.
    fn told(&self) -> mirror::Why {
        use mirror::Why as Waits;
        match self {
            Self::Covered => Waits::Covered,
            Self::Shape(Unshaped::TooLong) => Waits::TooBig,
            Self::Shape(Unshaped::Withdrawn) => Waits::Moving,
            Self::Shape(_) => Waits::Unshaped,
            Self::Read(why) => match why {
                Why::NoPlace => Waits::NoPlace,
                Why::Linked => Waits::Linked,
                Why::Away => Waits::Away,
                Why::Gone | Why::Changed => Waits::Moving,
                Why::TooLong | Why::TooBig => Waits::TooBig,
                Why::NotText | Why::Bad => Waits::Unshaped,
                Why::Fault(_) => Waits::Failed,
            },
        }
    }

    /// Whether it is asked again only some times.
    fn counts(&self) -> bool {
        matches!(self, Self::Shape(Unshaped::Late | Unshaped::Failed))
    }

    /// Whether it may go well with nothing changed: what stood in the way was not what they say.
    fn passes(&self, tries: u8) -> bool {
        match self {
            Self::Shape(Unshaped::Late | Unshaped::Failed) => tries < MOST_TRIES,
            Self::Shape(why) => matches!(why, Unshaped::Shut | Unshaped::Withdrawn),
            Self::Covered => false,
            Self::Read(why) => matches!(
                why,
                Why::NoPlace | Why::Away | Why::Gone | Why::Changed | Why::Fault(_)
            ),
        }
    }
}

fn weighs(formed: &Formed) -> usize {
    match &formed.gives {
        Ok(Gives::Words(words)) => words.len(),
        Ok(Gives::File(bytes)) => bytes.len(),
        Err(_) => 0,
    }
}

#[derive(Debug, Default)]
pub struct Forms {
    known: BTreeMap<(String, PathBuf), Known>,
}

#[derive(Debug)]
struct Known {
    /// The plugin and the way, for which it was turned.
    by: String,
    tries: u8,
    trouble: Option<Trouble>,
    formed: Formed,
}

impl Known {
    /// Whether asking again with nothing changed would come to the same.
    fn settled(&self) -> bool {
        let passes = |why: &Trouble| why.passes(self.tries);
        !self.trouble.as_ref().is_some_and(passes)
    }
}

/// What came of asking.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Turned {
    /// Another round has something to take from it, or to ask for.
    pub again: bool,
    /// Some were left for another time.
    pub more: bool,
}

pub type Ask<'a> = &'a dyn Fn(&Wanted<'_>, &MirrorShape) -> Result<Shaped, Unshaped>;

impl Forms {
    /// What is known already of these, with nobody asked. What may still go well is left out: its file waits.
    pub fn of(&self, wanted: &[Wanted<'_>]) -> BTreeMap<(&str, &Path), &Formed> {
        let known = wanted.iter().filter_map(|one| {
            let ((from, at), known) = self.known.get_key_value(&named(one))?;
            (known.settled() && known.by == by(one))
                .then_some(((from.as_str(), at.as_path()), &known.formed))
        });
        known.collect()
    }

    /// Turns what is wanted and forgets the rest. Whatever was turned already is asked of nobody again while neither
    /// side nor the plugin changed.
    pub fn turn(&mut self, wanted: &[Wanted<'_>], ask: Ask<'_>) -> Turned {
        self.turn_until(wanted, Instant::now() + LONGEST, ask)
    }

    fn turn_until(&mut self, wanted: &[Wanted<'_>], ends: Instant, ask: Ask<'_>) -> Turned {
        let mut before = std::mem::take(&mut self.known);
        let mut shut = BTreeSet::new();
        let (mut held, mut tried, mut turned) = (0, false, Turned::default());
        // Those turned before may be waiting for the person, and never keep a new one from being asked.
        let (old, new): (Vec<_>, Vec<_>) =
            (wanted.iter()).partition(|one| before.contains_key(&named(one)));
        for one in new.into_iter().chain(old) {
            let was = before.remove(&named(one));
            let known = match held >= MOST_HELD || Instant::now() >= ends {
                true => {
                    turned.more = true;
                    was
                }
                false => {
                    let (known, asked) = known(one, was, &mut shut, ask);
                    turned.again |= asked && known.settled();
                    tried |= asked && known.trouble.as_ref().is_some_and(Trouble::counts);
                    Some(known)
                }
            };
            if let Some(known) = known {
                held += weighs(&known.formed);
                self.known.insert(named(one), known);
            }
        }
        // One that is only late is let be until the next round, but not for those behind it.
        turned.again |= turned.more && tried;
        turned
    }
}

fn named(one: &Wanted<'_>) -> (String, PathBuf) {
    (one.from.to_owned(), one.at.clone())
}

fn by(one: &Wanted<'_>) -> String {
    let (record, into, cut, hides) = (one.record, one.into, one.cut, one.seal.hides());
    format!("{} {} {into:?} {cut:?} {hides}", record.id, record.print)
}

/// And whether anything new came of it.
fn known<'w>(
    one: &Wanted<'w>,
    was: Option<Known>,
    shut: &mut BTreeSet<&'w str>,
    ask: Ask<'_>,
) -> (Known, bool) {
    let by = by(one);
    let here = printed(one.words.as_bytes());
    let (there, unread) = match there(one) {
        Ok(there) => (there, None),
        Err(why) => (None, Some(why)),
    };
    let same = |was: &Known| was.by == by && was.formed.here == here && was.formed.there == there;
    let was = was.filter(|was| unread.is_none() && same(was));
    let tries = was.as_ref().map_or(0, |was| was.tries);
    if let Some(was) = was.filter(Known::settled) {
        return (was, false);
    }
    let id = one.record.id.as_str();
    let gives = match unread {
        Some(why) => Err(why.into()),
        // Shut for one, it is for all of its own: none waits for it again.
        None if shut.contains(id) => Err(Trouble::Shape(Unshaped::Shut)),
        None => gives(one, &there, ask),
    };
    if gives == Err(Trouble::Shape(Unshaped::Shut)) {
        shut.insert(id);
    }
    let (gives, hid, trouble) = match gives {
        Ok((gives, hid)) => (Ok(gives), hid, None),
        Err(why) => (Err(why.told()), 0, Some(why)),
    };
    let bare = !one.seal.hides();
    let known = Known {
        by,
        tries: tries.saturating_add(1),
        trouble,
        formed: Formed {
            there,
            here,
            bare,
            hid,
            gives,
        },
    };
    (known, true)
}

fn there(one: &Wanted<'_>) -> Result<Option<String>, Why> {
    match shaping::print_of(one.root, &one.at) {
        Ok(print) => Ok(Some(print)),
        Err(Why::Gone) if one.into == ShapeInto::File => Ok(None),
        Err(why) => Err(why),
    }
}

/// And how many passwords of its file it does not say.
fn gives(
    one: &Wanted<'_>,
    there: &Option<String>,
    ask: Ask<'_>,
) -> Result<(Gives, usize), Trouble> {
    match one.into {
        // It may have others now, of which the person said nothing.
        ShapeInto::Markdown if !one.seal.hides() && *there != one.there => Err(Why::Changed.into()),
        ShapeInto::Markdown => {
            let (words, hid) = words_of(one, Instant::now() + LONGEST_ONE, ask)?;
            // Written while it was turned, it is not what its print says.
            match self::there(one)? == *there {
                true => Ok((Gives::Words(words), hid)),
                false => Err(Why::Changed.into()),
            }
        }
        ShapeInto::File => file_of(one, ask).map(|file| (Gives::File(file), 0)),
    }
}

fn words_of(one: &Wanted<'_>, ends: Instant, ask: Ask<'_>) -> Result<(String, usize), Trouble> {
    let of: Thing = serde_json::from_value(json!({ "place": one.place, "file": one.file }))
        .map_err(|_| Trouble::Read(Why::Bad))?;
    let hides = Hides::of(&one.file);
    let look = Look {
        root: one.root,
        at: &one.at,
        cut: one.cut,
        settled: true,
        hides,
        seal: one.seal.clone(),
    };
    let most = usize::try_from(BODY_AT_MOST).unwrap_or(usize::MAX);
    let mut skipped = false;
    let (mut hid, mut bare) = (0, Vec::new());
    let whole = shaping::turned(look, most, &mut |part| {
        if Instant::now() >= ends {
            return Err(Trouble::Shape(Unshaped::Late));
        }
        hid += part.veiled;
        if !one.seal.hides() {
            bare.push(part.text.clone());
        }
        match ask(one, &piece(one, of.clone(), part.text)) {
            Ok(shaped) => shaped.items.into_iter().map(as_one).collect(),
            // A piece may have nothing to bring while the others do.
            Err(Unshaped::Empty) => {
                skipped = true;
                Ok(Vec::new())
            }
            Err(why) => Err(Trouble::Shape(why)),
        }
    })?;
    let Some(One { text, fields, .. }) = whole else {
        return match skipped {
            true => Err(Trouble::Shape(Unshaped::Empty)),
            false => Ok((String::new(), hid)),
        };
    };
    let fields = serde_json::to_value(fields)
        .and_then(serde_json::from_value::<Fields>)
        .map_err(|_| Trouble::Read(Why::Bad))?;
    let words = filing::with_fields(&text, &fields).ok_or(Trouble::Read(Why::Bad))?;
    let lost = bare.iter().map(|part| missing(part, hides, &words));
    let hid = hid + lost.sum::<usize>();
    match words.len() > most {
        true => Err(Why::TooBig.into()),
        false => Ok((words, hid)),
    }
}

fn as_one(one: tisty_plugin::calls::mirror::ShapedOne) -> Result<One, Trouble> {
    let fields = serde_json::to_value(one.fields)
        .and_then(serde_json::from_value)
        .map_err(|_| Trouble::Read(Why::Bad))?;
    Ok(One {
        key: one.key,
        text: one.text,
        fields,
    })
}

fn file_of(one: &Wanted<'_>, ask: Ask<'_>) -> Result<Vec<u8>, Trouble> {
    let of: Thing =
        serde_json::from_value(json!({ "doc": one.doc })).map_err(|_| Trouble::Read(Why::Bad))?;
    // A secret of the document would reach the plugin covered, and the file with the mark in its place.
    if holds_a_mark(one.words) || !veiled(one.words, Hides::Known, &one.seal).found.is_empty() {
        return Err(Trouble::Covered);
    }
    let shaped = ask(one, &piece(one, of, one.words.to_owned())).map_err(Trouble::Shape)?;
    let text = shaped
        .items
        .into_iter()
        .map(|one| one.text)
        .collect::<String>();
    match holds_a_mark(&text) {
        true => Err(Trouble::Covered),
        false => Ok(text.into_bytes()),
    }
}

fn piece(one: &Wanted<'_>, of: Thing, text: String) -> MirrorShape {
    MirrorShape {
        mirror: one.mirror.to_owned(),
        of,
        text,
        into: one.into,
    }
}

#[cfg(test)]
#[path = "forming_test.rs"]
mod tests;
