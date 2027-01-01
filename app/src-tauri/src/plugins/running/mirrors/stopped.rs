//! What the person is told once of why Agents no longer writes on this computer, kept so that it is once and not at each
//! start.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tisty_core::api::syncing::agents;
use tisty_core::witness::{self, channel};

use super::crossing::Crossed;
use crate::plugins::kept::mirrors::waking::Heard;

const NAMED: &str = "stopped.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Stopped {
    machine: String,
    /// They were told that they did not let it write.
    denied: bool,
    /// What they had said yes to is asked again, since nobody could tell what it was.
    anew: Option<Anew>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Anew {
    Untold,
    Told,
}

fn at(data: &Path) -> PathBuf {
    agents::folder(data).join(NAMED)
}

impl Stopped {
    /// One nobody can read, or of another computer, said nothing here.
    pub(super) fn open(data: &Path, here: &str) -> Self {
        let said = std::fs::read(at(data)).ok();
        let one = said.and_then(|said| serde_json::from_slice::<Self>(&said).ok());
        one.filter(|one| one.machine == here)
            .unwrap_or_else(|| Self {
                machine: here.to_owned(),
                ..Self::default()
            })
    }

    fn keep(&self, data: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(agents::folder(data))?;
        let said = serde_json::to_vec(self)?;
        tisty_core::store::write_atomic(&at(data), &said).map_err(std::io::Error::other)?;
        let _ = tisty_core::paths::ours_alone(&at(data));
        Ok(())
    }

    fn change(data: &Path, here: &str, how: impl FnOnce(&mut Self)) -> std::io::Result<()> {
        let was = Self::open(data, here);
        let mut now = was.clone();
        how(&mut now);
        match now == was {
            true => Ok(()),
            false => now.keep(data),
        }
    }

    /// All is to be asked again on this computer, and the person is still to be told.
    pub(super) fn asks_anew(data: &Path, here: &str) -> std::io::Result<()> {
        Self::change(data, here, |one| one.anew = Some(Anew::Untold))
    }

    pub(super) fn is_asked_anew(data: &Path, here: &str) -> bool {
        Self::open(data, here).anew.is_some()
    }

    /// The person answered, or what they had said reads again.
    pub(super) fn answered(data: &Path, here: &str) {
        let _ = Self::change(data, here, |one| one.anew = None);
    }

    /// They let it write, so if they take that back they are told again.
    pub(super) fn let_write(data: &Path, here: &str) {
        let _ = Self::change(data, here, |one| one.denied = false);
    }
}

/// Tells it once. It is marked before it is told and the mark goes when it could not be: better in the next round than
/// again at every one.
pub(super) fn told(
    (data, here): (&Path, &str),
    crossed: Crossed,
    tells: impl FnOnce(&'static str) -> Heard,
) {
    let was = Stopped::open(data, here);
    let mut now = was.clone();
    let said = match crossed {
        Crossed::Denied => {
            now.denied = true;
            "agentsStoppedDenied"
        }
        Crossed::Anew => {
            now.anew = Some(Anew::Told);
            "agentsStoppedAnew"
        }
        Crossed::Settled | Crossed::Again | Crossed::Stuck => return,
    };
    if now == was {
        return;
    }
    if now.keep(data).is_err() {
        let what = "why the agents stopped could not be noted, so it is not told yet";
        witness::warn(channel::CLOUD, what, &[]);
        return;
    }
    if let Heard::Later(_) = tells(said) {
        let _ = was.keep(data);
    }
}

#[cfg(test)]
#[path = "stopped_test.rs"]
mod tests;
