use std::path::PathBuf;

use tisty_plugin::calls::Refused;
use tisty_plugin::calls::things::{Inside, Thing};
use tisty_plugin::placed::Placed;

use crate::plugin_next::Asked;
use crate::plugins::kept::placed;
use crate::plugins::kept::placed::reading::{Unasked, looking};
use crate::plugins::kept::placed::standing::Here;

pub fn place_of(of: &Thing) -> Result<(&str, Option<&str>), Refused> {
    match of {
        Thing::Place {
            place,
            file,
            version: None,
        } => Ok((place.as_str(), file.as_ref().map(Inside::as_str))),
        _ => Err(Refused::Unfit),
    }
}

/// Looks in a place the person gave, and hands back what it found only while it still is theirs to be read: taken
/// back, or gone with its page meanwhile, it gives nothing.
pub fn in_a_place<T>(
    asked: &Asked<'_>,
    named: &str,
    look: impl FnOnce(&Here<'_>, &Placed, Unasked<'_>) -> Result<T, Refused>,
) -> Result<T, Refused> {
    let given = || placed::to_read(asked.app, asked.label, asked.record, named);
    let place = given()?;
    let found = looking(&private_of(asked), &place, |here, unasked| {
        look(here, &place, unasked)
    })?;
    match given()? == place {
        true => Ok(found),
        false => Err(Refused::Changed),
    }
}

pub fn private_of(asked: &Asked<'_>) -> PathBuf {
    use tauri::Manager;
    let session = asked.app.state::<std::sync::Mutex<crate::Session>>();
    crate::held(&session).paths.private()
}
