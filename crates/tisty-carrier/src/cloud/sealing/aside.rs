use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tisty_core::witness::{self, Fact, channel};
use tisty_sync::{Sealing, Trouble, Turn};

use super::super::budget::{Class, Metered};
use super::super::deleted::unheard;
use super::super::histories::{From, Side, segment_of};
use super::super::mirror::PAPERS;
use super::super::ruling;
use super::super::shelf::flat_name;
use super::{Turning, Twin, broke, deleted, twinned, twins};
use crate::sealed::{Opened, came_whole, folder, is_folder};
use crate::{Expect, Hitch, Remote, Seen};

const DAMAGED: &str = "damaged";
// Past this it is no longer a file gone wrong but the key or the provider, and nothing is set aside.
const DAMAGED_AT_MOST: usize = 20;

/// Where a file that opens with no key waits, just as it was, under the turn of the key that sealed it. No name there is
/// one Tisty reads, so nothing takes it for part of a copy: neither to clean it up nor to hold anything back.
pub(crate) fn at(turned: u32, before: u32, name: &str) -> String {
    format!("{}/{DAMAGED}/{before}/{name}", folder(turned))
}

/// The name it had, for one set aside.
pub(crate) fn name_of(at: &str) -> Option<&str> {
    let (top, inside) = at.split_once('/')?;
    let (_, name) = inside
        .strip_prefix(DAMAGED)?
        .strip_prefix('/')?
        .split_once('/')?;
    is_folder(top).then_some(name)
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

/// What the history here says of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Last {
    /// The print of its last text.
    Said(String),
    /// Deleted for good, so no computer sends it again.
    Deleted,
}

type AskLast = dyn Fn(&str) -> Option<Last> + Send;

/// What this computer has to put in the place of a document whose file up there does not open.
pub struct Lasts {
    pub data: PathBuf,
    /// None while it cannot tell. Asked only once the history here is known to hold the one up there.
    pub said: Box<AskLast>,
}

/// What a turn asks of this computer, and the damaged documents it could not answer for.
#[derive(Default)]
pub(super) struct Asked {
    lasts: Option<Lasts>,
    missing: BTreeSet<String>,
    unread: Option<BTreeSet<String>>,
}

enum Here {
    Text(String, Vec<u8>),
    Deleted,
    Missing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Mended {
    from: String,
    print: String,
}

impl Mended {
    pub(super) fn of(&self, damaged: &Seen) -> bool {
        self.from == damaged.revision
    }
}

fn paper_in(name: &str) -> Option<&str> {
    name.strip_prefix(PAPERS)?
        .strip_prefix('/')?
        .strip_suffix(".md")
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

fn damaged_history(device: &str) -> Hitch {
    Hitch::Barred(Trouble::DamagedHistory(device.to_string()))
}

fn history_of(name: &str) -> Option<&str> {
    let rest = name.strip_prefix(tisty_sync::STORE)?.strip_prefix('/')?;
    Some(rest.split('/').next().unwrap_or(rest))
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
    pub fn knowing(mut self, lasts: Lasts) -> Self {
        self.asked.lasts = Some(lasts);
        self
    }

    /// How many files did not open with their own key, and stay behind.
    pub fn damaged(&self) -> usize {
        self.journal.damaged.len()
    }

    /// Forgets what was found of files no longer there, and asks again for the documents nobody here could answer for.
    pub(super) fn asked_again(&mut self, there: impl Fn(&str) -> bool) {
        self.journal.damaged.retain(|name, _| there(name));
        self.journal.mended.retain(|name, _| there(name));
        self.asked.missing.clear();
        self.asked.unread = None;
    }

    /// Fails once nothing is left to copy but documents whose last text is not here, so all of them are told at once.
    pub(super) fn all_here(&mut self, left: usize) -> Result<(), Hitch> {
        if left > 0 || self.asked.missing.is_empty() {
            return Ok(());
        }
        Err(Hitch::Barred(Trouble::DamagedPapers {
            files: std::mem::take(&mut self.asked.missing)
                .into_iter()
                .collect(),
            unread: self
                .asked
                .unread
                .take()
                .map(|who| who.into_iter().collect()),
        }))
    }

    /// Fails where more than half of what was read does not open: that is no file gone wrong either.
    pub(super) fn damaged_within(&self, done: usize) -> Result<(), Hitch> {
        let mended = self.journal.mended.len();
        match self.journal.damaged.len() + mended > done.saturating_sub(mended) {
            true => Err(too_damaged(&self.journal.cloud)),
            false => Ok(()),
        }
    }

    /// Whether what does not open could go from this computer instead. A document whose name were left free would let any
    /// older text of it pass for the last one, so it either goes from here or stops the turn. An attachment is named by its
    /// bytes, and waits for whoever has it.
    pub(super) fn mended(
        &mut self,
        sides: &Sides,
        name: &str,
        revision: String,
        why: &impl ToString,
    ) -> Result<bool, Hitch> {
        witness::warn(
            channel::CLOUD,
            "a file in the cloud does not open with its key",
            &[
                ("at", Fact::Id(name.to_string())),
                ("why", Fact::Why(why.to_string())),
            ],
        );
        // Without part of a computer's history what everyone reads would no longer be the same, so none is left out.
        if let Some(device) = history_of(name) {
            return Err(damaged_history(device));
        }
        let found =
            self.journal.damaged.len() + self.journal.mended.len() + self.asked.missing.len();
        if found >= DAMAGED_AT_MOST {
            return Err(too_damaged(&self.journal.cloud));
        }
        let here = match paper_in(name) {
            Some(id) if self.heard(sides)? => self.last_here(id)?,
            Some(_) => Here::Missing,
            None => Here::Deleted,
        };
        match here {
            Here::Text(print, body) => {
                self.goes_from_here(sides.to, name, revision, (print, body))?;
                Ok(true)
            }
            Here::Deleted => {
                self.journal.mended.remove(name);
                self.journal.damaged.insert(name.to_string(), revision);
                Ok(false)
            }
            Here::Missing => {
                self.is_missing(name);
                Ok(false)
            }
        }
    }

    fn goes_from_here(
        &mut self,
        to: &dyn Remote,
        name: &str,
        from: String,
        (print, body): (String, Vec<u8>),
    ) -> Result<(), Hitch> {
        let held = crate::temp::Temp::new();
        held.create()
            .and_then(|mut file| file.write_all(&body))
            .map_err(broke)?;
        whole(to, &to.put(name, &held.0, Expect::Any)?, &held.0)?;
        twinned(
            &self.home,
            &Twin {
                name: name.to_string(),
                from: from.clone(),
                bytes: body.len() as u64,
            },
        )?;
        self.journal.damaged.remove(name);
        let mended = Mended { from, print };
        self.journal.mended.insert(name.to_string(), mended);
        Ok(())
    }

    fn is_missing(&mut self, name: &str) {
        let id = paper_in(name).unwrap_or(name).to_string();
        self.asked.missing.insert(id);
    }

    fn heard(&mut self, sides: &Sides) -> Result<bool, Hitch> {
        let there = sides.from.list("")?;
        let side = Side {
            listed: &there,
            from: From::Cloud(sides.from),
        };
        let Some(lasts) = &self.asked.lasts else {
            return Ok(false);
        };
        let Some(late) = unheard(&lasts.data, &side)? else {
            return Ok(true);
        };
        // A history that does not open is what holds it back then, and nothing done to the document would help.
        for one in &there {
            if let (Some(sealed), Some((device, _))) = (sides.opens, segment_of(&one.name))
                && let Opened::Damaged(..) = opened(sealed, &one.name, &mut std::io::sink())?
            {
                return Err(damaged_history(device));
            }
        }
        self.asked.unread = Some(late);
        Ok(false)
    }

    // Read by its print, so a text written since the history was asked never goes for the one it names.
    fn last_here(&self, id: &str) -> Result<Here, Hitch> {
        let Some(lasts) = &self.asked.lasts else {
            return Ok(Here::Missing);
        };
        let print = match (lasts.said)(id) {
            Some(Last::Said(print)) => print,
            Some(Last::Deleted) => return Ok(Here::Deleted),
            None => return Ok(Here::Missing),
        };
        let at = tisty_core::docs::resolve(&lasts.data.join(PAPERS), id).map_err(broke)?;
        let body = tisty_core::docs::read_as_printed(&at, &print).map_err(broke)?;
        Ok(body.map_or(Here::Missing, |body| Here::Text(print, body)))
    }

    // Asked again once nobody can write there, as one may have been written or deleted since it went.
    fn still_last(&mut self, sides: &Sides) -> Result<(), Hitch> {
        let sent = self.journal.mended.clone();
        let heard = sent.is_empty() || self.heard(sides)?;
        for (name, Mended { from, print }) in sent {
            let here = match paper_in(&name) {
                Some(id) if heard => self.last_here(id)?,
                _ => Here::Missing,
            };
            match here {
                Here::Text(last, _) if last == print => continue,
                Here::Text(last, body) => {
                    self.goes_from_here(sides.to, &name, from, (last, body))?;
                }
                Here::Deleted => {
                    self.journal.mended.remove(&name);
                    self.journal.damaged.insert(name, from);
                }
                Here::Missing => self.is_missing(&name),
            }
            self.journal.save(&self.home)?;
        }
        self.all_here(0)
    }

    /// Leaves what does not open up there just as it was before the place switches, so whoever cleans up the copy before
    /// takes away nothing it is the last of. False where one opened after all, or changed, and is still to be copied.
    pub(super) fn set_aside(&mut self, plain: &dyn Remote, sides: &Sides) -> Result<bool, Hitch> {
        let Some(sealed) = sides.opens else {
            return Ok(true);
        };
        self.still_last(sides)?;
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
        // Only one deleted for good is set aside, and no text of it is left in the new copy.
        for name in self.journal.damaged.keys() {
            if paper_in(name).is_some() {
                deleted(sides.to, name)?;
            }
        }
        let healed =
            |at: &&String| name_of(at).is_some_and(|name| !self.journal.damaged.contains_key(name));
        for at in known.keys().filter(healed) {
            deleted(plain, at)?;
        }
        Ok(true)
    }
}
