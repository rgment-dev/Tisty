use tisty_core::Paths;
use tisty_plugin::api::SERVED;
use tisty_plugin::approved::{self, Hold};
use tisty_plugin::backing;
use tisty_plugin::bundled::Prints;
use tisty_plugin::guide::{self, GUIDE};
use tisty_plugin::health::Marks;
use tisty_plugin::manifest::Manifest;
use tisty_plugin::package::{Package, sha256};
use tisty_plugin::record::Installed;

use super::community::community_on;

include!(concat!(env!("OUT_DIR"), "/officials.rs"));

// The tests run this binary over officials of their own making, told here; a release build never looks.
#[cfg(debug_assertions)]
fn made_for_a_test(paths: &Paths) -> Vec<(String, String)> {
    std::fs::read(paths.plugins().join("officials-of-a-test.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

#[cfg(not(debug_assertions))]
fn made_for_a_test(_: &Paths) -> Vec<(String, String)> {
    Vec::new()
}

pub(in crate::mcp) fn backed(paths: &Paths, record: &Installed, package: &Package) -> bool {
    let made = made_for_a_test(paths);
    let prints: Vec<(&str, &str)> = PRINTS
        .iter()
        .copied()
        .chain(made.iter().map(|(id, print)| (&**id, &**print)))
        .collect();
    backing::backed(&paths.plugins(), record, package, &prints)
}

pub(in crate::mcp) enum Speaking {
    Absent,
    Backed {
        manifest: Box<Manifest>,
        guided: bool,
    },
    Shut,
}

pub(in crate::mcp) fn speaking(paths: &Paths, id: &str) -> Speaking {
    let community = community_on(paths);
    let (record, manifest, package) = match approved::held(
        &paths.plugins(),
        id,
        SERVED,
        community,
        |record, _, package| backed(paths, record, package),
    ) {
        Hold::Absent => return Speaking::Absent,
        Hold::Shut => return Speaking::Shut,
        Hold::Backed(held) => *held,
    };
    let guided = Marks::under(&paths.plugins()).is_some_and(|marks| !marks.is_paused(id))
        && record.offers_guide(SERVED, community)
        && package
            .guides()
            .get(GUIDE)
            .is_some_and(|bytes| as_approved(&record, GUIDE, bytes).is_ok());
    Speaking::Backed {
        manifest: Box::new(manifest),
        guided,
    }
}

pub(in crate::mcp) fn pointed(id: &str) -> String {
    format!(
        "The plugin `{id}` declares this type of document and has a guide for agents, written by \
         its author: {}.",
        asked_at(id)
    )
}

pub(in crate::mcp) fn asked_at(id: &str) -> String {
    format!("`workspace_help` (`kind: \"plugins\"`, `topic: \"{id}\"`)")
}

pub(in crate::mcp) fn as_approved(
    record: &Installed,
    file: &str,
    bytes: &[u8],
) -> Result<String, String> {
    if record.guides.get(file) != Some(&sha256(bytes)) {
        return Err(format!(
            "The guide of `{}` changed since it was approved, so it is not served.",
            record.id
        ));
    }
    guide::read(file, bytes).map_err(|why| why.to_string())
}

#[cfg(test)]
#[path = "plugins_speaking_test.rs"]
mod tests;
