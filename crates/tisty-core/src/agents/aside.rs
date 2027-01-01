//! What is left of the old book of Agents once nobody can tell what it says: put beside itself, and its yes asked again.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::{Ledger, Went};
use crate::event::Whose;
use crate::mirror::{Book, Unread};

/// Puts the damaged book of this computer aside, as it was and never over another one. Nothing it said counts any more:
/// what the mirrors of `whose` may do is asked as of somebody new, and no file is taken for one Tisty wrote. The book is
/// the last to move, so cut before that it is done again. `false` when it is not damaged, and then nothing changes.
pub fn put_aside((data, home, here): (&Path, &Path, &str), whose: &Whose) -> Result<bool, Unread> {
    if !Ledger::is_damaged(data) {
        return Ok(false);
    }
    Book::take_back(home, here, |book| book.asks_anew(whose))?;
    Went::forget(data)
        .and_then(|()| {
            let at = Ledger::kept_at(data);
            std::fs::rename(&at, free(&at)?)
        })
        .map_err(|why| Unread::Io(why.to_string()))?;
    Ok(true)
}

fn free(at: &Path) -> std::io::Result<PathBuf> {
    let mut many = 1;
    loop {
        let one = match many {
            1 => at.with_extension("kept-unread"),
            _ => at.with_extension(format!("kept-unread-{many}")),
        };
        match one.symlink_metadata() {
            Err(why) if why.kind() == ErrorKind::NotFound => return Ok(one),
            Err(why) => return Err(why),
            Ok(_) => many += 1,
        }
    }
}

#[cfg(test)]
#[path = "aside_test.rs"]
mod tests;
