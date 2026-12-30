//! How far each file was read, on this computer alone: a mark of another one says nothing of a file here.

use std::path::{Path, PathBuf};

use super::{Mark, Why, named};

/// The marks of one owner, each file apart, so that one that cannot be read stops no other.
#[derive(Debug, Clone)]
pub struct Marks {
    home: PathBuf,
}

impl Marks {
    pub fn of(home: &Path) -> Self {
        Self {
            home: home.to_owned(),
        }
    }

    /// One that nobody can read is as none: the file comes in again.
    pub fn read(&self, at: &Path) -> Option<Mark> {
        let said = std::fs::read(named(&self.home, at)).ok()?;
        serde_json::from_slice(&said).ok()
    }

    /// Only once what was read is kept: said before, a cut would lose it.
    pub fn keep(&self, at: &Path, mark: &Mark) -> Result<(), Why> {
        std::fs::create_dir_all(&self.home)?;
        let _ = crate::paths::ours_alone(&self.home);
        let said = serde_json::to_vec(mark).map_err(std::io::Error::other)?;
        crate::store::write_atomic(&named(&self.home, at), &said)
            .map_err(crate::linked::Fault::from)?;
        Ok(())
    }

    pub fn forget(&self, at: &Path) -> Result<(), Why> {
        match std::fs::remove_file(named(&self.home, at)) {
            Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(why.into()),
            _ => Ok(()),
        }
    }
}
