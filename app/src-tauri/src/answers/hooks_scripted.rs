//! The hooks whose script another entry of the same assistant runs now, in place of the one Tisty put for the hook. The
//! old book never says of one of those that it is registered, and never puts its entry beside the other.

use std::path::Path;

use tisty_core::State;
use tisty_core::api::programs::scripts::{self, Kept};
use tisty_core::api::syncing::agents::hook_script::OWNER;
use tisty_core::api::syncing::agents::{self, HookYes, Ledger};
use tisty_core::event::Thing;

use crate::wiring::agents::whose;
use crate::wiring::hook_calls;
use crate::wiring::places::Place;
use tisty_plugin::approved;

/// What tells the scripts of a hook from any other.
pub(crate) struct Its<'a> {
    pub home: &'a Path,
    pub state: &'a State,
    /// The Linux they run in, by its name.
    pub distro: Option<&'a str>,
}

impl Its<'_> {
    /// By the document they are of, and one that says none by its name. Each with whether it rests.
    fn scripts(&self, file: &str, name: &str) -> Vec<(String, bool)> {
        let all = scripts::each_of(self.home, OWNER);
        if all.is_empty() {
            return Vec::new();
        }
        let doc = self.state.docs.iter().find(|(_, one)| one.file == file);
        let doc = doc.map(|(id, _)| Thing::Doc(*id));
        let own = match self.distro {
            Some(distro) => format!("{}{name}", prefix(distro)),
            None => name.to_owned(),
        };
        all.into_iter()
            .filter(|one| match &one.of {
                Some(of) => Some(of) == doc.as_ref(),
                None => one.name == own,
            })
            .map(|one| (one.name, one.rests))
            .collect()
    }

    /// The file of one of those assistants that runs it already. One of `spared` that rests gives way.
    pub fn runs_at(
        &self,
        place: &Place,
        (file, name): (&str, &str),
        asked: &[String],
        spared: &[String],
    ) -> Option<String> {
        let all = self.scripts(file, name).into_iter();
        all.filter(|(one, rests)| !(*rests && spared.contains(one)))
            .find_map(|(one, _)| scripted(place, &one, asked).into_iter().next())
    }

    /// Whether the plugin of those scripts is back at one that has none, where nobody can resume one.
    pub fn of_before(&self) -> bool {
        let record = approved::looked_for(self.home, &whose().plugin);
        record.is_ok_and(|one| one.is_some_and(|one| !one.speaks_next()))
    }

    /// The scripts that took the place of every entry of a hook. None of them while one is left, or a file does not read.
    pub fn took(&self, place: &Place, file: &str, yes: &HookYes) -> Vec<String> {
        let mut all = self.scripts(file, &yes.name);
        if all.is_empty() {
            return Vec::new();
        }
        let left = hook_calls::calls(place, &yes.name, &yes.agents);
        if !left.is_some_and(|left| left.is_empty()) {
            return Vec::new();
        }
        all.retain(|(one, _)| !scripted(place, one, &yes.agents).is_empty());
        all.into_iter().map(|(one, _)| one).collect()
    }

    /// The hooks of a book no entry of which is left, with what took their place.
    pub fn replaced(&self, place: &Place, ledger: &Ledger) -> Vec<Replaced> {
        let unread = |one: &String| matches!(scripts::kept(self.home, OWNER, one), Kept::Unread);
        ledger
            .hooks()
            .map(|(file, yes)| Replaced {
                file: file.to_owned(),
                yes: yes.clone(),
                by: self.took(place, file, yes),
            })
            .filter(|one| !one.by.is_empty() && !one.by.iter().any(unread))
            .collect()
    }

    /// Has a book stop saying registered of those it still says it of, and only then lets go of their scripts.
    pub fn lets_go(&self, data: &Path, mut all: Vec<Replaced>, ledger: &mut Ledger) -> bool {
        all.retain(|one| ledger.hook_yes(&one.file) == Some(&one.yes));
        for one in &all {
            ledger.drop_hook(&one.file);
        }
        if all.is_empty() || ledger.keep(data).is_err() {
            return false;
        }
        for one in all {
            agents::drop_scripts(&ledger.scripts(data), &one.yes.name);
            for script in one.by {
                let _ = scripts::dropped(self.home, OWNER, &script);
            }
        }
        true
    }
}

pub(crate) struct Replaced {
    file: String,
    yes: HookYes,
    by: Vec<String>,
}

/// How the scripts of a Linux are told from the ones of this computer.
pub(crate) fn prefix(distro: &str) -> String {
    format!("wsl.{}.", distro.to_lowercase())
}

fn scripted(place: &Place, script: &str, asked: &[String]) -> Vec<String> {
    hook_calls::scripted(place, &scripts::key(OWNER, script), asked)
}
