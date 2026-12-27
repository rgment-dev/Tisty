use std::path::Path;

use super::{Cache, beyond_their_rows, carried};
use crate::{Event, State, store};

/// The log only ever grows, so a cache left behind by files growing, as when a round brings
/// another machine's lines, can be caught up from their tails instead of replaying every event.
pub(super) fn grown(before: &str, now: &str) -> Option<Vec<(std::path::PathBuf, u64)>> {
    if before.is_empty() || now.is_empty() {
        return None;
    }
    let was: Vec<&str> = before.split('|').collect();
    let is: Vec<&str> = now.split('|').collect();
    if was.len() != is.len() {
        return None;
    }
    let mut found = Vec::new();
    for (a, b) in was.iter().zip(is.iter()) {
        if a == b {
            continue;
        }
        let (at, was_len) = a.rsplit_once(':')?;
        let (also, is_len) = b.rsplit_once(':')?;
        let (was_len, is_len) = (was_len.parse::<u64>().ok()?, is_len.parse::<u64>().ok()?);
        if at != also || is_len <= was_len || was_len == 0 {
            return None;
        }
        found.push((std::path::PathBuf::from(at), was_len));
    }
    (!found.is_empty()).then_some(found)
}

/// Padded so that comparing the text compares the same way the tuple does.
pub(super) fn keyed(event: &Event) -> Option<String> {
    let (at, device, seq) = event.sort_key();
    let nanos = at.as_nanosecond();
    (nanos >= 0).then(|| format!("{nanos:039}\u{1}{}\u{1}{seq:020}", device.0))
}

pub(super) fn highest(events: &[Event]) -> Option<String> {
    events.iter().filter_map(keyed).max()
}

/// A tail that begins mid-line is not a tail: the file was rewritten, not appended to.
fn appended(at: &Path, from: u64) -> bool {
    use std::io::{Read, Seek};
    let Ok(mut file) = std::fs::File::open(at) else {
        return false;
    };
    if file.seek(std::io::SeekFrom::Start(from - 1)).is_err() {
        return false;
    }
    let mut byte = [0u8; 1];
    file.read_exact(&mut byte).is_ok() && byte[0] == b'\n'
}

/// The print as far as each tail was read, which a line finished meanwhile leaves past where it was measured.
fn ended_at(print: &str, ends: &[(&Path, u64)]) -> String {
    print
        .split('|')
        .map(|part| {
            let read = part
                .rsplit_once(':')
                .and_then(|(at, _)| ends.iter().find(|(read, _)| *read == Path::new(at)));
            match read {
                Some((at, reached)) => format!("{}:{reached}", at.display()),
                None => part.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// The whole log in order, and the fingerprint of exactly what was read. A whole reading is long enough
/// for others to write in the middle: stamped short of what it holds, it would send the next reader to read it all again.
pub(super) fn read_whole(store_root: &Path, print: &str) -> crate::Result<(Vec<Event>, String)> {
    let store::Everything {
        mut events,
        mut ends,
    } = store::read_all_to(store_root)?;
    super::seam("read");
    for (at, reached) in &mut ends {
        let grew = std::fs::metadata(&*at).is_ok_and(|now| now.len() > *reached);
        if grew
            && *reached > 0
            && appended(at, *reached)
            && let Ok((more, onward)) = store::read_tail_to(at, *reached)
        {
            events.extend(more);
            *reached = onward;
        }
    }
    store::in_order(&mut events);
    let unread = print.split('|').filter(|part| {
        part.rsplit_once(':')
            .is_some_and(|(at, _)| !ends.iter().any(|(read, _)| read == Path::new(at)))
    });
    let mut parts: Vec<String> = unread.map(str::to_string).collect();
    parts.extend(
        ends.iter()
            .map(|(at, reached)| format!("{}:{reached}", at.display())),
    );
    parts.sort();
    Ok((events, parts.join("|")))
}

/// Why a projection read the whole history again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reread {
    /// No cache was kept yet, or a write threw it out.
    Thrown,
    /// The store has a file the cache never saw, or lacks one it did.
    Files,
    /// A file is not what the cache saw with more after it.
    Rewritten,
    /// Something new belongs before what the cache holds.
    Earlier,
    /// What is new could not be read, or the cache itself.
    Unread,
}

impl Reread {
    pub fn code(self) -> &'static str {
        match self {
            Reread::Thrown => "thrown",
            Reread::Files => "files",
            Reread::Rewritten => "rewritten",
            Reread::Earlier => "earlier",
            Reread::Unread => "unread",
        }
    }
}

struct Behind {
    before: String,
    last: String,
    tails: Vec<(std::path::PathBuf, u64)>,
    state: State,
}

// The fingerprint, the last event and the rows are read as one: rows another process caught
// up in between already hold the tail this one is about to apply.
fn behind(cache: &Cache, print: &str) -> std::result::Result<Behind, Reread> {
    let before = cache.meta("fingerprint").ok_or(Reread::Thrown)?;
    let last = cache.meta("last_key").ok_or(Reread::Thrown)?;
    let files = |print: &str| print.split('|').count();
    let tails = grown(&before, print).ok_or(match files(&before) == files(print) {
        true => Reread::Rewritten,
        false => Reread::Files,
    })?;
    // A closed segment never grows: one that did is read whole, where its count is checked.
    let all_appended = tails.iter().all(|(at, from)| {
        at.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| store::is_segment(n) && !store::is_closed(n))
            && appended(at, *from)
    });
    if !all_appended {
        return Err(Reread::Rewritten);
    }
    let state = cache.load_held(&before, true).ok_or(Reread::Unread)?;
    Ok(Behind {
        before,
        last,
        tails,
        state,
    })
}

/// The state with what the log grew applied on top, and the fingerprint it reaches.
pub(super) fn caught_up(
    cache: &mut Cache,
    print: &str,
) -> std::result::Result<(State, String), Reread> {
    let Behind {
        before,
        last,
        tails,
        mut state,
    } = cache
        .snapshot(|cache| Some(behind(cache, print)))
        .unwrap_or(Err(Reread::Unread))?;
    let mut fresh = Vec::new();
    let mut ends = Vec::new();
    for (at, from) in &tails {
        let (events, reached) = store::read_tail_to(at, *from).map_err(|_| Reread::Unread)?;
        fresh.extend(events);
        ends.push((at.as_path(), reached));
    }
    if fresh.is_empty() {
        return Err(Reread::Unread);
    }
    store::in_order(&mut fresh);
    // Replaying sorts every event together. Applying a tail on top only lands in the same place
    // when nothing in it belongs before what the cache already holds.
    if fresh.iter().any(|one| keyed(one).is_none_or(|k| k <= last)) {
        return Err(Reread::Earlier);
    }

    for event in &fresh {
        state.apply(event);
    }
    let reached = ended_at(print, &ends);
    match beyond_their_rows(&state, &fresh) {
        // Grown from this cache with all the log holds: kept whole, nobody has to read it again.
        true => {
            let _ =
                cache.store_through(&state, &reached, highest(&fresh).as_deref(), Some(&before));
        }
        false => carried(cache, &state, &fresh, &before, &reached),
    }
    Ok((state, reached))
}
