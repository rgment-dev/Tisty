//! What the person is writing through a plugin and has not saved, kept on this computer alone and never lost to a page
//! that closes: two words that do not fit together are two drafts, and only a drop or a landing takes one away.
mod file;
mod landing;
mod live;

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ulid::Ulid;

use crate::merge::bytes::{alike, joined};

pub use landing::{Block, Landing, Stands, block_at, block_now, landing, on_closing, stands};
use live::{Known, Live, Over};

/// As many characters as a page may say it holds.
pub const MOST_CHARS: usize = 200_000;
/// Of one plugin, all it has on the disk counted.
pub const MOST: usize = 200;
pub const MOST_BYTES: u64 = 64 * 1024 * 1024;
/// Of those, what is left for words already begun, and for those that would not fit into another.
const SPARE: usize = 20;
const SPARE_BYTES: u64 = 8 * 1024 * 1024;
const LEFT: &str = ".left";

/// Where the words go once saved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "in", rename_all = "lowercase")]
pub enum To {
    Doc {
        doc: String,
    },
    Entry {
        doc: String,
        entry: String,
    },
    /// Its place among those of its language is only a hint: one put above it moves it.
    Block {
        doc: String,
        language: String,
        nth: usize,
    },
    /// Not there yet, in a document that is: no other takes it.
    Into {
        doc: String,
    },
    /// Not there yet, nor maybe the document that will take it.
    New {
        kind: String,
        /// How to name the document that takes it, if there is none yet.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        note: bool,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        fields: BTreeMap<String, Value>,
    },
}

impl To {
    pub fn doc(&self) -> Option<&str> {
        match self {
            Self::Doc { doc }
            | Self::Entry { doc, .. }
            | Self::Block { doc, .. }
            | Self::Into { doc } => Some(doc),
            Self::New { .. } => None,
        }
    }

    /// Whether it names a place at all: one with nothing for a name would take words no page finds again.
    fn names(&self) -> bool {
        let said = |all: &[&str]| all.iter().all(|one| !one.trim().is_empty());
        match self {
            Self::Doc { doc } | Self::Into { doc } => said(&[doc]),
            Self::Entry { doc, entry } => said(&[doc, entry]),
            Self::Block { doc, language, .. } => said(&[doc, language]),
            Self::New { kind, .. } => said(&[kind]),
        }
    }

    /// With nothing in it but words of its own, which are always read back as they were written.
    fn is_plain(&self) -> bool {
        !matches!(self, Self::New { fields, .. } if !fields.is_empty())
    }

    pub fn is_new(&self) -> bool {
        matches!(self, Self::New { .. } | Self::Into { .. })
    }

    /// Where words said for `said` go when they were going here, or nothing when it is another place.
    fn goes(&self, said: &Self) -> Option<Self> {
        let docs = self.doc().zip(said.doc());
        match (self, said) {
            // Words for one document never go on in another.
            (Self::Into { .. }, _) | (_, Self::Into { .. })
                if docs.is_some_and(|(one, other)| one != other) =>
            {
                None
            }
            (Self::Into { .. }, Self::New { .. }) => Some(self.clone()),
            (Self::New { .. } | Self::Into { .. }, _) => Some(said.clone()),
            (_, Self::New { .. } | Self::Into { .. }) => Some(self.clone()),
            (
                Self::Block { doc, language, .. },
                Self::Block {
                    doc: other,
                    language: spoken,
                    ..
                },
            ) => (doc == other && language == spoken).then(|| said.clone()),
            _ => (self == said).then(|| said.clone()),
        }
    }

    // Two halves of a drawing or a table of data can each be right and make nothing together.
    fn weaves(&self) -> bool {
        !matches!(self, Self::Block { .. })
    }
}

/// What Tisty does by itself with the words once the page that holds them closes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WhenClosed {
    #[default]
    Save,
    /// They wait where they are, and nobody is asked.
    Keep,
    Ask,
}

impl WhenClosed {
    fn saves(&self) -> bool {
        *self == Self::Save
    }
}

/// Whose words a draft holds, as each hold said it. What cannot be told is a plugin's, never the person's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct By {
    /// The type of the sheet the person was typing in at every hold. One without their hand takes it away for good.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand: Option<String>,
    /// The document that sheet had in view at every hold: in any other, those words are not taken for the person's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
    /// Whether at any of them the plugin might have had the words from an agent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub talks: bool,
}

impl By {
    fn is_nobodys(&self) -> bool {
        *self == Self::default()
    }

    /// Of the words of both.
    fn with(&self, other: &Self) -> Self {
        Self {
            hand: self.hand.clone().filter(|_| self.hand == other.hand),
            shown: self.shown.clone().filter(|_| self.shown == other.shown),
            talks: self.talks || other.talks,
        }
    }
}

/// What the place said when the person began to write there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Base {
    pub text: String,
    pub print: String,
    /// Of a block, which one it was of those of its language that said the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twin: Option<Twin>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Twin {
    pub nth: usize,
    pub of: usize,
    /// How many there were of its language, whatever they said.
    pub all: usize,
}

impl Base {
    pub fn of(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            print: crate::docs::print_of_text(text),
            twin: None,
        }
    }
}

/// A save that went out: the words it carried and how the document would read with them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sent {
    pub text: String,
    pub doc: String,
    pub print: String,
    /// Where the words are once they land.
    pub to: To,
    /// How many times that document said them already, for words that go in as something new. For the rest, whether it
    /// ever read this way before.
    #[serde(default, skip_serializing_if = "none")]
    pub had: usize,
    /// When they went out: what the document said later is told by its history.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Timestamp>,
    /// What the place said under them, once the draft goes on over another text of it that may lack what others wrote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over: Option<Base>,
}

impl Sent {
    fn going_on(self, was: &Draft, now: Option<&Base>) -> Self {
        let under = was.base.as_ref();
        let moved = was.joins_its_place() && under != now;
        let over = self.over.or_else(|| under.filter(|_| moved).cloned());
        Self { over, ..self }
    }
}

fn none(had: &usize) -> bool {
    *had == 0
}

#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub id: String,
    pub plugin: String,
    pub to: To,
    pub text: String,
    pub base: Option<Base>,
    pub at: Timestamp,
    pub closed: WhenClosed,
    /// Never put together with what anybody else wrote: half of it and half of another mean nothing.
    pub whole: bool,
    pub sent: Option<Sent>,
    pub by: By,
}

impl Draft {
    /// Whether its words may be put together with those of others.
    pub fn weaves(&self) -> bool {
        self.to.weaves() && !self.whole
    }

    /// Whether it is joined with what somebody else wrote in its place.
    fn joins_its_place(&self) -> bool {
        self.weaves() && !self.to.is_new()
    }

    /// Whether part of a new entry is in its document already: saved whole by itself, what came after would say it twice.
    pub fn is_half_in(&self) -> bool {
        self.to.is_new() && self.base.is_some()
    }

    /// What a page that takes these words says it writes over.
    pub fn print(&self) -> String {
        crate::docs::print_of_text(&self.text)
    }
}

#[derive(Debug, Clone)]
pub struct Holding<'a> {
    pub draft: Option<&'a str>,
    pub to: &'a To,
    pub text: &'a str,
    /// Of the last text the page took, the place's or the draft's, and not of what it typed since.
    pub print: Option<&'a str>,
    /// What the place said, when that print is of it.
    pub base: Option<&'a Base>,
    pub closed: WhenClosed,
    /// Once a page says so, the draft is so for good.
    pub whole: bool,
    pub by: By,
}

/// What is held after a word: with nothing on the disk when it says what the place already does.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    pub draft: Draft,
    pub kept: bool,
}

#[derive(Debug)]
pub enum Refused {
    Invalid,
    Missing,
    TooBig,
    Full,
    Unkept(crate::Error),
}

impl From<crate::Error> for Refused {
    fn from(why: crate::Error) -> Self {
        Self::Unkept(why)
    }
}

type Answer<T> = std::result::Result<T, Refused>;

pub struct HeldDrafts {
    folder: PathBuf,
    live: Mutex<Live>,
}

fn plain(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!(parts.next(), Some(Component::Normal(_)))
        && parts.next().is_none()
        && !name.starts_with('.')
}

fn id_ok(id: &str) -> bool {
    id.parse::<Ulid>().is_ok_and(|one| one.to_string() == id)
}

fn blank(to: &To, text: &str) -> bool {
    to.is_new() && text.trim().is_empty()
}

impl HeldDrafts {
    pub fn at(paths: &crate::Paths) -> Self {
        Self::of(paths.plugin_drafts())
    }

    pub fn of(folder: PathBuf) -> Self {
        Self {
            folder,
            live: Mutex::default(),
        }
    }

    fn turn(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn home(&self, plugin: &str) -> Answer<PathBuf> {
        match plain(plugin) {
            true => Ok(self.folder.join(plugin)),
            false => Err(Refused::Invalid),
        }
    }

    /// Keeps what a page says it holds. `writer` is that page: what it last said tells its words from another page's.
    pub fn hold(
        &self,
        plugin: &str,
        writer: &str,
        said: Holding<'_>,
        now: Timestamp,
    ) -> Answer<Held> {
        let home = self.home(plugin)?;
        if !said.to.names() {
            return Err(Refused::Invalid);
        }
        if too_long(said.text) {
            return Err(Refused::TooBig);
        }
        let live = &mut *self.turn();
        let print = said.base.map(|base| base.print.as_str());
        let named = match said.draft {
            Some(id) if !id_ok(id) => return Err(Refused::Invalid),
            Some(id) => Some(live.meant(&home, id, writer, said.print.or(print))?),
            None => None,
        };
        // One that gives no print goes on from what it said, whatever its place says by now.
        let goes_on = named
            .as_deref()
            .is_some_and(|id| live.has_said(&home, id, writer));
        let said = Holding {
            print: said.print.or(print.filter(|_| !goes_on)),
            ..said
        };
        let there = match &named {
            Some(id) => live.read(&home, id)?,
            None if said.to.is_new() => None,
            None => live.in_the_same_place(&home, &said, writer)?,
        };
        let rest = named.as_ref().and_then(|id| live.rest(&home, id).cloned());
        let (was, begun) = match (there, rest) {
            (Some(was), _) => (Some(was), true),
            (None, Some(rest)) => (Some(rest.draft), rest.begun),
            (None, None) => (None, false),
        };
        let to = was.as_ref().and_then(|was| was.to.goes(said.to));
        let moved = was.is_some() && to.is_none() && said.to.is_new();
        let (Some(was), Some(to)) = (was, to) else {
            return fresh(live, &home, (plugin, writer), (named, moved), said, now);
        };
        let whole = was.whole || said.whole;
        let over = live.over(&home, writer, &was, &said);
        let fits = over
            .as_ref()
            .and_then(|over| together(over, &was, said.text, was.weaves() && !whole));
        // Any longer, whoever took it could never say it back.
        let fits = fits.filter(|(text, _)| !too_long(text));
        let said_over = match &over {
            Some(Over::Held(known)) => known.with(said.text),
            Some(Over::Place(base)) => Known::place(base).with(said.text),
            None => Known::loose(said.text, said.base),
        };
        // What brings no words tells nothing of whose they are, and with none held whoever wrote them before is gone.
        let by = match &fits {
            Some((text, _)) if alike(text, &was.text) => By {
                talks: was.by.talks || said.by.talks,
                ..was.by.clone()
            },
            _ if says_nothing(&was) => said.by.clone(),
            _ => was.by.with(&said.by),
        };
        // Held before their place was there, the words are over what the page says it found in it.
        let found = |text: &str| said.base.filter(|_| !to.is_new() && alike(text, said.text));
        let draft = match fits.map(|(text, base)| (base.or_else(|| found(&text).cloned()), text)) {
            Some((base, text)) => Draft {
                sent: was
                    .sent
                    .clone()
                    .map(|sent| sent.going_on(&was, base.as_ref())),
                by,
                to,
                text,
                base,
                at: now,
                closed: live.closing(&home, &was.id, writer, said.closed),
                whole,
                ..was.clone()
            },
            None => Draft {
                by,
                id: Ulid::generate().to_string(),
                plugin: was.plugin.clone(),
                to,
                text: said.text.to_owned(),
                base: said_over.base.clone(),
                at: now,
                closed: said.closed,
                whole,
                sent: None,
            },
        };
        let kept = held(live, &home, &was, &draft, begun)?;
        if draft.id != was.id {
            live.went(&was.id, writer, &draft.id);
        }
        live.said(&home, writer, said_over, &said, &draft);
        Ok(Held { draft, kept })
    }

    /// That page saved them and was told its place reads by that print from here on.
    pub fn saved_by(&self, plugin: &str, writer: &str, id: &str, print: &str) {
        if let Ok(home) = self.home(plugin) {
            self.turn().saved_by(&home, id, writer, print);
        }
    }

    /// A block that says by now what this page wrote before: the page put it there, so its words go on from that and not
    /// from what somebody else wrote.
    pub fn put_by(&self, plugin: &str, writer: &str, id: &str, now: &Base) -> Answer<()> {
        let home = self.home(plugin)?;
        if !id_ok(id) {
            return Ok(());
        }
        let live = &mut *self.turn();
        let id = live.gone_to(id, writer);
        let Some(draft) = live.read(&home, &id)? else {
            return Ok(());
        };
        let as_it_was = draft.base.as_ref();
        let as_it_was = as_it_was.is_some_and(|base| alike(&base.text, &now.text));
        if as_it_was || draft.to.weaves() || !live.put(&home, &id, writer, now) {
            return Ok(());
        }
        let base = Some(now.clone());
        Ok(live.whole(&home, &Draft { base, ..draft })?)
    }

    /// The print that page was told when its words landed: the one of now may be of words it never read.
    pub fn told_by(&self, plugin: &str, writer: &str, id: &str) -> Option<String> {
        let home = self.home(plugin).ok()?;
        self.turn().told_by(&home, id, writer)
    }

    /// What a page that goes on after its words landed has under them: they may have been put together with those of
    /// others, which it was never given. `print` is the one it had, or the one the save told it. Nothing inside when it goes
    /// on from words nobody knows.
    pub fn after_landing(
        &self,
        plugin: &str,
        writer: &str,
        to: &To,
        print: Option<&str>,
    ) -> Option<Option<Base>> {
        let home = self.home(plugin).ok()?;
        let live = self.turn();
        live.landed_from(&home, writer, to, print)
    }

    /// A place that says again what it did before the words of a page landed there: they were taken out, so whoever goes on
    /// with that print writes over what it says, and nothing of them is under it.
    pub fn undone(&self, plugin: &str, writer: &str, to: &To, print: &str) {
        if let Ok(home) = self.home(plugin) {
            self.turn().undone(&home, writer, to, print);
        }
    }

    /// That page was given all that a place says under that print: it goes on from that, and not from its own words alone.
    pub fn read_again(&self, plugin: &str, writer: &str, print: &str) {
        if let Ok(home) = self.home(plugin) {
            self.turn().read_again(&home, writer, print);
        }
    }

    /// Every place a plugin holds words for, or held them in this run.
    pub fn places(&self, plugin: &str) -> Answer<Vec<To>> {
        let home = self.home(plugin)?;
        let live = &mut *self.turn();
        let mut all: Vec<To> = live.every(&home)?.into_iter().map(|one| one.to).collect();
        all.extend(live.resting(&home).cloned());
        Ok(all)
    }

    /// All a plugin holds, the last written first.
    pub fn all(&self, plugin: &str) -> Answer<Vec<Draft>> {
        let home = self.home(plugin)?;
        Ok(self.turn().every(&home)?)
    }

    /// A draft as it is now, for that page to read and go on with.
    pub fn given(&self, plugin: &str, writer: &str, id: &str) -> Answer<Draft> {
        let home = self.home(plugin)?;
        let live = &mut *self.turn();
        let draft = found(live, &home, id)?;
        live.told(&home, writer, &draft);
        Ok(draft)
    }

    pub fn one(&self, plugin: &str, id: &str) -> Answer<Draft> {
        let home = self.home(plugin)?;
        found(&mut self.turn(), &home, id)
    }

    /// One a page may still name though nothing of it is held: its place says its words already, or it has none.
    pub fn at_rest(&self, plugin: &str, id: &str) -> Option<Draft> {
        let home = self.home(plugin).ok()?;
        let live = self.turn();
        live.rest(&home, id).map(|rest| rest.draft.clone())
    }

    /// Lets go of the words for good.
    pub fn drop(&self, plugin: &str, id: &str) -> Answer<()> {
        let home = self.home(plugin)?;
        let live = &mut *self.turn();
        found(live, &home, id)?;
        live.taken_away(&home, id)?;
        Ok(())
    }

    /// Said, and on the disk, before the document is written: cut right after, the next run knows the words landed and
    /// does not write them twice. A place that says them already takes this and `landed` too, never a drop: words typed
    /// since would go with it.
    pub fn sending(&self, plugin: &str, id: &str, sent: Sent) -> Answer<()> {
        let home = self.home(plugin)?;
        let live = &mut *self.turn();
        let draft = found(live, &home, id)?;
        let moved = |over: &Base| draft.joins_its_place() && draft.base.as_ref() != Some(over);
        let over = sent.over.filter(moved);
        Ok(live.sent(&home, draft, Sent { over, ..sent })?)
    }

    /// The words that went out are in the document. Any typed meanwhile stay held, over the ones that landed. `told` is
    /// the print the page hears of it, when it is not the one of the whole document.
    pub fn landed(&self, plugin: &str, id: &str, told: Option<&str>) -> Answer<Option<Draft>> {
        let home = self.home(plugin)?;
        let live = &mut *self.turn();
        let draft = found(live, &home, id)?;
        match draft.sent.clone() {
            Some(sent) => over_what_landed(live, &home, draft, sent, told),
            None => Err(Refused::Missing),
        }
    }

    /// What a run that was cut left sent: `reads` says whether that document holds, or held, that print.
    pub fn settled(&self, plugin: &str, reads: impl Fn(&Sent) -> bool) -> Answer<Vec<Draft>> {
        let home = self.home(plugin)?;
        let all = {
            let live = &mut *self.turn();
            file::swept(&home);
            live.every(&home)?
        };
        // Asked with nothing held: whoever writes a document tells it here with that document already in hand.
        let landed: BTreeMap<String, Sent> = all
            .into_iter()
            .filter_map(|one| Some((one.id, one.sent.filter(&reads)?)))
            .collect();
        let live = &mut *self.turn();
        let mut left = Vec::new();
        for one in live.every(&home)? {
            let sent = one.sent.clone();
            match sent.filter(|sent| landed.get(&one.id) == Some(sent)) {
                Some(sent) => left.extend(over_what_landed(live, &home, one, sent, None)?),
                None => left.push(one),
            }
        }
        Ok(left)
    }

    /// A document deleted for good takes its words from every plugin's drafts, those a removed plugin left included, but
    /// not those it never had.
    pub fn purged(&self, doc: &str) -> Answer<()> {
        let live = &mut *self.turn();
        let left = self.folder.join(LEFT);
        let mut homes = file::homes(&self.folder)?;
        // Last, so one of those that will not go keeps none of the others.
        homes.sort_by_key(|one| *one == left);
        for home in homes {
            for one in live.every(&home)? {
                if one.to.doc() == Some(doc) && !one.to.is_new() {
                    live.taken_away(&home, &one.id)?;
                }
            }
        }
        Ok(())
    }

    /// Pages that are gone say nothing more, so what they last said is forgotten; their words stay. It tells the drafts
    /// they leave with no page at all, each by its plugin and its name.
    pub fn closed(&self, gone: impl Fn(&str) -> bool) -> Vec<(String, String)> {
        let named = |at: PathBuf| {
            let plugin = at.parent()?.file_name()?.to_str()?.to_owned();
            Some((plugin, at.file_stem()?.to_str()?.to_owned()))
        };
        let left = self.turn().closed(gone);
        left.into_iter().filter_map(named).collect()
    }

    /// The person closed over those pages, told that they were not saved: the words they were asked about go, and only
    /// those. What was to be saved by itself is kept, neither written nor lost. Each by its plugin.
    pub fn unwanted(&self, gone: impl Fn(&str) -> bool) -> Answer<Vec<String>> {
        let live = &mut *self.turn();
        let mut went = Vec::new();
        for (at, said, closed) in live.left_open(gone) {
            let Some((home, id)) = at.parent().zip(at.file_stem().and_then(|id| id.to_str()))
            else {
                continue;
            };
            let there = live.read(home, id)?;
            let Some(there) = there.filter(|one| matches!(one.to, To::Block { .. })) else {
                continue;
            };
            match closed {
                WhenClosed::Ask if alike(&there.text, &said) => live.taken_away(home, id)?,
                WhenClosed::Save if there.closed == WhenClosed::Save => {
                    let kept = Draft {
                        closed: WhenClosed::Keep,
                        ..there
                    };
                    live.whole(home, &kept)?;
                }
                _ => continue,
            }
            let plugin = home.file_name().and_then(|name| name.to_str());
            went.extend(plugin.map(str::to_owned));
        }
        Ok(went)
    }

    /// A removed plugin's words are the person's: they wait for them apart, where no plugin given its id reads them.
    pub fn left_behind(&self, plugin: &str) -> Answer<usize> {
        let home = self.home(plugin)?;
        let live = &mut *self.turn();
        let all = live.every(&home)?;
        let left = self.folder.join(LEFT);
        for one in &all {
            file::moved(&home, &left, &one.id)?;
            live.forgotten(&home, &one.id);
        }
        file::swept(&home);
        let _ = std::fs::remove_dir(&home);
        Ok(all.len())
    }

    /// The same plugin goes by another name from here on, and its words with it.
    pub fn taken_along(&self, plugin: &str, name: &str) -> Answer<()> {
        let (home, to) = (self.home(plugin)?, self.home(name)?);
        let live = &mut *self.turn();
        for one in &live.every(&home)? {
            file::moved(&home, &to, &one.id)?;
        }
        Ok(())
    }

    pub fn left(&self) -> Answer<Vec<Draft>> {
        Ok(self.turn().every(&self.folder.join(LEFT))?)
    }

    pub fn left_let_go(&self, id: &str) -> Answer<()> {
        let left = self.folder.join(LEFT);
        let live = &mut *self.turn();
        found(live, &left, id)?;
        Ok(live.taken_away(&left, id)?)
    }
}

/// What no document takes, or no page may say.
fn too_long(text: &str) -> bool {
    crate::docs::settled(text).len() as u64 > crate::docs::BODY_AT_MOST
        || text.chars().count() > MOST_CHARS
}

fn found(live: &mut Live, home: &Path, id: &str) -> Answer<Draft> {
    match id_ok(id) {
        true => live.read(home, id)?.ok_or(Refused::Missing),
        false => Err(Refused::Invalid),
    }
}

/// The words that landed, as the place the draft goes on over would read with them.
fn under_what_is_left(draft: &Draft, sent: &Sent) -> Option<Base> {
    let Some(over) = sent.over.as_ref().filter(|_| draft.joins_its_place()) else {
        return Some(Base::of(&sent.text));
    };
    let base = draft.base.as_ref()?;
    let said = joined(&over.text, &sent.text, &base.text);
    Some(said.map_or_else(|| base.clone(), |said| Base::of(&said)))
}

fn over_what_landed(
    live: &mut Live,
    home: &Path,
    draft: Draft,
    sent: Sent,
    told: Option<&str>,
) -> Answer<Option<Draft>> {
    live.landed(home, &draft.id, told.unwrap_or(&sent.print));
    let base = under_what_is_left(&draft, &sent);
    let left = Draft {
        to: sent.to,
        base,
        sent: None,
        ..draft
    };
    if left
        .base
        .as_ref()
        .is_some_and(|base| base.text == left.text)
    {
        live.taken_away(home, &left.id)?;
        live.rests(home, left, true);
        return Ok(None);
    }
    live.whole(home, &left)?;
    Ok(Some(left))
}

fn fresh(
    live: &mut Live,
    home: &Path,
    (plugin, writer): (&str, &str),
    (named, moved): (Option<String>, bool),
    said: Holding<'_>,
    now: Timestamp,
) -> Answer<Held> {
    // Never under the name it came with: that may be of a file this release cannot read.
    let under = || live.under(home, named.as_deref().filter(|_| !moved)?, writer);
    let draft = Draft {
        id: Ulid::generate().to_string(),
        plugin: plugin.to_owned(),
        to: said.to.clone(),
        text: said.text.to_owned(),
        base: said.base.cloned().or_else(under),
        at: now,
        closed: said.closed,
        whole: said.whole,
        sent: None,
        by: said.by.clone(),
    };
    let kept = !says_nothing(&draft);
    if kept {
        live.fitted(home, &draft, false)?;
    } else {
        live.rests(home, draft.clone(), false);
    }
    if let Some(was) = named {
        live.went(&was, writer, &draft.id);
    }
    live.said(home, writer, Known::of(&draft), &said, &draft);
    Ok(Held { draft, kept })
}

/// Whether the draft is on the disk once this is done.
fn held(live: &mut Live, home: &Path, was: &Draft, draft: &Draft, begun: bool) -> Answer<bool> {
    let on_disk = draft.id == was.id && live.rest(home, &was.id).is_none();
    if says_nothing(draft) && draft.sent.is_none() {
        if on_disk {
            live.taken_away(home, &draft.id)?;
        }
        live.rests(home, draft.clone(), begun);
        return Ok(false);
    }
    if on_disk {
        live.changed(home, was, draft)?;
        return Ok(true);
    }
    live.fitted(home, draft, begun)?;
    Ok(true)
}

fn says_nothing(draft: &Draft) -> bool {
    let as_it_was = draft
        .base
        .as_ref()
        .is_some_and(|base| alike(&base.text, &draft.text));
    as_it_was || blank(&draft.to, &draft.text)
}

/// The words of both and what is under them, or none when they do not fit.
fn together(over: &Over, was: &Draft, text: &str, weaves: bool) -> Option<(String, Option<Base>)> {
    let kept = || Some((was.text.clone(), was.base.clone()));
    let taken = |base: Option<&Base>| Some((text.to_owned(), base.cloned()));
    match over {
        // Nothing of it is held any more, and its place may not say it now.
        Over::Place(base) if says_nothing(was) && !alike(&base.text, text) => taken(Some(base)),
        _ if alike(&was.text, text) => kept(),
        Over::Held(known) if alike(&known.text, text) => kept(),
        Over::Held(known) if alike(&known.text, &was.text) => taken(was.base.as_ref()),
        Over::Held(known) if weaves => {
            Some((joined(&known.text, text, &was.text)?, was.base.clone()))
        }
        Over::Place(base) if alike(&base.text, text) => kept(),
        Over::Place(base) if alike(&base.text, &was.text) => taken(Some(base)),
        Over::Place(base) if weaves => {
            // The words held come up to what the place says now before any other joins them.
            let under = was.base.as_ref()?;
            let up = match alike(&under.text, &base.text) {
                true => was.text.clone(),
                false => joined(&under.text, &was.text, &base.text)?,
            };
            Some((joined(&base.text, text, &up)?, Some(base.clone())))
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "held_drafts_test.rs"]
mod tests;

#[cfg(test)]
#[path = "held_drafts/cut_test.rs"]
mod cut;

#[cfg(test)]
#[path = "held_drafts/windows_test.rs"]
mod windows;
