use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tisty_share_proto::cloud::{CloudKey, Mark};
use tisty_sync::{NAMED, Sealing, Trouble, Turn};

use super::budget::{Class, Metered};
use super::lock::{Held, SEALING};
use super::policy::now;
use crate::{Expect, Hitch, Remote, Seen};

const JOURNAL: &str = "sealing.json";
const TWINS: &str = "sealing.twins";
const BATCH: usize = 64;
const BATCH_BYTES: u64 = if cfg!(test) {
    64 * 1024
} else {
    32 * 1024 * 1024
};
const SAID: u32 = 1;
// A build that knows no turned key must not take such a turn up, so it reads no journal of one.
const SAID_TURNED: u32 = 2;
// A round that read the word before the close may still be sending, so the place stays closed this long first.
const SETTLE: u64 = if cfg!(test) { 0 } else { 10 * 60 };
const WIPED_BETWEEN_LOOKS: usize = 16;
const STIRRED_EVERY: u64 = 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
    GivingUp,
    Claiming,
    Claimed,
    Copied,
    Closed,
    Settled,
    Switched,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Journal {
    v: u32,
    cloud: String,
    named: String,
    device: String,
    nonce: String,
    on: bool,
    phase: Phase,
    moved: u64,
    #[serde(default)]
    closed: u64,
    #[serde(default)]
    refused: BTreeMap<String, u64>,
    #[serde(default)]
    orphan: bool,
    #[serde(default)]
    rekey: bool,
    /// The turn of the key on the sealed side: the one written to, or the one read when turning off.
    #[serde(default)]
    turned: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Twin {
    name: String,
    from: String,
    bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stepped {
    Claimed,
    Copying {
        done: usize,
        left: usize,
    },
    Closed,
    Settling {
        left: usize,
    },
    Settled,
    /// The place names the next key; what is left is naming it in the log and taking the old copy away.
    Switched,
    Wiping {
        gone: usize,
        left: usize,
    },
    Done,
    GaveUp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Left {
    pub on: bool,
    pub turn: Turn,
    pub switched: bool,
    pub cloud: String,
    pub moved: u64,
    pub closed: bool,
    pub giving_up: bool,
}

pub struct Turning {
    plain: Arc<dyn Remote>,
    home: PathBuf,
    key: CloudKey,
    /// The key before, held only while a rekey still copies from it.
    was: Option<CloudKey>,
    journal: Journal,
    pending: Option<Owed>,
    sweep: Option<Sweep>,
}

struct Sweep {
    dead: Vec<Dead>,
    gone: usize,
    left: usize,
}

struct Dead {
    turned: u32,
    name: String,
    revision: String,
}

fn broke(e: impl ToString) -> Hitch {
    Hitch::Broke(e.to_string())
}

fn turned_away(cloud: &str) -> Hitch {
    Hitch::Barred(Trouble::Sealing(cloud.to_string()))
}

fn locked(home: &Path) -> Result<Held, Hitch> {
    Held::take(home, SEALING)
        .map_err(broke)?
        .ok_or_else(|| Hitch::Busy {
            wait: std::time::Duration::from_secs(5),
        })
}

fn word(remote: &dyn Remote) -> Result<(String, String), Hitch> {
    let mut said = Vec::new();
    let seen = remote.fetch(NAMED, 0, &mut said)?;
    let text = String::from_utf8(said).map_err(broke)?;
    Ok((text, seen.revision))
}

/// The turn the place says it has reached, to empty it: one no person makes says nothing, and never stops the emptying.
pub(super) fn turned_up_to(remote: &dyn Remote) -> Result<u32, Hitch> {
    let mut said = Vec::new();
    match remote.fetch(NAMED, 0, &mut said) {
        Ok(_) => {}
        Err(Hitch::Missing(_)) => return Ok(0),
        Err(other) => return Err(other),
    }
    let turned = tisty_sync::key_turn_in(&String::from_utf8_lossy(&said));
    Ok(crate::marks::within(NAMED, turned).map_or(0, |()| turned))
}

fn rewrite(remote: &dyn Remote, text: &str, revision: &str) -> Result<(), Hitch> {
    let held = crate::temp::Temp::new();
    let mut file = held.create().map_err(broke)?;
    file.write_all(text.as_bytes()).map_err(broke)?;
    drop(file);
    remote.put(NAMED, &held.0, Expect::Revision(revision.to_string()))?;
    Ok(())
}

fn sealed_over<'a>(
    plain: &'a dyn Remote,
    home: &'a Path,
    key: CloudKey,
    cloud: &str,
) -> crate::Sealed<Metered<'a>> {
    crate::Sealed::new(Metered::over(plain, home, Class::Sealing), key, cloud)
}

fn ours_to_turn(name: &str, folds: bool) -> bool {
    (super::mirror::mirrored(name) || super::index::on_shelf(name))
        && !crate::sealed::stays_plain(name, folds)
        && !name
            .split_once('/')
            .is_some_and(|(top, _)| crate::sealed::is_folder(top))
}

fn deleted(remote: &dyn Remote, name: &str) -> Result<(), Hitch> {
    match remote.delete(name, None) {
        Ok(()) | Err(Hitch::Missing(_)) => Ok(()),
        Err(other) => Err(other),
    }
}

impl Journal {
    fn claim(&self) -> String {
        format!("{}:{}", self.device, self.nonce)
    }

    fn load(home: &Path) -> Option<Self> {
        let said = std::fs::read(home.join(JOURNAL)).ok()?;
        serde_json::from_slice::<Self>(&said)
            .ok()
            .filter(|one| matches!(one.v, SAID | SAID_TURNED))
    }

    fn turn(&self) -> Turn {
        match (self.rekey, self.on) {
            (true, _) => Turn::Rekey,
            (false, true) => Turn::On,
            (false, false) => Turn::Off,
        }
    }

    fn going(mut self, turn: Turn, turned: u32) -> Self {
        self.on = turn == Turn::On;
        self.rekey = turn == Turn::Rekey;
        self.turned = turned;
        self.v = match self.rekey || turned > 0 {
            true => SAID_TURNED,
            false => SAID,
        };
        self
    }

    /// What the word says before the turn, or none for a place in the clear.
    fn before(&self) -> Option<String> {
        match self.turn() {
            Turn::On => None,
            Turn::Off => Some(tisty_sync::sealed_word(&self.cloud, self.turned)),
            Turn::Rekey => Some(tisty_sync::sealed_word(
                &self.cloud,
                self.turned.saturating_sub(1),
            )),
        }
    }

    fn after(&self) -> Option<String> {
        (self.turn() != Turn::Off).then(|| tisty_sync::sealed_word(&self.cloud, self.turned))
    }

    fn save(&mut self, home: &Path) -> Result<(), Hitch> {
        self.moved = now();
        let said = serde_json::to_vec(self).map_err(broke)?;
        std::fs::create_dir_all(home).map_err(broke)?;
        tisty_core::store::write_atomic(&home.join(JOURNAL), &said).map_err(broke)
    }
}

// Appended one line a file, so a cut leaves at worst one torn line, which is read as never written.
fn twins(home: &Path) -> BTreeMap<String, Twin> {
    let Ok(said) = std::fs::read_to_string(home.join(TWINS)) else {
        return BTreeMap::new();
    };
    said.lines()
        .filter_map(|line| serde_json::from_str::<Twin>(line).ok())
        .map(|twin| (twin.name.clone(), twin))
        .collect()
}

fn twinned(home: &Path, twin: &Twin) -> Result<(), Hitch> {
    let mut line = serde_json::to_vec(twin).map_err(broke)?;
    line.push(b'\n');
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(home.join(TWINS))
        .map_err(broke)?;
    file.write_all(&line).map_err(broke)
}

fn forget(home: &Path) {
    let _ = std::fs::remove_file(home.join(JOURNAL));
    let _ = std::fs::remove_file(home.join(TWINS));
}

struct Owed {
    copy: Vec<Seen>,
    gone: Vec<String>,
    refused: BTreeMap<String, u64>,
    done: usize,
}

impl Owed {
    fn left(&self) -> usize {
        self.copy.len() + self.gone.len()
    }
}

fn mark_holds(said: Option<Mark>, cloud: &str) -> Result<(), Hitch> {
    match said {
        Some(Mark::Holds) => Ok(()),
        Some(Mark::OtherPhrase) => Err(Hitch::Barred(Trouble::OtherPhrase(cloud.to_string()))),
        Some(Mark::Turned) => Err(Hitch::Barred(Trouble::Sealed(cloud.to_string()))),
        _ => Err(Hitch::Barred(Trouble::MarkDamaged(cloud.to_string()))),
    }
}

impl Turning {
    pub fn begin(
        plain: Arc<dyn Remote>,
        home: &Path,
        key: CloudKey,
        cloud: &str,
        device: &str,
        turn: Turn,
    ) -> Result<Self, Hitch> {
        Self::begun(plain, home, (None, key), cloud, device, turn)
    }

    /// Seals the cloud again with the next key of the same phrase, from one sealed folder to another.
    pub fn rekey(
        plain: Arc<dyn Remote>,
        home: &Path,
        (was, key): (CloudKey, CloudKey),
        cloud: &str,
        device: &str,
    ) -> Result<Self, Hitch> {
        Self::begun(plain, home, (Some(was), key), cloud, device, Turn::Rekey)
    }

    fn begun(
        plain: Arc<dyn Remote>,
        home: &Path,
        (was, key): (Option<CloudKey>, CloudKey),
        cloud: &str,
        device: &str,
        turn: Turn,
    ) -> Result<Self, Hitch> {
        {
            let _held = locked(home)?;
            if Journal::load(home).is_some() {
                return Err(turned_away(cloud));
            }
            let metered = Metered::over(&*plain, home, Class::Sealing);
            if turn != Turn::Off && metered.about(tisty_core::moved::NAMED)?.is_some() {
                return Err(Hitch::Barred(Trouble::Refused(
                    "a place that was left is never sealed".into(),
                )));
            }
            let (text, _) = word(&metered)?;
            let floor = match turn {
                Turn::On => turned_up_there(&*plain, home, &key, cloud, &text)?,
                _ => tisty_sync::key_turn_in(&text).max(super::standing::key_turn(home, cloud)),
            };
            let reads = match turn {
                Turn::On => None,
                Turn::Off => Some(&key),
                Turn::Rekey => was.as_ref(),
            };
            let follows = turn != Turn::Rekey
                || was
                    .as_ref()
                    .is_some_and(|was| was.turned().checked_add(1) == Some(key.turned()));
            crate::marks::within(cloud, key.turned())?;
            if !follows || reads.unwrap_or(&key).turned() < floor {
                return Err(Hitch::Barred(Trouble::Sealed(cloud.to_string())));
            }
            match (turn, tisty_sync::sealing_in(&text)) {
                (Turn::On, Sealing::Plain | Sealing::Unsaid) => {}
                (Turn::Off | Turn::Rekey, Sealing::Sealed(said)) if says(&said, cloud, reads) => {
                    let sealed = sealed_over(&*plain, home, reads.unwrap_or(&key).clone(), cloud);
                    mark_holds(sealed.marked()?, cloud)?;
                }
                (_, Sealing::Copying(_) | Sealing::Closed) => return Err(turned_away(cloud)),
                (Turn::Rekey, Sealing::Plain | Sealing::Unsaid) => {
                    return Err(Hitch::Barred(Trouble::Unsealed(cloud.to_string())));
                }
                (Turn::On | Turn::Rekey, _) => {
                    return Err(Hitch::Barred(Trouble::Sealed(cloud.to_string())));
                }
                (Turn::Off, _) => return Err(Hitch::Barred(Trouble::Unsealed(cloud.to_string()))),
            }
        }
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |at| at.as_nanos())
            .to_string();
        let mut journal = Journal {
            v: SAID,
            cloud: cloud.to_string(),
            named: key.named_for(cloud),
            device: device.to_string(),
            nonce,
            on: turn == Turn::On,
            phase: Phase::Claiming,
            moved: now(),
            closed: 0,
            refused: BTreeMap::new(),
            orphan: false,
            rekey: false,
            turned: 0,
        }
        .going(turn, key.turned());
        journal.save(home)?;
        let mut turning = Self {
            plain,
            home: home.to_path_buf(),
            key,
            was,
            journal,
            pending: None,
            sweep: None,
        };
        turning.step()?;
        Ok(turning)
    }

    pub fn resume(plain: Arc<dyn Remote>, home: &Path, key: CloudKey) -> Option<Self> {
        Self::resumed(plain, home, (None, key))
    }

    pub fn resume_rekey(
        plain: Arc<dyn Remote>,
        home: &Path,
        (was, key): (CloudKey, CloudKey),
    ) -> Option<Self> {
        Self::resumed(plain, home, (Some(was), key))
    }

    // The key before is asked for only while a rekey copies: switched or given up, the next one is enough.
    fn resumed(
        plain: Arc<dyn Remote>,
        home: &Path,
        (was, key): (Option<CloudKey>, CloudKey),
    ) -> Option<Self> {
        let journal = Journal::load(home)?;
        let copies = journal.rekey && !matches!(journal.phase, Phase::Switched | Phase::GivingUp);
        let holds = key.named_for(&journal.cloud) == journal.named
            && (!copies
                || was
                    .as_ref()
                    .is_some_and(|was| was.turned().checked_add(1) == Some(journal.turned)));
        holds.then(|| Self {
            plain,
            home: home.to_path_buf(),
            key,
            was: was.filter(|_| copies),
            journal,
            pending: None,
            sweep: None,
        })
    }

    pub fn left(home: &Path) -> Option<Left> {
        Journal::load(home).map(|journal| Left {
            on: journal.on,
            turn: journal.turn(),
            switched: journal.phase == Phase::Switched,
            closed: matches!(journal.phase, Phase::Closed | Phase::Settled),
            giving_up: journal.phase == Phase::GivingUp,
            cloud: journal.cloud,
            moved: journal.moved,
        })
    }

    // `before` is told the way the word says the turn went, under the lock, before anything is undone.
    pub fn orphaned(
        plain: Arc<dyn Remote>,
        home: &Path,
        key: CloudKey,
        cloud: &str,
        idle_after: u64,
        before: impl FnOnce(Turn) -> Result<(), Hitch>,
    ) -> Result<Option<Turn>, Hitch> {
        let _held = locked(home)?;
        if Journal::load(home).is_some() {
            return Err(turned_away(cloud));
        }
        let metered = Metered::over(&*plain, home, Class::Sealing);
        let (text, _) = word(&metered)?;
        drop(metered);
        let Some(claim) = tisty_sync::claim_in(&text) else {
            return Ok(None);
        };
        let (Some((device, nonce)), Some(turn)) = (claim.split_once(':'), turn_of(&text)) else {
            return Ok(None);
        };
        if idle_for(&text).is_none_or(|idle| idle < idle_after) {
            return Ok(None);
        }
        let there = tisty_sync::key_turn_in(&text);
        let turned = match turn {
            Turn::On => there.max(key.turned()),
            Turn::Off => there,
            Turn::Rekey => there.checked_add(1).ok_or_else(|| turned_away(cloud))?,
        };
        before(turn)?;
        let mut turning = Self {
            plain,
            home: home.to_path_buf(),
            was: None,
            sweep: None,
            journal: Journal {
                v: SAID,
                cloud: cloud.to_string(),
                named: key.named_for(cloud),
                device: device.to_string(),
                nonce: nonce.to_string(),
                on: turn == Turn::On,
                phase: Phase::GivingUp,
                moved: now(),
                closed: 0,
                refused: BTreeMap::new(),
                orphan: true,
                rekey: false,
                turned: 0,
            }
            .going(turn, turned),
            key,
            pending: None,
        };
        turning.journal.save(home)?;
        turning.given_up().map(|_| Some(turn))
    }

    pub fn said(&self) -> (&str, &str) {
        (&self.journal.cloud, &self.journal.named)
    }

    pub fn turn(&self) -> Turn {
        self.journal.turn()
    }

    /// What the old key's copy still holds that nothing tells is in the new one; nobody takes it away unasked.
    pub fn unswept(&self) -> usize {
        self.sweep.as_ref().map_or(0, |sweep| sweep.left)
    }

    pub fn refused(&self) -> &BTreeMap<String, u64> {
        &self.journal.refused
    }

    pub fn moved(&self) -> u64 {
        self.journal.moved
    }

    // By the turn in the journal, as whoever gives up another's rekey may hold only the key before.
    fn sealed(&self) -> crate::Sealed<Metered<'_>> {
        crate::Sealed::at_turn(
            Metered::over(&*self.plain, &self.home, Class::Sealing),
            self.key.clone(),
            &self.journal.cloud,
            self.journal.turned,
        )
    }

    pub fn step(&mut self) -> Result<Stepped, Hitch> {
        let (plain, home) = (self.plain.clone(), self.home.clone());
        let _held = locked(&home)?;
        if self.journal.phase == Phase::GivingUp {
            return self.given_up();
        }
        let metered = Metered::over(&*plain, &home, Class::Sealing);
        let (text, revision) = word(&metered)?;
        let claim = self.journal.claim();
        let cloud = self.journal.cloud.clone();
        let way = self.turn();
        let (before, after) = (self.journal.before(), self.journal.after());
        let ours = tisty_sync::claimed_by(&text, &claim);
        match (self.journal.phase, tisty_sync::sealing_in(&text)) {
            // Someone emptied the cloud since, and there is no old copy left to take away.
            (Phase::Switched, _) if tisty_sync::key_turn_in(&text) < self.journal.turned => {
                forget(&self.home);
                return Ok(Stepped::GaveUp);
            }
            (Phase::Switched, _) => return self.swept(&text),
            (_, Sealing::Sealed(said)) if after.as_ref() == Some(&said) => {
                return self.arrived();
            }
            (Phase::Settled, Sealing::Plain | Sealing::Unsaid) if way == Turn::Off => {
                self.sealed().unmark()?;
                forget(&self.home);
                return Ok(Stepped::Done);
            }
            (Phase::Claiming, Sealing::Plain | Sealing::Unsaid) if way == Turn::On => {
                return self.claimed(&metered, &text, &revision);
            }
            (Phase::Claiming, Sealing::Sealed(said)) if before.as_ref() == Some(&said) => {
                return self.claimed(&metered, &text, &revision);
            }
            (Phase::Claiming, Sealing::Copying(went)) if went == way && ours => {
                return self.held_claim(&metered);
            }
            (Phase::Claimed | Phase::Copied, Sealing::Copying(went)) if went == way && ours => {}
            (Phase::Closed | Phase::Settled, Sealing::Closed) if ours => {}
            _ => return Err(turned_away(&cloud)),
        }
        if matches!(self.journal.phase, Phase::Claimed | Phase::Closed)
            && idle_for(&text).is_some_and(|idle| idle >= STIRRED_EVERY)
        {
            let stirred =
                tisty_sync::stirred(&text, &claim, now()).ok_or_else(|| turned_away(&cloud))?;
            rewrite(&metered, &stirred, &revision)?;
        }
        let sealed = sealed_over(&*plain, &home, self.key.clone(), &cloud);
        let was = self
            .was
            .as_ref()
            .map(|was| sealed_over(&*plain, &home, was.clone(), &cloud));
        let (from, to): (&dyn Remote, &dyn Remote) = match (way, &was) {
            (Turn::On, _) => (&metered, &sealed),
            (Turn::Off, _) => (&sealed, &metered),
            (Turn::Rekey, Some(was)) => (was, &sealed),
            (Turn::Rekey, None) => return Err(turned_away(&cloud)),
        };
        match self.journal.phase {
            Phase::Claimed => match self.batch(from, to)? {
                0 => {
                    self.journal.phase = Phase::Copied;
                    self.journal.save(&self.home)?;
                    Ok(Stepped::Copying {
                        done: self.done(),
                        left: 0,
                    })
                }
                left => Ok(Stepped::Copying {
                    done: self.done(),
                    left,
                }),
            },
            Phase::Copied => {
                let closed =
                    tisty_sync::closed(&text, &claim).ok_or_else(|| turned_away(&cloud))?;
                rewrite(&metered, &closed, &revision)?;
                self.pending = None;
                self.journal.phase = Phase::Closed;
                self.journal.closed = now();
                self.journal.save(&self.home)?;
                Ok(Stepped::Closed)
            }
            Phase::Closed => match self.batch(from, to)? {
                0 if now() < self.journal.closed + SETTLE => {
                    self.pending = None;
                    Ok(Stepped::Settling { left: 0 })
                }
                0 => {
                    if way != Turn::Off {
                        self.opens_one(&sealed)?;
                    }
                    self.journal.phase = Phase::Settled;
                    self.journal.save(&self.home)?;
                    Ok(Stepped::Settled)
                }
                left => Ok(Stepped::Settling { left }),
            },
            Phase::Settled => {
                let switched = tisty_sync::switched(&text, &claim, after.as_deref())
                    .ok_or_else(|| turned_away(&cloud))?;
                rewrite(&metered, &switched, &revision)?;
                if way != Turn::Off {
                    return self.arrived();
                }
                sealed.unmark()?;
                forget(&self.home);
                Ok(Stepped::Done)
            }
            Phase::Claiming | Phase::GivingUp | Phase::Switched => Err(turned_away(&cloud)),
        }
    }

    // The word names the key, so from here on this machine never uses an earlier one.
    fn arrived(&mut self) -> Result<Stepped, Hitch> {
        super::standing::key_turned(&self.home, &self.journal.cloud, self.journal.turned)
            .map_err(broke)?;
        if self.turn() != Turn::Rekey {
            forget(&self.home);
            return Ok(Stepped::Done);
        }
        self.pending = None;
        self.journal.phase = Phase::Switched;
        self.journal.save(&self.home)?;
        Ok(Stepped::Switched)
    }

    fn swept(&mut self, text: &str) -> Result<Stepped, Hitch> {
        let begun = self.sweep.take();
        let past = self.past();
        let mut sweep = match begun {
            Some(sweep) => sweep,
            None => {
                past.still(text)?;
                if says(&word_sealed(text), past.cloud, Some(&self.key)) {
                    mark_holds(self.sealed().marked()?, past.cloud)?;
                }
                past.marked()?;
                past.dead(&twins(&self.home), false)?
            }
        };
        past.buried(&mut sweep, BATCH)?;
        let (gone, left) = (sweep.gone, sweep.dead.len());
        self.sweep = Some(sweep);
        if left > 0 {
            return Ok(Stepped::Wiping { gone, left });
        }
        forget(&self.home);
        Ok(Stepped::Done)
    }

    fn past(&self) -> Past<'_> {
        Past {
            plain: &*self.plain,
            home: &self.home,
            key: &self.key,
            cloud: &self.journal.cloud,
            turned: self.journal.turned,
        }
    }

    fn done(&self) -> usize {
        self.pending.as_ref().map_or(0, |owed| owed.done)
    }

    // Listed again only once a batch runs dry, so a large cloud is not read whole for every batch.
    fn batch(&mut self, from: &dyn Remote, to: &dyn Remote) -> Result<usize, Hitch> {
        let mut owed = match self.pending.take() {
            Some(owed) if owed.left() > 0 => owed,
            _ => self.owed(from, to)?,
        };
        self.journal.refused = owed.refused.clone();
        if owed.left() == 0 {
            self.pending = Some(owed);
            return Ok(0);
        }
        self.copied(from, to, &mut owed)?;
        self.journal.save(&self.home)?;
        let left = owed.left();
        self.pending = Some(owed);
        Ok(left.max(1))
    }

    fn claimed(
        &mut self,
        metered: &dyn Remote,
        text: &str,
        revision: &str,
    ) -> Result<Stepped, Hitch> {
        let phase = tisty_sync::phase(self.turn(), &self.journal.device, &self.journal.nonce);
        let claimed =
            tisty_sync::claimed(text, &phase).ok_or_else(|| turned_away(&self.journal.cloud))?;
        match rewrite(metered, &claimed, revision) {
            Ok(()) => self.held_claim(metered),
            Err(Hitch::Changed(_)) => Err(turned_away(&self.journal.cloud)),
            Err(other) => Err(other),
        }
    }

    // Read back before the mark: on Drive a claim can be checked, then overwritten by another's.
    fn held_claim(&mut self, metered: &dyn Remote) -> Result<Stepped, Hitch> {
        let (back, _) = word(metered)?;
        if !tisty_sync::claimed_by(&back, &self.journal.claim()) {
            return Err(turned_away(&self.journal.cloud));
        }
        if self.turn() != Turn::Rekey {
            self.past().marked()?;
        }
        self.sealed().mark_it()?;
        self.journal.phase = Phase::Claimed;
        self.journal.save(&self.home)?;
        Ok(Stepped::Claimed)
    }

    // Waits out the batch a driver may be in the middle of, and false says the turn had already switched.
    pub fn abort(mut self, before: impl FnOnce() -> Result<(), Hitch>) -> Result<bool, Hitch> {
        let _held = Held::wait_for(&self.home, SEALING, std::time::Duration::from_secs(120))
            .map_err(broke)?
            .ok_or(Hitch::Busy {
                wait: std::time::Duration::from_secs(5),
            })?;
        if self.journal.phase == Phase::Switched {
            return Ok(false);
        }
        if self.journal.phase != Phase::GivingUp {
            let metered = Metered::over(&*self.plain, &self.home, Class::Sealing);
            let (text, _) = word(&metered)?;
            let switched = match tisty_sync::sealing_in(&text) {
                Sealing::Sealed(said) => self.journal.after() == Some(said),
                Sealing::Plain | Sealing::Unsaid => {
                    self.turn() == Turn::Off && self.journal.phase == Phase::Settled
                }
                _ => false,
            };
            if switched || Journal::load(&self.home).is_none() {
                return Ok(false);
            }
            before()?;
            self.journal.phase = Phase::GivingUp;
            self.journal.save(&self.home)?;
        }
        self.given_up().map(|_| true)
    }

    // Kept in the journal before anything is undone, so a cut half way is undone the rest of the way next time.
    fn given_up(&self) -> Result<Stepped, Hitch> {
        let metered = Metered::over(&*self.plain, &self.home, Class::Sealing);
        let (text, revision) = word(&metered)?;
        if let Some(back) = tisty_sync::dropped(&text, &self.journal.claim()) {
            rewrite(&metered, &back, &revision)?;
        }
        let (now, _) = word(&metered)?;
        // What another machine claimed or switched to since is theirs, and nothing of it is undone here.
        let left_as_it_was = match (self.journal.before(), tisty_sync::sealing_in(&now)) {
            (None, Sealing::Plain | Sealing::Unsaid) => true,
            (Some(before), Sealing::Sealed(said)) => said == before,
            _ => false,
        };
        let off = self.turn() == Turn::Off;
        let (_, read) = word(&metered)?;
        let still = |done: usize| -> Result<bool, Hitch> {
            Ok(!done.is_multiple_of(WIPED_BETWEEN_LOOKS) || word(&metered)?.1 == read)
        };
        if left_as_it_was && !off {
            let sealed = self.sealed();
            let names: Vec<String> = metered
                .list(&crate::sealed::folder(self.journal.turned))?
                .into_iter()
                .map(|one| one.name)
                .filter(|name| !sealed.is_mark(name))
                .collect();
            for (done, name) in names.iter().enumerate() {
                if !still(done)? {
                    forget(&self.home);
                    return Ok(Stepped::GaveUp);
                }
                deleted(&metered, name)?;
            }
            if word(&metered)?.1 == read {
                sealed.unmark()?;
            }
        }
        if left_as_it_was && off {
            // Another machine's copies are not listed here, so every plain one its sealed twin still stands for goes.
            let copies: Vec<String> = match self.journal.orphan {
                true => standing_twins(&metered, &self.sealed())?,
                false => twins(&self.home).into_keys().collect(),
            };
            for (done, name) in copies.iter().enumerate() {
                if !still(done)? {
                    break;
                }
                deleted(&metered, name)?;
            }
        }
        forget(&self.home);
        Ok(Stepped::GaveUp)
    }

    fn owed(&self, from: &dyn Remote, to: &dyn Remote) -> Result<Owed, Hitch> {
        let folds = from.limits().folds_case;
        let (room, held) = (to.limits().most_per_file, from.limits().most_per_file);
        let listed = |side: &dyn Remote| -> Result<BTreeMap<String, Seen>, Hitch> {
            Ok(side
                .list("")?
                .into_iter()
                .filter(|one| ours_to_turn(&one.name, folds))
                .map(|one| (one.name.clone(), one))
                .collect())
        };
        let (sources, there) = (listed(from)?, listed(to)?);
        let twins = twins(&self.home);
        let mut owed = Owed {
            copy: Vec::new(),
            // One too big for the side read from was never there to copy, so it is never taken for gone.
            gone: there
                .iter()
                .filter(|(name, one)| !sources.contains_key(*name) && one.bytes <= held)
                .map(|(name, _)| name.clone())
                .collect(),
            refused: BTreeMap::new(),
            done: 0,
        };
        for (name, source) in sources {
            if source.bytes > room {
                if there.contains_key(&name) {
                    owed.gone.push(name.clone());
                }
                owed.refused.insert(name, source.bytes);
                continue;
            }
            let twin = twins.get(&name);
            let same = there
                .get(&name)
                .is_some_and(|one| one.bytes == source.bytes)
                && twin
                    .is_some_and(|twin| twin.from == source.revision && twin.bytes == source.bytes);
            match same {
                true => owed.done += 1,
                false => owed.copy.push(source),
            }
        }
        Ok(owed)
    }

    fn copied(&self, from: &dyn Remote, to: &dyn Remote, owed: &mut Owed) -> Result<(), Hitch> {
        let gone = owed.gone.len().min(BATCH);
        for name in owed.gone.drain(..gone).collect::<Vec<_>>() {
            deleted(to, &name)?;
        }
        let mut carried = 0;
        let copy = owed
            .copy
            .iter()
            .take(BATCH - gone)
            .take_while(|one| {
                let room = carried < BATCH_BYTES;
                carried += one.bytes;
                room
            })
            .count();
        for source in owed.copy.drain(..copy).collect::<Vec<_>>() {
            let held = crate::temp::Temp::new();
            let mut file = held.create().map_err(broke)?;
            let got = match from.fetch(&source.name, 0, &mut file) {
                Ok(got) => got,
                Err(Hitch::Missing(_)) => continue,
                Err(other) => return Err(other),
            };
            drop(file);
            to.put(&source.name, &held.0, Expect::Any)?;
            twinned(
                &self.home,
                &Twin {
                    name: source.name.clone(),
                    from: got.revision,
                    bytes: got.bytes,
                },
            )?;
            owed.done += 1;
        }
        Ok(())
    }

    fn opens_one(&self, sealed: &dyn Remote) -> Result<(), Hitch> {
        let folds = sealed.limits().folds_case;
        let smallest = sealed
            .list(crate::STORE)?
            .into_iter()
            .filter(|one| ours_to_turn(&one.name, folds))
            .min_by_key(|one| one.bytes);
        match smallest {
            Some(one) => sealed.fetch(&one.name, 0, &mut std::io::sink()).map(|_| ()),
            None => Ok(()),
        }
    }
}

// Only a name whose twin stands with the same size goes, and the word is read again every batch in case a turn began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wiped {
    pub gone: usize,
    pub left: usize,
}

pub fn wipe_behind(
    plain: Arc<dyn Remote>,
    home: &Path,
    key: CloudKey,
    cloud: &str,
) -> Result<Wiped, Hitch> {
    let _held = locked(home)?;
    let metered = Metered::over(&*plain, home, Class::Sealing);
    let (text, revision) = word(&metered)?;
    let word_to_be = tisty_sync::sealed_word(cloud, key.turned());
    let sealed = sealed_over(&*plain, home, key, cloud);
    let (behind, kept): (&dyn Remote, &dyn Remote) = match tisty_sync::sealing_in(&text) {
        Sealing::Sealed(said) if said == word_to_be => (&metered, &sealed),
        Sealing::Plain | Sealing::Unsaid => (&sealed, &metered),
        _ => return Err(turned_away(cloud)),
    };
    let mut gone: usize = 0;
    let (twins, left) = twins_and_rest(behind, kept)?;
    for name in twins {
        if gone.is_multiple_of(WIPED_BETWEEN_LOOKS) && word(&metered)?.1 != revision {
            return Err(turned_away(cloud));
        }
        deleted(behind, &name)?;
        gone += 1;
    }
    Ok(Wiped { gone, left })
}

fn standing_twins(behind: &dyn Remote, kept: &dyn Remote) -> Result<Vec<String>, Hitch> {
    Ok(twins_and_rest(behind, kept)?.0)
}

fn twins_and_rest(behind: &dyn Remote, kept: &dyn Remote) -> Result<(Vec<String>, usize), Hitch> {
    let folds = behind.limits().folds_case;
    let standing: BTreeMap<String, u64> = kept
        .list("")?
        .into_iter()
        .filter(|one| ours_to_turn(&one.name, folds))
        .map(|one| (one.name, one.bytes))
        .collect();
    let (twins, rest): (Vec<_>, Vec<_>) = behind
        .list("")?
        .into_iter()
        .filter(|one| ours_to_turn(&one.name, folds))
        .partition(|one| standing.get(&one.name) == Some(&one.bytes));
    Ok((twins.into_iter().map(|one| one.name).collect(), rest.len()))
}

pub fn turn_size(plain: &dyn Remote) -> Result<u64, Hitch> {
    let folds = plain.limits().folds_case;
    Ok(plain
        .list("")?
        .into_iter()
        .filter(|one| ours_to_turn(&one.name, folds))
        .map(|one| one.bytes)
        .sum())
}

/// How much a rekey copies, and so the room it needs beside: everything the key now in use seals.
pub fn rekey_size(plain: &dyn Remote, turned: u32) -> Result<u64, Hitch> {
    Ok(plain
        .list(&crate::sealed::folder(turned))?
        .into_iter()
        .map(|one| one.bytes)
        .sum())
}

fn says(said: &str, cloud: &str, key: Option<&CloudKey>) -> bool {
    key.is_some_and(|key| said == tisty_sync::sealed_word(cloud, key.turned()))
}

/// The turn of the key a cloud in the clear has to be sealed with: none before it is taken there again.
pub fn turn_to_seal(
    plain: &dyn Remote,
    home: &Path,
    key: &CloudKey,
    cloud: &str,
) -> Result<u32, Hitch> {
    let (text, _) = word(&Metered::over(plain, home, Class::Sealing))?;
    turned_up_there(plain, home, key, cloud, &text)
}

// An emptied cloud says no turn in its word and this machine keeps none, but the marks of the keys done with stay.
fn turned_up_there(
    plain: &dyn Remote,
    home: &Path,
    key: &CloudKey,
    cloud: &str,
    text: &str,
) -> Result<u32, Hitch> {
    let mut turned = tisty_sync::key_turn_in(text).max(super::standing::key_turn(home, cloud));
    loop {
        crate::marks::within(cloud, turned)?;
        let metered = Metered::over(plain, home, Class::Sealing);
        let sealed = crate::Sealed::at_turn(metered, key.clone(), cloud, turned);
        match sealed.marked()? {
            Some(Mark::Turned) => {
                turned = turned.checked_add(1).ok_or_else(|| turned_away(cloud))?;
            }
            _ => return Ok(turned),
        }
    }
}

/// Whether the place names this very key and holds a mark only it could make: what a machine asks before it names the
/// key in the log or keeps it as the one in use.
pub fn stands(plain: &dyn Remote, home: &Path, key: &CloudKey, cloud: &str) -> Result<bool, Hitch> {
    let metered = Metered::over(plain, home, Class::Sealing);
    let (text, _) = word(&metered)?;
    match tisty_sync::sealing_in(&text) {
        Sealing::Sealed(said) if says(&said, cloud, Some(key)) => {
            let sealed = sealed_over(plain, home, key.clone(), cloud);
            Ok(matches!(sealed.marked()?, Some(Mark::Holds)))
        }
        _ => Ok(false),
    }
}

/// Ends what a rekey left once the place switched, from any machine with the new key and as many times as it takes.
/// Only what the new copy also holds goes; the rest is counted, and goes too once the person `asked` for it.
pub fn finish_rekey(
    plain: Arc<dyn Remote>,
    home: &Path,
    key: &CloudKey,
    cloud: &str,
    asked: bool,
) -> Result<Wiped, Hitch> {
    let _held = locked(home)?;
    if Journal::load(home).is_some() || !stands(&*plain, home, key, cloud)? {
        return Err(turned_away(cloud));
    }
    super::standing::key_turned(home, cloud, key.turned()).map_err(broke)?;
    let past = Past {
        plain: &*plain,
        home,
        key,
        cloud,
        turned: key.turned(),
    };
    past.marked()?;
    let mut sweep = past.dead(&BTreeMap::new(), asked)?;
    past.buried(&mut sweep, usize::MAX)?;
    Ok(Wiped {
        gone: sweep.gone,
        left: sweep.left,
    })
}

fn word_sealed(text: &str) -> String {
    match tisty_sync::sealing_in(text) {
        Sealing::Sealed(said) => said,
        _ => String::new(),
    }
}

/// The folders of the keys that came before, once the place is past them.
struct Past<'a> {
    plain: &'a dyn Remote,
    home: &'a Path,
    key: &'a CloudKey,
    cloud: &'a str,
    turned: u32,
}

impl Past<'_> {
    // The key at hand opens nothing of another turn, and listing and taking away need none.
    fn folder(&self, turned: u32) -> crate::Sealed<Metered<'_>> {
        crate::Sealed::at_turn(
            Metered::over(self.plain, self.home, Class::Sealing),
            self.key.clone(),
            self.cloud,
            turned,
        )
    }

    fn still(&self, text: &str) -> Result<(), Hitch> {
        match tisty_sync::key_turn_in(text) >= self.turned {
            true => Ok(()),
            false => Err(turned_away(self.cloud)),
        }
    }

    fn marked(&self) -> Result<(), Hitch> {
        let metered = Metered::over(self.plain, self.home, Class::Sealing);
        crate::marks::retired(&metered, self.cloud, self.turned)
    }

    // Dead is what a twin says was copied from here just as it is, or, with no twin, what stands in the new copy with the same size.
    fn dead(&self, twins: &BTreeMap<String, Twin>, asked: bool) -> Result<Sweep, Hitch> {
        let folds = self.plain.limits().folds_case;
        let listed = |turned: u32| -> Result<Vec<Seen>, Hitch> {
            let mut seen = self.folder(turned).list("")?;
            seen.retain(|one| ours_to_turn(&one.name, folds));
            Ok(seen)
        };
        let standing: BTreeMap<String, u64> = listed(self.turned)?
            .into_iter()
            .map(|one| (one.name, one.bytes))
            .collect();
        let mut sweep = Sweep {
            dead: Vec::new(),
            gone: 0,
            left: 0,
        };
        for turned in 0..self.turned {
            for one in listed(turned)? {
                let copied = match twins.get(&one.name) {
                    Some(twin) => twin.from == one.revision,
                    None => standing.get(&one.name) == Some(&one.bytes),
                };
                match asked || copied {
                    true => sweep.dead.push(Dead {
                        turned,
                        name: one.name,
                        revision: one.revision,
                    }),
                    false => sweep.left += 1,
                }
            }
        }
        Ok(sweep)
    }

    fn buried(&self, sweep: &mut Sweep, most: usize) -> Result<(), Hitch> {
        let metered = Metered::over(self.plain, self.home, Class::Sealing);
        let some = sweep.dead.len().min(most);
        for (at, one) in sweep.dead.drain(..some).enumerate() {
            if at.is_multiple_of(WIPED_BETWEEN_LOOKS) {
                self.still(&word(&metered)?.0)?;
            }
            let as_seen = Some(one.revision.as_str()).filter(|revision| !revision.is_empty());
            match self.folder(one.turned).delete(&one.name, as_seen) {
                Ok(()) | Err(Hitch::Missing(_)) => sweep.gone += 1,
                Err(Hitch::Changed(_)) => sweep.left += 1,
                Err(other) => return Err(other),
            }
        }
        Ok(())
    }
}

// The nonce says when a claim was made and the turn stirs the word as it works, so the word tells how long it stood still.
pub fn idle_for(text: &str) -> Option<u64> {
    let claim = tisty_sync::claim_in(text)?;
    let (_, nonce) = claim.split_once(':')?;
    let made = u64::try_from(nonce.parse::<u128>().ok()? / 1_000_000_000).unwrap_or(u64::MAX);
    let last = tisty_sync::stirred_in(text).map_or(made, |stirred| stirred.max(made));
    Some(now().saturating_sub(last))
}

pub fn turn_of(text: &str) -> Option<Turn> {
    tisty_sync::turn_in(text)
}
