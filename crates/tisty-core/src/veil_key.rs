//! A key of this computer, never told: it numbers the marks over what is hidden, and names what a file holds so that
//! nobody works out from the name what was hidden in it.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use sha2::Sha256;

use crate::Result;
use crate::veiled::Seal;

const LONG: usize = 32;
const PRINT: usize = 16;

pub struct VeilKey([u8; LONG]);

pub(crate) fn kept(private: &Path) -> PathBuf {
    private.join("veil-key")
}

impl VeilKey {
    /// The one this computer has, or a new one the first time.
    pub fn here(private: &Path) -> Result<Self> {
        static MAKING: Mutex<()> = Mutex::new(());
        let _one = MAKING.lock().unwrap_or_else(PoisonError::into_inner);
        let at = kept(private);
        match std::fs::read(&at) {
            Ok(held) => {
                if let Ok(key) = held.try_into() {
                    return Ok(Self(key));
                }
            }
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {}
            Err(why) => return Err(why.into()),
        }
        let mut key = [0; LONG];
        getrandom::fill(&mut key).map_err(std::io::Error::other)?;
        std::fs::create_dir_all(private)?;
        crate::store::write_atomic(&at, &key)?;
        let _ = crate::paths::ours_alone(&at);
        Ok(Self(key))
    }

    pub fn seal(&self, about: impl Into<String>) -> Seal {
        Seal::new(self.0, about)
    }

    /// Names what something holds: the same for the same bytes of the same thing on this computer. Those of another
    /// thing have another name, so nobody writes guesses in one to try them against this.
    pub fn print(&self, about: &str, bytes: &[u8]) -> String {
        use hmac::{KeyInit, Mac};
        let mut key = [0; 64];
        key[..LONG].copy_from_slice(&self.0);
        let mut mac = hmac::Hmac::<Sha256>::new(&key.into());
        mac.update(b"tisty.print.v1\0");
        mac.update(&(about.len() as u64).to_be_bytes());
        mac.update(about.as_bytes());
        mac.update(bytes);
        let said = mac.finalize().into_bytes();
        said.iter()
            .take(PRINT)
            .map(|one| format!("{one:02x}"))
            .collect()
    }
}

#[cfg(test)]
#[path = "veil_key_test.rs"]
mod tests;
