use std::path::Path;

use tisty_share_proto::cloud::{CloudKey, Mark, mark_says};
use tisty_sync::{NAMED, SealedAs, Sealing, Trouble, Turn};

use crate::{Hitch, Remote, Seen};

const KEY_TURN: &str = "key-turn";

/// Which key of a cloud rules, from all that tells of it: its word, the marks up there and what this machine used
/// before. A provider may show what was there before and never what comes later, so whatever tells of a later key
/// stands; when the word does not fit with it, nothing is said and nothing gets done on it.
pub(crate) struct Ruling<'a> {
    remote: &'a dyn Remote,
    home: &'a Path,
    cloud: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rules {
    /// No key: once sealed again, it takes the one of this turn.
    NoKey {
        next: u32,
    },
    Key(u32),
}

fn sealed_with_another(cloud: &str) -> Hitch {
    Hitch::Barred(Trouble::Sealed(cloud.to_string()))
}

fn still_turning(cloud: &str) -> Hitch {
    Hitch::Barred(Trouble::Sealing(cloud.to_string()))
}

/// What is left of the copy a key done with sealed holds this back until it goes.
pub(crate) fn key_left(at: &str) -> Hitch {
    Hitch::Barred(Trouble::KeyLeft(at.to_string()))
}

fn named_in(text: &str) -> Option<SealedAs> {
    match tisty_sync::sealing_in(text) {
        Sealing::Sealed(said) => Some(said),
        Sealing::Plain | Sealing::Unsaid => None,
        Sealing::Copying(_) | Sealing::Closed => tisty_sync::sealed_in(text),
    }
}

fn fetched(remote: &dyn Remote) -> Result<Option<(Vec<u8>, Seen)>, Hitch> {
    let mut said = Vec::new();
    match remote.fetch(NAMED, 0, &mut said) {
        Ok(seen) => Ok(Some((said, seen))),
        Err(Hitch::Missing(_)) => Ok(None),
        Err(other) => Err(other),
    }
}

/// The word with its revision, or none for a place that has none.
pub(super) fn word(remote: &dyn Remote) -> Result<Option<(String, Seen)>, Hitch> {
    let Some((said, seen)) = fetched(remote)? else {
        return Ok(None);
    };
    let text = String::from_utf8(said).map_err(|e| Hitch::Broke(e.to_string()))?;
    Ok(Some((text, seen)))
}

impl<'a> Ruling<'a> {
    pub fn over(remote: &'a dyn Remote, home: &'a Path, cloud: &'a str) -> Self {
        Self {
            remote,
            home,
            cloud,
        }
    }

    pub fn rules(&self, text: &str) -> Result<Rules, Hitch> {
        let named = named_in(text);
        if named.as_ref().is_some_and(|said| said.cloud != self.cloud) {
            return Err(sealed_with_another(self.cloud));
        }
        let next = self.not_done_with(text)?;
        match named {
            None => Ok(Rules::NoKey { next }),
            Some(said) if said.turned == next => Ok(Rules::Key(next)),
            Some(_) => Err(sealed_with_another(self.cloud)),
        }
    }

    // An emptied cloud says no turn in its word and this machine keeps none, but the marks of the keys done with stay.
    fn not_done_with(&self, text: &str) -> Result<u32, Hitch> {
        let mut turned = tisty_sync::key_turn_in(text).max(key_turn(self.home, self.cloud));
        loop {
            crate::marks::within(self.cloud, turned)?;
            match crate::marks::read(self.remote, &crate::marks::at(turned))? {
                Some(found) if found.done_with() => turned += 1,
                _ => return Ok(turned),
            }
        }
    }

    /// False only for a key that will never be the one in use again; what cannot be told yet is an error.
    pub fn opens(&self, key: &CloudKey, text: Option<&str>) -> Result<bool, Hitch> {
        let next = self.not_done_with(text.unwrap_or_default())?;
        if key.turned() < next {
            return Ok(false);
        }
        let ours = SealedAs::of(self.cloud, key.turned());
        let said = text.is_none_or(|text| named_in(text).as_ref() == Some(&ours));
        match said && key.turned() == next {
            true => Ok(matches!(self.mark_of(key)?, Some(Mark::Holds))),
            false => Err(still_turning(self.cloud)),
        }
    }

    fn mark_of(&self, key: &CloudKey) -> Result<Option<Mark>, Hitch> {
        let found = crate::marks::read(self.remote, &crate::marks::at(key.turned()))?;
        Ok(found.map(|found| match &found.said {
            Some(said) => mark_says(key, self.cloud, said),
            None => Mark::Damaged,
        }))
    }

    /// Whether the mark of this key's folder is one only this key could make, and why not.
    pub fn holds(&self, key: &CloudKey) -> Result<(), Hitch> {
        let cloud = self.cloud.to_string();
        match self.mark_of(key)? {
            Some(Mark::Holds) => Ok(()),
            Some(Mark::OtherPhrase) => Err(Hitch::Barred(Trouble::OtherPhrase(cloud))),
            Some(Mark::Turned) => Err(sealed_with_another(self.cloud)),
            _ => Err(Hitch::Barred(Trouble::MarkDamaged(cloud))),
        }
    }

    /// One turning at a time: none starts until the copies of the keys before this turn are gone.
    pub fn cleaned_up(&self, turned: u32) -> Result<(), Hitch> {
        let folds = self.remote.limits().folds_case;
        for before in 0..turned {
            let there = self.remote.list(&crate::sealed::folder(before))?;
            if there
                .iter()
                .any(|one| crate::marks::left_over(&one.name, turned, folds).is_some())
            {
                return Err(key_left(self.cloud));
            }
        }
        Ok(())
    }

    /// Whether the word already says this turn or a later one, which no older word could.
    pub fn past(&self, turned: u32, text: &str) -> bool {
        tisty_sync::key_turn_in(text) >= turned
    }

    /// Says for good that every key before this turn is done with.
    pub fn retired(&self, turned: u32) -> Result<(), Hitch> {
        crate::marks::retired(self.remote, self.cloud, turned)
    }
}

/// The turn the place says it has reached, to empty it once its key is not turning: one no person makes says nothing,
/// and never stops the emptying.
pub(super) fn reached(remote: &dyn Remote) -> Result<u32, Hitch> {
    let said = fetched(remote)?.map_or_else(Vec::new, |(said, _)| said);
    let text = String::from_utf8_lossy(&said);
    if tisty_sync::turn_in(&text) == Some(Turn::Rekey) {
        return Err(still_turning(NAMED));
    }
    let turned = tisty_sync::key_turn_in(&text);
    Ok(crate::marks::within(NAMED, turned).map_or(0, |()| turned))
}

/// Whatever the provider shows, a machine that has used one key of a cloud never goes back to an earlier one.
pub(super) fn may_use(home: &Path, sealed: &SealedAs) -> bool {
    sealed.turned >= key_turn(home, &sealed.cloud)
}

/// The last turn of this cloud's key that this machine used, kept apart from the index, which starts over now and then.
pub fn key_turn(home: &Path, cloud: &str) -> u32 {
    std::fs::read_to_string(home.join(KEY_TURN))
        .ok()
        .map(|said| SealedAs::read(said.trim()))
        .filter(|used| used.cloud == cloud)
        .map_or(0, |used| used.turned)
}

/// From here on this machine never uses a key before this one.
pub fn used(home: &Path, sealed: &SealedAs) -> Result<(), Hitch> {
    if sealed.turned <= key_turn(home, &sealed.cloud) {
        return Ok(());
    }
    let broke = |e: String| Hitch::Broke(e);
    std::fs::create_dir_all(home).map_err(|e| broke(e.to_string()))?;
    tisty_core::store::write_atomic(&home.join(KEY_TURN), sealed.word().as_bytes())
        .map_err(|e| broke(e.to_string()))
}
