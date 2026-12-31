use std::path::Path;

use super::{Kept, SHED, holds, named, named_for, noted_line, parting, plain, poured, resolve};
use crate::Result;
use crate::state::State;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brought {
    pub kept: Kept,
    /// False when it was kept already, under that same name.
    pub new: bool,
}

/// Keeps what somebody who does not see every file brings. The same bytes kept already are told only if `lent` says so
/// of their name: otherwise they are kept beside it, and nobody learns by it what the person has.
pub fn bring(
    bytes: &[u8],
    called: &str,
    root: &Path,
    state: &State,
    lent: &dyn Fn(&str) -> bool,
) -> Result<Brought> {
    crate::crossing::may_write(root)?;
    let shed = root.join(SHED);
    std::fs::create_dir_all(&shed)?;
    let _ = crate::paths::ours_alone(root);
    let _ = crate::paths::ours_alone(&shed);

    let part = shed.join(parting());
    let brought = beside(bytes, called, root, &part, state, lent);
    // One that found its place was renamed away; this reaches only a copy that did not.
    let _ = std::fs::remove_file(&part);
    brought
}

fn beside(
    mut bytes: &[u8],
    called: &str,
    root: &Path,
    part: &Path,
    state: &State,
    lent: &dyn Fn(&str) -> bool,
) -> Result<Brought> {
    let limit = bytes.len() as u64;
    let (sha256, bytes) = poured(&mut bytes, part, limit)?;
    let told = |at: String| Kept {
        at,
        sha256: sha256.clone(),
        bytes,
    };
    let same = state.kept.iter().filter(|(_, (one, _))| *one == sha256);
    for (at, _) in same.filter(|(at, _)| lent(at)) {
        let held = resolve(at, root)?;
        let freed = !held.exists() && named_for(at, &sha256);
        if freed {
            std::fs::rename(part, &held)?;
            let _ = crate::paths::ours_alone(&held);
        }
        if freed || holds(&held, part, bytes) {
            return Ok(Brought {
                kept: told(at.clone()),
                new: false,
            });
        }
    }

    let called = Path::new(called);
    let stem = called.file_stem().unwrap_or_default().to_string_lossy();
    let ext = called
        .extension()
        .and_then(|one| one.to_str())
        .map(str::to_lowercase)
        .filter(|one| plain(one))
        .map(|one| format!(".{one}"))
        .unwrap_or_default();
    // The whole stamp from the first, so the name never says that a shorter one was taken.
    let stamp = &sha256[2..18];
    let free = |leaf: &String| {
        let at = format!("{SHED}/{leaf}");
        !state.kept.contains_key(&at)
            && !state.retired.contains(&at)
            && !root.join(SHED).join(leaf).exists()
    };
    // Cut as it will be written and before its number goes on, or a long name would lose it.
    let short = crate::text::composed(&stem).to_lowercase();
    let short: String = short.chars().take(40).collect();
    let numbered = |nth: usize| match nth {
        1 => named(Path::new(&format!("{stem}.x")), stamp, &ext),
        _ => named(Path::new(&format!("{short}-{nth}.x")), stamp, &ext),
    };
    let leaf = (1..).map(numbered).find(free).unwrap_or_default();
    let target = root.join(SHED).join(&leaf);
    std::fs::rename(part, &target)?;
    let _ = crate::paths::ours_alone(&target);
    let kept = told(format!("{SHED}/{leaf}"));
    noted_line(root, &kept);
    Ok(Brought { kept, new: true })
}

#[cfg(test)]
#[path = "bringing_test.rs"]
mod tests;
