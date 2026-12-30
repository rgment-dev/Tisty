//! One reading of a file, part by part and never whole in memory.

use std::fs::{File, Metadata};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use super::{Cut, LARGEST, LONGEST_PART, Mark, Why, hexed};
use crate::linked::escapes;
use crate::veiled::{Hides, Seal, Veiler};

const BOM: &str = "\u{feff}";
// Some disks count time two seconds at a time: written again within them, a file keeps its date.
const COARSEST_DATE: Duration = Duration::from_secs(3);

pub struct Look<'a> {
    /// The folder the person gave, and the file in it.
    pub root: &'a Path,
    pub at: &'a Path,
    pub cut: &'a Cut,
    /// Whether nobody has written in it for a while. Until then what nothing closes yet waits.
    pub settled: bool,
    pub hides: Hides,
    pub seal: Seal,
}

pub enum Begun {
    /// Nothing new, and the mark to keep in place of the one there was when it saves reading it all to know it.
    Nothing(Option<Mark>),
    New(Box<Reading>),
}

/// What the parts are, for whoever keeps what they were turned into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Since {
    First,
    /// Only what was written after what was given: it goes under it.
    More,
    /// What was given is not there as it was, so it comes whole again, in place of it.
    Again,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub text: String,
    /// How many secrets are covered in it.
    pub veiled: usize,
    /// How far the file is read once this part is kept.
    pub mark: Mark,
}

pub struct Reading {
    file: BufReader<File>,
    cut: Cut,
    settled: bool,
    veiler: Veiler,
    since: Since,
    print: Sha256,
    mark: Mark,
    /// Read, and too long for the part it was read for.
    held: Option<Unit>,
    /// What stands in the way past the last part.
    failed: Option<Why>,
    seal: Seal,
    stamp: Option<(u64, i64)>,
    done: bool,
}

/// What goes whole in one part.
struct Unit {
    text: String,
    veiled: usize,
    /// How it stands after it.
    mark: Mark,
}

impl Reading {
    /// What is given is kept by its mark, part by part or all at the end.
    pub fn begin(look: Look<'_>, mark: Option<&Mark>) -> Result<Begun, Why> {
        let (mut file, told) = opened(look.root, look.at)?;
        let stamp = stamp_of(&told);
        let seal = printed(&look.seal, &[]);
        let known = mark.filter(|mark| mark.cut == *look.cut && mark.seal == seal);
        if stamp.is_some() && known.is_some_and(|mark| mark.whole == stamp) {
            return Ok(Begun::Nothing(None));
        }
        let there = match known {
            Some(mark) => goes_on(&mut file, mark, &look.seal)?,
            None => None,
        };
        let since = match (mark, &there) {
            (None, _) => Since::First,
            (_, Some(_)) => Since::More,
            _ => Since::Again,
        };
        let taken = mark.zip(there);
        let taken = taken.and_then(|(mark, print)| Some((mark, print, mark.rest?)));
        file.seek(SeekFrom::Start(
            taken.as_ref().map_or(0, |(mark, ..)| mark.closed),
        ))?;
        let start = Mark {
            cut: look.cut.clone(),
            seal,
            closed: 0,
            print: hexed(&look.seal.print().finalize()),
            rest: None,
            open: None,
            whole: None,
        };
        let (veiler, print, start) = match taken {
            Some((mark, print, rest)) => {
                let start = Mark {
                    open: None,
                    whole: None,
                    ..mark.clone()
                };
                (
                    Veiler::after(rest, look.hides, look.seal.clone()),
                    print,
                    start,
                )
            }
            None => (
                Veiler::new(look.hides, look.seal.clone()),
                look.seal.print(),
                start,
            ),
        };
        let mut one = Self {
            file,
            cut: look.cut.clone(),
            settled: look.settled,
            veiler,
            since,
            print,
            mark: start,
            held: None,
            failed: None,
            seal: look.seal,
            stamp: stamp.filter(|_| dated_before_now(&told)),
            done: false,
        };
        if let (Since::More, Some(mark)) = (since, mark) {
            one.past(mark)?;
        }
        one.held = one.unit()?;
        if one.held.is_some() {
            return Ok(Begun::New(Box::new(one)));
        }
        let seen = one.since == Since::More && one.mark.whole.is_some();
        Ok(Begun::Nothing(seen.then_some(one.mark)))
    }

    pub fn since(&self) -> Since {
        self.since
    }

    /// The next part, or `None` past the last. What cannot be read is said once all before it was given.
    pub fn part(&mut self) -> Result<Option<Part>, Why> {
        let Some(first) = self.held.take() else {
            return self.failed.take().map_or(Ok(None), Err);
        };
        let mut part = Part {
            text: first.text,
            veiled: first.veiled,
            mark: first.mark,
        };
        loop {
            let next = match self.unit() {
                Ok(Some(next)) => next,
                Ok(None) => break,
                Err(why) => {
                    self.done = true;
                    self.failed = Some(why);
                    break;
                }
            };
            if part.text.len() + next.text.len() > LONGEST_PART {
                self.held = Some(next);
                break;
            }
            part.text.push_str(&next.text);
            part.veiled += next.veiled;
            part.mark = next.mark;
        }
        Ok(Some(part))
    }

    // Read again, not only counted: each secret has its number by its place in the whole, and one may still be open.
    fn past(&mut self, mark: &Mark) -> Result<(), Why> {
        while self.mark.closed < mark.closed {
            self.unit()?.ok_or(Why::Changed)?;
        }
        if self.mark.closed != mark.closed || self.mark.print != mark.print {
            return Err(Why::Changed);
        }
        if mark.open.is_some() {
            self.unit()?;
        }
        Ok(())
    }

    fn unit(&mut self) -> Result<Option<Unit>, Why> {
        if self.done {
            return Ok(None);
        }
        let (raw, closed) = raw(&mut self.file, &self.cut)?;
        if raw.is_empty() || !closed && !self.settled {
            self.done = true;
            self.mark.whole = self.stamp.filter(|_| raw.is_empty());
            return Ok(None);
        }
        let text = std::str::from_utf8(&raw).map_err(|_| Why::NotText)?;
        if text.contains('\0') {
            return Err(Why::NotText);
        }
        let text = match self.mark.closed {
            0 => text.trim_start_matches(BOM),
            _ => text,
        };
        let said = self.veiler.part(text);
        if said.text.len() > LONGEST_PART {
            return Err(Why::TooLong);
        }
        match closed {
            true => {
                self.print.update(&raw);
                self.mark.closed += raw.len() as u64;
                self.mark.print = hexed(&self.print.clone().finalize());
                self.mark.rest = self.veiler.rest();
            }
            false => {
                self.done = true;
                self.mark.open = Some((raw.len() as u64, printed(&self.seal, &raw)));
                self.mark.whole = self.stamp;
            }
        }
        // Nothing past it: said now, for whoever keeps the last part and looks no further.
        if closed && self.file.fill_buf()?.is_empty() {
            self.done = true;
            self.mark.whole = self.stamp;
        }
        Ok(Some(Unit {
            text: said.text,
            veiled: said.found.len(),
            mark: self.mark.clone(),
        }))
    }
}

pub(super) fn opened(root: &Path, at: &Path) -> Result<(BufReader<File>, Metadata), Why> {
    if !root.is_dir() {
        return Err(Why::NoPlace);
    }
    if escapes(root, at) {
        return Err(Why::Linked);
    }
    if crate::holes::a_hole(at) {
        return Err(Why::Away);
    }
    let gone = |why: std::io::Error| match why.kind() {
        std::io::ErrorKind::NotFound => Why::Gone,
        _ => why.into(),
    };
    // Looked at before it is opened: a pipe would keep whoever opens it waiting for good.
    if !std::fs::metadata(at).map_err(gone)?.is_file() {
        return Err(std::io::Error::other("it is not a file").into());
    }
    let file = File::open(at).map_err(gone)?;
    let told = file.metadata()?;
    if told.len() > LARGEST {
        return Err(Why::TooBig);
    }
    Ok((BufReader::new(file), told))
}

pub(super) fn stamp_of(told: &Metadata) -> Option<(u64, i64)> {
    let when = told.modified().ok()?;
    let when = when.duration_since(UNIX_EPOCH).ok()?;
    Some((told.len(), when.as_nanos() as i64))
}

fn dated_before_now(told: &Metadata) -> bool {
    let now = SystemTime::now();
    told.modified().is_ok_and(|when| {
        // One dated ahead gets another date as soon as it is written.
        let apart = now
            .duration_since(when)
            .unwrap_or_else(|why| why.duration());
        apart > COARSEST_DATE
    })
}

fn printed(seal: &Seal, bytes: &[u8]) -> String {
    hexed(&seal.print().chain_update(bytes).finalize())
}

/// The print of all that was given and closed, when it is there as it was, with nothing but what closes the rest of it
/// written in between.
fn goes_on(file: &mut BufReader<File>, mark: &Mark, seal: &Seal) -> Result<Option<Sha256>, Why> {
    let cut = &mark.cut;
    let mut print = seal.print();
    let mut left = mark.closed;
    while left > 0 {
        let near = file.fill_buf()?;
        let some = near.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        if some == 0 {
            return Ok(None);
        }
        print.update(&near[..some]);
        file.consume(some);
        left -= some as u64;
    }
    if hexed(&print.clone().finalize()) != mark.print {
        return Ok(None);
    }
    let Some((long, said)) = &mark.open else {
        return Ok(Some(print));
    };
    let (raw, closed) = match raw(file, cut) {
        Err(Why::TooLong) => return Ok(None),
        other => other?,
    };
    let Some((given, rest)) = raw.split_at_checked(*long as usize) else {
        return Ok(None);
    };
    // Closed as it was given: by the end of its line, or by the words that go alone in the next one.
    let alone = |rest: &[u8]| matches!(cut, Cut::At(_)) && closes(rest, cut);
    let ends = |rest: &[u8]| {
        let next = rest.strip_prefix(b"\r").unwrap_or(rest);
        let next = next.strip_prefix(b"\n");
        next.is_some_and(|next| next.is_empty() || alone(next))
            || given.ends_with(b"\n") && alone(rest)
    };
    let same = printed(seal, given) == *said;
    Ok((same && (rest.is_empty() || closed && ends(rest))).then_some(print))
}

fn closes(line: &[u8], cut: &Cut) -> bool {
    match (cut, line.strip_suffix(b"\n")) {
        (Cut::Lines, Some(_)) => true,
        (Cut::At(by), Some(line)) => line.trim_ascii_end() == by.trim_end().as_bytes(),
        _ => false,
    }
}

/// Up to the next place where it may be cut, and whether it got there.
fn raw(file: &mut BufReader<File>, cut: &Cut) -> Result<(Vec<u8>, bool), Why> {
    let mut all = Vec::new();
    loop {
        let from = all.len();
        let room = (LONGEST_PART + 1 - from) as u64;
        let read = file.by_ref().take(room).read_until(b'\n', &mut all)?;
        if all.len() > LONGEST_PART {
            return Err(Why::TooLong);
        }
        if read == 0 {
            return Ok((all, false));
        }
        if closes(&all[from..], cut) {
            return Ok((all, true));
        }
    }
}
