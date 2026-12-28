use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use tisty_core::witness::{self, Fact, channel};
use tisty_sync::{Sealing, Trouble, Turn};

use super::super::budget::{Class, Metered};
use super::super::ruling;
use super::super::shelf::flat_name;
use super::{Turning, Twin, broke, deleted, twinned, twins};
use crate::sealed::{Opened, came_whole, folder, is_folder};
use crate::{Expect, Hitch, Remote, Seen};

const DAMAGED: &str = "damaged";
const EARLIER: &str = "earlier";
// Past this it is no longer a file gone wrong but the key or the provider, and nothing is set aside.
const DAMAGED_AT_MOST: usize = 20;

/// Where a file that opens with no key waits, just as it was, under the turn of the key that sealed it. No name there is
/// one Tisty reads, so nothing takes it for part of a copy: neither to clean it up nor to hold anything back.
pub(crate) fn at(turned: u32, before: u32, name: &str) -> String {
    format!("{}/{DAMAGED}/{before}/{name}", folder(turned))
}

// Beside those, and sealed, the text the new copy had of a document whose last one does not open.
fn earlier(name: &str) -> String {
    format!("{DAMAGED}/{EARLIER}/{name}")
}

fn earlier_of<'a>(at: &'a str, side: &str) -> Option<&'a str> {
    at.strip_prefix(side)?
        .strip_prefix(&format!("/{}", earlier("")))
}

/// Whether it waits there, of either kind.
pub(super) fn waits(at: &str) -> bool {
    at.split_once('/')
        .is_some_and(|(top, inside)| is_folder(top) && inside.split('/').next() == Some(DAMAGED))
}

/// The name it had, for one set aside.
pub(crate) fn name_of(at: &str) -> Option<&str> {
    let (top, inside) = at.split_once('/')?;
    let (before, name) = inside
        .strip_prefix(DAMAGED)?
        .strip_prefix('/')?
        .split_once('/')?;
    (is_folder(top) && before != EARLIER).then_some(name)
}

/// What was set aside for not opening and nobody has sent again since.
pub fn still_damaged(plain: &dyn Remote, home: &Path) -> Result<Vec<String>, Hitch> {
    let metered = Metered::over(plain, home, Class::Sealing);
    let Some((text, _)) = ruling::word(&metered)? else {
        return Ok(Vec::new());
    };
    let turned = tisty_sync::key_turn_in(&text);
    let side = match tisty_sync::sealing_in(&text) {
        Sealing::Plain | Sealing::Unsaid | Sealing::Copying(Turn::On) => String::new(),
        _ => format!("{}/", folder(turned)),
    };
    let all = metered.list("")?;
    let there: BTreeSet<&str> = all
        .iter()
        .filter_map(|one| one.name.strip_prefix(&side))
        .collect();
    // An older version laid attachments in folders, and one sent again goes by its flat name.
    let still: BTreeSet<String> = all
        .iter()
        .filter_map(|one| name_of(&one.name))
        .map(|name| flat_name(name).unwrap_or_else(|| name.to_string()))
        .filter(|name| !there.contains(name.as_str()))
        .collect();
    Ok(still.into_iter().collect())
}

/// The documents set aside where a cloud is read now, sent again since or not.
pub(crate) fn papers_in(remote: &dyn Remote) -> Result<BTreeSet<String>, Hitch> {
    let under = match crate::sealed::reading(remote.root()) {
        Some(_) => DAMAGED.to_string(),
        None => format!("{}/{DAMAGED}", folder(0)),
    };
    let there = match remote.list(&under) {
        Err(Hitch::Missing(_)) => Vec::new(),
        there => there?,
    };
    let paper = |one: Seen| {
        let (_, name) = one
            .name
            .strip_prefix(&under)?
            .strip_prefix('/')?
            .split_once('/')?;
        let id = name.strip_prefix("docs/")?.strip_suffix(".md")?;
        Some(id.to_string())
    };
    Ok(there.into_iter().filter_map(paper).collect())
}

/// The two sides of a turn, and the sealed one again where it is the one read.
pub(super) struct Sides<'a> {
    pub(super) from: &'a dyn Remote,
    pub(super) to: &'a dyn Remote,
    pub(super) opens: Option<&'a crate::Sealed<Metered<'a>>>,
}

fn too_damaged(cloud: &str) -> Hitch {
    Hitch::Barred(Trouble::DamagedMany(cloud.to_string()))
}

// Read twice, in case it was the way here and not the file.
pub(super) fn opened(
    sealed: &crate::Sealed<Metered>,
    name: &str,
    into: &mut dyn Write,
) -> Result<Opened, Hitch> {
    match sealed.opened_from(name, 0, into)? {
        Opened::Damaged(..) => sealed.opened_from(name, 0, into),
        whole => Ok(whole),
    }
}

// A copy cut short on the way would stand for the only one left.
fn whole(remote: &dyn Remote, seen: &Seen, at: &Path) -> Result<(), Hitch> {
    match came_whole(remote, seen, at)? {
        true => Ok(()),
        false => Err(broke(format!("{} did not come or go whole", seen.name))),
    }
}

impl Turning {
    /// Fails where more than half of what was read does not open: that is no file gone wrong either.
    pub(super) fn damaged_within(&self, whole: usize) -> Result<(), Hitch> {
        match self.journal.damaged.len() > whole {
            true => Err(too_damaged(&self.journal.cloud)),
            false => Ok(()),
        }
    }

    // Without part of a computer's history what everyone reads would no longer be the same, so that one is never left out.
    pub(super) fn found_damaged(
        &mut self,
        name: &str,
        revision: String,
        why: &impl ToString,
    ) -> Result<(), Hitch> {
        witness::warn(
            channel::CLOUD,
            "a file in the cloud does not open with its key",
            &[
                ("at", Fact::Id(name.to_string())),
                ("why", Fact::Why(why.to_string())),
            ],
        );
        if let Some(rest) = name
            .strip_prefix(tisty_sync::STORE)
            .and_then(|rest| rest.strip_prefix('/'))
        {
            let device = rest.split('/').next().unwrap_or(rest);
            return Err(Hitch::Barred(Trouble::DamagedHistory(device.to_string())));
        }
        self.journal.damaged.insert(name.to_string(), revision);
        match self.journal.damaged.len() > DAMAGED_AT_MOST {
            true => Err(too_damaged(&self.journal.cloud)),
            false => Ok(()),
        }
    }

    /// Leaves what does not open up there just as it was before the place switches, so whoever cleans up the copy before
    /// takes away nothing it is the last of. False where one opened after all, or changed, and is still to be copied.
    pub(super) fn set_aside(&mut self, plain: &dyn Remote, sides: &Sides) -> Result<bool, Hitch> {
        let Some(sealed) = sides.opens else {
            return Ok(true);
        };
        let turned = self.journal.turned;
        let before = match self.turn() {
            Turn::Rekey => turned.saturating_sub(1),
            _ => turned,
        };
        let known = twins(&self.home);
        for (name, revision) in self.journal.damaged.clone() {
            let aside = at(turned, before, &name);
            if known.get(&aside).is_some_and(|twin| twin.from == revision)
                && plain.about(&aside)?.is_some()
            {
                continue;
            }
            let held = crate::temp::Temp::new();
            let mut file = held.create().map_err(broke)?;
            let from = format!("{}/{name}", folder(before));
            let got = match opened(sealed, &name, &mut std::io::sink()) {
                Ok(Opened::Damaged(..)) => plain.fetch(&from, 0, &mut file),
                Ok(Opened::Whole(_)) | Err(Hitch::Missing(_)) => Err(Hitch::Missing(from)),
                Err(other) => return Err(other),
            };
            drop(file);
            let got = match got {
                Ok(got) if got.revision == revision => got,
                Ok(_) | Err(Hitch::Missing(_)) => {
                    self.journal.damaged.remove(&name);
                    self.journal.save(&self.home)?;
                    self.pending = None;
                    return Ok(false);
                }
                Err(other) => return Err(other),
            };
            whole(plain, &got, &held.0)?;
            whole(plain, &plain.put(&aside, &held.0, Expect::Any)?, &held.0)?;
            twinned(
                &self.home,
                &Twin {
                    name: aside,
                    from: got.revision,
                    bytes: got.bytes,
                },
            )?;
        }
        for name in self.journal.damaged.keys() {
            // An attachment is named by its bytes, so what is there of one is no older.
            if !super::super::index::on_shelf(name) {
                self.earlier_kept(sides.to, name)?;
            }
        }
        let side = folder(turned);
        let healed = |at: &&String| {
            name_of(at)
                .or_else(|| earlier_of(at, &side))
                .is_some_and(|name| !self.journal.damaged.contains_key(name))
        };
        for at in known.keys().filter(healed) {
            deleted(plain, at)?;
        }
        Ok(true)
    }

    // Moved only now, past every reason to stop, so the name is free for whoever has the last text.
    fn earlier_kept(&self, to: &dyn Remote, name: &str) -> Result<(), Hitch> {
        let held = crate::temp::Temp::new();
        let mut file = held.create().map_err(broke)?;
        let got = match to.fetch(name, 0, &mut file) {
            Ok(got) => got,
            Err(Hitch::Missing(_)) => return Ok(()),
            Err(other) => return Err(other),
        };
        drop(file);
        whole(to, &got, &held.0)?;
        let (sealed, at) = (self.sealed(), earlier(name));
        sealed.put(&at, &held.0, Expect::Any)?;
        sealed.fetch(&at, 0, &mut std::io::sink())?;
        twinned(
            &self.home,
            &Twin {
                name: format!("{}/{at}", folder(self.journal.turned)),
                from: got.revision,
                bytes: got.bytes,
            },
        )?;
        deleted(to, name)
    }

    /// What a turn to the clear that is given up takes away again: its own copies, and never the last text that opens.
    /// One that was in the clear before goes back there, and one only this turn had brought stays under the seal.
    pub(super) fn only_copies(&self, plain: &dyn Remote) -> Result<Vec<String>, Hitch> {
        let copied = twins(&self.home);
        for name in self.journal.damaged.keys() {
            if copied.contains_key(name) {
                self.earlier_kept(plain, name)?;
            }
        }
        let side = folder(self.journal.turned);
        for at in copied.keys() {
            let Some(name) = earlier_of(at, &side).filter(|name| !copied.contains_key(*name))
            else {
                continue;
            };
            self.earlier_back(plain, name)?;
            deleted(plain, at)?;
        }
        let ours = |at: &String| earlier_of(at, &side).is_none();
        Ok(copied.into_keys().filter(ours).collect())
    }

    fn earlier_back(&self, plain: &dyn Remote, name: &str) -> Result<(), Hitch> {
        if plain.about(name)?.is_some() {
            return Ok(());
        }
        let held = crate::temp::Temp::new();
        let mut file = held.create().map_err(broke)?;
        match self.sealed().fetch(&earlier(name), 0, &mut file) {
            Ok(_) => {}
            Err(Hitch::Missing(_)) => return Ok(()),
            Err(other) => return Err(other),
        }
        drop(file);
        whole(plain, &plain.put(name, &held.0, Expect::Any)?, &held.0)
    }
}
