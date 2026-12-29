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

pub use landing::{Landing, Stands, block_now, landing, on_closing, stands};
use live::{Live, Rest, Seen};

pub const LONGEST: usize = 1024 * 1024;
/// Of one plugin. One already begun goes on past it, and so do words that would not fit into another.
pub const MOST: usize = 200;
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
            Self::Doc { doc } | Self::Entry { doc, .. } | Self::Block { doc, .. } => Some(doc),
            Self::New { .. } => None,
        }
    }

    pub fn is_new(&self) -> bool {
        matches!(self, Self::New { .. })
    }

    /// Where words said for `said` go when they were going here, or nothing when it is another place.
    fn goes(&self, said: &Self) -> Option<Self> {
        match (self, said) {
            (Self::New { .. }, _) => Some(said.clone()),
            (_, Self::New { .. }) => Some(self.clone()),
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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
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

/// What the place said when the person began to write there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Base {
    pub text: String,
    pub print: String,
}

impl Base {
    pub fn of(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            print: crate::docs::print_of_text(text),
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
    pub sent: Option<Sent>,
}

#[derive(Debug, Clone, Copy)]
pub struct Holding<'a> {
    pub draft: Option<&'a str>,
    pub to: &'a To,
    pub text: &'a str,
    /// What the place said when the person began, when the page's print still names something known.
    pub base: Option<&'a Base>,
    pub closed: WhenClosed,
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
        if said.text.len() > LONGEST {
            return Err(Refused::TooBig);
        }
        let live = &mut *self.turn();
        let named = match said.draft {
            Some(id) if !id_ok(id) => return Err(Refused::Invalid),
            Some(id) => Some(live.gone_to(id, writer)),
            None => None,
        };
        let there = match &named {
            Some(id) => live.read(&home, id)?,
            None if said.to.is_new() => None,
            None => live.in_the_same_place(&home, &said, writer)?,
        };
        let to = there.as_ref().and_then(|was| was.to.goes(said.to));
        let (Some(was), Some(to)) = (there, to) else {
            return begun(live, &home, plugin, writer, named, said, now);
        };
        let was_said = live.seen(&home, &was.id, writer);
        let text = together(was_said, &was, said.text).filter(|text| text.len() <= LONGEST);
        let own = text
            .is_none()
            .then(|| live.over(&home, &was.id, writer, said.text));
        let over = own.flatten().or_else(|| was.base.clone());
        let now = Draft {
            base: rebased(
                over.as_ref(),
                text.as_deref().unwrap_or(said.text),
                said.base,
            ),
            text: text.clone().unwrap_or_else(|| said.text.to_owned()),
            to,
            at: now,
            closed: said.closed,
            ..was.clone()
        };
        match text {
            Some(_) => carried_on(live, &home, writer, &was, now, said.text),
            None => apart(live, &home, writer, now),
        }
    }

    /// All a plugin holds, the last written first; `writer` has read them from here on.
    pub fn all(&self, plugin: &str, writer: &str) -> Answer<Vec<Draft>> {
        let home = self.home(plugin)?;
        let live = &mut *self.turn();
        let all = live.every(&home)?;
        for one in &all {
            live.told(&home, &one.id, writer, &one.text);
        }
        Ok(all)
    }

    pub fn one(&self, plugin: &str, id: &str) -> Answer<Draft> {
        let home = self.home(plugin)?;
        found(&mut self.turn(), &home, id)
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
        Ok(live.sent(&home, draft, sent)?)
    }

    /// The words that went out are in the document. Any typed meanwhile stay held, over the ones that landed.
    pub fn landed(&self, plugin: &str, id: &str) -> Answer<Option<Draft>> {
        let home = self.home(plugin)?;
        let live = &mut *self.turn();
        let draft = found(live, &home, id)?;
        match draft.sent.clone() {
            Some(sent) => over_what_landed(live, &home, draft, sent),
            None => Err(Refused::Missing),
        }
    }

    /// What a run that was cut left sent: `reads` says whether that document holds, or held, that print.
    pub fn settled(&self, plugin: &str, reads: impl Fn(&Sent) -> bool) -> Answer<Vec<Draft>> {
        let home = self.home(plugin)?;
        let live = &mut *self.turn();
        file::swept(&home);
        let mut left = Vec::new();
        for one in live.every(&home)? {
            match one.sent.clone().filter(&reads) {
                Some(sent) => left.extend(over_what_landed(live, &home, one, sent)?),
                None => left.push(one),
            }
        }
        Ok(left)
    }

    /// A document deleted for good takes its words from every plugin's drafts, and from those left to the person.
    pub fn purged(&self, doc: &str) -> Answer<()> {
        let live = &mut *self.turn();
        for home in file::homes(&self.folder)? {
            for one in live.every(&home)? {
                if one.to.doc() == Some(doc) {
                    live.taken_away(&home, &one.id)?;
                }
            }
        }
        Ok(())
    }

    /// A page that is gone says nothing more, so what it last said is forgotten; its words stay.
    pub fn closed(&self, writer: &str) {
        self.turn().closed(writer);
    }

    /// A removed plugin's words are the person's: they wait for them apart, where no plugin given its id reads them.
    pub fn left_behind(&self, plugin: &str) -> Answer<usize> {
        let home = self.home(plugin)?;
        let live = &mut *self.turn();
        let all = live.every(&home)?;
        let left = self.folder.join(LEFT);
        for one in &all {
            live.whole(&left, one)?;
            live.taken_away(&home, &one.id)?;
        }
        file::swept(&home);
        let _ = std::fs::remove_dir(&home);
        Ok(all.len())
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

fn found(live: &mut Live, home: &Path, id: &str) -> Answer<Draft> {
    match id_ok(id) {
        true => live.read(home, id)?.ok_or(Refused::Missing),
        false => Err(Refused::Invalid),
    }
}

fn over_what_landed(
    live: &mut Live,
    home: &Path,
    draft: Draft,
    sent: Sent,
) -> Answer<Option<Draft>> {
    live.landed(home, &draft.id, draft.base.as_ref(), &sent.text);
    let left = Draft {
        to: sent.to,
        base: Some(Base::of(&sent.text)),
        sent: None,
        ..draft
    };
    if left.text == sent.text {
        live.taken_away(home, &left.id)?;
        live.rests(home, &left.id, resting(&left, true));
        return Ok(None);
    }
    live.whole(home, &left)?;
    Ok(Some(left))
}

fn begun(
    live: &mut Live,
    home: &Path,
    plugin: &str,
    writer: &str,
    named: Option<String>,
    said: Holding<'_>,
    now: Timestamp,
) -> Answer<Held> {
    // Only a name that rests goes on: any other may be of a file this release cannot read, and is not written over.
    let rest = named.as_ref().and_then(|id| {
        let rest = live.rest(home, id)?;
        let own = live.over(home, id, writer, said.text);
        let over = own.or_else(|| rest.base.clone());
        let base = rebased(over.as_ref(), said.text, said.base);
        Some((id.clone(), rest.to.goes(said.to)?, base, rest.begun))
    });
    let (id, to, base, was_begun) = rest.unwrap_or_else(|| {
        let id = Ulid::generate().to_string();
        (id, said.to.clone(), said.base.cloned(), false)
    });
    let draft = Draft {
        id,
        plugin: plugin.to_owned(),
        text: said.text.to_owned(),
        at: now,
        closed: said.closed,
        sent: None,
        to,
        base,
    };
    let kept = !says_nothing(&draft);
    if kept {
        if !was_begun && live.every(home)?.len() >= MOST {
            return Err(Refused::Full);
        }
        live.whole(home, &draft)?;
    } else {
        live.rests(home, &draft.id, resting(&draft, was_begun));
    }
    if let Some(was) = named.filter(|was| *was != draft.id) {
        live.went(&was, writer, &draft.id);
    }
    live.told(home, &draft.id, writer, &draft.text);
    Ok(Held { draft, kept })
}

fn resting(draft: &Draft, begun: bool) -> Rest {
    Rest {
        begun,
        to: draft.to.clone(),
        base: draft.base.clone(),
    }
}

fn says_nothing(draft: &Draft) -> bool {
    let as_it_was = draft
        .base
        .as_ref()
        .is_some_and(|base| base.text == draft.text);
    as_it_was || blank(&draft.to, &draft.text)
}

/// The words of both, or none when they do not fit. What a page wrote over is what it last said, or what it was told
/// back if it took it: whichever its words are nearer to.
fn together(seen: Option<&Seen>, was: &Draft, text: &str) -> Option<String> {
    if was.text == text {
        return Some(text.to_owned());
    }
    let over: Vec<&str> = match seen {
        Some(seen) => vec![&seen.said, &seen.told],
        None => was.base.iter().map(|base| base.text.as_str()).collect(),
    };
    let over = landing::nearest(&over, text)?;
    if over == was.text {
        return Some(text.to_owned());
    }
    match was.to.weaves() {
        true => crate::merge::merged(over, text, &was.text),
        false => (over == text).then(|| was.text.clone()),
    }
}

fn carried_on(
    live: &mut Live,
    home: &Path,
    writer: &str,
    was: &Draft,
    draft: Draft,
    said: &str,
) -> Answer<Held> {
    let kept = !says_nothing(&draft) || draft.sent.is_some();
    if kept {
        live.changed(home, was, &draft)?;
    } else {
        live.taken_away(home, &draft.id)?;
        live.rests(home, &draft.id, resting(&draft, true));
    }
    live.said(home, &draft.id, writer, said, &draft.text);
    Ok(Held { draft, kept })
}

// A page that read the document again may still be saying the words it had before: its new print is believed only when
// the words are nearer to what that print names.
fn rebased(was: Option<&Base>, text: &str, said: Option<&Base>) -> Option<Base> {
    let (Some(old), Some(new)) = (was, said) else {
        return was.or(said).cloned();
    };
    let nearer = landing::nearest(&[&old.text, &new.text], text) == Some(new.text.as_str());
    Some(if nearer { new.clone() } else { old.clone() })
}

fn apart(live: &mut Live, home: &Path, writer: &str, draft: Draft) -> Answer<Held> {
    let own = Draft {
        id: Ulid::generate().to_string(),
        sent: None,
        ..draft
    };
    let kept = !says_nothing(&own);
    if kept {
        live.whole(home, &own)?;
    } else {
        live.rests(home, &own.id, resting(&own, true));
    }
    live.went(&draft.id, writer, &own.id);
    live.told(home, &own.id, writer, &own.text);
    Ok(Held { draft: own, kept })
}

#[cfg(test)]
#[path = "held_drafts_test.rs"]
mod tests;

#[cfg(test)]
#[path = "held_drafts/cut_test.rs"]
mod cut;
