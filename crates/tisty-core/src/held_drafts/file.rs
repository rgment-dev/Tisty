use std::io::Write;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::{Base, By, Draft, Sent, To, WhenClosed};
use crate::Result;
use crate::witness::{self, Fact, channel};

const VERSION: u32 = 1;
const EXT: &str = "draft";

#[derive(Serialize, Deserialize)]
struct Head {
    v: u32,
    id: String,
    plugin: String,
    to: To,
    text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base: Option<Base>,
    at: Timestamp,
    #[serde(default, skip_serializing_if = "WhenClosed::saves")]
    closed: WhenClosed,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    whole: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sent: Option<Sent>,
    #[serde(default, skip_serializing_if = "By::is_nobodys")]
    by: By,
}

/// What follows the draft written whole: a change by its bytes, or a save going out, with the words as they stand there.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Line {
    Typed {
        at: Timestamp,
        from: usize,
        to: usize,
        put: String,
    },
    Sent {
        doc: String,
        print: String,
        goes: To,
        /// Only when more was typed since.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[serde(default, skip_serializing_if = "super::none")]
        had: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<Timestamp>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        over: Option<Box<Base>>,
    },
}

#[derive(Debug, Clone)]
pub(super) struct Read {
    pub draft: Draft,
    pub lines: usize,
    pub bytes: u64,
    /// Those of the draft as it was last written whole.
    pub whole: u64,
    /// Every byte was understood, so one more line can follow.
    pub clean: bool,
}

pub(super) fn named(home: &Path, id: &str) -> PathBuf {
    home.join(format!("{id}.{EXT}"))
}

pub(super) fn ids(home: &Path) -> Result<Vec<String>> {
    let files = match std::fs::read_dir(home) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        files => files?,
    };
    let mut all = Vec::new();
    for one in files {
        let path = one?.path();
        if path.extension().is_some_and(|ext| ext == EXT)
            && let Some(id) = path.file_stem().and_then(|stem| stem.to_str())
            && super::id_ok(id)
        {
            all.push(id.to_owned());
        }
    }
    Ok(all)
}

/// What the drafts of a plugin take on the disk, all that was typed in them since they were last written whole included.
#[derive(Debug, Default)]
pub(super) struct Taken {
    /// How many there are but that one.
    pub others: usize,
    pub by_others: u64,
    pub by_it: u64,
}

pub(super) fn taken(home: &Path, id: &str) -> Result<Taken> {
    let files = match std::fs::read_dir(home) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Taken::default()),
        files => files?,
    };
    let (mut taken, own) = (Taken::default(), named(home, id));
    for one in files {
        let one = one?;
        let path = one.path();
        if path.extension().is_none_or(|ext| ext != EXT) {
            continue;
        }
        let bytes = one.metadata().map_or(0, |about| about.len());
        if path == own {
            taken.by_it = bytes;
        } else {
            taken.others += 1;
            taken.by_others += bytes;
        }
    }
    Ok(taken)
}

pub(super) fn homes(folder: &Path) -> Result<Vec<PathBuf>> {
    let all = match std::fs::read_dir(folder) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        all => all?,
    };
    let mut homes = Vec::new();
    for one in all {
        let one = one?;
        if one.file_type()?.is_dir() {
            homes.push(one.path());
        }
    }
    Ok(homes)
}

/// A file nobody can read is left where it is and said, never taken for a draft that is not there and written over.
pub(super) fn read(home: &Path, id: &str) -> Result<Option<Read>> {
    let at = named(home, id);
    let bytes = match crate::store::again(|| std::fs::read(&at), crate::store::for_a_moment) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        bytes => bytes?,
    };
    let read = understood(&bytes).filter(|read| read.draft.id == id);
    if read.is_none() {
        witness::warn(
            channel::STORE,
            "a held draft could not be read, and was left as it is",
            &[("at", Fact::Path(at))],
        );
    }
    Ok(read)
}

fn understood(bytes: &[u8]) -> Option<Read> {
    let first = bytes.iter().position(|one| *one == b'\n')?;
    let head: Head = serde_json::from_slice(&bytes[..first]).ok()?;
    if head.v != VERSION {
        return None;
    }
    let mut draft = Draft {
        id: head.id,
        plugin: head.plugin,
        to: head.to,
        text: head.text,
        base: head.base,
        at: head.at,
        closed: head.closed,
        whole: head.whole,
        sent: head.sent,
        by: head.by,
    };
    let mut rest = &bytes[first + 1..];
    let mut lines = 0;
    // What a run died in the middle of ends the reading: all before it was said whole.
    while let Some(end) = rest.iter().position(|one| *one == b'\n') {
        let Some(()) = serde_json::from_slice(&rest[..end])
            .ok()
            .and_then(|line| followed(&mut draft, line))
        else {
            break;
        };
        rest = &rest[end + 1..];
        lines += 1;
    }
    Some(Read {
        draft,
        lines,
        bytes: bytes.len() as u64,
        whole: first as u64 + 1,
        clean: rest.is_empty(),
    })
}

fn followed(draft: &mut Draft, line: Line) -> Option<()> {
    match line {
        Line::Typed { at, from, to, put } => {
            draft.text.get(from..to)?;
            draft.text.replace_range(from..to, &put);
            draft.at = at;
        }
        Line::Sent {
            doc,
            print,
            goes,
            text,
            had,
            at,
            over,
        } => {
            draft.sent = Some(Sent {
                text: text.unwrap_or_else(|| draft.text.clone()),
                doc,
                print,
                to: goes,
                had,
                at,
                over: over.map(|over| *over),
            });
        }
    }
    Some(())
}

pub(super) fn whole(home: &Path, draft: &Draft) -> Result<Read> {
    put(home, draft, &headed(draft)?)
}

pub(super) fn headed(draft: &Draft) -> Result<Vec<u8>> {
    let head = Head {
        v: VERSION,
        id: draft.id.clone(),
        plugin: draft.plugin.clone(),
        to: draft.to.clone(),
        text: draft.text.clone(),
        base: draft.base.clone(),
        at: draft.at,
        closed: draft.closed,
        whole: draft.whole,
        sent: draft.sent.clone(),
        by: draft.by.clone(),
    };
    let mut bytes = serde_json::to_vec(&head)?;
    // What is nested past what a reader takes would be on the disk and never found again.
    if !head.to.is_plain() {
        serde_json::from_slice::<serde_json::Value>(&bytes)?;
    }
    bytes.push(b'\n');
    Ok(bytes)
}

pub(super) fn put(home: &Path, draft: &Draft, bytes: &[u8]) -> Result<Read> {
    std::fs::create_dir_all(home)?;
    let _ = crate::paths::ours_alone(home);
    crate::store::write_atomic(&named(home, &draft.id), bytes)?;
    Ok(Read {
        draft: draft.clone(),
        lines: 0,
        bytes: bytes.len() as u64,
        whole: bytes.len() as u64,
        clean: true,
    })
}

pub(super) fn typed(was: &str, now: &Draft) -> Result<Vec<u8>> {
    let (from, to, put) = super::landing::change(was, &now.text);
    line(&Line::Typed {
        at: now.at,
        from,
        to,
        put: put.to_owned(),
    })
}

pub(super) fn sent(sent: &Sent, held: &str) -> Result<Vec<u8>> {
    line(&Line::Sent {
        doc: sent.doc.clone(),
        print: sent.print.clone(),
        goes: sent.to.clone(),
        text: (sent.text != held).then(|| sent.text.clone()),
        had: sent.had,
        at: sent.at,
        over: sent.over.clone().map(Box::new),
    })
}

fn line(one: &Line) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(one)?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// A process that dies leaves its writes with the system; `wait` is for a power cut, and every key cannot pay it.
pub(super) fn followed_by(home: &Path, id: &str, line: &[u8], wait: bool) -> Result<()> {
    let at = named(home, id);
    let open = || std::fs::OpenOptions::new().append(true).open(&at);
    let mut out = crate::store::again(open, crate::store::for_a_moment)?;
    out.write_all(line)?;
    if wait {
        crate::counting::flushed(&out)?;
    }
    Ok(())
}

pub(super) fn reached(at: &Path) -> Result<()> {
    let file = std::fs::OpenOptions::new().append(true).open(at)?;
    Ok(crate::counting::flushed(&file)?)
}

/// What a run that died before giving a draft its name left: nobody was told those words were kept.
pub(super) fn swept(home: &Path) {
    for one in std::fs::read_dir(home).into_iter().flatten().flatten() {
        let at = one.path();
        if at.extension().is_some_and(|ext| ext == "tmp") {
            let _ = std::fs::remove_file(at);
        }
    }
}

/// Whole and at once: what another hand was adding goes with it, or finds it gone and is written anew.
pub(super) fn moved(home: &Path, to: &Path, id: &str) -> Result<()> {
    std::fs::create_dir_all(to)?;
    let _ = crate::paths::ours_alone(to);
    let (from, at) = (named(home, id), named(to, id));
    let moves = || std::fs::rename(&from, &at);
    Ok(crate::store::again(moves, crate::store::for_a_moment)?)
}

pub(super) fn gone(home: &Path, id: &str) -> Result<()> {
    let at = named(home, id);
    let taken = crate::store::again(|| std::fs::remove_file(&at), crate::store::for_a_moment);
    match taken {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(why.into()),
        _ => Ok(()),
    }
}
