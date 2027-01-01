use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Mutex, PoisonError, RwLock};

use tisty_plugin::api::SERVED;
use tisty_plugin::approved;
use tisty_plugin::fences;
use tisty_plugin::manifest::Manifest;
use tisty_plugin::record::{Installed, RECORDS, Standing};

/// What the person approved of one plugin that this Tisty can open.
pub fn record(cache: &Path, id: &str) -> Option<Installed> {
    approved::record(cache, id).filter(|record| record.standing(SERVED) == Standing::Ready)
}

pub(crate) fn records(cache: &Path) -> Vec<Installed> {
    let Ok(entries) = std::fs::read_dir(cache.join(RECORDS)) else {
        return Vec::new();
    };
    let mut all: Vec<Installed> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != "json" {
                return None;
            }
            record(cache, path.file_stem()?.to_str()?)
        })
        .collect();
    all.sort_by(|one, other| one.id.cmp(&other.id));
    all
}

pub fn approved_manifest(cache: &Path, record: &Installed) -> Option<Manifest> {
    approved::package(cache, record).map(|(manifest, _)| manifest)
}

/// The package a call was let in with, for who reads its manifest once the call is under way.
#[derive(Debug, Clone)]
pub struct Package(Box<Installed>);

impl Package {
    pub fn of(record: &Installed) -> Self {
        Self(Box::new(record.clone()))
    }

    #[cfg(tisty_flag = "plugin_api_next")]
    pub fn id(&self) -> &str {
        &self.0.id
    }

    pub fn manifest(&self, cache: &Path) -> Option<Manifest> {
        approved_manifest(cache, &self.0)
    }

    /// The languages of the blocks it draws, with those of mermaid when it is who draws them.
    pub fn languages(&self, cache: &Path, drawer: Option<&str>) -> Option<Vec<String>> {
        let mut manifest = self.manifest(cache)?;
        match drawer == Some(self.0.id.as_str()) && claims_mermaid(&self.0, &manifest) {
            true => fences::spelled_out(&mut manifest.contributes),
            false => fences::withheld(&mut manifest.contributes),
        }
        let blocks = manifest.contributes.blocks.into_iter();
        Some(blocks.map(|one| one.language).collect())
    }
}

// Judged again each time it opens, by who reviewed the package approved, whatever let it in.
pub fn claims_mermaid(record: &Installed, manifest: &Manifest) -> bool {
    fences::claims(&manifest.contributes) && fences::may_claim(record.provenance, &manifest.api)
}

#[derive(Default)]
pub struct Approved {
    open: RwLock<HashMap<String, Installed>>,
    // The ones a list Tisty read anew closed: the person closes theirs one by one, before any list.
    fell: Mutex<BTreeSet<String>>,
}

impl Approved {
    // What the window opened is all the bridge answers for: a plugin no longer listed is closed.
    pub fn keep(&self, records: impl IntoIterator<Item = Installed>) {
        let fresh: HashMap<_, _> = records
            .into_iter()
            .filter(|record| record.standing(SERVED) == Standing::Ready)
            .map(|record| (record.id.clone(), record))
            .collect();
        let mut open = self.open.write().unwrap_or_else(PoisonError::into_inner);
        let mut fell = self.fell.lock().unwrap_or_else(PoisonError::into_inner);
        fell.extend(open.keys().cloned());
        fell.retain(|id| !fresh.contains_key(id));
        *open = fresh;
    }

    pub fn fell(&self, id: &str) -> bool {
        self.fell
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(id)
    }

    #[cfg(test)]
    pub fn open(&self, record: Installed) -> bool {
        if record.standing(SERVED) != Standing::Ready {
            return false;
        }
        self.open
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(record.id.clone(), record);
        true
    }

    pub fn renew(&self, record: Installed) {
        if record.standing(SERVED) != Standing::Ready {
            return self.close(&record.id);
        }
        let mut open = self.open.write().unwrap_or_else(PoisonError::into_inner);
        match open.get_mut(&record.id) {
            Some(kept) if record.is_as_judged(kept) => *kept = record,
            // Another package or level than the one judged when it opened: it waits to be judged again.
            Some(_) => drop(open.remove(&record.id)),
            None => {}
        }
    }

    // What changed in Settings while the packages were being read stands over what was read before. Read with the lock
    // held, so whoever writes a record after this one is read renews it after this too.
    pub fn catch_up(&self, read: impl Fn(&Installed) -> Option<Installed>) {
        let mut open = self.open.write().unwrap_or_else(PoisonError::into_inner);
        let mut fell = self.fell.lock().unwrap_or_else(PoisonError::into_inner);
        open.retain(|id, kept| match read(kept) {
            Some(now) if now.is_as_judged(kept) => {
                let ready = now.standing(SERVED) == Standing::Ready;
                *kept = now;
                ready
            }
            _ => {
                fell.insert(id.clone());
                false
            }
        });
    }

    /// The ones open now, Tisty's own among them.
    pub fn open_now(&self) -> Vec<String> {
        self.open
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .keys()
            .cloned()
            .collect()
    }

    // Every plugin but Tisty's own leaves at once; their ids tell the frames and the window what to let go of.
    pub fn close_community(&self) -> Vec<String> {
        let mut open = self.open.write().unwrap_or_else(PoisonError::into_inner);
        let mut closed: Vec<String> = open
            .extract_if(|_, record| !record.is_official())
            .map(|(id, _)| id)
            .collect();
        closed.sort();
        closed
    }

    pub fn close(&self, id: &str) {
        self.open
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
    }

    pub fn records(&self) -> Vec<Installed> {
        self.open
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect()
    }

    pub fn record(&self, id: &str) -> Option<Installed> {
        self.open
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .cloned()
    }

    pub fn is_open_as(&self, id: &str, still: impl FnOnce(&Installed) -> bool) -> bool {
        self.open
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .is_some_and(still)
    }
}
