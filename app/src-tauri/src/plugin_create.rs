use std::path::Path;
use std::sync::Mutex;

use tisty_plugin::bridge::holds;
use tisty_plugin::record::Installed;
use tisty_plugin::{approved, create, fences};

use crate::plugin_bridge::Approved;
use crate::{Answer, Refusal, Session, held};

const BLOCKS: &str = "ui.blocks";

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Started {
    source: String,
    fence: String,
}

fn started(
    cache: &Path,
    record: &Installed,
    draws: impl Fn(&str) -> bool,
    (create, start): (&str, &str),
    tongue: &str,
) -> Option<Started> {
    if !holds(record, BLOCKS) {
        return None;
    }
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
    let said = create::source_of(&manifest, package.starts(), create, start, tongue)?;
    Some(Started {
        fence: create::fenced(&language, &said),
        source: said,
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
    let chosen = crate::plugin_drawers::Chosen::read(&held(&session).paths.private());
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
#[path = "plugin_create_test.rs"]
mod tests;
