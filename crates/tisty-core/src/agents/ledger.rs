use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Refused;
use crate::witness::{self, channel};

const NAMED: &str = "ledger.json";
const READ_AT_MOST: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    machine: String,
    #[serde(default)]
    consented: bool,
    #[serde(default)]
    all_off: bool,
    #[serde(default)]
    off: BTreeSet<String>,
    #[serde(default)]
    wrote: BTreeMap<String, String>,
    #[serde(default)]
    took: BTreeSet<String>,
    #[serde(default)]
    left: BTreeSet<String>,
    #[serde(default)]
    applied: BTreeMap<String, BTreeSet<String>>,
    #[serde(default)]
    led: BTreeSet<String>,
    #[serde(default)]
    waits: BTreeSet<String>,
    #[serde(default)]
    tisty_skills: bool,
    #[serde(default)]
    stayed: BTreeSet<String>,
    #[serde(default)]
    chosen: BTreeMap<String, String>,
    #[serde(default)]
    chosen_over: BTreeMap<String, BTreeSet<String>>,
    #[serde(default)]
    words: BTreeMap<String, String>,
    #[serde(default)]
    homing: Option<BTreeSet<String>>,
    #[serde(default)]
    hooks: BTreeMap<String, HookYes>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    brought: BTreeMap<String, Brought>,
    #[serde(default)]
    readers: BTreeMap<String, bool>,
    #[serde(default)]
    theirs: BTreeMap<String, bool>,
    #[serde(default)]
    records: BTreeSet<String>,
    #[serde(default)]
    rules: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reach: Option<Reach>,
    /// Its documents go out through mirrors now. An earlier Tisty loses this, so its absence says that one was here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    held: bool,
    /// Where it is kept: this computer's own file, or a WSL distro's beside it.
    #[serde(skip)]
    file: String,
    /// Begun anew beside one that is kept and nobody could read, which it never takes the place of.
    #[serde(skip)]
    spared: bool,
}

/// The person's yes to one hook on this computer: the exact words, and the script bytes they became.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookYes {
    pub print: String,
    pub name: String,
    pub script: String,
    pub event: String,
    pub tools: String,
    pub timeout: u32,
    pub agents: Vec<String>,
}

/// Where a hook brought from an agent's own file came from on this computer, and what Tisty took out there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brought {
    pub script: String,
    pub script_print: String,
    pub from: Vec<BroughtFrom>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BroughtFrom {
    pub agent: String,
    pub at: String,
    pub event: String,
    pub matcher: Option<String>,
    pub command: String,
    pub timeout: Option<u32>,
    pub print: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reach {
    pub name: String,
    pub home: String,
}

const DISTRO_SCRATCH: [&str; 3] = [".cache", "tisty", "hooks"];

impl Reach {
    pub fn root(&self) -> PathBuf {
        PathBuf::from(format!(r"\\wsl.localhost\{}", self.name))
    }

    pub fn scratch(&self) -> PathBuf {
        self.home
            .split('/')
            .filter(|step| !step.is_empty())
            .chain(DISTRO_SCRATCH)
            .fold(self.root(), |at, step| at.join(step))
    }

    pub fn folder(&self) -> String {
        format!(
            "{}/{}",
            self.home.trim_end_matches('/'),
            DISTRO_SCRATCH.join("/")
        )
    }
}

impl Ledger {
    pub fn fresh(here: &str) -> Self {
        Self {
            machine: here.to_string(),
            ..Self::default()
        }
    }

    // A ledger copied from another computer carries that computer's consent, never this one's.
    pub fn open(data: &Path, here: &str) -> Self {
        Self::open_sparing(data, here, || false)
    }

    /// As `open`. One that is kept and cannot be read is never written over when `spares`, which is asked only then.
    pub fn open_sparing(data: &Path, here: &str, spares: impl FnOnce() -> bool) -> Self {
        Self::mine_sparing(data, here, spares).unwrap_or_else(|| Self::after_another(here))
    }

    /// A WSL distro counts as a computer of its own, kept by its registry id so one made again starts fresh.
    pub fn of_distro(data: &Path, here: &str, id: &str) -> Option<Self> {
        let (machine, file) = Self::distro_book(here, id)?;
        Some(Self::open_in(data, &machine, &file))
    }

    fn distro_book(here: &str, id: &str) -> Option<(String, String)> {
        let id = Self::distro_key(id).filter(|_| !here.is_empty())?;
        Some((format!("{here}/wsl:{id}"), format!("ledger.wsl.{id}.json")))
    }

    /// What is known for sure of this computer, or of a distro of it by its registry id. None when a book is kept and
    /// does not read now, so nobody can tell what the person approved.
    pub fn sure(data: &Path, here: &str, distro: Option<&str>) -> Option<Self> {
        let (machine, file) = match distro {
            Some(id) => Self::distro_book(here, id)?,
            None => (here.to_owned(), NAMED.to_owned()),
        };
        let kept = super::folder(data).join(&file);
        match Self::read(data, &file) {
            Some(one) if one.machine == machine => Some(one),
            Some(_) => Some(Self::fresh(&machine)),
            None => matches!(kept.symlink_metadata(), Err(why) if why.kind() == std::io::ErrorKind::NotFound)
                .then(|| Self::fresh(&machine)),
        }
    }

    /// The registry ids of the distros that have a ledger here.
    pub fn distros(data: &Path) -> Vec<String> {
        let mut ids: Vec<String> = std::fs::read_dir(super::folder(data))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|one| one.file_name().into_string().ok())
            .filter_map(|leaf| {
                let id = leaf.strip_prefix("ledger.wsl.")?.strip_suffix(".json")?;
                Self::distro_key(id).filter(|key| key == id)
            })
            .collect();
        ids.sort();
        ids
    }

    pub fn distro_key(id: &str) -> Option<String> {
        let id = id.trim_matches(['{', '}']).to_ascii_lowercase();
        let named = id.chars().all(|one| one.is_ascii_hexdigit() || one == '-');
        (!id.is_empty() && named).then_some(id)
    }

    fn open_in(data: &Path, here: &str, file: &str) -> Self {
        let mut ledger = match Self::read(data, file) {
            Some(ledger) if ledger.machine == here => ledger,
            Some(_) => Self::after_another(here),
            None => Self::fresh(here),
        };
        ledger.file = file.to_string();
        ledger
    }

    fn after_another(here: &str) -> Self {
        witness::warn(
            channel::AGENT,
            "the agent ledger was written on another computer, so this one starts without its consent",
            &[],
        );
        Self::fresh(here)
    }

    fn of_a_distro(&self) -> bool {
        self.file() != NAMED
    }

    fn file(&self) -> &str {
        match self.file.is_empty() {
            true => NAMED,
            false => &self.file,
        }
    }

    /// This computer's ledger, or none when the one kept here was written on another computer.
    pub fn mine(data: &Path, here: &str) -> Option<Self> {
        Self::mine_sparing(data, here, || false)
    }

    /// As `mine`, sparing what `open_sparing` spares.
    pub fn mine_sparing(data: &Path, here: &str, spares: impl FnOnce() -> bool) -> Option<Self> {
        match Self::read(data, NAMED) {
            Some(ledger) => (ledger.machine == here).then_some(ledger),
            None => Some(Self {
                spared: Self::is_kept(data) && spares(),
                ..Self::fresh(here)
            }),
        }
    }

    /// Whether it says nothing because the one kept could not be read, and that one stays as it is.
    pub fn is_spared(&self) -> bool {
        self.spared
    }

    fn read(data: &Path, file: &str) -> Option<Self> {
        let at = super::folder(data).join(file);
        // Read while another thread puts the new one in its place, it must not look like a computer that never said yes.
        let weighed = || match std::fs::metadata(&at)?.len() {
            0..=READ_AT_MOST => std::fs::read(&at).map(Some),
            _ => Ok(None),
        };
        crate::store::again(weighed, crate::store::for_a_moment)
            .ok()
            .flatten()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
    }

    /// This computer's own book, only when it can be written again with nothing lost: one that is not there, does not
    /// read, is of another computer or says more than this Tisty knows is left as it is.
    pub fn whole(data: &Path, here: &str) -> Option<Self> {
        let said = std::fs::read(super::folder(data).join(NAMED)).ok()?;
        let told: serde_json::Value = serde_json::from_slice(&said).ok()?;
        let one: Self = serde_json::from_slice(&said).ok()?;
        let again = serde_json::to_value(&one).ok()?;
        (!here.is_empty() && one.machine == here && all_in(&told, Some(&again))).then_some(one)
    }

    /// What the one kept says of this computer, or none when nothing was read.
    pub fn told(data: &Path, here: &str) -> Option<Self> {
        Self::read(data, NAMED).filter(|one| one.machine == here)
    }

    /// Whether one is kept here, though nobody can read it now.
    pub fn is_kept(data: &Path) -> bool {
        let at = Self::kept_at(data);
        !matches!(at.symlink_metadata(), Err(why) if why.kind() == std::io::ErrorKind::NotFound)
    }

    /// Whether it opens and nobody can tell what it says. One that is locked, away or of a newer Tisty is not damaged.
    pub fn is_damaged(data: &Path) -> bool {
        let said = std::fs::read(Self::kept_at(data));
        said.is_ok_and(|said| serde_json::from_slice::<Self>(&said).is_err())
    }

    pub(super) fn kept_at(data: &Path) -> PathBuf {
        super::folder(data).join(NAMED)
    }

    pub fn keep(&self, data: &Path) -> Result<(), Refused> {
        if self.spared {
            return Err(Refused::Damaged);
        }
        let folder = super::folder(data);
        std::fs::create_dir_all(&folder)?;
        let _ = crate::paths::ours_alone(&folder);
        let said = serde_json::to_vec_pretty(self).map_err(|e| Refused::Io(e.to_string()))?;
        let at = folder.join(self.file());
        crate::store::write_atomic(&at, &said)?;
        let _ = crate::paths::ours_alone(&at);
        Ok(())
    }

    pub fn consent(&mut self, given: bool) {
        self.consented = given;
    }

    // A computer that cannot name itself cannot tell its own consent from a copied one.
    pub fn consented(&self) -> bool {
        self.consented && self.named()
    }

    // Tisty's own skills have their own yes; like the other, it never holds on a computer that cannot name itself.
    pub fn tisty_skills(&self) -> bool {
        self.tisty_skills && self.named()
    }

    pub fn named(&self) -> bool {
        !self.machine.is_empty()
    }

    pub fn reads_records(&self, client: &str) -> bool {
        self.records.contains(client) && self.named()
    }

    pub fn read_records(&mut self, client: &str, allowed: bool) {
        match allowed {
            true => self.records.insert(client.to_string()),
            false => self.records.remove(client),
        };
    }

    pub fn take_tisty_skills(&mut self, on: bool) {
        self.tisty_skills = on;
    }

    pub fn turn_all(&mut self, on: bool) {
        self.all_off = !on;
    }

    pub fn turn(&mut self, assistant: &str, on: bool) {
        match on {
            true => self.off.remove(assistant),
            false => self.off.insert(assistant.to_string()),
        };
    }

    pub fn syncs(&self, assistant: &str) -> bool {
        !self.all_off && !self.is_off(assistant)
    }

    /// Whether that one was turned off by its own switch, whatever the switch of all of them says.
    pub(super) fn is_off(&self, assistant: &str) -> bool {
        self.off.contains(assistant)
    }

    pub(super) fn off(&self) -> impl Iterator<Item = &str> {
        self.off.iter().map(String::as_str)
    }

    pub(super) fn is_all_off(&self) -> bool {
        self.all_off
    }

    pub fn written(&self, at: &Path) -> Option<&str> {
        self.wrote.get(&keyed(at)).map(String::as_str)
    }

    pub fn settle(&mut self, at: &Path, bytes: &[u8]) {
        self.stayed.remove(&folded(at));
        self.wrote.insert(keyed(at), crate::attach::printed(bytes));
    }

    /// The person deleted what wrote this file and chose to leave it with the agent: until Tisty writes it again, it is theirs.
    pub fn stay(&mut self, at: &Path) {
        self.stayed.insert(folded(at));
    }

    pub fn stays(&self, at: &Path) -> bool {
        self.stayed.contains(&folded(at))
    }

    /// The person's «apply here» or «not on this computer», for this computer alone.
    pub fn take(&mut self, file: &str, here: bool) {
        let (into, out) = match here {
            true => (&mut self.took, &mut self.left),
            false => (&mut self.left, &mut self.took),
        };
        out.remove(file);
        into.insert(file.to_string());
        self.waits.remove(file);
    }

    /// Of those that would write one place, the person's choice on this computer, and the sides it was made over.
    pub fn choose(&mut self, place: &str, side: &str, over: impl IntoIterator<Item = String>) {
        self.chosen.insert(place.to_string(), side.to_string());
        self.chosen_over
            .insert(place.to_string(), over.into_iter().collect());
    }

    pub fn chosen(&self, place: &str) -> Option<&str> {
        self.chosen.get(place).map(String::as_str)
    }

    /// A side that came after the choice was never weighed against it, so the choice does not cover it.
    pub fn chosen_over(&self, place: &str, side: &str) -> bool {
        self.chosen_over
            .get(place)
            .is_some_and(|over| over.contains(side))
    }

    /// Held back for a person who stopped it elsewhere. What they had answered here is not forgotten.
    pub(super) fn refuse(&mut self, file: &str) {
        self.left.insert(file.to_string());
    }

    /// Only for a gate that is asked and never for the disk: an earlier Tisty would take it for a yes given to it.
    pub(super) fn lend(&mut self, file: &str, let_out: bool) {
        self.left.remove(file);
        match let_out {
            true => {
                self.took.insert(file.to_string());
                self.waits.remove(file);
            }
            false => {
                self.took.remove(file);
                self.waits.insert(file.to_string());
            }
        }
    }

    pub fn went_over(&self) -> bool {
        self.held
    }

    pub fn go_over(&mut self) {
        self.held = true;
    }

    pub fn take_rule(&mut self, file: &str, here: bool) {
        match here {
            true => self.rules.insert(file.to_string()),
            false => self.rules.remove(file),
        };
    }

    pub fn rule_taken(&self, file: &str) -> bool {
        self.rules.contains(file)
    }

    pub fn let_read(&mut self, reader: &str, yes: bool) {
        self.readers.insert(reader.to_string(), yes);
    }

    pub fn reader_said(&self, reader: &str) -> Option<bool> {
        self.readers.get(reader).copied()
    }

    pub fn readers(&self) -> BTreeSet<String> {
        match self.consented() {
            true => self
                .readers
                .iter()
                .filter(|(_, yes)| **yes)
                .map(|(id, _)| id.clone())
                .collect(),
            false => BTreeSet::new(),
        }
    }

    pub fn keep_theirs(&mut self, folder: &Path, keep: bool) {
        self.theirs.insert(folded(folder), keep);
    }

    pub fn keeps_any_theirs(&self) -> bool {
        self.theirs.values().any(|keep| *keep)
    }

    pub fn kept_theirs(&self, folder: &Path) -> Option<bool> {
        self.theirs.get(&folded(folder)).copied()
    }

    /// The words of a document of this computer's own that were let in here, whoever approved them.
    pub fn let_in(&mut self, file: &str, print: &str) -> bool {
        self.words
            .insert(file.to_string(), print.to_string())
            .as_deref()
            != Some(print)
    }

    pub fn let_in_words(&self, file: &str) -> Option<&str> {
        self.words.get(file).map(String::as_str)
    }

    /// What an earlier Tisty left at the root and goes to this computer's folder, once known; none left means it went.
    pub fn homing(&self) -> Option<&BTreeSet<String>> {
        self.homing.as_ref()
    }

    pub fn home_all(&mut self, files: BTreeSet<String>) {
        self.homing = Some(files);
    }

    pub fn went_home(&mut self, file: &str) {
        if let Some(left) = &mut self.homing {
            left.remove(file);
        }
    }

    pub fn homed(&self) -> bool {
        self.homing.as_ref().is_some_and(BTreeSet::is_empty)
    }

    // Once a document waited here, approving its words here still leaves the choice to «apply here».
    pub fn wait_all<'a>(&mut self, files: impl IntoIterator<Item = &'a str>) -> bool {
        let before = self.waits.len();
        self.waits.extend(files.into_iter().map(str::to_string));
        self.waits.len() != before
    }

    pub fn waits(&self, file: &str) -> bool {
        self.waits.contains(file)
    }

    // What the person's hand let in here stays taken after another computer is the last to approve it.
    pub fn taken_all<'a>(&mut self, files: impl IntoIterator<Item = &'a str>) -> bool {
        let before = self.took.len();
        self.took.extend(documents(files));
        self.took.len() != before
    }

    pub fn register_hook(&mut self, file: &str, yes: HookYes) {
        self.hooks.insert(file.to_string(), yes);
    }

    pub fn hook_yes(&self, file: &str) -> Option<&HookYes> {
        self.hooks.get(file)
    }

    pub fn hook_named(&self, name: &str) -> Option<(&str, &HookYes)> {
        self.hooks
            .iter()
            .find(|(_, yes)| yes.name == name)
            .map(|(file, yes)| (file.as_str(), yes))
    }

    pub fn hooks(&self) -> impl Iterator<Item = (&str, &HookYes)> {
        self.hooks.iter().map(|(file, yes)| (file.as_str(), yes))
    }

    pub fn drop_hook(&mut self, file: &str) -> Option<HookYes> {
        self.hooks.remove(file)
    }

    pub fn bring_from(&mut self, file: &str, brought: Brought) {
        self.brought.insert(file.to_string(), brought);
    }

    pub fn brought(&self, file: &str) -> Option<&Brought> {
        self.brought.get(file)
    }

    pub fn brought_mut(&mut self, file: &str) -> Option<&mut Brought> {
        self.brought.get_mut(file)
    }

    pub fn all_brought(&self) -> impl Iterator<Item = (&str, &Brought)> {
        self.brought.iter().map(|(file, one)| (file.as_str(), one))
    }

    pub fn forget_brought(&mut self, file: &str) -> Option<Brought> {
        self.brought.remove(file)
    }

    pub fn scripts(&self, data: &Path) -> PathBuf {
        let distro = self
            .file()
            .strip_prefix("ledger.")
            .and_then(|rest| rest.strip_suffix(".json"))
            .filter(|_| self.of_a_distro());
        match distro {
            Some(named) => super::folder(data).join(format!("hooks.{named}")),
            None => super::hooks_folder(data),
        }
    }

    pub fn reach(&self) -> Option<&Reach> {
        self.reach.as_ref()
    }

    pub fn reached_by(&mut self, reach: Reach) {
        self.reach = Some(reach);
    }

    pub fn took(&self, file: &str) -> bool {
        self.took.contains(file)
    }

    pub fn left(&self, file: &str) -> bool {
        self.left.contains(file)
    }

    // What went into a file stays taken here, so a later change of this computer's name drops nothing from it.
    pub fn applied_to(&mut self, at: &Path, files: impl IntoIterator<Item = String>) {
        let files: BTreeSet<String> = files.into_iter().collect();
        if !self.of_a_distro() {
            self.took
                .extend(documents(files.iter().map(String::as_str)));
        }
        self.applied.insert(keyed(at), files);
    }

    pub fn applied_at(&self, at: &Path) -> impl Iterator<Item = &str> {
        self.applied
            .get(&keyed(at))
            .into_iter()
            .flatten()
            .map(String::as_str)
    }

    // A file written by a build that kept no record of its documents.
    pub fn unproven(&self, at: &Path) -> bool {
        let key = keyed(at);
        self.wrote.contains_key(&key) && !self.applied.contains_key(&key)
    }

    /// A file an earlier build made of several documents.
    pub fn mixed(&self, at: &Path) -> bool {
        self.applied_at(at).nth(1).is_some()
    }

    pub fn written_files(&self) -> impl Iterator<Item = (&Path, &BTreeSet<String>)> {
        self.applied
            .iter()
            .map(|(at, files)| (Path::new(at.as_str()), files))
    }

    // Once Tisty put its line in a file, a line missing later is the person's doing, never put back alone.
    pub fn lead(&mut self, at: &Path, line: Option<&str>) {
        self.led.insert(led_key(at, line));
    }

    /// The old mark goes with what was known of the whole file; the other lines keep their own.
    pub fn unlead(&mut self, at: &Path, line: Option<&str>) {
        self.led.remove(&led_key(at, line));
        if line.is_none() {
            self.forget_words(at);
        }
    }

    pub fn led(&self, at: &Path, line: Option<&str>) -> bool {
        self.led.contains(&led_key(at, line))
    }

    /// Every line put in that file, `None` for the one from before each kept its own words.
    pub fn leads(&self, at: &Path) -> impl Iterator<Item = Option<&str>> {
        let key = keyed(at);
        self.led.iter().filter_map(move |one| {
            let rest = one.strip_prefix(&key)?;
            match rest.strip_prefix('\n') {
                Some(line) => Some(Some(line)),
                None => rest.is_empty().then_some(None),
            }
        })
    }

    pub fn forget(&mut self, at: &Path) {
        let key = keyed(at);
        let lines = format!("{key}\n");
        self.led
            .retain(|one| *one != key && !one.starts_with(&lines));
        self.forget_words(at);
    }

    fn forget_words(&mut self, at: &Path) {
        let key = keyed(at);
        self.wrote.remove(&key);
        self.applied.remove(&key);
        self.stayed.remove(&folded(at));
    }

    pub fn applied(&self) -> BTreeSet<&str> {
        self.applied
            .values()
            .flatten()
            .map(String::as_str)
            .collect()
    }
}

// The base every linked file is weighed against is the same book AGENTS kept, on disk as it was.
impl crate::linked::Book for Ledger {
    fn written(&self, at: &Path) -> Option<&str> {
        Ledger::written(self, at)
    }

    fn settle(&mut self, at: &Path, bytes: &[u8]) {
        Ledger::settle(self, at, bytes);
    }

    fn forget(&mut self, at: &Path) {
        Ledger::forget(self, at);
    }
}

// Tisty's own skills are taken by their one switch, so their keys never count as a document taken here.
fn documents<'a>(files: impl IntoIterator<Item = &'a str>) -> impl Iterator<Item = String> {
    files
        .into_iter()
        .filter(|file| !super::builtin(file))
        .map(str::to_string)
}

// What is empty may be left out when it is written again.
fn all_in(told: &serde_json::Value, again: Option<&serde_json::Value>) -> bool {
    use serde_json::Value;
    match (told, again) {
        (Value::Null | Value::Bool(false), _) => true,
        (Value::Object(told), again) => {
            (told.iter()).all(|(key, one)| all_in(one, again.and_then(|it| it.get(key))))
        }
        (Value::Array(told), None) => told.is_empty(),
        (Value::Array(told), Some(Value::Array(again))) => {
            // A list of names is a set, which this Tisty may keep in another order.
            told.len() == again.len()
                && (told.iter().zip(again))
                    .all(|(one, it)| !one.is_object() || all_in(one, Some(it)))
        }
        (told, again) => Some(told) == again,
    }
}

fn led_key(at: &Path, line: Option<&str>) -> String {
    match line {
        Some(line) => format!("{}\n{line}", keyed(at)),
        None => keyed(at),
    }
}

fn keyed(at: &Path) -> String {
    at.to_string_lossy().into_owned()
}

// Windows and macOS keep `Voice` and `voice` in one file, so what the person left there is one choice.
fn folded(at: &Path) -> String {
    super::path_key(at)
}

#[cfg(test)]
#[path = "ledger_test.rs"]
mod tests;
