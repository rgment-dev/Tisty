//! Scripts the person approved once: which one, where it runs and for how long. It knows neither who wants it nor what for.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use tisty_platform::{self as platform, Current, Workplaces};

use crate::agents::{extension, hook_name, hook_run};
use crate::processes::{self, Ends, Held, NotRan, Output, Ran, Sink};
use crate::store::write_atomic;
use distro::There;

pub mod answers;
mod calling;
mod distro;
pub mod heard;
pub mod manner;
mod python;
mod shells;
mod standing;

pub use calling::{MARKS, known_agent, marked_agent};
pub use distro::{Distro, leads_into};
pub use manner::{Line, Manner, may_be_given};
pub use python::misnamed;
pub use shells::{Written, args, within_powershell, written as written_for_shells};
pub use standing::{Earlier, Of, Standing, State, approved_key, each_of, earlier, standing};

const FOLDER: &str = "addon-scripts";
const ROOMS: &str = "script-runs";
const RECORD: &str = "json";
const PAUSED: &str = "paused";
/// The command of Tisty that others call an approved script with.
pub const RUNS: &str = "run-script";
const VERSION: u32 = 1;
const RECORD_AT_MOST: usize = 1024 * 1024;
const PRINT_CHARS: usize = 12;
const LONGEST_OWNER: usize = 64;
const CLEARED_WITHIN: Duration = Duration::from_secs(1);
// Each makes an interpreter load code before the script's own, and a relative one, from the folder it works in.
pub(crate) const LOADS_MORE: [&str; 9] = [
    "BASH_ENV",
    "ENV",
    "NODE_OPTIONS",
    "NODE_PATH",
    "PYTHONHOME",
    "PYTHONPATH",
    "PYTHONPYCACHEPREFIX",
    "PYTHONSTARTUP",
    "PYTHONUSERBASE",
];
const BYTE_MARK: &str = "\u{feff}";
const OWNER_VAR: &str = "TISTY_PLUGIN";
const WITHIN_VAR: &str = "TISTY_SCRIPTS";

pub const SCRIPT_AT_MOST: usize = 1024 * 1024;
pub const LONGEST_SECONDS: u32 = 600;
/// Where in the cache the calls of approved scripts are kept, apart from those of hooks.
pub const CALLS: &str = "script-calls";

/// A folder the person let whoever asks work in, by the name of that yes and by what it led to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub id: String,
    pub at: PathBuf,
    /// Where it really was when it was approved, with every link followed.
    real: PathBuf,
    /// Written as a distro names it, and only for a script that runs there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    in_a_distro: bool,
}

impl Place {
    pub fn of(id: &str, at: &Path) -> std::io::Result<Self> {
        let real = std::fs::canonicalize(at)?;
        match real.is_dir() {
            true => Ok(Self {
                id: id.to_owned(),
                at: at.to_path_buf(),
                real,
                in_a_distro: false,
            }),
            false => Err(std::io::ErrorKind::NotADirectory.into()),
        }
    }

    pub fn real(&self) -> &Path {
        &self.real
    }

    // One in a distro is looked at there as it starts: from here it would start the distro only to look.
    fn stands(&self) -> bool {
        let link = |at: &Path| std::fs::read_link(at).ok();
        // It was on this computer when it was approved, and a link has led into a distro since.
        let led = || !self.on_a_distros_share() && leads_into(&self.at, &link).is_some();
        self.in_a_distro
            || !led()
                && std::fs::canonicalize(&self.at).is_ok_and(|now| now == self.real && now.is_dir())
    }
}

/// Everything Tisty gives a script. Nothing else reaches it but what its caller sends in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub owner: String,
    pub name: String,
    pub script: String,
    pub place: Option<Place>,
    /// The Linux distro it runs in; none runs it on this computer's own system.
    pub distro: Option<Distro>,
    pub seconds: u32,
    pub manner: Manner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rest {
    /// The person stopped it, and nothing is amiss.
    Paused,
    /// The person stopped it with its owner, and it goes on when that does.
    Off,
    /// The person took back the folder it runs in.
    PlaceTaken,
}

/// The program of this computer that runs a script, and what it is told before the script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Runner {
    pub program: PathBuf,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
}

impl Runner {
    /// The one found now for a script of that name. None for one that runs in a distro, which has its own.
    pub fn of(name: &str, distro: Option<&Distro>) -> Option<Self> {
        let ending = extension(name).filter(|_| distro.is_none())?;
        let (program, args) = hook_run::interpreter(ending).ok()?;
        Some(Self { program, args })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    v: u32,
    pub owner: String,
    pub name: String,
    pub print: String,
    pub place: Option<Place>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distro: Option<Distro>,
    /// What ran that kind of script here when the person approved it: whoever calls it finds no other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<Runner>,
    pub seconds: u32,
    pub at: jiff::Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<Rest>,
    /// What it hangs from is in the trash: it goes on once that is back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub away: bool,
    #[serde(default, skip_serializing_if = "Manner::plain")]
    pub manner: Manner,
}

impl Approval {
    pub fn covers(&self, wanted: &Wanted) -> bool {
        self.owner == wanted.owner
            && self.name == wanted.name
            && self.print == crate::attach::printed(wanted.script.as_bytes())
            && self.place == wanted.place
            && self.distro.as_ref().map(Distro::apart) == wanted.distro.as_ref().map(Distro::apart)
            && self.seconds == wanted.seconds
            && self.manner == wanted.manner
    }

    pub fn key(&self) -> String {
        key(&self.owner, &self.name)
    }

    /// For a hook, which was approved for whatever runs that kind of script at each call.
    pub fn with_what_runs_it_now(&self) -> Self {
        let now = Runner::of(&self.name, self.distro.as_ref());
        Self {
            runner: now.or_else(|| self.runner.clone()),
            ..self.clone()
        }
    }

    /// The line of that name, or the only one there is when it has none of its own. None is no line of this yes.
    pub fn line(&self, name: Option<&str>) -> Option<Line> {
        match name {
            None if self.manner.lines.is_empty() => Some(Line {
                name: String::new(),
                vars: Default::default(),
                answers: Vec::new(),
                about: None,
            }),
            None => None,
            Some(name) => self
                .manner
                .lines
                .iter()
                .find(|one| one.name == name)
                .cloned(),
        }
    }

    /// How each of its lines is named by whoever calls it.
    pub fn keys(&self) -> Vec<String> {
        match self.manner.lines.as_slice() {
            [] => vec![self.key()],
            lines => {
                let of = |one: &Line| format!("{}:{}", self.key(), one.name);
                lines.iter().map(of).collect()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unfit {
    Owner,
    Name,
    Script,
    Seconds,
    Distro,
    /// A folder of the distro for a script that runs out of it, or the other way round.
    Place,
    Manner,
    /// The line of a script of Python that names an encoding other than UTF-8.
    Encoding(usize),
    Io(String),
}

impl From<std::io::Error> for Unfit {
    fn from(why: std::io::Error) -> Self {
        Self::Io(why.to_string())
    }
}

impl From<crate::Error> for Unfit {
    fn from(why: crate::Error) -> Self {
        Self::Io(why.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    Absent,
    /// There is a yes and this Tisty cannot read it: a later one may have written it.
    Unread,
    Here(Box<Approval>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotRun {
    Paused,
    /// The folder it runs in is gone, leads somewhere else or was taken back.
    Place,
    /// The distro it runs in is gone, or did not answer.
    Distro,
    /// The copy kept is not the script the person approved.
    Changed,
    NoInterpreter,
    /// It is already running further up, and would start itself with no end.
    Within,
    Io(String),
}

/// How another program names it, in words no shell reads as anything else.
pub fn key(owner: &str, name: &str) -> String {
    format!("{owner}:{name}")
}

pub fn named(key: &str) -> Option<(&str, &str)> {
    key.split_once(':')
        .filter(|(owner, name)| fits_owner(owner) && fits_name(name))
}

/// As `named`, with the name of the line when it says one.
pub fn called(key: &str) -> Option<(&str, &str, Option<&str>)> {
    let whole = named(key).map(|(owner, name)| (owner, name, None));
    whole.or_else(|| {
        let (rest, line) = key.rsplit_once(':')?;
        let (owner, name) = named(rest)?;
        manner::fits_line(line).then_some((owner, name, Some(line)))
    })
}

fn fits_owner(owner: &str) -> bool {
    let plain = |one: u8| one.is_ascii_lowercase() || one.is_ascii_digit() || one == b'-';
    (1..=LONGEST_OWNER).contains(&owner.len())
        && !owner.starts_with('-')
        && owner.bytes().all(plain)
        && !crate::attach::reserved(owner)
}

// The name is a file's and nothing else: no separator, no drive, no device, and an ending Tisty knows how to run.
fn fits_name(name: &str) -> bool {
    hook_name(name) && !crate::attach::reserved(name)
}

/// Whether a script and one of its lines could be approved by those names. None of them says whose it is.
pub fn may_be_named(name: &str, line: Option<&str>) -> bool {
    fits_name(name) && line.is_none_or(manner::fits_line)
}

fn folder(home: &Path, owner: &str) -> PathBuf {
    home.join(FOLDER).join(owner)
}

fn record(home: &Path, owner: &str, name: &str) -> PathBuf {
    folder(home, owner).join(format!("{name}.{RECORD}"))
}

// Each copy is kept under its own print, so a new yes is written beside the one that runs.
fn copy(home: &Path, approval: &Approval) -> PathBuf {
    let short = approval.print.get(..PRINT_CHARS).unwrap_or(&approval.print);
    folder(home, &approval.owner).join(format!("{}.{short}", approval.name))
}

/// Whether this could be approved at all, before anybody is asked.
pub fn fits(wanted: &Wanted) -> Result<(), Unfit> {
    if !fits_owner(&wanted.owner) {
        return Err(Unfit::Owner);
    }
    if !fits_name(&wanted.name) {
        return Err(Unfit::Name);
    }
    if wanted.script.trim().is_empty() || wanted.script.len() > SCRIPT_AT_MOST {
        return Err(Unfit::Script);
    }
    if !(1..=LONGEST_SECONDS).contains(&wanted.seconds) {
        return Err(Unfit::Seconds);
    }
    if !wanted.distro.as_ref().is_none_or(Distro::fits) {
        return Err(Unfit::Distro);
    }
    let inner = wanted.distro.is_some();
    if wanted
        .place
        .as_ref()
        .is_some_and(|one| one.in_a_distro != inner)
    {
        return Err(Unfit::Place);
    }
    if !wanted.manner.fits() || (wanted.manner.where_called && wanted.place.is_some()) {
        return Err(Unfit::Manner);
    }
    said(&approved(wanted, jiff::Timestamp::UNIX_EPOCH))?;
    misnamed(&wanted.name, &wanted.script).map_or(Ok(()), |line| Err(Unfit::Encoding(line)))
}

fn approved(wanted: &Wanted, at: jiff::Timestamp) -> Approval {
    Approval {
        v: VERSION,
        owner: wanted.owner.clone(),
        name: wanted.name.clone(),
        print: crate::attach::printed(wanted.script.as_bytes()),
        place: wanted.place.clone(),
        distro: wanted.distro.clone(),
        runner: Runner::of(&wanted.name, wanted.distro.as_ref()),
        seconds: wanted.seconds,
        at,
        rest: None,
        away: false,
        manner: wanted.manner.clone(),
    }
}

/// Keeps the person's yes to exactly this, in place of the one there was.
pub fn approve(home: &Path, wanted: &Wanted, at: jiff::Timestamp) -> Result<Approval, Unfit> {
    let mut all = approve_all(home, std::slice::from_ref(wanted), at)?;
    all.pop().ok_or(Unfit::Name)
}

/// One yes to several: when one of them cannot be kept, all stay as they were.
pub fn approve_all(
    home: &Path,
    wanted: &[Wanted],
    at: jiff::Timestamp,
) -> Result<Vec<Approval>, Unfit> {
    wanted.iter().try_for_each(fits)?;
    let _alone = alone();
    let all: Vec<Approval> = wanted.iter().map(|one| approved(one, at)).collect();
    for (one, approval) in wanted.iter().zip(&all) {
        let folder = folder(home, &one.owner);
        std::fs::create_dir_all(&folder)?;
        let _ = crate::paths::ours_alone(&folder);
        write_atomic(&copy(home, approval), one.script.as_bytes())?;
    }
    let mut before: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
    for approval in &all {
        let at = record(home, &approval.owner, &approval.name);
        let kept = match std::fs::read(&at) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(why) => Err(Unfit::from(why)),
        };
        let kept = kept.and_then(|bytes| written(home, approval).map(|()| bytes));
        match kept {
            Ok(bytes) => before.push((at, bytes)),
            Err(why) => {
                for (at, bytes) in before {
                    let _ = match bytes {
                        Some(bytes) => write_atomic(&at, &bytes),
                        None => std::fs::remove_file(&at).map_err(Into::into),
                    };
                }
                return Err(why);
            }
        }
    }
    for approval in &all {
        for stale in copies(home, &approval.owner, &approval.name) {
            if stale != copy(home, approval) {
                let _ = std::fs::remove_file(stale);
            }
        }
        let _ = std::fs::remove_file(paused_mark(home, &approval.owner, &approval.name));
    }
    Ok(all)
}

fn said(approval: &Approval) -> Result<Vec<u8>, Unfit> {
    let said = serde_json::to_vec(approval).map_err(|why| Unfit::Io(why.to_string()))?;
    match said.len() > RECORD_AT_MOST {
        true => Err(Unfit::Manner),
        false => Ok(said),
    }
}

fn written(home: &Path, approval: &Approval) -> Result<(), Unfit> {
    write_atomic(
        &record(home, &approval.owner, &approval.name),
        &said(approval)?,
    )?;
    Ok(())
}

fn copies(home: &Path, owner: &str, name: &str) -> Vec<PathBuf> {
    let of_it = |leaf: &str| {
        leaf.strip_prefix(name)
            .and_then(|rest| rest.strip_prefix('.'))
            .is_some_and(|print| {
                print.len() == PRINT_CHARS && print.bytes().all(|one| one.is_ascii_hexdigit())
            })
    };
    listed(&folder(home, owner))
        .into_iter()
        .filter(|at| {
            at.file_name()
                .and_then(|leaf| leaf.to_str())
                .is_some_and(of_it)
        })
        .collect()
}

fn listed(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|one| one.path())
        .collect()
}

fn read_up_to(at: &Path, most: usize) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let limit = u64::try_from(most).unwrap_or(u64::MAX).saturating_add(1);
    std::fs::File::open(at)?
        .take(limit)
        .read_to_end(&mut bytes)?;
    match bytes.len() > most {
        true => Err(std::io::ErrorKind::FileTooLarge.into()),
        false => Ok(bytes),
    }
}

pub fn kept(home: &Path, owner: &str, name: &str) -> Kept {
    if !fits_owner(owner) || !fits_name(name) {
        return Kept::Absent;
    }
    let bytes = match read_up_to(&record(home, owner, name), RECORD_AT_MOST) {
        Ok(bytes) => bytes,
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Kept::Absent,
        Err(_) => return Kept::Unread,
    };
    match serde_json::from_slice::<Approval>(&bytes) {
        Ok(one) if one.v == VERSION && one.owner == owner && one.name == name => {
            Kept::Here(Box::new(one))
        }
        _ => Kept::Unread,
    }
}

/// Whoever has a yes here, whether or not it is still around.
pub fn owners(home: &Path) -> Vec<String> {
    let mut all: Vec<String> = leaves(&home.join(FOLDER))
        .filter(|owner| fits_owner(owner) && !names(home, owner).is_empty())
        .collect();
    all.sort();
    all.dedup();
    all
}

fn names(home: &Path, owner: &str) -> Vec<String> {
    let mut all: Vec<String> = leaves(&folder(home, owner))
        .filter_map(|leaf| Some(leaf.strip_suffix(".json")?.to_string()))
        .filter(|name| fits_name(name))
        .collect();
    all.sort();
    all.dedup();
    all
}

// Where the system takes both cases for one, what is written in capitals runs like any other, so it is listed too.
fn leaves(folder: &Path) -> impl Iterator<Item = String> {
    listed(folder)
        .into_iter()
        .filter_map(|at| Some(at.file_name()?.to_str()?.to_ascii_lowercase()))
}

/// Takes back what hangs from something deleted for good, and stops what hangs from something in the trash while it is
/// there. What this state knows nothing of stays as it is: the store may not be whole here yet.
pub fn follow(home: &Path, state: &crate::state::State) {
    for owner in owners(home) {
        for name in names(home, &owner) {
            let _alone = alone();
            let Kept::Here(mut one) = kept(home, &owner, &name) else {
                continue;
            };
            let Some(of) = &one.manner.of else {
                continue;
            };
            let Some(id) = of.anchor() else {
                continue;
            };
            let away = state.trash.contains_key(&id);
            let known = away || state.thing_stands(of);
            if state.is_erased(id) {
                let _ = forgotten(home, &owner, &name);
            } else if known && away != one.away {
                one.away = away;
                let _ = written(home, &one);
            }
        }
    }
}

/// Stops every script of this owner whose folder is no longer one the person lets it work in. Given again, it takes a
/// new yes.
pub fn places_left(
    home: &Path,
    owner: &str,
    given: &dyn Fn(&Place, Option<&Distro>) -> bool,
) -> Result<(), Unfit> {
    each(home, owner, |name| {
        rested(home, owner, name, Some(Rest::PlaceTaken), &|one| {
            let left = |place: &Place| !given(place, one.distro.as_ref());
            one.rest != Some(Rest::PlaceTaken) && one.place.as_ref().is_some_and(left)
        })
    })
}

/// Goes through all of them, and tells the first that could not be: one that fails leaves no other running.
fn each(
    home: &Path,
    owner: &str,
    mut one: impl FnMut(&str) -> Result<bool, Unfit>,
) -> Result<(), Unfit> {
    names(home, owner)
        .iter()
        .map(|name| one(name).map(drop))
        .fold(Ok(()), Result::and)
}

// What reads a yes and then writes it does so with nobody else in between.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    TURN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn set_rest(home: &Path, owner: &str, name: &str, rest: Option<Rest>) -> Result<bool, Unfit> {
    rested(home, owner, name, rest, &|_| true)
}

// Judged and written with nobody else in between. Whether it was one to change.
fn rested(
    home: &Path,
    owner: &str,
    name: &str,
    rest: Option<Rest>,
    its: &dyn Fn(&Approval) -> bool,
) -> Result<bool, Unfit> {
    let _alone = alone();
    let Kept::Here(mut approval) = kept(home, owner, name) else {
        return Ok(false);
    };
    if !its(&approval) {
        return Ok(false);
    }
    approval.rest = rest;
    written(home, &approval)?;
    Ok(true)
}

/// Stops one, or lets it go on. One whose folder was taken back does not go on that way.
pub fn pause(home: &Path, owner: &str, name: &str, paused: bool) -> Result<bool, Unfit> {
    let rest = paused.then_some(Rest::Paused);
    rested(home, owner, name, rest, &|one| {
        one.rest != Some(Rest::PlaceTaken)
    })
}

/// Stops with its owner every script of theirs that goes on, or lets go on those stopped that way.
pub fn off_all(home: &Path, owner: &str, off: bool) -> Result<(), Unfit> {
    let (from, to) = match off {
        true => (None, Some(Rest::Off)),
        false => (Some(Rest::Off), None),
    };
    each(home, owner, |name| {
        rested(home, owner, name, to, &|one| one.rest == from)
    })
}

/// Takes the yes back, one this Tisty cannot read too. Whether there was one.
// The record goes first: with no yes, a copy left behind runs for nobody.
pub fn forget(home: &Path, owner: &str, name: &str) -> std::io::Result<bool> {
    if !fits_owner(owner) || !fits_name(name) {
        return Ok(false);
    }
    let _alone = alone();
    gone(std::fs::remove_file(paused_mark(home, owner, name)))?;
    forgotten(home, owner, name)
}

/// The same, asked for by its owner: one the person had paused is remembered, to tell them if it asks for it again.
pub fn dropped(home: &Path, owner: &str, name: &str) -> std::io::Result<bool> {
    let _alone = alone();
    if matches!(kept(home, owner, name), Kept::Here(one) if one.rest == Some(Rest::Paused)) {
        std::fs::write(paused_mark(home, owner, name), "")?;
    }
    match fits_owner(owner) && fits_name(name) {
        true => forgotten(home, owner, name),
        false => Ok(false),
    }
}

/// Whether the person had it paused, also when its owner dropped it since.
pub fn was_paused(home: &Path, owner: &str, name: &str) -> bool {
    match kept(home, owner, name) {
        Kept::Here(one) => one.rest == Some(Rest::Paused),
        Kept::Absent => {
            fits_owner(owner) && fits_name(name) && paused_mark(home, owner, name).exists()
        }
        Kept::Unread => false,
    }
}

fn paused_mark(home: &Path, owner: &str, name: &str) -> PathBuf {
    folder(home, owner).join(format!("{name}.{PAUSED}"))
}

fn forgotten(home: &Path, owner: &str, name: &str) -> std::io::Result<bool> {
    let there_was = gone(std::fs::remove_file(record(home, owner, name)))?;
    for at in copies(home, owner, name) {
        let _ = std::fs::remove_file(at);
    }
    Ok(there_was)
}

pub fn forget_all(home: &Path, owner: &str) -> std::io::Result<bool> {
    let _alone = alone();
    match fits_owner(owner) {
        true => gone(std::fs::remove_dir_all(folder(home, owner))),
        false => Ok(false),
    }
}

fn gone(done: std::io::Result<()>) -> std::io::Result<bool> {
    match done {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(false),
        done => done.map(|()| true),
    }
}

/// The approved script, laid in a folder of its own and about to run. Dropped, it takes that folder away.
pub struct Ready {
    seconds: u32,
    way: Way,
}

enum Way {
    Here {
        command: Command,
        room: Room,
        _kept: platform::Kept,
    },
    There(There),
}

struct Room(PathBuf);

impl Drop for Room {
    fn drop(&mut self) {
        // A script may have filled it, and whoever called waits no longer for that: what is left goes with a later sweep.
        let at = self.0.clone();
        let (tell, told) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            // Windows holds the folder a moment more while the last of what was ended in it goes away.
            for _ in 0..20 {
                if std::fs::remove_dir_all(&at).is_ok() || !at.exists() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = tell.send(());
        });
        let _ = told.recv_timeout(CLEARED_WITHIN);
    }
}

/// An approved script that nothing keeps from running: its very text, and what runs it when that is here.
struct Checked {
    ending: &'static str,
    script: Vec<u8>,
    here: Option<(PathBuf, Vec<String>)>,
}

// The one answer to whether it would run, for whoever runs it and for whoever lists it.
fn checked(home: &Path, approval: &Approval) -> Result<Checked, NotRun> {
    if approval.away {
        return Err(NotRun::Paused);
    }
    match approval.rest {
        Some(Rest::Paused | Rest::Off) => return Err(NotRun::Paused),
        Some(Rest::PlaceTaken) => return Err(NotRun::Place),
        None => {}
    }
    in_its_place(approval)?;
    let script = read_up_to(&copy(home, approval), SCRIPT_AT_MOST).map_err(|_| NotRun::Changed)?;
    if crate::attach::printed(&script) != approval.print {
        return Err(NotRun::Changed);
    }
    runnable(approval, script)
}

fn in_its_place(approval: &Approval) -> Result<(), NotRun> {
    match approval.place.as_ref().is_none_or(Place::stands) {
        true => Ok(()),
        false => Err(NotRun::Place),
    }
}

fn runnable(approval: &Approval, script: Vec<u8>) -> Result<Checked, NotRun> {
    let ending = extension(&approval.name).ok_or(NotRun::NoInterpreter)?;
    let here = match &approval.distro {
        None => {
            let runner = approval.runner.clone().filter(|one| one.program.is_file());
            let Runner { program, args } = runner.ok_or(NotRun::NoInterpreter)?;
            Some((program, args))
        }
        Some(distro) => {
            distro.called_now().ok_or(NotRun::Distro)?;
            None
        }
    };
    Ok(Checked {
        ending,
        script,
        here,
    })
}

/// What the person approved, and nothing that changed since: its text, its folder and its time.
pub fn ready(home: &Path, cache: &Path, approval: &Approval, line: &Line) -> Result<Ready, NotRun> {
    let above = std::env::var(WITHIN_VAR).unwrap_or_default();
    let key = approval.key();
    if above.split(' ').any(|one| one == key) {
        return Err(NotRun::Within);
    }
    let checked = checked(home, approval)?;
    let mut vars = line.vars.clone();
    vars.insert(
        WITHIN_VAR.to_string(),
        format!("{above} {key}").trim().to_string(),
    );
    laid(cache, approval, checked, vars)
}

/// What the person lets run a single time, by the very program they were told: no yes to it is kept.
pub fn once(
    cache: &Path,
    wanted: &Wanted,
    runner: Option<Runner>,
    vars: BTreeMap<String, String>,
) -> Result<Ready, NotRun> {
    let approval = Approval {
        runner,
        ..approved(wanted, jiff::Timestamp::now())
    };
    in_its_place(&approval)?;
    let checked = runnable(&approval, wanted.script.clone().into_bytes())?;
    laid(cache, &approval, checked, vars)
}

fn laid(
    cache: &Path,
    approval: &Approval,
    checked: Checked,
    mut vars: BTreeMap<String, String>,
) -> Result<Ready, NotRun> {
    let Checked {
        ending,
        script,
        here,
    } = checked;
    vars.insert(OWNER_VAR.to_string(), approval.owner.clone());
    let Some((program, args)) = here else {
        let distro = approval.distro.as_ref().ok_or(NotRun::Distro)?;
        return Ok(Ready {
            seconds: approval.seconds,
            way: Way::There(distro::laid(distro, approval, ending, &script, &vars)?),
        });
    };
    let room = room(cache)?;
    let copy = room.0.join(&approval.name);
    std::fs::write(&copy, spelled(ending, &script)).map_err(io)?;
    let mut command = Command::new(program);
    command.args(args).arg(&copy).envs(vars);
    if !approval.manner.where_called {
        command.current_dir(&room.0);
    }
    for named in LOADS_MORE {
        if !approval.manner.keeps.contains(named) {
            command.env_remove(named);
        }
    }
    let (command, kept) = match &approval.place {
        Some(place) => Current
            .working_in(command, &place.real)
            .map_err(|_| NotRun::Place)?,
        None => (command, Box::new(()) as platform::Kept),
    };
    Ok(Ready {
        seconds: approval.seconds,
        way: Way::Here {
            command,
            room,
            _kept: kept,
        },
    })
}

fn io(why: std::io::Error) -> NotRun {
    NotRun::Io(why.to_string())
}

fn room(cache: &Path) -> Result<Room, NotRun> {
    let rooms = cache.join(ROOMS);
    let sweeping = rooms.clone();
    std::thread::spawn(move || swept(&sweeping, SystemTime::now()));
    let at = rooms.join(ulid::Ulid::generate().to_string());
    std::fs::create_dir_all(&at).map_err(io)?;
    let room = Room(at);
    crate::paths::ours_alone(&room.0).map_err(io)?;
    Ok(room)
}

// One a run left when it was killed: by now no run it could belong to goes on.
fn swept(rooms: &Path, now: SystemTime) {
    let over = Duration::from_secs(u64::from(LONGEST_SECONDS) * 2);
    for at in listed(rooms) {
        let old = std::fs::metadata(&at)
            .and_then(|one| one.modified())
            .is_ok_and(|made| now.duration_since(made).is_ok_and(|age| age > over));
        if old {
            let _ = std::fs::remove_dir_all(at);
        }
    }
}

/// Whether its line ends are changed to run it. The copy kept stays as it was approved.
pub fn changes_line_ends(wanted: &Wanted) -> bool {
    let bash = wanted.name.ends_with(".sh") || wanted.distro.is_some();
    bash && wanted.script.contains("\r\n")
}

// Windows PowerShell reads a script with no mark in the system's own code page, where a dash or an accent can close a
// string, and Python in whichever one a comment of the script names, where a comment can hold code. With the mark both
// read the very text the person was shown, or refuse to. Bash takes the end of a line of Windows for a letter more.
pub fn spelled(ending: &str, script: &[u8]) -> Vec<u8> {
    if ending == "sh" {
        return crate::agents::for_linux(script.to_vec());
    }
    let misread = match ending {
        "ps1" => !script.is_ascii(),
        "py" => true,
        _ => false,
    };
    match misread && !script.starts_with(BYTE_MARK.as_bytes()) {
        true => [BYTE_MARK.as_bytes(), script].concat(),
        false => script.to_vec(),
    }
}

impl Ready {
    /// Asked for by its owner, which hands it `heard` and is told what it wrote.
    pub fn read(
        self,
        heard: Vec<u8>,
        at_most: usize,
        asked_at: Instant,
        held: Held<'_>,
    ) -> Result<(Ran, Output), NotRun> {
        let (output, errors) = (Sink::of(at_most), Sink::of(processes::SAID_AT_MOST));
        let ends = Ends {
            input: Box::new(std::io::Cursor::new(heard)),
            output: Box::new(output.clone()),
            errors: Box::new(errors.clone()),
        };
        let ran = self.through(asked_at, held, ends)?;
        Ok((errors.said(ran), output.told()))
    }

    /// Called by another program: `caller` is that one's own streams, never anything of its owner's.
    pub fn through(self, asked_at: Instant, held: Held<'_>, caller: Ends) -> Result<Ran, NotRun> {
        let timeout = Duration::from_secs(u64::from(self.seconds));
        match self.way {
            Way::There(there) => there.run(timeout, asked_at, held, caller),
            Way::Here {
                command,
                room: _room,
                _kept,
            } => {
                processes::run_through(command, timeout, asked_at, held, caller).map_err(unstarted)
            }
        }
    }
}

fn unstarted(why: NotRan) -> NotRun {
    match why {
        NotRan::Unstarted(why) | NotRan::Untied(why) => io(why),
    }
}

#[cfg(test)]
#[path = "scripts_test.rs"]
mod tests;
