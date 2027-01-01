use std::path::Path;
use std::sync::Mutex;

use tisty_core::api::syncing::agents;
use tisty_plugin::bridge::holds;
use tisty_plugin::record::Installed;
use tisty_plugin::{approved, create, fences};

use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::kinds::own_kinds;
use crate::{Answer, Refusal, Session, held};

const BLOCKS: &str = "ui.blocks";
const COMMANDS: &str = "ui.commands";

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Started {
    source: String,
    fence: String,
    /// What goes over the title, in a document started whole.
    #[serde(skip_serializing_if = "Option::is_none")]
    header: Option<String>,
}

fn started(
    cache: &Path,
    record: &Installed,
    draws: impl Fn(&str) -> bool,
    (create, start): (&str, &str),
    tongue: &str,
) -> Option<Started> {
    let (mut manifest, package) = approved::package(cache, record)?;
    if !draws(fences::MERMAID) {
        fences::withheld(&mut manifest.contributes);
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    fences::left_to_chosen(&mut manifest.contributes, &draws);
    let language = manifest
        .contributes
        .create
        .iter()
        .find(|one| one.id == create)?
        .language
        .clone();
    if !holds(record, language.as_ref().map_or(COMMANDS, |_| BLOCKS)) {
        return None;
    }
    let said = create::source_of(&manifest, package.starts(), create, start, tongue)?;
    let Some(language) = language else {
        return whole(&said, &record.id);
    };
    Some(Started {
        fence: create::fenced(&language, &said),
        source: said,
        header: None,
    })
}

// It says of itself no more than a document the plugin makes with `docs.create`.
fn whole(said: &str, plugin: &str) -> Option<Started> {
    if agents::claimed(said) || !own_kinds(said, plugin) {
        return None;
    }
    let (header, rest) = create::parted(said);
    // A text that is all header may end in its last mark, and the title would go on that same line.
    let end = match header.is_empty() || header.ends_with('\n') {
        true => "",
        false => "\n",
    };
    Some(Started {
        source: rest.to_owned(),
        fence: rest.to_owned(),
        header: Some(format!("{header}{end}")),
    })
}

#[tauri::command(async)]
pub fn plugin_start(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    plugin: String,
    create: String,
    start: String,
    tongue: String,
) -> Answer<Started> {
    let record = approved
        .record(&plugin)
        .ok_or_else(|| Refusal::of("notAllowed"))?;
    let (cache, draws_mermaid) = {
        let now = held(&session);
        let drawer = now.config.plugins_mermaid.as_deref();
        (now.paths.plugins(), drawer == Some(plugin.as_str()))
    };
    #[cfg(tisty_flag = "plugin_api_next")]
    let chosen = crate::plugins::kept::drawers::Chosen::read(&held(&session).paths.private());
    let draws = |language: &str| {
        #[cfg(tisty_flag = "plugin_api_next")]
        if chosen.is_of(language, &plugin) {
            return true;
        }
        draws_mermaid && fences::is_mermaid(language)
    };
    started(&cache, &record, draws, (&create, &start), &tongue)
        .ok_or_else(|| Refusal::of("notAllowed"))
}

#[cfg(test)]
#[path = "starting_test.rs"]
mod tests;
