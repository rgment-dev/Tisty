use std::path::PathBuf;

use tisty_talks::agents::{WAYS, Way};

use super::{catalog, here};

/// An agent that is here and Tisty knows how to talk with.
pub struct Talker {
    pub way: &'static Way,
    pub name: String,
    /// What runs to talk with it. None when the agent is here and what it needs for this is not.
    pub program: Option<PathBuf>,
}

pub fn talkers() -> Vec<Talker> {
    let Some(place) = here() else {
        return Vec::new();
    };
    let known = catalog::all();
    let found = WAYS.iter().filter_map(|way| {
        let client = known.iter().find(|one| one.id == way.client)?;
        let program = place.on_path(way.program);
        (program.is_some() || client.installed(&place)).then(|| Talker {
            way,
            name: client.name.clone(),
            program,
        })
    });
    found.collect()
}
