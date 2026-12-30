//! What the files and the documents of a mirror turn into, asked of its plugin before a round so that the round only
//! looks it up: asking takes long, and nothing may be held meanwhile.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::json;
use tisty_core::api::documents::docs::BODY_AT_MOST;
use tisty_core::api::sharing::veiled::{Hides, Seal, holds_a_mark, veiled};
use tisty_core::api::syncing::linked::printed;
use tisty_core::api::syncing::shaping::{self, Cut, Look, One, Why};
use tisty_plugin::calls::mirror::{MirrorShape, ShapeInto, Shaped};
use tisty_plugin::calls::things::{Fields, Thing};

use super::super::filing;
use super::shape::Unshaped;

/// How much is turned in one go. What is left waits for the next, so thousands of files never stand in memory at once.
const MOST_HELD: usize = 32 * 1024 * 1024;
/// How long it goes on asking in one go, so a slow plugin never keeps the mirrors of the others waiting for long.
const LONGEST: Duration = Duration::from_secs(30);
/// One that never answers in time is asked this many times, and not again until something changes.
const MOST_TRIES: u8 = 3;

/// A document and its file, whose form only the plugin knows, when one of the two moved.
pub struct Wanted<'a> {
    /// Who keeps it so, by the name its words are signed with.
    pub from: &'a str,
    /// Its plugin, by who it is and what it is now: another version may turn it into something else.
    pub plugin: &'a str,
    pub print: &'a str,
    pub mirror: &'a str,
    pub place: &'a str,
    /// By its path in the place, with `/`.
    pub file: &'a str,
    pub root: &'a Path,
    pub at: PathBuf,
    pub doc: &'a str,
    pub words: &'a str,
    pub into: ShapeInto,
    pub cut: &'a Cut,
    pub seal: Seal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gives {
    /// What the document is to say.
    Words(String),
    /// What the file is to say.
    File(Vec<u8>),
}

/// Why it has no shape now. Only that file waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unformed {
    Read(Why),
    /// It holds a mark over a secret, which would take the place of the real one in the file.
    Covered,
    Shape(Unshaped),
}

impl From<Why> for Unformed {
    fn from(why: Why) -> Self {
        Self::Read(why)
    }
}

impl Unformed {
    /// Whether it may go well with nothing changed: what stood in the way was not what they say.
    fn passes(&self, tries: u8) -> bool {
        match self {
            Self::Shape(Unshaped::Late | Unshaped::Failed) => tries < MOST_TRIES,
            Self::Shape(why) => *why == Unshaped::Shut,
            Self::Covered => false,
            Self::Read(why) => matches!(
                why,
                Why::NoPlace | Why::Away | Why::Gone | Why::Changed | Why::Fault(_)
            ),
        }
    }
}

/// It holds only while both read as they did: by the print of the bytes of one and that of the words of the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formed {
    pub there: Option<String>,
    pub here: String,
    pub gives: Result<Gives, Unformed>,
}

impl Formed {
    fn weighs(&self) -> usize {
        match &self.gives {
            Ok(Gives::Words(words)) => words.len(),
            Ok(Gives::File(bytes)) => bytes.len(),
            Err(_) => 0,
        }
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
    formed: Formed,
}

/// Those that could be turned now, and whether some were left for another time.
pub struct Turned<'a> {
    pub forms: BTreeMap<(&'a str, &'a Path), &'a Formed>,
    pub more: bool,
}

pub type Ask<'a> = &'a dyn Fn(&Wanted<'_>, &MirrorShape) -> Result<Shaped, Unshaped>;

impl Forms {
    /// Turns what is wanted and forgets the rest. Whatever was turned already is asked of nobody again while neither
    /// side nor the plugin changed.
    pub fn turn(&mut self, wanted: &[Wanted<'_>], ask: Ask<'_>) -> Turned<'_> {
        self.turn_until(wanted, Instant::now() + LONGEST, ask)
    }

    fn turn_until(&mut self, wanted: &[Wanted<'_>], ends: Instant, ask: Ask<'_>) -> Turned<'_> {
        let mut before = std::mem::take(&mut self.known);
        let mut shut = BTreeSet::new();
        let (mut held, mut more) = (0, false);
        for one in wanted {
            let name = (one.from.to_owned(), one.at.clone());
            let was = before.remove(&name);
            let known = match held >= MOST_HELD || Instant::now() >= ends {
                true => {
                    more = true;
                    was
                }
                false => Some(known(one, was, &mut shut, ask)),
            };
            if let Some(known) = known {
                held += known.formed.weighs();
                self.known.insert(name, known);
            }
        }
        let forms = self.known.iter();
        let forms = forms.map(|((from, at), one)| ((from.as_str(), at.as_path()), &one.formed));
        Turned {
            forms: forms.collect(),
            more,
        }
    }
}

fn known<'w>(
    one: &Wanted<'w>,
    was: Option<Known>,
    shut: &mut BTreeSet<&'w str>,
    ask: Ask<'_>,
) -> Known {
    let by = format!("{} {} {:?} {:?}", one.plugin, one.print, one.into, one.cut);
    let here = printed(one.words.as_bytes());
    let (there, unread) = match there(one) {
        Ok(there) => (there, None),
        Err(why) => (None, Some(why)),
    };
    let same = |was: &Known| was.by == by && was.formed.here == here && was.formed.there == there;
    let was = was.filter(|was| unread.is_none() && same(was));
    let tries = was.as_ref().map_or(0, |was| was.tries);
    if let Some(was) = was
        && !matches!(&was.formed.gives, Err(why) if why.passes(tries))
    {
        return was;
    }
    let gives = match unread {
        Some(why) => Err(why.into()),
        // Shut for one, it is for all of its own: none waits for it again.
        None if shut.contains(one.plugin) => Err(Unformed::Shape(Unshaped::Shut)),
        None => gives(one, &there, ask),
    };
    if gives == Err(Unformed::Shape(Unshaped::Shut)) {
        shut.insert(one.plugin);
    }
    Known {
        by,
        tries: tries.saturating_add(1),
        formed: Formed { there, here, gives },
    }
}

fn there(one: &Wanted<'_>) -> Result<Option<String>, Why> {
    match shaping::print_of(one.root, &one.at) {
        Ok(print) => Ok(Some(print)),
        Err(Why::Gone) if one.into == ShapeInto::File => Ok(None),
        Err(why) => Err(why),
    }
}

fn gives(one: &Wanted<'_>, there: &Option<String>, ask: Ask<'_>) -> Result<Gives, Unformed> {
    match one.into {
        ShapeInto::Markdown => {
            let words = words_of(one, ask)?;
            // Written while it was turned, it is not what its print says.
            match self::there(one)? == *there {
                true => Ok(Gives::Words(words)),
                false => Err(Why::Changed.into()),
            }
        }
        ShapeInto::File => file_of(one, ask).map(Gives::File),
    }
}

fn words_of(one: &Wanted<'_>, ask: Ask<'_>) -> Result<String, Unformed> {
    let of: Thing = serde_json::from_value(json!({ "place": one.place, "file": one.file }))
        .map_err(|_| Unformed::Read(Why::Bad))?;
    let look = Look {
        root: one.root,
        at: &one.at,
        cut: one.cut,
        settled: true,
        hides: Hides::of(one.file),
        seal: one.seal.clone(),
    };
    let most = usize::try_from(BODY_AT_MOST).unwrap_or(usize::MAX);
    let whole = shaping::turned(look, most, &mut |text| {
        let shaped = ask(one, &piece(one, of.clone(), text)).map_err(Unformed::Shape)?;
        shaped.items.into_iter().map(as_one).collect()
    })?;
    let Some(One { text, fields, .. }) = whole else {
        return Ok(String::new());
    };
    let fields = serde_json::to_value(fields)
        .and_then(serde_json::from_value::<Fields>)
        .map_err(|_| Unformed::Read(Why::Bad))?;
    let words = filing::with_fields(&text, &fields).ok_or(Unformed::Read(Why::Bad))?;
    match words.len() > most {
        true => Err(Why::TooBig.into()),
        false => Ok(words),
    }
}

fn as_one(one: tisty_plugin::calls::mirror::ShapedOne) -> Result<One, Unformed> {
    let fields = serde_json::to_value(one.fields)
        .and_then(serde_json::from_value)
        .map_err(|_| Unformed::Read(Why::Bad))?;
    Ok(One {
        key: one.key,
        text: one.text,
        fields,
    })
}

fn file_of(one: &Wanted<'_>, ask: Ask<'_>) -> Result<Vec<u8>, Unformed> {
    let of: Thing =
        serde_json::from_value(json!({ "doc": one.doc })).map_err(|_| Unformed::Read(Why::Bad))?;
    // A secret of the document would reach the plugin covered, and the file with the mark in its place.
    if holds_a_mark(one.words) || !veiled(one.words, Hides::Known, &one.seal).found.is_empty() {
        return Err(Unformed::Covered);
    }
    let shaped = ask(one, &piece(one, of, one.words.to_owned())).map_err(Unformed::Shape)?;
    let text = shaped
        .items
        .into_iter()
        .map(|one| one.text)
        .collect::<String>();
    match holds_a_mark(&text) {
        true => Err(Unformed::Covered),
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
