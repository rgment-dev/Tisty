use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tisty_markdown::diagrams::as_read;

use super::file::{self, Read, named};
use super::landing::change;
use super::{
    Answer, Base, Draft, Holding, MOST, MOST_BYTES, Refused, SPARE, SPARE_BYTES, Sent, To,
    WhenClosed,
};
use crate::Result;

// Past these, the draft is written whole again so that reading it stays quick and it takes little more than its words.
const LINES: usize = 1000;
const TIMES_ITS_WORDS: u64 = 4;
const LITTLE: u64 = 64 * 1024;
const DEVICE: Duration = Duration::from_secs(1);

/// The last texts of a draft a page may have taken.
const TOLD: usize = 8;

/// A text a page may be writing over.
#[derive(Debug, Clone)]
pub(super) struct Known {
    pub text: String,
    /// What the place said under it: older than it could be is safe, newer is not.
    pub base: Option<Base>,
    /// What of it goes in the save now out.
    out: Option<String>,
    print: String,
}

impl Known {
    pub fn of(draft: &Draft) -> Self {
        Self {
            print: draft.print(),
            text: draft.text.clone(),
            base: draft.base.clone(),
            // Over another text of the place, what went out is not what is under this one.
            out: draft
                .sent
                .as_ref()
                .filter(|sent| sent.over.is_none())
                .map(|sent| sent.text.clone()),
        }
    }

    pub fn place(base: &Base) -> Self {
        Self {
            text: base.text.clone(),
            base: Some(base.clone()),
            out: None,
            print: base.print.clone(),
        }
    }

    /// Words nobody can say what they were written over.
    pub fn loose(text: &str, base: Option<&Base>) -> Self {
        Self {
            text: text.to_owned(),
            base: base.cloned(),
            out: None,
            print: String::new(),
        }
    }

    /// What a page wrote over this.
    pub fn with(&self, text: &str) -> Self {
        Self {
            text: text.to_owned(),
            print: String::new(),
            ..self.clone()
        }
    }
}

/// What one page and one draft have told each other.
#[derive(Debug, Default)]
struct Page {
    print: Option<String>,
    said: Option<Known>,
    /// The last texts of the draft it was given to read.
    told: VecDeque<Known>,
    /// The last texts it said itself.
    before: VecDeque<String>,
    closed: WhenClosed,
    /// How the place read once words of this draft landed there, until the page is given what it says. Only of a page
    /// with words in it, or that saved it: for any other, that print is of the place it reads.
    landed: Option<String>,
    /// What it had been given of the draft it saved with no words of its own, which is under that print.
    saved_as: Option<Known>,
    /// When it was last given words of the draft, as `Live::reads` counts.
    given: u64,
    /// The print this page was told when it saved them, which it may ask for again.
    saved: Option<String>,
}

impl Page {
    /// Whether it goes on from its own words: with the print it had, or the one their landing told.
    fn goes_with(&self, print: &str) -> bool {
        let known = [&self.print, &self.landed];
        known.into_iter().flatten().any(|one| one == print)
    }

    /// The text this page has under that print: what it said last, or was given if it said nothing. Never the one words of
    /// others were put together in, which it may not have taken.
    fn knows(&self, print: Option<&str>) -> Option<&Known> {
        match print {
            Some(print) if !self.goes_with(print) => {
                self.told.iter().rev().find(|one| one.print == print)
            }
            Some(_) => self.said.as_ref().or(self.saved_as.as_ref()),
            None => self.said.as_ref().or_else(|| self.told.back()),
        }
    }

    /// It hears that its place reads by that print with the words it has.
    fn hears(&mut self, print: &str) {
        self.landed = Some(print.to_owned());
        self.saved_as = self.told.back().filter(|_| self.said.is_none()).cloned();
    }

    fn told(&mut self, one: Known) {
        self.told.retain(|other| other.print != one.print);
        self.told.push_back(one);
        while self.told.len() > TOLD {
            self.told.pop_front();
        }
    }

    fn every(&mut self) -> impl Iterator<Item = &mut Known> {
        let had = self.said.iter_mut().chain(self.saved_as.iter_mut());
        had.chain(self.told.iter_mut())
    }
}

#[derive(Debug)]
pub(super) enum Over {
    /// What the page said, or a text of the draft it took.
    Held(Known),
    /// What the place says, read apart from the draft.
    Place(Base),
}

/// A draft with nothing left to hold, which a page may still go on with.
#[derive(Debug, Clone)]
pub(super) struct Rest {
    pub draft: Draft,
    /// It was on the disk once, so it takes no new room.
    pub begun: bool,
}

/// Whether one more line can follow in the file of a draft.
fn takes(read: &Read, line: &[u8]) -> bool {
    let most = LITTLE.max(TIMES_ITS_WORDS * read.whole);
    read.clean && read.lines < LINES && read.bytes + line.len() as u64 <= most
}

/// Only of this run: every word is on the disk before it is answered. Each draft goes by its file.
#[derive(Default)]
pub(super) struct Live {
    open: HashMap<PathBuf, Read>,
    pages: HashMap<String, HashMap<PathBuf, Page>>,
    went: HashMap<(String, String), String>,
    rests: HashMap<PathBuf, Rest>,
    /// The prints each page with drafts was given all the text of, and after how many readings and drafts.
    reads: HashMap<String, HashMap<String, u64>>,
    turns: u64,
    waited: HashMap<PathBuf, Instant>,
    /// Those whose last words the device may not have yet.
    unsure: HashSet<PathBuf>,
}

/// Whether a text goes on from a draft, though it names the place: it has every line that one put, right after the same
/// line, and at most says more at the end of the last.
fn goes_on(given: &Known, text: &str) -> bool {
    let Some(base) = &given.base else {
        return false;
    };
    let said = |text: &'_ str| -> Vec<String> {
        let all = text.lines().map(str::trim).filter(|line| !line.is_empty());
        all.map(str::to_owned).collect()
    };
    let (from, _, put) = change(&base.text, &given.text);
    let to = from + put.len();
    let from = given.text[..from].rfind('\n').map_or(0, |at| at + 1);
    let to = given.text[to..]
        .find('\n')
        .map_or(given.text.len(), |at| to + at);
    let lines = said(&given.text[from..to]);
    let Some((last, whole)) = lines.split_last().filter(|_| !put.trim().is_empty()) else {
        return false;
    };
    let before = said(&given.text[..from]).pop();
    let all = said(text);
    let more = |line: &str| {
        let more = line.strip_prefix(last.as_str());
        more.is_some_and(|more| !more.starts_with(char::is_alphanumeric))
    };
    all.windows(lines.len()).enumerate().any(|(at, some)| {
        let above = at.checked_sub(1).map(|at| &all[at]);
        above == before.as_ref() && some.starts_with(whole) && more(&some[whole.len()])
    })
}

impl Live {
    fn page(&self, home: &Path, id: &str, writer: &str) -> Option<&Page> {
        self.pages.get(writer)?.get(&named(home, id))
    }

    /// What these words were written over: what the page said last, unless its print says it took another text since.
    pub fn over(&self, home: &Path, writer: &str, was: &Draft, said: &Holding<'_>) -> Option<Over> {
        let (print, place) = (said.print, said.base);
        let page = self.page(home, &was.id, writer);
        if let Some(known) = page.and_then(|page| page.knows(print)) {
            return Some(Over::Held(known.clone()));
        }
        // It goes on after a save, from words nobody knows.
        if page.is_some_and(|page| print.is_some_and(|print| page.goes_with(print))) {
            return None;
        }
        let Some(print) = print else {
            return was.base.clone().map(Over::Place);
        };
        // A print names one text alone, so it does not matter which page was given it.
        let at = named(home, &was.id);
        let mut told = self.pages.values().filter_map(|page| page.get(&at));
        let took = told.find_map(|page| page.told.iter().find(|one| one.print == print));
        let took = took.cloned().or_else(|| {
            let kept = Known::of(was);
            (kept.print == print).then_some(kept)
        });
        let place = || place.filter(|base| base.print == print).cloned();
        let given = || page.filter(|page| page.said.is_none())?.told.back();
        let given = || given().filter(|given| goes_on(given, said.text));
        took.or_else(|| given().cloned())
            .map(Over::Held)
            .or_else(|| place().map(Over::Place))
    }

    pub fn said(
        &mut self,
        home: &Path,
        writer: &str,
        said: Known,
        over: &Holding<'_>,
        now: &Draft,
    ) {
        let page = self.pages.entry(writer.to_owned()).or_default();
        let page = page.entry(named(home, &now.id)).or_default();
        page.print = over.print.map(str::to_owned);
        page.before.push_back(said.text.clone());
        while page.before.len() > TOLD {
            page.before.pop_front();
        }
        page.said = Some(said);
        page.closed = over.closed;
        page.told(Known::of(now));
    }

    pub fn told(&mut self, home: &Path, writer: &str, now: &Draft) {
        self.turns += 1;
        let page = self.pages.entry(writer.to_owned()).or_default();
        let page = page.entry(named(home, &now.id)).or_default();
        page.given = self.turns;
        page.told(Known::of(now));
    }

    /// What was under the last words of a page, for when their draft is gone.
    pub fn under(&self, home: &Path, id: &str, writer: &str) -> Option<Base> {
        self.page(home, id, writer)?.said.as_ref()?.base.clone()
    }

    /// The most careful of all who have it open: one page never saves what another asked to keep.
    pub fn closing(&self, home: &Path, id: &str, writer: &str, said: WhenClosed) -> WhenClosed {
        let at = named(home, id);
        let others = self.pages.iter().filter(|(who, _)| *who != writer);
        let others = others.filter_map(|(_, page)| page.get(&at));
        let asked = others
            .filter(|page| page.said.is_some())
            .map(|page| page.closed);
        asked.fold(said, WhenClosed::max)
    }

    pub fn landed(&mut self, home: &Path, id: &str, print: &str) {
        let at = named(home, id);
        for page in self.pages.values_mut().filter_map(|page| page.get_mut(&at)) {
            page.saved = Some(print.to_owned());
            if page.said.is_some() {
                page.hears(print);
            }
            for one in page.every() {
                if let Some(out) = one.out.take() {
                    one.base = Some(Base::of(&out));
                }
            }
        }
    }

    pub fn rest(&self, home: &Path, id: &str) -> Option<&Rest> {
        self.rests.get(&named(home, id))
    }

    pub fn resting<'a>(&'a self, home: &'a Path) -> impl Iterator<Item = &'a To> {
        let rests = self.rests.iter();
        rests.filter_map(move |(at, rest)| at.starts_with(home).then_some(&rest.draft.to))
    }

    pub fn rests(&mut self, home: &Path, draft: Draft, begun: bool) {
        self.rests
            .insert(named(home, &draft.id), Rest { draft, begun });
    }

    /// Which print a page was told its place reads by once its words landed.
    pub fn saved_by(&mut self, home: &Path, id: &str, writer: &str, print: &str) {
        let page = self.pages.entry(writer.to_owned()).or_default();
        let page = page.entry(named(home, id)).or_default();
        page.hears(print);
        page.saved = page.landed.clone();
    }

    pub fn told_by(&mut self, home: &Path, id: &str, writer: &str) -> Option<String> {
        let page = self.pages.get_mut(writer)?.get_mut(&named(home, id))?;
        let reads = self.reads.get(writer);
        let read = |print: &String| reads?.get(print).filter(|at| **at > page.given);
        let unread = page.saved.clone().filter(|print| read(print).is_none());
        if let Some(print) = unread.filter(|_| page.said.is_none()) {
            page.hears(&print);
        }
        // With nothing left to hold it never went out: its place stays under the print the page gave.
        page.saved.clone().or_else(|| page.print.clone())
    }

    pub fn landed_from(
        &self,
        home: &Path,
        writer: &str,
        to: &To,
        print: Option<&str>,
    ) -> Option<Option<Base>> {
        let pages = self.pages.get(writer)?.iter();
        let landed = pages.filter(|(at, page)| at.starts_with(home) && page.landed.is_some());
        let rests = landed.filter_map(|(at, page)| Some((page, self.rests.get(at)?)));
        let same = rests.filter(|(page, rest)| {
            let goes = print.is_none_or(|print| page.goes_with(print));
            rest.draft.to == *to && (goes || page.knows(print).is_some())
        });
        let (page, _) = same.max_by_key(|(_, rest)| rest.draft.at)?;
        let print = print.or(page.print.as_deref()).unwrap_or_default();
        Some(page.knows(Some(print)).map(|known| Base {
            print: print.to_owned(),
            ..Base::of(&known.text)
        }))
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

    /// The one a page means by that name: the one it took, whose print it gives, and if not its own, set apart from it.
    pub fn meant(
        &mut self,
        home: &Path,
        id: &str,
        writer: &str,
        print: Option<&str>,
    ) -> Result<String> {
        let own = self.gone_to(id, writer);
        if own == id {
            return Ok(own);
        }
        let named = self.read(home, id)?;
        if named.is_some_and(|one| print == Some(one.print().as_str())) {
            self.went.remove(&(writer.to_owned(), id.to_owned()));
            return Ok(id.to_owned());
        }
        Ok(own)
    }

    pub fn undone(&mut self, home: &Path, writer: &str, to: &To, print: &str) {
        let Some(pages) = self.pages.get_mut(writer) else {
            return;
        };
        let is = |print: &str, one: &Option<String>| one.as_deref() == Some(print);
        let over: Vec<PathBuf> = pages
            .iter()
            .filter(|(at, page)| at.starts_with(home) && is(print, &page.print))
            .filter(|(_, page)| page.landed.is_some() && !is(print, &page.landed))
            .map(|(at, _)| at.clone())
            .collect();
        for at in over {
            if self.rests.get(&at).is_some_and(|rest| rest.draft.to == *to) {
                self.rests.remove(&at);
                pages.remove(&at);
            }
        }
    }

    /// Not for words still held: a page that typed on through its save has its own under that print, not the place's.
    pub fn read_again(&mut self, home: &Path, writer: &str, print: &str) {
        let Some(pages) = self.pages.get_mut(writer) else {
            return;
        };
        self.turns += 1;
        let reads = self.reads.entry(writer.to_owned()).or_default();
        reads.insert(print.to_owned(), self.turns);
        let rests = &self.rests;
        let typed_on = |at: &PathBuf, page: &Page| page.said.is_some() && !rests.contains_key(at);
        let pages = pages.iter_mut().filter(|(at, _)| at.starts_with(home));
        for (_, page) in pages.filter(|(at, page)| !typed_on(at, page)) {
            if page.landed.as_deref() == Some(print) {
                page.landed = None;
                page.print.take_if(|had| had == print);
            }
        }
    }

    /// Whether what a place says now is a text that page said, which is from then on what is under its words.
    pub fn put(&mut self, home: &Path, id: &str, writer: &str, now: &Base) -> bool {
        let page = self.pages.get_mut(writer);
        let Some(page) = page.and_then(|pages| pages.get_mut(&named(home, id))) else {
            return false;
        };
        let says = as_read(&now.text);
        let is_its_own = page.before.iter().any(|one| as_read(one) == says);
        if let Some(said) = page.said.as_mut().filter(|_| is_its_own) {
            said.base = Some(now.clone());
        }
        is_its_own
    }

    /// The drafts these pages wrote in and no other has open, with what they last said and what was to become of it.
    pub fn left_open(&self, gone: impl Fn(&str) -> bool) -> Vec<(PathBuf, String, WhenClosed)> {
        let (gone, stay): (Vec<_>, Vec<_>) = self.pages.iter().partition(|(who, _)| gone(who));
        let open = |at: &PathBuf| {
            let mut pages = stay.iter().filter_map(|(_, pages)| pages.get(at));
            pages.any(|page| page.said.is_some())
        };
        let all = gone.iter().flat_map(|(_, pages)| pages.iter());
        all.filter(|(at, _)| !open(at))
            .filter_map(|(at, page)| {
                let said = page.said.as_ref()?.text.clone();
                Some((at.clone(), said, page.closed))
            })
            .collect()
    }

    /// Those these pages wrote in and no other page has open.
    pub fn closed(&mut self, gone: impl Fn(&str) -> bool) -> BTreeSet<PathBuf> {
        let pages: Vec<String> = self.pages.keys().filter(|who| gone(who)).cloned().collect();
        self.reads.retain(|who, _| !pages.contains(who));
        let mut left = BTreeSet::new();
        for (at, page) in pages
            .iter()
            .filter_map(|who| self.pages.remove(who))
            .flatten()
        {
            if self.unsure.remove(&at) {
                let _ = file::reached(&at);
            }
            if page.said.is_some() {
                left.insert(at);
            }
        }
        self.went.retain(|(who, _), _| !gone(who));
        let open = |at: &PathBuf| {
            let mut pages = self.pages.values().filter_map(|page| page.get(at));
            pages.any(|page| page.said.is_some())
        };
        left.retain(|at| !open(at));
        left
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
        let own = |live: &Self, one: &Draft| {
            let page = live.page(home, &one.id, writer);
            page.is_some_and(|page| page.said.is_some())
        };
        let mut all = self.every(home)?;
        all.retain(|one| {
            let reads = match (&one.base, said.base) {
                (Some(was), Some(now)) => was.text == now.text,
                _ => true,
            };
            one.to == *said.to && ((one.weaves() && !said.whole) || reads)
        });
        let at = all.iter().position(|one| own(self, one)).unwrap_or(0);
        Ok((!all.is_empty()).then(|| all.swap_remove(at)))
    }

    /// Whether that page already said what it holds under that name.
    pub fn has_said(&self, home: &Path, id: &str, writer: &str) -> bool {
        let page = self.page(home, id, writer);
        page.is_some_and(|page| page.said.is_some())
    }

    pub fn whole(&mut self, home: &Path, draft: &Draft) -> Result<()> {
        let read = file::whole(home, draft)?;
        self.opened(home, read);
        Ok(())
    }

    /// Whole, unless there is no room left for it. Words already begun have some that no new one takes, and what takes
    /// less than it did always fits.
    pub fn fitted(&mut self, home: &Path, draft: &Draft, begun: bool) -> Answer<()> {
        let bytes = file::headed(draft)?;
        let taken = file::taken(home, &draft.id)?;
        let (files, room) = match begun {
            true => (MOST, MOST_BYTES),
            false => (MOST - SPARE, MOST_BYTES - SPARE_BYTES),
        };
        let will = bytes.len() as u64;
        let is_new = taken.by_it == 0;
        if (is_new && taken.others >= files)
            || (will > taken.by_it && taken.by_others + will > room)
        {
            return Err(Refused::Full);
        }
        let read = file::put(home, draft, &bytes)?;
        self.opened(home, read);
        Ok(())
    }

    fn opened(&mut self, home: &Path, read: Read) {
        let at = named(home, &read.draft.id);
        self.open.insert(at.clone(), read);
        self.unsure.remove(&at);
        self.rests.remove(&at);
        self.waited.insert(at, Instant::now());
    }

    /// Only the change goes to the disk, unless more than the words moved or the file cannot take one more line.
    pub fn changed(&mut self, home: &Path, was: &Draft, now: &Draft) -> Answer<()> {
        let same_head = was.to == now.to
            && was.base == now.base
            && was.closed == now.closed
            && was.whole == now.whole
            && was.by == now.by;
        if same_head && was.text == now.text {
            return Ok(());
        }
        let at = named(home, &now.id);
        let line = file::typed(&was.text, now)?;
        let follows = self.open.get(&at).is_some_and(|read| takes(read, &line));
        if !same_head || !follows {
            return self.fitted(home, now, true);
        }
        let taken = file::taken(home, &now.id)?;
        if taken.by_others + taken.by_it + line.len() as u64 > MOST_BYTES {
            return self.fitted(home, now, true);
        }
        let wait = self
            .waited
            .get(&at)
            .is_none_or(|since| since.elapsed() >= DEVICE);
        Ok(self.followed(home, now, &line, wait)?)
    }

    pub fn sent(&mut self, home: &Path, held: Draft, sent: Sent) -> Result<()> {
        let line = file::sent(&sent, &held.text)?;
        // Words typed since the save was decided do not go with it.
        let (whole, words) = (sent.text == held.text, sent.text.clone());
        let now = Draft {
            sent: Some(sent),
            ..held
        };
        let at = named(home, &now.id);
        if self.open.get(&at).is_some_and(|read| takes(read, &line)) {
            self.followed(home, &now, &line, true)?;
        } else {
            self.whole(home, &now)?;
        }
        for page in self.pages.values_mut().filter_map(|page| page.get_mut(&at)) {
            for one in page.every() {
                let goes = whole || one.text == words;
                one.out = goes.then(|| one.text.clone());
            }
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
        self.forgotten(home, id);
        Ok(())
    }

    /// One already moved from there: a file of that name is by now what another hand wrote since.
    pub fn forgotten(&mut self, home: &Path, id: &str) {
        let at = named(home, id);
        self.open.remove(&at);
        self.waited.remove(&at);
        self.unsure.remove(&at);
        self.rests.remove(&at);
    }
}
