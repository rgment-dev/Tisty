//! The hooks the person approved for their assistants, once scripts of Agents: who writes down what they said of each.
//! Their files go on calling the same line, so of the two that could run one, each call runs exactly one.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::hook_script::{OWNER, script_of};
use super::{HookYes, Ledger, Refused, not_yet};
use crate::event::Thing;
use crate::scripts::{self, Approval, Kept, Runner};

const NAMED: &str = "hooks-went.json";

/// What the old book says of one meanwhile, for an earlier Tisty to go by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Back {
    /// As it was approved, since it runs.
    Stands,
    /// On its way in or out of it, cut halfway or not.
    Moving,
    /// Out of it while it does not run.
    Left,
    /// Out of it for good, as another entry of its assistants runs its script in place of the one it had.
    Replaced,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Over {
    yes: HookYes,
    back: Back,
    /// The scripts that took its place.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    by: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HooksWent {
    machine: String,
    /// By the document of each.
    hooks: BTreeMap<String, Over>,
}

/// How the plugin whose scripts they are stands on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plugin {
    /// It may have scripts that run.
    Keeps,
    /// It is gone, off, or no longer let have them.
    Rests,
    /// One that still goes by the old book.
    Earlier,
}

pub struct Ground<'a> {
    pub data: &'a Path,
    /// Where the approved scripts are.
    pub home: &'a Path,
    pub here: &'a str,
    pub plugin: Plugin,
    /// Takes one out of the files that call it and of the old book, whether all of them let go. None while Tisty writes in
    /// no file of an assistant.
    pub out: Option<&'a dyn Fn(&HookYes) -> bool>,
    /// The scripts other entries run now in place of the ones of a hook, by its document. None while one of those is left.
    pub took: &'a dyn Fn(&str, &HookYes) -> Vec<String>,
}

impl HooksWent {
    /// `None` when nobody can tell which went over.
    pub fn open(data: &Path, here: &str) -> Option<Self> {
        let fresh = Self {
            machine: here.to_owned(),
            ..Self::default()
        };
        if here.is_empty() {
            return None;
        }
        let at = super::folder(data).join(NAMED);
        match crate::store::again(|| std::fs::read(&at), crate::store::for_a_moment) {
            Ok(said) => {
                let one: Self = serde_json::from_slice(&said).ok()?;
                Some(if one.machine == here { one } else { fresh })
            }
            Err(why) if why.kind() == ErrorKind::NotFound => Some(fresh),
            Err(_) => None,
        }
    }

    fn keep(&self, data: &Path) -> Result<(), Refused> {
        let folder = super::folder(data);
        std::fs::create_dir_all(&folder)?;
        let said = serde_json::to_vec(self).map_err(|why| Refused::Io(why.to_string()))?;
        let at = folder.join(NAMED);
        crate::store::write_atomic(&at, &said)?;
        let _ = crate::paths::ours_alone(&at);
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.hooks.is_empty()
    }

    /// The document of each, with the yes it went over with.
    pub fn all(&self) -> impl Iterator<Item = (&str, &HookYes)> {
        let all = self.hooks.iter();
        all.map(|(file, one)| (file.as_str(), &one.yes))
    }

    /// The yes of the one that runs as a script when its hook is called, or none when the old book still answers for it.
    pub fn answers_for(data: &Path, here: &str, name: &str) -> Option<HookYes> {
        let mut seen = Self::open(data, here)?;
        loop {
            let found = seen.over(data, name);
            // One that moved while the old book was read is weighed again.
            let again = Self::open(data, here)?;
            if again == seen {
                return found;
            }
            seen = again;
        }
    }

    fn over(&self, data: &Path, name: &str) -> Option<HookYes> {
        let (file, over) = self.hooks.iter().find(|(_, one)| one.yes.name == name)?;
        // With no old book to read, it could only stop what the person approved.
        let stands = Ledger::told(data, &self.machine)
            .is_none_or(|ledger| !over.was_answered_since(&ledger, file));
        stands.then(|| over.yes.clone())
    }

    /// Names the ones the old book still tells and that are scripts already, so nobody is shown them twice.
    pub fn told_twice(data: &Path, here: &str, home: &Path) -> Vec<String> {
        let all = Self::open(data, here).unwrap_or_default().hooks;
        let names = all.into_values().map(|one| one.yes.name);
        names
            .filter(|name| !matches!(scripts::kept(home, OWNER, name), Kept::Absent))
            .collect()
    }

    /// Takes one over as the person approved it, with the mark last: cut before it, the old road goes on and this is done
    /// again to the same end.
    pub fn go(&mut self, on: &Ground<'_>, file: &str, of: Thing) -> Option<()> {
        let ledger = Ledger::whole(on.data, on.here).filter(|one| !not_yet(one))?;
        let yes = ledger.hook_yes(file)?;
        let script = super::script_kept(&ledger.scripts(on.data), yes)?;
        let wanted = script_of(yes, &script, of)?;
        match scripts::kept(on.home, OWNER, &yes.name) {
            Kept::Here(one) if one.covers(&wanted) => {}
            // Whoever finds nothing to run it now would leave it with nothing for good.
            Kept::Absent if !scripts::was_paused(on.home, OWNER, &yes.name) => {
                Runner::of(&yes.name, None)?;
                scripts::approve(on.home, &wanted, jiff::Timestamp::now()).ok()?;
            }
            Kept::Absent | Kept::Here(_) | Kept::Unread => return None,
        }
        self.marks(on.data, file, &Over::of(yes), Back::Stands)
    }

    /// Whether that document went over.
    pub fn has(&self, file: &str) -> bool {
        self.hooks.contains_key(file)
    }

    /// Whether a new yes in the old book to that document, by that name, would lift a pause of the person.
    pub fn is_paused(&self, home: &Path, file: &str, name: &str) -> bool {
        let its = self.scripts_of(file);
        let mut touched = its.iter().map(String::as_str).chain([name]);
        touched.any(|name| scripts::was_paused(home, OWNER, name))
    }

    /// The scripts that go by what the person says of that document in the old book.
    pub fn scripts_of(&self, file: &str) -> Vec<String> {
        let over = self.hooks.get(file);
        over.map_or_else(Vec::new, |one| one.scripts().cloned().collect())
    }

    /// Ends the pause of a hook the person just registered in the old book: of one whose script Agents dropped, and of one
    /// whose pause that book was not told yet, as the same yes would not read as a new one.
    pub fn registered(data: &Path, here: &str, home: &Path, (file, name): (&str, &str)) {
        if matches!(scripts::kept(home, OWNER, name), Kept::Absent) {
            let _ = scripts::forget(home, OWNER, name);
        }
        let Some(mut went) = Self::open(data, here) else {
            return;
        };
        let over = went.hooks.get(file).cloned();
        let paused =
            |one: &Over| (one.scripts()).any(|name| scripts::was_paused(home, OWNER, name));
        if let Some(over) = over.filter(paused) {
            let _ = went.marks(data, file, &over, Back::Left);
        }
    }

    /// Has the old book say of each what the person says of its script now, for an earlier Tisty to go by. One that cannot
    /// be settled stays as it was until the next time.
    pub fn agree(&mut self, on: &Ground<'_>) {
        self.notices(on);
        let files: Vec<String> = self.hooks.keys().cloned().collect();
        for file in files {
            let _ = self.settle(on, &file);
        }
    }

    // Of one that never went over the old book would go on saying what no entry does.
    fn notices(&mut self, on: &Ground<'_>) {
        let Some(ledger) = Ledger::whole(on.data, on.here).filter(|one| !not_yet(one)) else {
            return;
        };
        for (file, yes) in ledger.hooks() {
            if !self.has(file) && !(on.took)(file, yes).is_empty() {
                let _ = self.marks(on.data, file, &Over::of(yes), Back::Moving);
            }
        }
    }

    /// Ends those whose document is gone, as the person taking their script back would. Nothing ends while no file of an
    /// assistant may be written.
    pub fn end(&mut self, on: &Ground<'_>, gone: &dyn Fn(&str) -> bool) {
        if on.out.is_none() {
            return;
        }
        let all = self.hooks.iter().filter(|(file, _)| gone(file));
        let all: Vec<(String, Over)> = all.map(|(file, one)| (file.clone(), one.clone())).collect();
        for (file, over) in all {
            let took = (on.took)(&file, &over.yes);
            if all_go(over.scripts().chain(&took), on, scripts::forget) {
                let _ = self.settle(on, &file);
            }
        }
    }

    fn settle(&mut self, on: &Ground<'_>, file: &str) -> Option<()> {
        let mut over = self.hooks.get(file)?.clone();
        if !Ledger::is_kept(on.data) {
            // Put aside or gone whole, which says nothing of this one.
            let back = match over.back {
                Back::Replaced => Back::Replaced,
                _ => Back::Left,
            };
            return self.marks(on.data, file, &over, back);
        }
        let ledger = Ledger::whole(on.data, on.here)?;
        if over.was_answered_since(&ledger, file) {
            return match all_go(over.scripts(), on, scripts::forget) {
                true => self.drops(on.data, file),
                false => None,
            };
        }
        let took = (on.took)(file, &over.yes);
        if !took.is_empty() {
            over.by = took;
            return self.replaced(on, file, &over);
        }
        if over.back == Back::Replaced {
            return self.replaced(on, file, &over);
        }
        let one = match scripts::kept(on.home, OWNER, &over.yes.name) {
            Kept::Unread => return None,
            Kept::Absent => return self.taken_back(on, file, &over, &[]),
            Kept::Here(one) => one,
        };
        let goes_on = runs(&one);
        match on.plugin {
            Plugin::Keeps if goes_on => self.returns(on.data, file, &over),
            Plugin::Earlier if goes_on => {
                self.returns(on.data, file, &over)?;
                // In this order: a mark with no script reads as one the person removed.
                self.drops(on.data, file)?;
                scripts::forget(on.home, OWNER, &over.yes.name)
                    .ok()
                    .map(|_| ())
            }
            _ => self.leaves(on.data, file, &over, Back::Left),
        }
    }

    /// The old book says nothing of one while the scripts that took its place are kept. Back with a plugin that goes by that
    /// book, the person is asked again, and of one they paused nothing returns to its files.
    fn replaced(&mut self, on: &Ground<'_>, file: &str, over: &Over) -> Option<()> {
        let names: Vec<String> = over.scripts().cloned().collect();
        let all: Vec<Kept> = names
            .iter()
            .map(|name| scripts::kept(on.home, OWNER, name))
            .collect();
        if all.iter().any(|one| matches!(one, Kept::Unread)) {
            return None;
        }
        if all.iter().all(|one| matches!(one, Kept::Absent)) {
            return self.taken_back(on, file, over, &[]);
        }
        let goes_on = |one: &Kept| matches!(one, Kept::Here(one) if runs(one));
        match on.plugin == Plugin::Earlier && all.iter().any(goes_on) {
            true => self.taken_back(on, file, over, &names),
            false => self.leaves(on.data, file, over, Back::Replaced),
        }
    }

    /// Out of its files and of the old book, and what the person had before it returns. Only then do those scripts go.
    fn taken_back(
        &mut self,
        on: &Ground<'_>,
        file: &str,
        over: &Over,
        names: &[String],
    ) -> Option<()> {
        let stays = match names.is_empty() {
            true => Back::Left,
            false => Back::Replaced,
        };
        let Some(out) = on.out else {
            return self.leaves(on.data, file, over, stays);
        };
        self.returns(on.data, file, over)?;
        match out(&over.yes) && all_go(names, on, scripts::dropped) {
            true => self.drops(on.data, file),
            false => self.leaves(on.data, file, over, stays),
        }
    }

    fn returns(&mut self, data: &Path, file: &str, over: &Over) -> Option<()> {
        if over.back == Back::Stands {
            return Some(());
        }
        self.moves(data, file, over, &|ledger| {
            ledger.register_hook(file, over.yes.clone());
        })?;
        self.marks(data, file, over, Back::Stands)
    }

    fn leaves(&mut self, data: &Path, file: &str, over: &Over, back: Back) -> Option<()> {
        if over.back == back && self.hooks.get(file) == Some(over) {
            return Some(());
        }
        self.moves(data, file, over, &|ledger| {
            ledger.drop_hook(file);
        })?;
        self.marks(data, file, over, back)
    }

    fn moves(
        &mut self,
        data: &Path,
        file: &str,
        over: &Over,
        how: &dyn Fn(&mut Ledger),
    ) -> Option<()> {
        self.marks(data, file, over, Back::Moving)?;
        let was = Ledger::whole(data, &self.machine)?;
        let mut now = was.clone();
        how(&mut now);
        (now == was).then_some(()).or_else(|| now.keep(data).ok())
    }

    fn marks(&mut self, data: &Path, file: &str, over: &Over, back: Back) -> Option<()> {
        let over = Over {
            back,
            ..over.clone()
        };
        self.changes(data, |hooks| hooks.insert(file.to_owned(), over))
    }

    fn drops(&mut self, data: &Path, file: &str) -> Option<()> {
        self.changes(data, |hooks| hooks.remove(file))
    }

    fn changes<T>(
        &mut self,
        data: &Path,
        how: impl FnOnce(&mut BTreeMap<String, Over>) -> T,
    ) -> Option<()> {
        let mut now = self.clone();
        how(&mut now.hooks);
        if now != *self {
            now.keep(data).ok()?;
            *self = now;
        }
        Some(())
    }
}

/// Whether each of those scripts is out.
fn all_go<'a>(
    names: impl IntoIterator<Item = &'a String>,
    on: &Ground<'_>,
    out: fn(&Path, &str, &str) -> std::io::Result<bool>,
) -> bool {
    let mut names = names.into_iter();
    names.all(|name| out(on.home, OWNER, name).is_ok())
}

fn runs(one: &Approval) -> bool {
    one.rest.is_none() && !one.away
}

impl Over {
    fn of(yes: &HookYes) -> Self {
        Self {
            yes: yes.clone(),
            back: Back::Stands,
            by: Vec::new(),
        }
    }

    /// The one it went over as, and the ones that took its place.
    fn scripts(&self) -> impl Iterator<Item = &String> {
        let by = self.by.iter().filter(|one| **one != self.yes.name);
        [&self.yes.name].into_iter().chain(by)
    }

    /// Whether the old book was told something else of it since, or has its name for another document: the person said so
    /// there, and it wins.
    fn was_answered_since(&self, ledger: &Ledger, file: &str) -> bool {
        let named = ledger.hook_named(&self.yes.name);
        if named.is_some_and(|(other, _)| other != file) {
            return true;
        }
        let now = ledger.hook_yes(file);
        match self.back {
            Back::Stands => now != Some(&self.yes),
            Back::Moving => now.is_some_and(|now| *now != self.yes),
            Back::Left | Back::Replaced => now.is_some(),
        }
    }
}

#[cfg(test)]
#[path = "hooks_went_test.rs"]
mod tests;
