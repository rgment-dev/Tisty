use std::path::Path;

use super::*;

type Watching = Arc<dyn Fn(&Fake, Did<'_>) + Send + Sync>;
type Words = Arc<std::sync::Mutex<Vec<(Vec<u8>, crate::Seen)>>>;

// What a machine just did up there, with what the file held before it went.
pub(super) enum Did<'a> {
    Put(&'a str),
    Deleted(&'a str, Vec<u8>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Goes {
    Through,
    Cut,
    // Done up there, and the machine never hears that it was.
    Unheard,
    // Only half of a sealed file comes or goes, and nobody says so.
    Short,
}

// Cuts one call of the machines and none of the test's own reads, and shows a test every write of theirs.
pub(super) struct Cutting {
    fake: Arc<Fake>,
    left: std::sync::Mutex<std::collections::VecDeque<Goes>>,
    calls: std::sync::atomic::AtomicUsize,
    most: std::sync::atomic::AtomicUsize,
    watching: Option<Watching>,
    // The words there were, and how many reads still get which of them, counted back from the last.
    words_before: Words,
    behind: std::sync::Mutex<(usize, usize)>,
}

impl Cutting {
    pub(super) fn over(fake: &Arc<Fake>) -> Arc<Self> {
        Self::made(fake, None, Words::default())
    }

    pub(super) fn watched_by(fake: &Arc<Fake>, watching: Watching) -> Arc<Self> {
        Self::made(fake, Some(watching), Words::default())
    }

    // Another machine's way to the same place, cut and behind on its own.
    pub(super) fn beside(&self) -> Arc<Self> {
        Self::made(&self.fake, self.watching.clone(), self.words_before.clone())
    }

    fn made(fake: &Arc<Fake>, watching: Option<Watching>, words_before: Words) -> Arc<Self> {
        Arc::new(Self {
            fake: fake.clone(),
            left: Default::default(),
            calls: Default::default(),
            most: usize::MAX.into(),
            watching,
            words_before,
            behind: Default::default(),
        })
    }

    pub(super) fn cut_after(&self, passing: usize) {
        self.ends_after(passing, Goes::Cut);
    }

    pub(super) fn ends_after(&self, passing: usize, how: Goes) {
        let mut left = self.left.lock().unwrap();
        left.extend(std::iter::repeat_n(Goes::Through, passing));
        left.push_back(how);
    }

    // As a provider that answers from a copy not yet up to date.
    pub(super) fn word_behind(&self, reads: usize) {
        self.word_from(1, reads);
    }

    pub(super) fn word_from(&self, changes_ago: usize, reads: usize) {
        *self.behind.lock().unwrap() = (changes_ago, reads);
    }

    // No provider is behind for as long as this, so no earlier word is ever shown again.
    pub(super) fn caught_up(&self) {
        self.word_behind(0);
        self.words_before.lock().unwrap().clear();
    }

    fn stale(&self, name: &str) -> Option<(Vec<u8>, crate::Seen)> {
        if name != tisty_sync::NAMED {
            return None;
        }
        let mut behind = self.behind.lock().unwrap();
        let words = self.words_before.lock().unwrap();
        let before = words.get(words.len().checked_sub(behind.0)?)?.clone();
        behind.1 = behind.1.checked_sub(1)?;
        Some(before)
    }

    fn word_going(&self, name: &str) {
        if name != tisty_sync::NAMED {
            return;
        }
        let mut held = Vec::new();
        if let Ok(seen) = self.fake.fetch(name, 0, &mut held) {
            self.words_before.lock().unwrap().push((held, seen));
        }
    }

    // Past this many calls a machine is taken for one that never ends.
    pub(super) fn at_most(&self, calls: usize) {
        self.most.store(calls, std::sync::atomic::Ordering::Relaxed);
    }

    pub(super) fn calls(&self) -> usize {
        self.calls.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn heard(&self) -> Result<(), Hitch> {
        self.gate().map(|_| ())
    }

    fn gate(&self) -> Result<Goes, Hitch> {
        let calls = self
            .calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        assert!(
            calls < self.most.load(std::sync::atomic::Ordering::Relaxed),
            "the provider is asked without end"
        );
        match self.left.lock().unwrap().pop_front() {
            Some(Goes::Cut) => Err(cut()),
            Some(goes) => Ok(goes),
            None => Ok(Goes::Through),
        }
    }

    fn show(&self, did: Did<'_>) {
        if let Some(watching) = &self.watching {
            watching(&self.fake, did);
        }
    }
}

fn cut() -> Hitch {
    Hitch::Unreachable(None, "cut".into())
}

fn told<T>(goes: Goes, done: T) -> Result<T, Hitch> {
    match goes {
        Goes::Unheard => Err(cut()),
        _ => Ok(done),
    }
}

impl Remote for Cutting {
    fn limits(&self) -> crate::Limits {
        self.fake.limits()
    }

    fn list(&self, under: &str) -> Result<Vec<crate::Seen>, Hitch> {
        self.heard()?;
        self.fake.list(under)
    }

    fn fetch(
        &self,
        name: &str,
        from: u64,
        into: &mut dyn std::io::Write,
    ) -> Result<crate::Seen, Hitch> {
        let goes = self.gate()?;
        if goes == Goes::Short && name.starts_with("sealed") {
            self.fake.truncate_next(1);
        }
        if let Some((body, seen)) = self.stale(name) {
            into.write_all(&body)
                .map_err(|e| Hitch::Broke(e.to_string()))?;
            return Ok(seen);
        }
        self.fake.fetch(name, from, into)
    }

    fn put(&self, name: &str, from: &Path, expect: Expect) -> Result<crate::Seen, Hitch> {
        let goes = self.gate()?;
        self.word_going(name);
        let seen = match goes == Goes::Short && name.starts_with("sealed") {
            true => {
                let said = std::fs::read(from).unwrap();
                let half = tempfile::NamedTempFile::new().unwrap();
                std::fs::write(half.path(), &said[..said.len() / 2]).unwrap();
                self.fake.put(name, half.path(), expect)?
            }
            false => self.fake.put(name, from, expect)?,
        };
        self.show(Did::Put(name));
        told(goes, seen)
    }

    fn delete(&self, name: &str, expect: Option<&str>) -> Result<(), Hitch> {
        let goes = self.gate()?;
        self.word_going(name);
        let mut held = Vec::new();
        let _ = self.fake.fetch(name, 0, &mut held);
        self.fake.delete(name, expect)?;
        self.show(Did::Deleted(name, held));
        told(goes, ())
    }

    fn hash_of(&self, local: &Path) -> std::io::Result<String> {
        self.fake.hash_of(local)
    }

    fn renamed(&self, from: &str, to: &str) -> Result<(), Hitch> {
        self.heard()?;
        self.fake.renamed(from, to)?;
        self.show(Did::Put(to));
        Ok(())
    }

    fn about(&self, name: &str) -> Result<Option<crate::Seen>, Hitch> {
        self.heard()?;
        if let Some((_, seen)) = self.stale(name) {
            return Ok(Some(seen));
        }
        self.fake.about(name)
    }

    fn changes(&self, since: Option<&str>) -> Result<crate::Changes, Hitch> {
        self.heard()?;
        self.fake.changes(since)
    }

    fn hears(&self, since: &str) -> Option<Box<dyn crate::Watch>> {
        self.fake.hears(since)
    }

    fn lends(&self, name: &str) -> Result<Option<String>, Hitch> {
        self.fake.lends(name)
    }

    fn room(&self) -> Result<Option<u64>, Hitch> {
        self.fake.room()
    }

    fn spent_beyond(&self) -> u64 {
        self.fake.spent_beyond()
    }

    fn moved_on(&self) {
        self.fake.moved_on();
    }

    fn root(&self) -> &str {
        self.fake.root()
    }

    fn mark_up(&self) -> Result<(), Hitch> {
        self.fake.mark_up()
    }

    fn other_keys_emptied(&self, turned: u32) -> Result<usize, Hitch> {
        self.fake.other_keys_emptied(turned)
    }
}
