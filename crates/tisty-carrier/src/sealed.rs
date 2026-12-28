use std::io::Write;
use std::path::Path;

use tisty_share_proto::cloud::{CloudKey, Mark, Unsealed, mark, mark_says, open, seal};
use tisty_sync::{MARKER, NAMED, STORE, SealedAs};

use crate::marks::{self, Found, MARK};
use crate::{Changes, Expect, Hitch, Limits, Remote, Seen, Watch};

const INSIDE: &str = "sealed";

/// What a sealed root reads, or none for one in the clear.
pub(crate) fn reading(root: &str) -> Option<SealedAs> {
    root.strip_prefix(INSIDE)?
        .strip_prefix(':')
        .map(SealedAs::read)
}

/// Each key seals in a folder of its own, so the one before stays whole until the next holds everything.
pub(crate) fn folder(turned: u32) -> String {
    SealedAs::of(INSIDE, turned).word()
}

pub(crate) fn is_folder(name: &str) -> bool {
    SealedAs::read(name).cloud == INSIDE
}

pub(crate) fn stays_plain(name: &str, folds: bool) -> bool {
    let same = |one: &str| crate::remote::same_name(folds, one, name);
    [
        NAMED,
        tisty_core::moved::NAMED,
        &format!("{STORE}/{MARKER}"),
    ]
    .into_iter()
    .any(same)
}
const HEADER: u64 = 24;
const TAG: u64 = 16;
const BLOCK: u64 = 64 * 1024;

pub struct Sealed<R> {
    inner: R,
    key: CloudKey,
    cloud: String,
    turned: u32,
    folder: String,
    root: String,
}

/// What came of reading a sealed file: `Damaged` came whole from the provider and still does not open with its key.
pub(crate) enum Opened {
    Whole(Seen),
    Damaged(Seen, Unsealed),
}

fn broke(e: impl ToString) -> Hitch {
    Hitch::Broke(e.to_string())
}

fn named_back(hitch: Hitch, inner: &str, name: &str) -> Hitch {
    match hitch {
        Hitch::Missing(one) if one == inner => Hitch::Missing(name.to_string()),
        Hitch::Changed(one) if one == inner => Hitch::Changed(name.to_string()),
        other => other,
    }
}

#[cfg(test)]
pub(crate) fn sealed_len(plain: u64) -> u64 {
    HEADER + plain + TAG * plain.div_ceil(BLOCK).max(1)
}

fn plain_room(sealed: u64) -> u64 {
    let body = sealed.saturating_sub(HEADER);
    (body / (BLOCK + TAG)) * BLOCK + (body % (BLOCK + TAG)).saturating_sub(TAG)
}

pub(crate) fn plain_len(sealed: u64) -> Option<u64> {
    let body = sealed.checked_sub(HEADER)?;
    let (full, rest) = (body / (BLOCK + TAG), body % (BLOCK + TAG));
    match (full, rest) {
        (0, rest) if rest < TAG => None,
        (_, 0) => Some(full * BLOCK),
        (_, rest) if rest < TAG => None,
        (_, rest) => Some(full * BLOCK + rest - TAG),
    }
}

/// Whether what lies here is what the provider says it holds, by its length and by its hash where it tells one.
pub(crate) fn came_whole(remote: &dyn Remote, told: &Seen, at: &Path) -> Result<bool, Hitch> {
    let long = std::fs::metadata(at).map_err(broke)?.len() == told.bytes;
    Ok(long && (told.hash.is_empty() || remote.hash_of(at).map_err(broke)? == told.hash))
}

impl<R: Remote> Sealed<R> {
    /// Only with the key the signed log names for this cloud, so a phrase the log never chose cannot read or mark it.
    pub fn opened(inner: R, key: CloudKey, cloud: &str, named: &str) -> Option<Self> {
        // A word with a turn behind it is not a cloud's id, and the first key would be let in under it.
        let bare = SealedAs::read(cloud).turned == 0;
        (bare && key.named_for(cloud) == named).then(|| Self::new(inner, key, cloud))
    }

    pub(crate) fn new(inner: R, key: CloudKey, cloud: impl Into<String>) -> Self {
        let turned = key.turned();
        Self::at_turn(inner, key, cloud, turned)
    }

    /// Another key's folder, to list it and take it away: what is inside opens only with its own.
    pub(crate) fn at_turn(inner: R, key: CloudKey, cloud: impl Into<String>, turned: u32) -> Self {
        let cloud = cloud.into();
        let word = SealedAs::of(cloud.as_str(), turned).word();
        Self {
            inner,
            key,
            turned,
            folder: folder(turned),
            root: format!("{INSIDE}:{word}"),
            cloud,
        }
    }

    fn mark_at(&self) -> String {
        marks::at(self.turned)
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn inner(&self) -> &R {
        &self.inner
    }

    pub fn marked(&self) -> Result<Option<Mark>, Hitch> {
        let found = marks::read(&self.inner, &self.mark_at())?;
        Ok(found.map(|found| self.says(&found)))
    }

    fn says(&self, found: &Found) -> Mark {
        match &found.said {
            Some(said) => mark_says(&self.key, &self.cloud, said),
            None => Mark::Damaged,
        }
    }

    pub fn unmark(&self) -> Result<(), Hitch> {
        marks::taken_down(&self.inner, &self.mark_at()).map(|_| ())
    }

    // A put that lost the race to another machine reads back whichever mark won.
    // The app builds this only with the key the signed log names for this cloud, so a mark that says nothing is written again.
    pub fn mark_it(&self) -> Result<(), Hitch> {
        let at = self.mark_at();
        let found = marks::read(&self.inner, &at)?;
        let said = found.as_ref().map(|found| self.says(found));
        if !matches!(said, None | Some(Mark::Damaged)) {
            return self.mark_holds(said);
        }
        let mark = mark(&self.key, &self.cloud).ok_or_else(|| broke("no way to mark the cloud"))?;
        match marks::changed(&self.inner, &at, found.as_ref(), Some(&mark)) {
            Ok(()) | Err(Hitch::Changed(_)) => {}
            Err(other) => return Err(other),
        }
        match self.marked()? {
            None if found.is_none() => Err(broke("the mark could not be read back")),
            said => self.mark_holds(said),
        }
    }

    fn damaged(&self) -> Hitch {
        Hitch::Barred(tisty_sync::Trouble::MarkDamaged(self.root.clone()))
    }

    fn none_before_in_use(&self) -> Result<(), Hitch> {
        for before in 0..self.turned {
            if marks::read(&self.inner, &marks::at(before))?.is_some_and(|one| one.done_with()) {
                continue;
            }
            let there = self.inner.list(&folder(before))?;
            let left =
                |one: &Seen| marks::left_over(&one.name, self.turned, self.folds()).is_some();
            if there.iter().any(left) {
                return Err(match self.inner.about(tisty_sync::NAMED)? {
                    Some(_) => crate::cloud::ruling::key_left(&self.root),
                    None => Hitch::Barred(tisty_sync::Trouble::Wordless(self.root.clone())),
                });
            }
        }
        Ok(())
    }

    fn mark_holds(&self, said: Option<Mark>) -> Result<(), Hitch> {
        let at = || self.root.clone();
        match said {
            Some(Mark::Holds) => Ok(()),
            Some(Mark::OtherPhrase) => Err(Hitch::Barred(tisty_sync::Trouble::OtherPhrase(at()))),
            Some(Mark::Turned) => Err(Hitch::Barred(tisty_sync::Trouble::Sealed(at()))),
            Some(Mark::Newer) => Err(Hitch::Barred(tisty_sync::Trouble::Shape(at()))),
            _ => Err(self.damaged()),
        }
    }

    pub(crate) fn is_mark(&self, name: &str) -> bool {
        self.same(name, &self.mark_at())
    }

    fn folds(&self) -> bool {
        self.inner.limits().folds_case
    }

    fn same(&self, one: &str, other: &str) -> bool {
        crate::remote::same_name(self.folds(), one, other)
    }

    fn is_clear(&self, name: &str) -> bool {
        stays_plain(name, self.folds())
    }

    fn reserved(&self, name: &str) -> Result<(), Hitch> {
        match self.same(name, MARK) {
            true => Err(broke("that name is the mark of a sealed cloud")),
            false => Ok(()),
        }
    }

    fn placed(&self, name: &str) -> String {
        match self.is_clear(name) {
            true => name.to_string(),
            false => format!("{}/{name}", self.folder),
        }
    }

    fn bound(&self, name: &str) -> String {
        crate::remote::keyed(self.folds(), name)
    }

    fn shown(&self, name: &str) -> Option<String> {
        if self.is_clear(name) {
            return Some(crate::remote::folded(name));
        }
        let (top, inside) = name.split_once('/')?;
        (self.same(top, &self.folder)
            && !inside.is_empty()
            && !self.same(inside, MARK)
            && !self.is_clear(inside))
        .then(|| inside.to_string())
    }

    fn held_as(&self, one: &Seen, asked: &str) -> String {
        self.shown(&one.name).unwrap_or_else(|| asked.to_string())
    }

    fn seen(&self, one: Seen, name: &str, hash: String) -> Seen {
        match self.is_clear(name) {
            true => Seen {
                name: name.to_string(),
                ..one
            },
            false => Seen {
                name: name.to_string(),
                bytes: plain_len(one.bytes).unwrap_or(one.bytes),
                hash,
                revision: one.revision,
            },
        }
    }

    fn listed(&self, many: Vec<Seen>) -> Vec<Seen> {
        many.into_iter()
            .filter_map(|one| {
                let name = self.shown(&one.name)?;
                Some(self.seen(one, &name, String::new()))
            })
            .collect()
    }

    /// Everything here but what no sealed file could weigh, and those apart: a damaged one stands for nothing.
    pub(crate) fn list_sound(&self) -> Result<(Vec<Seen>, Vec<Seen>), Hitch> {
        let sound = |one: &Seen| self.is_clear(&one.name) || plain_len(one.bytes).is_some();
        let (sound, damaged): (Vec<_>, Vec<_>) = self.inner.list("")?.into_iter().partition(sound);
        Ok((self.listed(sound), self.listed(damaged)))
    }

    pub(crate) fn opened_from(
        &self,
        name: &str,
        from: u64,
        into: &mut dyn Write,
    ) -> Result<Opened, Hitch> {
        self.reserved(name)
            .map_err(|_| Hitch::Missing(name.to_string()))?;
        let inner = self.placed(name);
        let (cipher, plain) = (crate::temp::Temp::new(), crate::temp::Temp::new());
        let mut to = cipher.create().map_err(broke)?;
        let got = self.inner.fetch(&inner, 0, &mut to);
        drop(to);
        let got = got.map_err(|e| named_back(e, &inner, name))?;
        if plain_len(got.bytes).is_some_and(|len| from > len) {
            return Err(broke(format!("{name} was asked for past its end")));
        }
        let mut from_cipher = std::fs::File::open(&cipher.0).map_err(broke)?;
        let mut to_plain = plain.create().map_err(broke)?;
        let opened = open(
            &self.key,
            &self.cloud,
            &self.bound(name),
            &mut from_cipher,
            &mut to_plain,
        );
        drop(to_plain);
        match opened {
            Ok(_) => {}
            Err(why @ (Unsealed::Foreign | Unsealed::Refused))
                if came_whole(&self.inner, &got, &cipher.0)? =>
            {
                return Ok(Opened::Damaged(got, why));
            }
            Err(why) => return Err(broke(format!("{name} does not open: {why}"))),
        }
        let hash = self.inner.hash_of(&plain.0).map_err(broke)?;
        let mut read = std::fs::File::open(&plain.0).map_err(broke)?;
        std::io::Seek::seek(&mut read, std::io::SeekFrom::Start(from)).map_err(broke)?;
        std::io::copy(&mut read, into).map_err(broke)?;
        let there = self.held_as(&got, name);
        Ok(Opened::Whole(self.seen(got, &there, hash)))
    }

    fn within(&self, under: &str) -> Result<Vec<Seen>, Hitch> {
        let under = under.trim_matches('/');
        if under.is_empty() {
            return Ok(self.listed(self.inner.list("")?));
        }
        let mut seen = self.listed(self.inner.list(&format!("{}/{under}", self.folder))?);
        if under == STORE {
            let id = format!("{STORE}/{MARKER}");
            seen.extend(self.inner.about(&id)?.map(|one| {
                let name = self.held_as(&one, &id);
                self.seen(one, &name, String::new())
            }));
        }
        Ok(seen)
    }
}

impl<R: Remote> Remote for Sealed<R> {
    fn limits(&self) -> Limits {
        let mut limits = self.inner.limits();
        limits.most_per_file = plain_room(limits.most_per_file);
        limits
    }

    fn list(&self, under: &str) -> Result<Vec<Seen>, Hitch> {
        self.within(under)
    }

    fn fetch(&self, name: &str, from: u64, into: &mut dyn Write) -> Result<Seen, Hitch> {
        if self.is_clear(name) {
            return self.inner.fetch(name, from, into);
        }
        match self.opened_from(name, from, into)? {
            Opened::Whole(seen) => Ok(seen),
            Opened::Damaged(_, why) => Err(broke(format!("{name} does not open: {why}"))),
        }
    }

    fn put(&self, name: &str, from: &Path, expect: Expect) -> Result<Seen, Hitch> {
        if self.is_clear(name) {
            return self.inner.put(name, from, expect);
        }
        self.reserved(name)?;
        let inner = self.placed(name);
        let (cipher, snapshot) = (crate::temp::Temp::new(), crate::temp::Temp::new());
        let mut source = std::fs::File::open(from).map_err(broke)?;
        let mut copy = snapshot.create().map_err(broke)?;
        std::io::copy(&mut source, &mut copy).map_err(broke)?;
        drop(copy);
        let mut plain = std::fs::File::open(&snapshot.0).map_err(broke)?;
        let mut to = cipher.create().map_err(broke)?;
        seal(
            &self.key,
            &self.cloud,
            &self.bound(name),
            &mut plain,
            &mut to,
        )
        .map_err(broke)?;
        drop(to);
        let there = self
            .inner
            .put(&inner, &cipher.0, expect)
            .map_err(|e| named_back(e, &inner, name))?;
        if !there.hash.is_empty() && self.inner.hash_of(&cipher.0).map_err(broke)? != there.hash {
            return Err(broke(format!(
                "{name} did not reach the provider as sealed"
            )));
        }
        let hash = self.inner.hash_of(&snapshot.0).map_err(broke)?;
        let held = self.held_as(&there, name);
        Ok(self.seen(there, &held, hash))
    }

    fn delete(&self, name: &str, expect: Option<&str>) -> Result<(), Hitch> {
        self.reserved(name)?;
        let inner = self.placed(name);
        self.inner
            .delete(&inner, expect)
            .map_err(|e| named_back(e, &inner, name))
    }

    fn hash_of(&self, local: &Path) -> std::io::Result<String> {
        self.inner.hash_of(local)
    }

    fn about(&self, name: &str) -> Result<Option<Seen>, Hitch> {
        if self.reserved(name).is_err() {
            return Ok(None);
        }
        let inner = self.placed(name);
        Ok(self
            .inner
            .about(&inner)
            .map_err(|e| named_back(e, &inner, name))?
            .map(|one| {
                let held = self.held_as(&one, name);
                self.seen(one, &held, String::new())
            }))
    }

    fn changes(&self, since: Option<&str>) -> Result<Changes, Hitch> {
        Ok(match self.inner.changes(since)? {
            Changes::Whole { seen, cursor } => Changes::Whole {
                seen: self.listed(seen),
                cursor,
            },
            Changes::Since {
                changed,
                gone,
                cursor,
            } => Changes::Since {
                changed: self.listed(changed),
                gone: gone.iter().filter_map(|name| self.shown(name)).collect(),
                cursor,
            },
        })
    }

    fn hears(&self, since: &str) -> Option<Box<dyn Watch>> {
        self.inner.hears(since)
    }

    fn room(&self) -> Result<Option<u64>, Hitch> {
        self.inner.room()
    }

    fn spent_beyond(&self) -> u64 {
        self.inner.spent_beyond()
    }

    fn moved_on(&self) {
        self.inner.moved_on();
    }

    fn root(&self) -> &str {
        &self.root
    }

    // The keys before are said done with first: with its word not up yet, or lost, a place born with a later key would be
    // taken for one of theirs.
    fn mark_up(&self) -> Result<(), Hitch> {
        if self.turned > 0 {
            match self.marked()? {
                Some(Mark::Holds) => {}
                None | Some(Mark::Damaged) => self.none_before_in_use()?,
                said => return self.mark_holds(said),
            }
            marks::retired(&self.inner, &self.cloud, self.turned)?;
        }
        self.mark_it()
    }

    fn other_keys_emptied(&self, turned: u32) -> Result<usize, Hitch> {
        let turned = turned.max(self.key.turned());
        let all = self.inner.list("")?;
        let folds = self.folds();
        if all
            .iter()
            .any(|one| marks::left_over(&one.name, turned, folds).is_some())
        {
            return Err(crate::cloud::ruling::key_left(&self.root));
        }
        marks::retired(&self.inner, &self.cloud, turned)?;
        let mut gone = 0;
        for one in all {
            let others = one
                .name
                .split_once('/')
                .is_some_and(|(top, _)| is_folder(top) && !self.same(top, &self.folder));
            if !others {
                continue;
            }
            if marks::is_one(&one.name) {
                gone += usize::from(marks::taken_down(&self.inner, &one.name)?);
                continue;
            }
            match self.inner.delete(&one.name, None) {
                Ok(()) | Err(Hitch::Missing(_)) => gone += 1,
                Err(other) => return Err(other),
            }
        }
        Ok(gone)
    }

    fn beneath(&self) -> Option<&dyn Remote> {
        Some(&self.inner)
    }

    // Read twice, in case it was the way here and not the file.
    fn damaged(&self, one: &Seen) -> Result<bool, Hitch> {
        if self.is_clear(&one.name) {
            return Ok(false);
        }
        for _ in 0..2 {
            match self.opened_from(&one.name, 0, &mut std::io::sink())? {
                Opened::Damaged(got, _) if got.revision == one.revision => {}
                _ => return Ok(false),
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
#[path = "sealed_test.rs"]
mod tests;
