use std::collections::BTreeSet;

use tisty_markdown::front;

use super::card::{Card, Kind};
use super::header::{ABOUT, NAME, keyed, skill_head};

const SHOWN: usize = 60;
const DASHES: [char; 3] = ['-', '–', '—'];

/// Why an assistant could not read the header a person has just written above an agent's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderFault {
    /// It has lost one of the two lines that hold it.
    Open,
    /// This line, as it is written.
    Line(String),
    /// A skill needs this key, with something in it.
    Lacks(&'static str),
}

/// What the new words break in the header that the old ones did not break already.
pub fn header_fault(was: &str, now: &str) -> Option<HeaderFault> {
    let card = Card::of(now).filter(|card| !card.code())?;
    let leaf = card.name.rsplit('/').next().unwrap_or(&card.name);
    let skill = card.kind == Kind::Skill && leaf.eq_ignore_ascii_case("SKILL.md");
    let (was, now) = (words(was), words(now));
    let (before, after) = (header(was, skill), header(now, skill));
    if after.is_empty() && broken_off(before, now) {
        return Some(HeaderFault::Open);
    }
    let known = faults(before, skill);
    faults(after, skill)
        .into_iter()
        .find(|one| !known.contains(one))
}

fn words(body: &str) -> &str {
    front::span(body).map_or(body, |own| &body[own.end..])
}

fn header(words: &str, skill: bool) -> &str {
    match skill {
        true => skill_head(words),
        false => front::span(words).map_or("", |at| &words[at]),
    }
}

fn broken_off(before: &str, now: &str) -> bool {
    let first = now.lines().next().unwrap_or_default().trim_end();
    !before.is_empty()
        && !first.is_empty()
        && (first.chars().all(|one| DASHES.contains(&one))
            || before.lines().any(|line| line.trim_end() == first))
}

fn faults(header: &str, skill: bool) -> Vec<HeaderFault> {
    let read = front::yaml_mended(header);
    let mut out: Vec<HeaderFault> = read.unread.iter().map(|line| said(line)).collect();
    if !skill {
        return out;
    }
    let lines: Vec<&str> = header.lines().collect();
    let line_of = |key: &String| lines.iter().find(|line| keyed(line, key).is_some());
    out.extend(read.quoted.iter().filter_map(line_of).map(|one| said(one)));
    let mut seen = BTreeSet::new();
    out.extend(
        lines
            .iter()
            .filter(|line| !line.starts_with([' ', '\t', '#', '-']))
            .filter_map(|line| Some((line, line.split_once(':')?.0.trim().to_lowercase())))
            .filter(|(_, key)| !seen.insert(key.clone()))
            .map(|(line, _)| said(line)),
    );
    out.extend(
        [NAME, ABOUT]
            .into_iter()
            .filter(|key| !told(&lines, key))
            .map(HeaderFault::Lacks),
    );
    out
}

fn told(lines: &[&str], key: &str) -> bool {
    let Some(at) = lines.iter().position(|line| keyed(line, key).is_some()) else {
        return false;
    };
    let own = keyed(lines[at], key).map_or("", |(_, value)| value);
    let under = lines[at + 1..]
        .iter()
        .take_while(|line| line.starts_with([' ', '\t']) || line.trim().is_empty())
        .any(|line| !line.trim().is_empty());
    under
        || !own
            .trim_matches(['"', '\'', '|', '>', '+', '-', ' '])
            .is_empty()
}

fn said(line: &str) -> HeaderFault {
    let line = line.trim();
    match line.char_indices().nth(SHOWN) {
        Some((at, _)) => HeaderFault::Line(format!("{}…", &line[..at])),
        None => HeaderFault::Line(line.to_owned()),
    }
}

#[cfg(test)]
#[path = "header_fault_test.rs"]
mod tests;
