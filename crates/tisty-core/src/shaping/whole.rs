//! A file that is one document, turned whole.

use std::path::Path;

use sha2::{Digest, Sha256};

use super::reading::opened;
use super::{Begun, Look, One, Reading, Why, hexed, joined};

/// Its print, as `linked::printed` says it of the same bytes, with the file never whole in memory.
pub fn print_of(root: &Path, at: &Path) -> Result<String, Why> {
    use std::io::BufRead;
    let (mut file, _) = opened(root, at)?;
    let mut print = Sha256::new();
    loop {
        let near = file.fill_buf()?;
        if near.is_empty() {
            return Ok(hexed(&print.finalize()));
        }
        print.update(near);
        let some = near.len();
        file.consume(some);
    }
}

/// Every part of it turned by `ask`, in order, into the one document it is, or nothing when it says nothing. `most` is how
/// much that one may say.
pub fn turned<E: From<Why>>(
    look: Look<'_>,
    most: usize,
    ask: &mut dyn FnMut(String) -> Result<Vec<One>, E>,
) -> Result<Option<One>, E> {
    let mut parts = Vec::new();
    let mut said = 0;
    if let Begun::New(mut reading) = Reading::begin(look, None)? {
        while let Some(part) = reading.part()? {
            let ones = ask(part.text)?;
            said += ones.iter().map(|one| one.text.len()).sum::<usize>();
            // Asked no further for what will not fit.
            if said > most {
                return Err(Why::TooBig.into());
            }
            parts.push(ones);
        }
    }
    let mut all = joined(parts, most)?;
    match all.len() > 1 {
        true => Err(Why::Bad.into()),
        false => Ok(all.pop()),
    }
}
