use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tisty_share_proto::cloud::CloudKey;
use tisty_sync::{NAMED, SealedAs, Sealing, Trouble, Turn};

use super::budget::{Class, Metered};
use super::deleted::Deleted;
use super::lock::{Held, SEALING};
use super::policy::now;
use super::ruling::{self, Rules, Ruling};
use crate::sealed::Opened;
use crate::{Expect, Hitch, Remote, Seen};

pub(crate) mod aside;
use aside::{Lasts, Mended, Sides};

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
    /// The files that do not open with their own key, by the revision that was read.
    #[serde(default)]
    damaged: BTreeMap<String, String>,
    /// The documents among those that went from this computer instead.
    #[serde(default)]
    mended: BTreeMap<String, Mended>,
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
    /// The turn of the key written to, or of the one read when turning off.
    pub turned: u32,
    pub switched: bool,
    pub cloud: String,
    /// The name of the key this turn goes on with.
    pub named: String,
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
    lasts: Option<Lasts>,
}

struct Sweep {
    dead: Vec<Dead>,
    gone: usize,
    left: usize,
}

struct Dead {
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
    ruling::word(remote)?
        .map(|(text, seen)| (text, seen.revision))
        .ok_or_else(|| Hitch::Missing(NAMED.to_string()))
}

// Only the word that stands can be written over, so writing it just as it was read also proves it is no older one.
fn rewrite(remote: &dyn Remote, text: &str, revision: &str) -> Result<String, Hitch> {
    let held = crate::temp::Temp::new();
    let mut file = held.create().map_err(broke)?;
    file.write_all(text.as_bytes()).map_err(broke)?;
    drop(file);
    let seen = remote.put(NAMED, &held.0, Expect::Revision(revision.to_string()))?;
    Ok(seen.revision)
}

fn sealed_over<'a>(
    plain: &'a dyn Remote,
    home: &'a Path,
    key: CloudKey,
    cloud: &str,
) -> crate::Sealed<Metered<'a>> {
    crate::Sealed::new(Metered::over(plain, home, Class::Sealing), key, cloud)
}

pub(crate) fn ours_to_turn(name: &str, folds: bool) -> bool {
    (super::mirror::mirrored(name) || super::index::on_shelf(name))
        && !crate::sealed::stays_plain(name, folds)
        && sealed_inside(name).is_none()
}

// The folder of whichever key, since one emptied half way or a change given up leaves more than one.
fn sealed_inside(name: &str) -> Option<&str> {
    let (top, inside) = name.split_once('/')?;
    crate::sealed::is_folder(top).then_some(inside)
}

/// Fails where the key opens none of what is there, tried from the lightest. With nothing there it has nothing to prove.
pub(super) fn opens_any(sealed: &dyn Remote, all: &[&Seen]) -> Result<(), Hitch> {
    match opens_one(sealed, all)? {
        Some(false) => Err(Hitch::Barred(Trouble::OtherPhrase(
            sealed.root().to_string(),
        ))),
        _ => Ok(()),
    }
}

/// Whether the key opens any of them, or none where nothing is there.
pub(super) fn opens_one(sealed: &dyn Remote, all: &[&Seen]) -> Result<Option<bool>, Hitch> {
    let mut lightest: Vec<&&Seen> = all.iter().collect();
    lightest.sort_by_key(|one| one.bytes);
    let mut unread = false;
    for one in lightest {
        match sealed.fetch(&one.name, 0, &mut std::io::sink()) {
            Ok(_) => return Ok(Some(true)),
            Err(Hitch::Broke(_)) => unread = true,
            Err(Hitch::Missing(_)) => {}
            Err(other) => return Err(other),
        }
    }
    Ok(unread.then_some(false))
}

/// Whether any of these is a file some key seals. Marks alone are what an emptied cloud keeps, and tell of nothing left.
pub(super) fn sealed_in_sight(all: &[Seen], folds: bool) -> bool {
    all.iter()
        .filter_map(|one| sealed_inside(&one.name))
        .any(|inside| ours_to_turn(inside, folds))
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
    fn before(&self) -> Option<SealedAs> {
        match self.turn() {
            Turn::On => None,
            Turn::Off => Some(SealedAs::of(self.cloud.as_str(), self.turned)),
            Turn::Rekey => Some(SealedAs::of(
                self.cloud.as_str(),
                self.turned.saturating_sub(1),
            )),
        }
    }

    fn after(&self) -> Option<SealedAs> {
        (self.turn() != Turn::Off).then(|| SealedAs::of(self.cloud.as_str(), self.turned))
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
            if matches!(
                tisty_sync::sealing_in(&text),
                Sealing::Copying(_) | Sealing::Closed
            ) {
                return Err(turned_away(cloud));
            }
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
            let ruling = Ruling::over(&metered, home, cloud);
            match (reads, ruling.rules(&text)?) {
                (_, Rules::Key(turned)) if turn == Turn::Off && turned > 0 => {
                    return Err(Hitch::Barred(Trouble::Refused(
                        "a cloud whose key was turned is not taken back to the clear".into(),
                    )));
                }
                (None, Rules::NoKey { next }) if key.turned() == next => {}
                (Some(reads), Rules::Key(turned)) if follows && reads.turned() == turned => {
                    ruling.holds(reads)?;
                }
                (Some(_), Rules::NoKey { .. }) => {
                    return Err(Hitch::Barred(Trouble::Unsealed(cloud.to_string())));
                }
                _ => return Err(Hitch::Barred(Trouble::Sealed(cloud.to_string()))),
            }
            ruling.cleaned_up(reads.unwrap_or(&key).turned())?;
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
            damaged: BTreeMap::new(),
            mended: BTreeMap::new(),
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
            lasts: None,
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
            lasts: None,
        })
    }

    pub fn left(home: &Path) -> Option<Left> {
        Journal::load(home).map(|journal| Left {
            on: journal.on,
            turn: journal.turn(),
            turned: journal.turned,
            switched: journal.phase == Phase::Switched,
            closed: matches!(journal.phase, Phase::Closed | Phase::Settled),
            giving_up: journal.phase == Phase::GivingUp,
            cloud: journal.cloud,
            named: journal.named,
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
        let Some(claim) = tisty_sync::claim_in(&text) else {
            return Ok(None);
        };
        let (Some((device, nonce)), Some(turn)) = (claim.split_once(':'), turn_of(&text)) else {
            return Ok(None);
        };
        if idle_for(&text).is_none_or(|idle| idle < idle_after) {
            return Ok(None);
        }
        let turned = match (turn, Ruling::over(&metered, home, cloud).rules(&text)?) {
            (Turn::On, Rules::NoKey { next }) => next.max(key.turned()),
            (Turn::Off, Rules::Key(turned)) => turned,
            (Turn::Rekey, Rules::Key(turned)) => turned + 1,
            _ => return Err(turned_away(cloud)),
        };
        drop(metered);
        before(turn)?;
        let mut turning = Self {
            plain,
            home: home.to_path_buf(),
            was: None,
            sweep: None,
            lasts: None,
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
                damaged: BTreeMap::new(),
                mended: BTreeMap::new(),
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
        // Once the place switched the journal is what counts, whatever the word shows.
        if self.journal.phase == Phase::Switched {
            return self.swept();
        }
        let metered = Metered::over(&*plain, &home, Class::Sealing);
        let (text, revision) = word(&metered)?;
        let claim = self.journal.claim();
        let cloud = self.journal.cloud.clone();
        let way = self.turn();
        let (before, after) = (self.journal.before(), self.journal.after());
        let ours = tisty_sync::claimed_by(&text, &claim);
        match (self.journal.phase, tisty_sync::sealing_in(&text)) {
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
        let (to, opens): (&dyn Remote, _) = match (way, &was) {
            (Turn::On, _) => (&sealed, None),
            (Turn::Off, _) => (&metered, Some(&sealed)),
            (Turn::Rekey, Some(was)) => (&sealed, Some(was)),
            (Turn::Rekey, None) => return Err(turned_away(&cloud)),
        };
        let sides = Sides {
            from: opens.map_or(&metered, |opens| opens),
            to,
            opens,
        };
        match self.journal.phase {
            Phase::Claimed => match self.batch(&sides)? {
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
            Phase::Closed => match self.batch(&sides)? {
                0 if now() < self.journal.closed + SETTLE => {
                    self.pending = None;
                    Ok(Stepped::Settling { left: 0 })
                }
                0 if !self.set_aside(&metered, &sides)? => Ok(Stepped::Settling { left: 1 }),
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
                let switched = tisty_sync::switched(&text, &claim, after.as_ref())
                    .ok_or_else(|| turned_away(&cloud))?;
                if way == Turn::On {
                    super::knock::sealed_again(&metered)?;
                }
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
        let now = SealedAs::of(self.journal.cloud.as_str(), self.journal.turned);
        ruling::used(&self.home, &now)?;
        if self.turn() != Turn::Rekey {
            forget(&self.home);
            return Ok(Stepped::Done);
        }
        self.pending = None;
        self.journal.phase = Phase::Switched;
        self.journal.save(&self.home)?;
        self.past().marked()?;
        Ok(Stepped::Switched)
    }

    fn swept(&mut self) -> Result<Stepped, Hitch> {
        let begun = self.sweep.take();
        let past = self.past();
        let mut sweep = match begun {
            Some(sweep) => sweep,
            None => {
                past.marked()?;
                past.dead(Some(&twins(&self.home)))?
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
            cloud: &self.journal.cloud,
            turned: self.journal.turned,
        }
    }

    fn done(&self) -> usize {
        self.pending.as_ref().map_or(0, |owed| owed.done)
    }

    // Listed again only once a batch runs dry, so a large cloud is not read whole for every batch.
    fn batch(&mut self, sides: &Sides) -> Result<usize, Hitch> {
        let mut owed = match self.pending.take() {
            Some(owed) if owed.left() > 0 => owed,
            _ => self.owed(sides)?,
        };
        self.journal.refused = owed.refused.clone();
        if owed.left() == 0 {
            self.damaged_within(owed.done)?;
            self.pending = Some(owed);
            return Ok(0);
        }
        self.copied(sides, &mut owed)?;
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
            Ok(_) => self.held_claim(metered),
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
        self.given_up().map(|reached| reached == Stepped::GaveUp)
    }

    // Kept in the journal before anything is undone, so a cut half way is undone the rest of the way next time.
    fn given_up(&mut self) -> Result<Stepped, Hitch> {
        let metered = Metered::over(&*self.plain, &self.home, Class::Sealing);
        let (text, revision) = word(&metered)?;
        let dropped = tisty_sync::dropped(&text, &self.journal.claim());
        let now = dropped.as_deref().unwrap_or(&text);
        // The place had switched all the same, and the copy before is still owed its clean-up.
        if self.journal.rekey
            && !self.journal.orphan
            && matches!(tisty_sync::sealing_in(now), Sealing::Sealed(said) if self.journal.after().as_ref() == Some(&said))
        {
            return self.arrived();
        }
        // What another machine claimed or switched to since is theirs, and nothing of it is undone here.
        let left_as_it_was = match (self.journal.before(), tisty_sync::sealing_in(now)) {
            (None, Sealing::Plain | Sealing::Unsaid) => true,
            (Some(before), Sealing::Sealed(said)) => said == before,
            _ => false,
        };
        let off = self.turn() == Turn::Off;
        let read = match dropped.is_some() || left_as_it_was {
            true => rewrite(&metered, now, &revision)?,
            false => revision,
        };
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
                // Only a rekey sets aside in the folder it fills; what is there otherwise is from a turn before.
                .filter(|name| self.journal.rekey || aside::name_of(name).is_none())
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

    fn owed(&mut self, sides: &Sides) -> Result<Owed, Hitch> {
        let (from, to) = (sides.from, sides.to);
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
        let (damaged, mended) = (&mut self.journal.damaged, &mut self.journal.mended);
        damaged.retain(|name, _| sources.contains_key(name));
        mended.retain(|name, _| sources.contains_key(name));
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
            if damaged.get(&name) == Some(&source.revision) {
                continue;
            }
            if there.contains_key(&name) && mended.get(&name).is_some_and(|one| one.of(&source)) {
                owed.done += 1;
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

    fn copied(&mut self, sides: &Sides, owed: &mut Owed) -> Result<(), Hitch> {
        let to = sides.to;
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
            let read = match sides.opens {
                Some(sealed) => aside::opened(sealed, &source.name, &mut file),
                None => sides
                    .from
                    .fetch(&source.name, 0, &mut file)
                    .map(Opened::Whole),
            };
            let got = match read {
                Ok(Opened::Whole(got)) => got,
                Ok(Opened::Damaged(got, why)) => {
                    owed.done +=
                        usize::from(self.mended(sides, &source.name, got.revision, &why)?);
                    continue;
                }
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
            self.journal.damaged.remove(&source.name);
            self.journal.mended.remove(&source.name);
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

// The word is read again every batch in case a turn began.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Wiped {
    pub gone: usize,
    pub left: usize,
    /// Whether a computer wrote here after the copy, so only what stands the same on both sides went.
    pub late: bool,
}

pub fn wipe_behind(
    plain: Arc<dyn Remote>,
    home: &Path,
    key: CloudKey,
    cloud: &str,
) -> Result<Wiped, Hitch> {
    wiped(plain, home, key, cloud, None)
}

/// The same, and the plain copy goes too of the documents deleted since, which left no sealed twin to go by.
pub fn wipe_behind_knowing(
    plain: Arc<dyn Remote>,
    home: &Path,
    key: CloudKey,
    cloud: &str,
    deleted: &Deleted,
) -> Result<Wiped, Hitch> {
    wiped(plain, home, key, cloud, Some(deleted))
}

fn wiped(
    plain: Arc<dyn Remote>,
    home: &Path,
    key: CloudKey,
    cloud: &str,
    deleted: Option<&Deleted>,
) -> Result<Wiped, Hitch> {
    let _held = locked(home)?;
    let metered = Metered::over(&*plain, home, Class::Sealing);
    let (text, revision) = word(&metered)?;
    if matches!(
        tisty_sync::sealing_in(&text),
        Sealing::Copying(_) | Sealing::Closed
    ) {
        return Err(turned_away(cloud));
    }
    let rules = Ruling::over(&metered, home, cloud).rules(&text)?;
    let turned = key.turned();
    let sealed = sealed_over(&*plain, home, key, cloud);
    let under_seal = match rules {
        Rules::Key(now) if now == turned => true,
        Rules::NoKey { .. } => false,
        Rules::Key(_) => return Err(turned_away(cloud)),
    };
    let revision = rewrite(&metered, &text, &revision)?;
    let (behind, (goes, left, late)): (&dyn Remote, _) = match under_seal {
        true => (&metered, sealed_since(&metered, &sealed, deleted)?),
        false => {
            let (twins, left) = twins_and_rest(&sealed, &metered)?;
            (&sealed, (twins, left, false))
        }
    };
    let mut wiped = Wiped {
        gone: 0,
        left,
        late,
    };
    for (at, one) in goes.iter().enumerate() {
        if at.is_multiple_of(WIPED_BETWEEN_LOOKS) && word(&metered)?.1 != revision {
            return Err(turned_away(cloud));
        }
        match behind.delete(&one.name, Some(&one.revision)) {
            Ok(()) | Err(Hitch::Missing(_)) => wiped.gone += 1,
            // Written since it was listed, so nothing is known of what it holds now.
            Err(Hitch::Changed(_)) => {
                wiped.left += 1;
                wiped.late |= super::histories::segment_of(&one.name).is_some();
            }
            Err(other) => return Err(other),
        }
    }
    Ok(wiped)
}

fn standing_twins(behind: &dyn Remote, kept: &dyn Remote) -> Result<Vec<String>, Hitch> {
    let twins = twins_and_rest(behind, kept)?.0;
    Ok(twins.into_iter().map(|one| one.name).collect())
}

fn twins_and_rest(behind: &dyn Remote, kept: &dyn Remote) -> Result<(Vec<Seen>, usize), Hitch> {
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
    Ok((twins, rest.len()))
}

// What the plain copy of a sealed place loses. Its files grew or changed under the seal since, so once every history is
// known to stand there whole a name is enough. That says nothing of a text that reached the plain copy late and without
// its line in the history: it goes, and stays only on the computer that wrote it. One that wrote late keeps its history.
fn sealed_since<R: Remote>(
    plain: &dyn Remote,
    sealed: &crate::Sealed<R>,
    deleted: Option<&Deleted>,
) -> Result<(Vec<Seen>, usize, bool), Hitch> {
    use super::histories::{From, Side, not_held, segment_of, stray_copy};
    let folds = plain.limits().folds_case;
    let (behind, (kept, damaged)) = (plain.list("")?, sealed.list_sound()?);
    let side = |listed, remote| Side {
        listed,
        from: From::Cloud(remote),
    };
    let under_seal = side(&kept, sealed);
    let late = not_held(&side(&behind, plain), &under_seal)?;
    let standing: BTreeMap<&str, u64> = kept
        .iter()
        .filter(|one| ours_to_turn(&one.name, folds))
        .map(|one| (one.name.as_str(), one.bytes))
        .collect();
    let cut = damaged.iter().any(|one| segment_of(&one.name).is_some());
    let shed = match deleted.filter(|_| late.is_empty() && !cut) {
        Some(deleted) => deleted.papers(&under_seal)?,
        None => BTreeSet::new(),
    };
    // A round moves what an old build left on a shelf to the flat folder, and only under the seal.
    let moved = |one: &Seen| {
        let flat = super::shelf::flat_name(&one.name)?;
        standing
            .get(flat.as_str())
            .filter(|bytes| **bytes == one.bytes)
    };
    let goes = |one: &Seen| {
        let twin = standing.get(one.name.as_str()).or_else(|| moved(one));
        match segment_of(&one.name) {
            Some((device, _)) if late.contains(device) => false,
            Some(_) if late.is_empty() => true,
            _ => match twin {
                Some(bytes) => late.is_empty() || *bytes == one.bytes,
                None => shed.contains(&one.name),
            },
        }
    };
    // Nothing seals nor reads one of these, so it is only told of.
    let strays = behind.iter().filter(|one| stray_copy(&one.name)).count();
    let (mut goes, rest): (Vec<_>, Vec<_>) = behind
        .into_iter()
        .filter(|one| ours_to_turn(&one.name, folds))
        .partition(goes);
    // Histories go last and from their end, so a wipe cut short leaves the start of each, which still reads as held.
    goes.sort_by_key(|one| {
        segment_of(&one.name).map(|(_, number)| std::cmp::Reverse(number.unwrap_or(u64::MAX)))
    });
    Ok((goes, rest.len() + strays, !late.is_empty()))
}

#[derive(Default)]
pub(super) struct InTheClear {
    pub ours: Vec<Seen>,
    /// Files Tisty does not know for its own, which stay where the person left them.
    pub theirs: usize,
}

/// What Tisty wrote in the clear before the place was sealed, never a file the person keeps in the same folders.
pub(super) fn left_plain(beneath: &dyn Remote) -> Result<InTheClear, Hitch> {
    let folds = beneath.limits().folds_case;
    let all = beneath.list("")?;
    let writers: BTreeSet<String> = all.iter().filter_map(|one| writer_of(&one.name)).collect();
    let (ours, rest): (Vec<Seen>, Vec<Seen>) = all
        .into_iter()
        .filter(|one| sealed_inside(&one.name).is_none())
        .filter(|one| !crate::sealed::stays_plain(&one.name, folds))
        .partition(|one| {
            super::knock::is_ours(&one.name)
                || ours_to_turn(&one.name, folds) && backed(&one.name, &writers)
        });
    Ok(InTheClear {
        ours,
        theirs: rest.len(),
    })
}

/// The same, with every attachment the log does not know read before anything goes, since a name can only look like Tisty's.
pub(super) fn left_plain_for_sure(
    beneath: &dyn Remote,
    known: &BTreeSet<String>,
) -> Result<InTheClear, Hitch> {
    let InTheClear { ours, mut theirs } = left_plain(beneath)?;
    let vouched = |name: &str| {
        !super::index::on_shelf(name)
            || tisty_core::attach::canonical(name).is_some_and(|flat| known.contains(&flat))
    };
    let mut sure = Vec::with_capacity(ours.len());
    for one in ours {
        match vouched(&one.name) || super::shelf::holds_what_its_name_says(beneath, &one.name)? {
            true => sure.push(one),
            false => theirs += 1,
        }
    }
    Ok(InTheClear { ours: sure, theirs })
}

/// Whether a place not sealed yet holds copies of this store in the clear, where a sealed one would lie beside them.
pub fn clear_copies_in(plain: &dyn Remote, machines: &BTreeSet<String>) -> Result<bool, Hitch> {
    match word(plain) {
        Ok((text, _)) => {
            return Ok(matches!(
                tisty_sync::sealing_in(&text),
                Sealing::Plain | Sealing::Unsaid
            ));
        }
        Err(Hitch::Missing(_)) => {}
        Err(other) => return Err(other),
    }
    let folds = plain.limits().folds_case;
    let all = plain.list("")?;
    let mut writers = machines.clone();
    writers.extend(all.iter().filter_map(|one| writer_of(&one.name)));
    Ok(all
        .iter()
        .any(|one| ours_to_turn(&one.name, folds) && backed(&one.name, &writers)))
}

// Read from the sealed history too, since the one in the clear may have gone before a wipe was cut short.
fn writer_of(name: &str) -> Option<String> {
    let name = sealed_inside(name).unwrap_or(name);
    let (device, leaf) = name
        .strip_prefix(tisty_sync::STORE)?
        .strip_prefix('/')?
        .split_once('/')?;
    (tisty_core::store::is_device_name(device) && tisty_core::store::is_segment(leaf))
        .then(|| device.to_string())
}

fn backed(name: &str, writers: &BTreeSet<String>) -> bool {
    if super::index::on_shelf(name) {
        return super::shelf::ours_by_name(name);
    }
    let Some((top, rest)) = name.split_once('/') else {
        return false;
    };
    match top == tisty_sync::STORE {
        true => rest
            .split_once('/')
            .is_some_and(|(device, _)| writers.contains(device)),
        // A document is named after its computer, without the start every computer's name shares.
        false => rest.rsplit_once('-').is_some_and(|(device, _)| {
            writers.contains(device) || writers.contains(&format!("dev_{device}"))
        }),
    }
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

/// The turn of the key a cloud in the clear has to be sealed with: none before it is taken there again.
pub fn turn_to_seal(plain: &dyn Remote, home: &Path, cloud: &str) -> Result<u32, Hitch> {
    let metered = Metered::over(plain, home, Class::Sealing);
    let (text, _) = word(&metered)?;
    match Ruling::over(&metered, home, cloud).rules(&text)? {
        Rules::NoKey { next } => Ok(next),
        Rules::Key(turned) => Ok(turned),
    }
}

/// The turn of the key the place itself is sealed with now. With no word up there its marks tell, and never less than
/// this machine last heard.
pub fn turn_there(plain: &dyn Remote, home: &Path, cloud: &str, heard: u32) -> Result<u32, Hitch> {
    let metered = Metered::over(plain, home, Class::Sealing);
    let text = ruling::word(&metered)?.map_or_else(String::new, |(text, _)| text);
    match Ruling::over(&metered, home, cloud).rules(&text)? {
        Rules::Key(turned) => Ok(turned),
        Rules::NoKey { next } => Ok(next.max(heard)),
    }
}

/// Whether the place names this very key and holds a mark only it could make: what a machine asks before it names the
/// key in the log or keeps it as the one in use.
pub fn stands(plain: &dyn Remote, home: &Path, key: &CloudKey, cloud: &str) -> Result<bool, Hitch> {
    let metered = Metered::over(plain, home, Class::Sealing);
    let (text, _) = word(&metered)?;
    if !matches!(tisty_sync::sealing_in(&text), Sealing::Sealed(_)) {
        return Ok(false);
    }
    let ruling = Ruling::over(&metered, home, cloud);
    match ruling.rules(&text)? == Rules::Key(key.turned()) {
        true => ruling.opens(key, Some(&text)),
        false => Ok(false),
    }
}

/// Ends what a rekey left once the place switched, from any machine with the new key and as many times as it takes.
/// Which files came along only the machine that copied them can tell, so the copy before is counted here and goes once
/// the person `asked` for it.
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
    ruling::used(home, &SealedAs::of(cloud, key.turned()))?;
    let past = Past {
        plain: &*plain,
        home,
        cloud,
        turned: key.turned(),
    };
    past.marked()?;
    let mut sweep = past.dead(None)?;
    if !asked {
        return Ok(Wiped {
            gone: 0,
            left: sweep.dead.len(),
            late: false,
        });
    }
    past.buried(&mut sweep, usize::MAX)?;
    Ok(Wiped {
        gone: sweep.gone,
        left: sweep.left,
        late: false,
    })
}

/// Whether a cloud was deleted whole: it has no word, and no copy sealed with any key is in sight.
pub fn deleted_whole(plain: &dyn Remote, home: &Path) -> Result<bool, Hitch> {
    let metered = Metered::over(plain, home, Class::Sealing);
    if ruling::word(&metered)?.is_some() {
        return Ok(false);
    }
    let folds = metered.limits().folds_case;
    Ok(!sealed_in_sight(&metered.list("")?, folds))
}

/// The cloud a place holds sealed, or `born` where nothing of one is there yet, with none of what emptying its plain copy
/// would count beside it.
pub fn only_sealed_in(
    plain: &dyn Remote,
    home: &Path,
    born: Option<String>,
) -> Result<Option<String>, Hitch> {
    let metered = Metered::over(plain, home, Class::Sealing);
    let said = ruling::word(&metered)?.map(|(text, _)| tisty_sync::sealing_in(&text));
    let newborn = said.is_none();
    let Some(cloud) = (match said {
        Some(Sealing::Sealed(said)) => Some(said.cloud),
        Some(_) => None,
        None => born,
    }) else {
        return Ok(None);
    };
    let folds = metered.limits().folds_case;
    let all = metered.list("")?;
    let in_the_clear =
        |one: &Seen| ours_to_turn(&one.name, folds) || super::histories::stray_copy(&one.name);
    let alone = !all.iter().any(in_the_clear) && !(newborn && sealed_in_sight(&all, folds));
    Ok(alone.then_some(cloud))
}

/// The folders of the keys that came before, once the place is past them.
struct Past<'a> {
    plain: &'a dyn Remote,
    home: &'a Path,
    cloud: &'a str,
    turned: u32,
}

impl Past<'_> {
    fn still(&self) -> Result<(), Hitch> {
        let metered = Metered::over(self.plain, self.home, Class::Sealing);
        let past = ruling::word(&metered)?.is_some_and(|(text, _)| {
            Ruling::over(&metered, self.home, self.cloud).past(self.turned, &text)
        });
        past.then_some(()).ok_or_else(|| turned_away(self.cloud))
    }

    fn marked(&self) -> Result<(), Hitch> {
        let metered = Metered::over(self.plain, self.home, Class::Sealing);
        Ruling::over(&metered, self.home, self.cloud).retired(self.turned)
    }

    // Dead is what a twin says was copied from here just as it is, or everything when no twins are asked for.
    fn dead(&self, twins: Option<&BTreeMap<String, Twin>>) -> Result<Sweep, Hitch> {
        let metered = Metered::over(self.plain, self.home, Class::Sealing);
        let folds = metered.limits().folds_case;
        let mut sweep = Sweep {
            dead: Vec::new(),
            gone: 0,
            left: 0,
        };
        for turned in 0..self.turned {
            for one in metered.list(&crate::sealed::folder(turned))? {
                let Some(inside) = crate::marks::left_over(&one.name, self.turned, folds) else {
                    continue;
                };
                let dead = twins.is_none_or(|twins| {
                    [inside, &aside::at(self.turned, turned, inside)]
                        .into_iter()
                        .filter_map(|name| twins.get(name))
                        .any(|twin| twin.from == one.revision)
                });
                match dead {
                    true => sweep.dead.push(Dead {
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
                self.still()?;
            }
            let as_seen = Some(one.revision.as_str()).filter(|revision| !revision.is_empty());
            match metered.delete(&one.name, as_seen) {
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
