use std::borrow::Cow;

use tisty_markdown::front;

use super::card::Card;
use super::trigger::{AGENTS, EVENT, TIMEOUT, TOOLS, Trigger};

pub(super) const NAME: &str = "name";
pub(super) const ABOUT: &str = "description";
const BLOCK_MARKS: [char; 5] = ['|', '>', '+', '-', ' '];
const YAML_WORDS: [&str; 9] = ["y", "n", "yes", "no", "true", "false", "on", "off", "null"];

fn flat(said: &str) -> String {
    said.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn scalar(said: &str) -> String {
    let said = flat(said);
    let plain = said.starts_with(char::is_alphabetic)
        && !YAML_WORDS
            .iter()
            .any(|word| said.eq_ignore_ascii_case(word))
        && !said.contains([
            ':', '#', '"', '\'', '\\', '[', ']', '{', '}', '&', '*', '!', '|', '>', '%', '@', '`',
        ]);
    match plain {
        true => said,
        false => format!("'{}'", said.replace('\'', "''")),
    }
}

/// The header a new skill starts with, above its words.
pub fn skill_header(name: &str, about: &str) -> String {
    opened(name, about, "\n")
}

fn opened(name: &str, about: &str, end: &str) -> String {
    let (name, about) = (scalar(name), scalar(about));
    format!("---{end}{NAME}: {name}{end}{ABOUT}: {about}{end}---{end}")
}

/// The document of a skill with that name and what it is for in its header, mended where it stands or put above the
/// words when they have none that closes. A side left out stays as it is; `None` where the header would lack it.
pub fn with_skill_header(body: &str, name: Option<&str>, about: Option<&str>) -> Option<String> {
    let card = front::span(body)?.end;
    let (card, words) = body.split_at(card);
    let end = match words.contains("\r\n") {
        true => "\r\n",
        false => "\n",
    };
    let Some(lines) = closed(words) else {
        return Some(format!("{card}{}{words}", opened(name?, about?, end)));
    };
    let shut = lines.iter().skip(1).position(|one| shuts(one))? + 1;
    let mut kept: Vec<Cow<'_, str>> = lines[1..shut].iter().map(|one| (*one).into()).collect();
    for (key, said) in [(ABOUT, about), (NAME, name)] {
        set(&mut kept, key, said, end)?;
    }
    Some(format!(
        "{card}{}{}{}",
        lines[0],
        kept.concat(),
        lines[shut..].concat()
    ))
}

fn closed(words: &str) -> Option<Vec<&str>> {
    let lines: Vec<&str> = words.split_inclusive('\n').collect();
    let first = lines.first()?.trim_start_matches('\u{feff}').trim_end();
    (first == "---" && lines.iter().skip(1).any(|one| shuts(one))).then_some(lines)
}

fn shuts(line: &str) -> bool {
    matches!(line.trim_end(), "---" | "...")
}

fn set(lines: &mut Vec<Cow<'_, str>>, key: &str, said: Option<&str>, end: &str) -> Option<()> {
    let at = lines.iter().position(|one| keyed(one, key).is_some());
    let was = at.map(|at| at..past(lines, at));
    let first = was.as_ref().map_or(0, |was| was.end);
    let Some(said) = said else {
        let twice = lines[first..].iter().any(|one| keyed(one, key).is_some());
        return (!twice && is_read(&lines[was?], key)).then_some(());
    };
    // Two of a key are one more than a reader takes, so the later ones go.
    while let Some(again) = (first..lines.len()).find(|n| keyed(&lines[*n], key).is_some()) {
        let past = past(lines, again);
        lines.drain(again..past);
    }
    let line = |named: &str| Cow::Owned(format!("{named}: {}{end}", scalar(said)));
    match was {
        Some(was) if reads_as(&value(&lines[was.clone()], key)) == Some(flat(said)) => {}
        Some(was) => {
            let line = line(keyed(&lines[was.start], key)?.0);
            lines.splice(was, [line]);
        }
        None => lines.insert(0, line(key)),
    }
    Some(())
}

fn is_read(lines: &[Cow<'_, str>], key: &str) -> bool {
    let read = front::yaml_mended(&format!("---\n{}---\n", lines.concat()));
    let is_said = !value(lines, key).trim_matches(BLOCK_MARKS).is_empty();
    is_said && read.quoted.is_empty() && read.unread.is_empty()
}

/// The header a skill has above its words, and nothing where none closes.
pub fn skill_head(words: &str) -> &str {
    let Some(lines) = closed(words) else {
        return "";
    };
    let shut = lines.iter().skip(1).take_while(|one| !shuts(one)).count() + 1;
    &words[..lines[..=shut].iter().map(|one| one.len()).sum()]
}

/// What new words do to the name an assistant calls a skill by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Renamed {
    No,
    To(String),
    /// Assistants may each read another name there.
    Unsure,
}

pub fn renamed(was: &str, will: &str) -> Renamed {
    let (was, will) = (headed(was), headed(will));
    if was == will {
        return Renamed::No;
    }
    let Header::Closed(will) = will else {
        return Renamed::Unsure;
    };
    let was = match was {
        Header::Closed(lines) => lines,
        Header::Open(_) => Vec::new(),
    };
    let new = |line: &&&str| !was.contains(*line);
    // With every key set in, none of them stands where a name is looked for.
    let first = will.iter().find(|line| says(line));
    if first.is_some_and(|line| line.starts_with([' ', '\t']))
        || !will.iter().filter(new).all(|line| is_plain(line))
    {
        return Renamed::Unsure;
    }
    let (had, has) = (names_in(&was), names_in(&will));
    match has.as_slice() {
        same if same == had => Renamed::No,
        [] => Renamed::No,
        // A letter no name has, or a blank only some take off, is read by each in its way.
        [one] if one.iter().all(|line| line.is_ascii()) => {
            name_read(&value(one, NAME)).map_or(Renamed::Unsure, Renamed::To)
        }
        _ => Renamed::Unsure,
    }
}

/// What stands above the words of a skill, with no line that opens it. One that never closes goes on to the end for some.
#[derive(PartialEq, Eq)]
enum Header<'a> {
    Closed(Vec<&'a str>),
    Open(&'a str),
}

fn headed(body: &str) -> Header<'_> {
    let words = front::span(body).map_or(body, |at| &body[at.end..]);
    // Some readers pass over what is blank above a header.
    let words = words.trim_start_matches(|one: char| one.is_whitespace() || one == '\u{feff}');
    let head = skill_head(words);
    if head.is_empty() && words.starts_with("---") {
        return Header::Open(words);
    }
    let lines = head.split_inclusive('\n').skip(1);
    Header::Closed(
        lines
            .map(|line| line.trim_end_matches(['\r', '\n']))
            .collect(),
    )
}

fn names_in<'a>(lines: &[&'a str]) -> Vec<Vec<Cow<'a, str>>> {
    let lines: Vec<Cow<'_, str>> = lines.iter().map(|line| (*line).into()).collect();
    (0..lines.len())
        .filter(|at| keyed(&lines[*at], NAME).is_some())
        .map(|at| lines[at..past(&lines, at)].to_vec())
        .collect()
}

fn name_read(said: &str) -> Option<String> {
    let bare = |one: char| one.is_ascii_alphanumeric() || one == '-';
    let in_a_base = ["0x", "0o", "0b"].iter().any(|base| said.starts_with(base));
    let is_word = said.starts_with(|one: char| one.is_ascii_digit())
        && said.chars().all(bare)
        && said.contains(|one: char| one.is_ascii_alphabetic())
        && !in_a_base
        && said.parse::<f64>().is_err();
    match is_word {
        true => Some(said.to_owned()),
        false => reads_as(said),
    }
}

fn says(line: &&&str) -> bool {
    let line = line.trim();
    !line.is_empty() && !line.starts_with('#')
}

// Its key is one YAML reads as it is written, so none stands for another, and nothing in it begins another line.
fn is_plain(line: &str) -> bool {
    let breaks = |one: char| one.is_control() && one != '\t' || "\u{2028}\u{2029}".contains(one);
    if line.contains(breaks) {
        return false;
    }
    let bare = line.trim_end();
    let goes_on = bare.starts_with([' ', '\t', '#']) || bare.starts_with("- ");
    if bare.is_empty() || goes_on || ["-", "---"].contains(&bare) {
        return true;
    }
    bare.split_once(':').is_some_and(|(key, said)| {
        let key = key.trim_end();
        !key.is_empty()
            && key
                .chars()
                .all(|one| one.is_ascii_alphanumeric() || "-_".contains(one))
            && (said.is_empty() || said.starts_with([' ', '\t']))
    })
}

/// The key as the line writes it, and what follows it.
pub(super) fn keyed<'a>(line: &'a str, key: &str) -> Option<(&'a str, &'a str)> {
    let (named, said) = line.split_once(':')?;
    let bare = named.trim_end().trim_matches(['"', '\'']);
    (!named.starts_with([' ', '\t']) && bare.eq_ignore_ascii_case(key))
        .then(|| (named.trim_end(), said.trim()))
}

// Its indented lines are its value, and so are those of a list under a key with none.
fn past(lines: &[Cow<'_, str>], at: usize) -> usize {
    let bare = lines[at].split_once(':').is_none_or(|(_, said)| {
        let said = said.trim();
        said.is_empty() || said.starts_with('#')
    });
    let goes_on = |one: &str| {
        let listed = one.trim_end() == "-" || one.starts_with("- ");
        one.trim().is_empty() || one.starts_with([' ', '\t']) || (bare && listed)
    };
    let more = lines[at + 1..]
        .iter()
        .take_while(|one| goes_on(one))
        .collect::<Vec<_>>();
    let blank = more
        .iter()
        .rev()
        .take_while(|one| one.trim().is_empty())
        .count();
    at + 1 + more.len() - blank
}

fn value(lines: &[Cow<'_, str>], key: &str) -> String {
    let Some((first, more)) = lines.split_first() else {
        return String::new();
    };
    let first = keyed(first, key).map_or("", |(_, said)| said);
    std::iter::once(first)
        .chain(more.iter().map(|one| one.trim()))
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_owned()
}

/// What YAML reads there, when it is sure to: anything else is written again.
fn reads_as(value: &str) -> Option<String> {
    let block = |mark: &str| {
        let style = mark.trim_end_matches(|one: char| one.is_ascii_digit() || "+-".contains(one));
        matches!(style, "|" | ">")
    };
    if let Some((mark, said)) = value.split_once(' ')
        && block(mark)
    {
        return Some(flat(said));
    }
    let inside = |quote: char| value.strip_prefix(quote)?.strip_suffix(quote);
    if let Some(said) = inside('\'') {
        let said_once = said.replace("''", "");
        return (!said_once.contains('\'')).then(|| flat(&said.replace("''", "'")));
    }
    if let Some(said) = inside('"') {
        return (!said.contains(['"', '\\'])).then(|| flat(said));
    }
    (scalar(value) == flat(value)).then(|| flat(value))
}

/// The document of a hook run at another moment: only its `hook-` lines change.
pub fn with_trigger(body: &str, trigger: &Trigger) -> Option<String> {
    let said = [
        (EVENT, trigger.event.word().to_owned()),
        (TOOLS, trigger.tools.word().to_owned()),
        (TIMEOUT, trigger.timeout.to_string()),
        (AGENTS, format!("[{}]", trigger.agents.join(", "))),
    ];
    let now = said.iter().fold(body.to_owned(), |now, (key, value)| {
        front::with_field(&now, key, value)
    });
    (Card::of(&now)?.trigger.as_ref() == Some(trigger)).then_some(now)
}

#[cfg(test)]
#[path = "header_test.rs"]
mod tests;
