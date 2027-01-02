//! The hooks the person approved for their assistants, once scripts of Agents: who writes down what they said of each.
//! Their files go on calling the same line, so of the two that could run one, each call runs exactly one.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::hook_script::{OWNER, script_of};
use super::{HookYes, Ledger, Refused, not_yet};
use crate::event::Thing;
use crate::scripts::{self, Kept, Runner};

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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Over {
    yes: HookYes,
    back: Back,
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
        self.marks(on.data, file, yes, Back::Stands)
    }

    /// Whether that document went over.
    pub fn has(&self, file: &str) -> bool {
        self.hooks.contains_key(file)
    }

    /// Whether a new yes in the old book to that document, by that name, would lift a pause of the person.
    pub fn is_paused(&self, home: &Path, file: &str, name: &str) -> bool {
        let its = self.hooks.get(file).map(|one| one.yes.name.as_str());
        let mut touched = its.into_iter().chain([name]);
        touched.any(|name| scripts::was_paused(home, OWNER, name))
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
        if let Some(over) = over.filter(|one| scripts::was_paused(home, OWNER, &one.yes.name)) {
            let _ = went.marks(data, file, &over.yes, Back::Left);
        }
    }

    /// Has the old book say of each what the person says of its script now, for an earlier Tisty to go by. One that cannot
    /// be settled stays as it was until the next time.
    pub fn agree(&mut self, on: &Ground<'_>) {
        let files: Vec<String> = self.hooks.keys().cloned().collect();
        for file in files {
            let _ = self.settle(on, &file);
        }
    }

    /// Ends those whose document is gone, as the person taking their script back would. Nothing ends while no file of an
    /// assistant may be written.
    pub fn end(&mut self, on: &Ground<'_>, gone: &dyn Fn(&str) -> bool) {
        if on.out.is_none() {
            return;
        }
        let all = self.hooks.iter().filter(|(file, _)| gone(file));
        let all: Vec<(String, String)> = all
            .map(|(file, one)| (file.clone(), one.yes.name.clone()))
            .collect();
        for (file, name) in all {
            if scripts::forget(on.home, OWNER, &name).is_ok() {
                let _ = self.settle(on, &file);
            }
        }
    }

    fn settle(&mut self, on: &Ground<'_>, file: &str) -> Option<()> {
        let over = self.hooks.get(file)?.clone();
        let yes = &over.yes;
        if !Ledger::is_kept(on.data) {
            // Put aside or gone whole, which says nothing of this one.
            return self.marks(on.data, file, yes, Back::Left);
        }
        let ledger = Ledger::whole(on.data, on.here)?;
        if over.was_answered_since(&ledger, file) {
            scripts::forget(on.home, OWNER, &yes.name).ok()?;
            return self.drops(on.data, file);
        }
        let one = match scripts::kept(on.home, OWNER, &yes.name) {
            Kept::Unread => return None,
            Kept::Absent => {
                let Some(out) = on.out else {
                    return self.leaves(on.data, file, &over);
                };
                self.returns(on.data, file, &over)?;
                return match out(yes) {
                    true => self.drops(on.data, file),
                    false => self.leaves(on.data, file, &over),
                };
            }
            Kept::Here(one) => one,
        };
        let goes_on = one.rest.is_none() && !one.away;
        match on.plugin {
            Plugin::Keeps if goes_on => self.returns(on.data, file, &over),
            Plugin::Earlier if goes_on => {
                self.returns(on.data, file, &over)?;
                // In this order: a mark with no script reads as one the person removed.
                self.drops(on.data, file)?;
                scripts::forget(on.home, OWNER, &yes.name).ok().map(|_| ())
            }
            _ => self.leaves(on.data, file, &over),
        }
    }

    fn returns(&mut self, data: &Path, file: &str, over: &Over) -> Option<()> {
        if over.back == Back::Stands {
            return Some(());
        }
        self.moves(data, file, &over.yes, &|ledger| {
            ledger.register_hook(file, over.yes.clone());
        })?;
        self.marks(data, file, &over.yes, Back::Stands)
    }

    fn leaves(&mut self, data: &Path, file: &str, over: &Over) -> Option<()> {
        if over.back == Back::Left && self.hooks.get(file) == Some(over) {
            return Some(());
        }
        self.moves(data, file, &over.yes, &|ledger| {
            ledger.drop_hook(file);
        })?;
        self.marks(data, file, &over.yes, Back::Left)
    }

    fn moves(
        &mut self,
        data: &Path,
        file: &str,
        yes: &HookYes,
        how: &dyn Fn(&mut Ledger),
    ) -> Option<()> {
        self.marks(data, file, yes, Back::Moving)?;
        let was = Ledger::whole(data, &self.machine)?;
        let mut now = was.clone();
        how(&mut now);
        (now == was).then_some(()).or_else(|| now.keep(data).ok())
    }

    fn marks(&mut self, data: &Path, file: &str, yes: &HookYes, back: Back) -> Option<()> {
        let over = Over {
            yes: yes.clone(),
            back,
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

impl Over {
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
            Back::Left => now.is_some(),
        }
    }
}

#[cfg(test)]
#[path = "hooks_went_test.rs"]
mod tests;
