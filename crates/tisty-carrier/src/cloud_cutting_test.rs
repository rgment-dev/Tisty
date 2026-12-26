use std::path::Path;

use super::*;

type Watching = Box<dyn Fn(&Fake, Did<'_>) + Send + Sync>;

// What a machine just did up there, with what the file held before it went.
pub(super) enum Did<'a> {
    Put(&'a str),
    Deleted(&'a str, Vec<u8>),
}

// Cuts one call of the machines and none of the test's own reads, and shows a test every write of theirs.
pub(super) struct Cutting {
    fake: Arc<Fake>,
    left: std::sync::Mutex<std::collections::VecDeque<bool>>,
    calls: std::sync::atomic::AtomicUsize,
    most: std::sync::atomic::AtomicUsize,
    watching: Option<Watching>,
    // The words there were, and how many reads still get which of them, counted back from the last.
    words_before: std::sync::Mutex<Vec<(Vec<u8>, crate::Seen)>>,
    behind: std::sync::Mutex<(usize, usize)>,
}

impl Cutting {
    pub(super) fn over(fake: &Arc<Fake>) -> Arc<Self> {
        Self::made(fake, None)
    }

    pub(super) fn watched_by(fake: &Arc<Fake>, watching: Watching) -> Arc<Self> {
        Self::made(fake, Some(watching))
    }

    fn made(fake: &Arc<Fake>, watching: Option<Watching>) -> Arc<Self> {
        Arc::new(Self {
            fake: fake.clone(),
            left: Default::default(),
            calls: Default::default(),
            most: usize::MAX.into(),
            watching,
            words_before: Default::default(),
            behind: Default::default(),
        })
    }

    pub(super) fn cut_after(&self, passing: usize) {
        let mut left = self.left.lock().unwrap();
        left.extend(std::iter::repeat_n(false, passing));
        left.push_back(true);
    }

    // As a provider that answers from a copy not yet up to date.
    pub(super) fn word_behind(&self, reads: usize) {
        self.word_from(1, reads);
    }

    pub(super) fn word_from(&self, changes_ago: usize, reads: usize) {
        *self.behind.lock().unwrap() = (changes_ago, reads);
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

    fn gate(&self) -> Result<(), Hitch> {
        let calls = self
            .calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        assert!(
            calls < self.most.load(std::sync::atomic::Ordering::Relaxed),
            "the provider is asked without end"
        );
        match self.left.lock().unwrap().pop_front() {
            Some(true) => Err(Hitch::Unreachable(None, "cut".into())),
            _ => Ok(()),
        }
    }

    fn show(&self, did: Did<'_>) {
        if let Some(watching) = &self.watching {
            watching(&self.fake, did);
        }
    }
}

impl Remote for Cutting {
    fn limits(&self) -> crate::Limits {
        self.fake.limits()
    }

    fn list(&self, under: &str) -> Result<Vec<crate::Seen>, Hitch> {
        self.gate()?;
        self.fake.list(under)
    }

    fn fetch(
        &self,
        name: &str,
        from: u64,
        into: &mut dyn std::io::Write,
    ) -> Result<crate::Seen, Hitch> {
        self.gate()?;
        if let Some((body, seen)) = self.stale(name) {
            into.write_all(&body)
                .map_err(|e| Hitch::Broke(e.to_string()))?;
            return Ok(seen);
        }
        self.fake.fetch(name, from, into)
    }

    fn put(&self, name: &str, from: &Path, expect: Expect) -> Result<crate::Seen, Hitch> {
        self.gate()?;
        self.word_going(name);
        let seen = self.fake.put(name, from, expect)?;
        self.show(Did::Put(name));
        Ok(seen)
    }

    fn delete(&self, name: &str, expect: Option<&str>) -> Result<(), Hitch> {
        self.gate()?;
        self.word_going(name);
        let mut held = Vec::new();
        let _ = self.fake.fetch(name, 0, &mut held);
        self.fake.delete(name, expect)?;
        self.show(Did::Deleted(name, held));
        Ok(())
    }

    fn hash_of(&self, local: &Path) -> std::io::Result<String> {
        self.fake.hash_of(local)
    }

    fn renamed(&self, from: &str, to: &str) -> Result<(), Hitch> {
        self.gate()?;
        self.fake.renamed(from, to)?;
        self.show(Did::Put(to));
        Ok(())
    }

    fn about(&self, name: &str) -> Result<Option<crate::Seen>, Hitch> {
        self.gate()?;
        if let Some((_, seen)) = self.stale(name) {
            return Ok(Some(seen));
        }
        self.fake.about(name)
    }

    fn changes(&self, since: Option<&str>) -> Result<crate::Changes, Hitch> {
        self.gate()?;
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
