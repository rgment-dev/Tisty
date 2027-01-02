//! What stays on this computer of the agents a plugin may talk with, and of what they said.

use std::path::Path;

use tisty_plugin::record::Installed;

pub mod added;
pub mod earlier;

/// Goes with the rest of what the plugin keeps, and never before.
pub fn forget(private: &Path, plugin: &str) -> std::io::Result<()> {
    earlier::forget(private, plugin)?;
    added::forget(private, plugin)
}

/// Another package takes its place. Unless both were reviewed it may be of anybody, so it begins with no agent. Gives back
/// those the one before had, for when it stays after all.
pub fn replaced(private: &Path, was: &Installed, by: &Installed) -> std::io::Result<Vec<String>> {
    let rule = tisty_plugin::permission::rule_of("talks.open");
    let reviewed = |one: &Installed| rule.is_some_and(|rule| one.provenance.allows(rule));
    if reviewed(was) && reviewed(by) {
        return Ok(Vec::new());
    }
    added::taken_from(private, &by.id)
}

/// The one that was to be replaced stays, with the agents it had.
pub fn stayed(private: &Path, plugin: &str, had: &[String]) {
    if !had.is_empty() {
        let _ = added::change(private, |all| {
            for one in all.agents.iter_mut().filter(|one| had.contains(&one.id)) {
                one.plugins.insert(plugin.to_owned());
            }
        });
    }
}
