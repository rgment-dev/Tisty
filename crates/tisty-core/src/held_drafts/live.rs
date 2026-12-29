use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::file::{self, Read, named};
use super::landing::nearest;
use super::{Base, Draft, Holding, Sent, To};
use crate::Result;

// Past these, the draft is written whole again so that reading it stays quick.
const LINES: usize = 1000;
const DEVICE: Duration = Duration::from_secs(1);

/// What a page last said it held, and what it was answered.
#[derive(Debug, Clone, Default)]
pub(super) struct Seen {
    pub said: String,
    pub told: String,
    /// Both, as they were when the save now out went.
    going: Vec<String>,
    /// What the page may have written over, of all that has landed.
    landed: Vec<String>,
}

/// Where the next words of a draft with nothing left to hold go, and what they are written over.
#[derive(Debug, Clone)]
pub(super) struct Rest {
    pub to: To,
    pub base: Option<Base>,
    /// It was on the disk once, so it takes no new room.
    pub begun: bool,
}

/// Only of this run: every word is on the disk before it is answered. Each draft goes by its file.
#[derive(Default)]
pub(super) struct Live {
    open: HashMap<PathBuf, Read>,
    pages: HashMap<String, HashMap<PathBuf, Seen>>,
    went: HashMap<(String, String), String>,
    rests: HashMap<PathBuf, Rest>,
    waited: HashMap<PathBuf, Instant>,
    /// Those whose last words the device may not have yet.
    unsure: HashSet<PathBuf>,
}

impl Live {
    pub fn seen(&self, home: &Path, id: &str, writer: &str) -> Option<&Seen> {
        self.pages.get(writer)?.get(&named(home, id))
    }

    pub fn said(&mut self, home: &Path, id: &str, writer: &str, said: &str, told: &str) {
        let page = self.pages.entry(writer.to_owned()).or_default();
        let seen = page.entry(named(home, id)).or_default();
        said.clone_into(&mut seen.said);
        told.clone_into(&mut seen.told);
    }

    /// A page that never took the words of another still writes over its own, landed with them or not.
    pub fn over(&self, home: &Path, id: &str, writer: &str, text: &str) -> Option<Base> {
        let landed = &self.seen(home, id, writer)?.landed;
        let landed: Vec<&str> = landed.iter().map(String::as_str).collect();
        nearest(&landed, text).map(Base::of)
    }

    pub fn landed(&mut self, home: &Path, id: &str, was: Option<&Base>, now: &str) {
        let at = named(home, id);
        for seen in self.pages.values_mut().filter_map(|page| page.get_mut(&at)) {
            let mut over = std::mem::take(&mut seen.going);
            if over.is_empty() {
                over.extend(was.map(|base| base.text.clone()));
            }
            over.push(now.to_owned());
            seen.landed = over;
        }
    }

    pub fn told(&mut self, home: &Path, id: &str, writer: &str, text: &str) {
        self.said(home, id, writer, text, text);
    }

    pub fn rest(&self, home: &Path, id: &str) -> Option<&Rest> {
        self.rests.get(&named(home, id))
    }

    pub fn rests(&mut self, home: &Path, id: &str, rest: Rest) {
        self.rests.insert(named(home, id), rest);
    }

    /// The page goes on under a name whose words were not its own, and its own are in another.
    pub fn went(&mut self, from: &str, writer: &str, to: &str) {
        self.went
            .insert((writer.to_owned(), from.to_owned()), to.to_owned());
    }

    pub fn gone_to(&self, id: &str, writer: &str) -> String {
        let mut at = id.to_owned();
        while let Some(next) = self.went.get(&(writer.to_owned(), at.clone())) {
            at.clone_from(next);
        }
        at
    }

    pub fn closed(&mut self, writer: &str) {
        for at in self.pages.remove(writer).unwrap_or_default().into_keys() {
            if self.unsure.remove(&at) {
                let _ = file::reached(&at);
            }
        }
        self.went.retain(|(who, _), _| who != writer);
    }

    pub fn read(&mut self, home: &Path, id: &str) -> Result<Option<Draft>> {
        let at = named(home, id);
        let bytes = match std::fs::metadata(&at) {
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {
                self.open.remove(&at);
                return Ok(None);
            }
            about => about?.len(),
        };
        if let Some(held) = self.open.get(&at).filter(|held| held.bytes == bytes) {
            return Ok(Some(held.draft.clone()));
        }
        let read = file::read(home, id)?;
        let draft = read.as_ref().map(|read| read.draft.clone());
        match read {
            Some(read) => self.open.insert(at, read),
            None => self.open.remove(&at),
        };
        Ok(draft)
    }

    pub fn every(&mut self, home: &Path) -> Result<Vec<Draft>> {
        let mut all = Vec::new();
        for id in file::ids(home)? {
            all.extend(self.read(home, &id)?);
        }
        all.sort_by(|one, other| (other.at, &other.id).cmp(&(one.at, &one.id)));
        Ok(all)
    }

    /// The page's own first, then the last one written there. A block that reads otherwise is another one, moved here.
    pub fn in_the_same_place(
        &mut self,
        home: &Path,
        said: &Holding<'_>,
        writer: &str,
    ) -> Result<Option<Draft>> {
        let own = |live: &Self, one: &Draft| live.seen(home, &one.id, writer).is_some();
        let mut all = self.every(home)?;
        all.retain(|one| {
            let reads = match (&one.base, said.base) {
                (Some(was), Some(now)) => was.text == now.text,
                _ => true,
            };
            one.to == *said.to && (one.to.weaves() || reads)
        });
        let at = all.iter().position(|one| own(self, one)).unwrap_or(0);
        Ok((!all.is_empty()).then(|| all.swap_remove(at)))
    }

    pub fn whole(&mut self, home: &Path, draft: &Draft) -> Result<()> {
        let at = named(home, &draft.id);
        let read = file::whole(home, draft)?;
        self.open.insert(at.clone(), read);
        self.unsure.remove(&at);
        self.waited.insert(at, Instant::now());
        Ok(())
    }

    /// Only the change goes to the disk, unless more than the words moved or the file cannot take one more line.
    pub fn changed(&mut self, home: &Path, was: &Draft, now: &Draft) -> Result<()> {
        let same_head = was.to == now.to && was.base == now.base && was.closed == now.closed;
        if same_head && was.text == now.text {
            return Ok(());
        }
        let at = named(home, &now.id);
        let room = |read: &Read| read.clean && read.lines < LINES;
        if !same_head || !self.open.get(&at).is_some_and(room) {
            return self.whole(home, now);
        }
        let line = file::typed(&was.text, now)?;
        let wait = self
            .waited
            .get(&at)
            .is_none_or(|since| since.elapsed() >= DEVICE);
        self.followed(home, now, &line, wait)
    }

    pub fn sent(&mut self, home: &Path, held: Draft, sent: Sent) -> Result<()> {
        let line = file::sent(&sent, &held.text)?;
        let now = Draft {
            sent: Some(sent),
            ..held
        };
        let at = named(home, &now.id);
        if self.open.get(&at).is_some_and(|read| read.clean) {
            self.followed(home, &now, &line, true)?;
        } else {
            self.whole(home, &now)?;
        }
        for seen in self.pages.values_mut().filter_map(|page| page.get_mut(&at)) {
            seen.going = vec![seen.said.clone(), seen.told.clone()];
        }
        Ok(())
    }

    // A line that may be half written is one nothing may follow: the draft is written whole over it.
    fn followed(&mut self, home: &Path, now: &Draft, line: &[u8], wait: bool) -> Result<()> {
        let at = named(home, &now.id);
        if file::followed_by(home, &now.id, line, wait).is_err() {
            self.open.remove(&at);
            return self.whole(home, now);
        }
        if let Some(read) = self.open.get_mut(&at) {
            read.draft = now.clone();
            read.lines += 1;
            read.bytes += line.len() as u64;
        }
        if wait {
            self.unsure.remove(&at);
            self.waited.insert(at, Instant::now());
        } else {
            self.unsure.insert(at);
        }
        Ok(())
    }

    pub fn taken_away(&mut self, home: &Path, id: &str) -> Result<()> {
        file::gone(home, id)?;
        let at = named(home, id);
        self.open.remove(&at);
        self.waited.remove(&at);
        self.unsure.remove(&at);
        self.rests.remove(&at);
        Ok(())
    }
}
