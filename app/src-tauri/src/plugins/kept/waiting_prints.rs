//! The print a plugin is told of what waits for the person.
use tisty_core::Paths;
use tisty_core::api::documents::awaiting::Name;
use tisty_core::api::sharing::veiled::VeilKey;

use crate::plugin_bridge::Refused;

/// The print of the words that wait, made with the key of this computer. One that waits has the same in every call.
pub(crate) fn print_with_key(paths: &Paths, name: &Name, print: &str) -> Result<String, Refused> {
    let key = VeilKey::here(&paths.private()).map_err(|_| Refused::Failed)?;
    Ok(key.print(&format!("{name}\0review"), print.as_bytes()))
}
