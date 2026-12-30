//! A file as rows or as values, each with its secrets under a mark. What it says is looked at as it was written and
//! again as it is read: a secret behind an escape or between doubled quotes shows only the second time.

use serde_json::{Map, Value};

use crate::ics::{self, Day, Unread};
use crate::veiled::{Hides, Seal, veiled};

const MOST_NODES: u32 = 200_000;
const DEEPEST: usize = 100;
const DOTS: &str = "••••••••";

#[derive(Debug, Clone, PartialEq)]
pub struct Shaped<T> {
    pub given: T,
    /// How many secrets are under a mark in it.
    pub veiled: usize,
}

/// A seal for each piece looked at by itself, so that no two marks have the same number.
pub type Seals<'a> = &'a dyn Fn(usize) -> Seal;

/// The rows of a file of cells, whichever sign parts them.
pub fn table(text: &str, name: &str, seals: Seals<'_>) -> Option<Shaped<Vec<Vec<String>>>> {
    let ending = name.rsplit_once('.')?.1.to_ascii_lowercase();
    let sign = match ending.as_str() {
        "csv" => parted_by(text),
        "tsv" | "tab" => '\t',
        _ => return None,
    };
    let shown = veiled(text, Hides::of(name), &seals(0));
    let mut all = rows(&shown.text, sign)?;
    // A mark that took a sign with it would move the cells after it.
    let long = |all: &[Vec<String>]| all.iter().map(Vec::len).collect::<Vec<_>>();
    if long(&all) != long(&rows(text, sign)?) {
        return None;
    }
    let mut given = shown.found.len();
    let mut nth = 0;
    for cell in all.iter_mut().flatten() {
        nth += 1;
        given += alone(cell, &seals(nth));
    }
    Some(Shaped {
        given: all,
        veiled: given,
    })
}

/// The events of a calendar, told on this clock.
pub fn events(
    text: &str,
    name: &str,
    seals: Seals<'_>,
    now: &jiff::ZonedDateTime,
) -> Result<Shaped<Vec<Day>>, Unread> {
    let shown = veiled(text, Hides::of(name), &seals(0));
    let mut all = ics::days(&ics::read(&shown.text)?, now).ok_or(Unread::TooMany)?;
    let mut given = shown.found.len();
    let mut nth = 0;
    for day in &mut all {
        // A line folded in the middle of a word is whole only now.
        for said in [&mut day.id, &mut day.title, &mut day.place, &mut day.text] {
            nth += 1;
            given += alone(said, &seals(nth));
        }
    }
    Ok(Shaped {
        given: all,
        veiled: given,
    })
}

fn alone(said: &mut String, seal: &Seal) -> usize {
    let shown = veiled(said, Hides::Known, seal);
    let found = shown.found.len();
    if found > 0 {
        *said = shown.text;
    }
    found
}

fn parted_by(text: &str) -> char {
    let mut quoted = false;
    let head: String = text
        .chars()
        .take_while(|one| {
            quoted ^= *one == '"';
            quoted || *one != '\n'
        })
        .collect();
    let count = |sign: char| {
        let mut quoted = false;
        head.chars()
            .filter(|one| {
                quoted ^= *one == '"';
                !quoted && *one == sign
            })
            .count()
    };
    // The first of those that part it most: a price with a comma parts less than the sign between the cells.
    [',', ';', '\t', '|']
        .into_iter()
        .rev()
        .max_by_key(|one| count(*one))
        .unwrap_or(',')
}

// As spreadsheets write it: a cell in quotes may hold the sign, a line or a quote, which is then written twice.
fn rows(text: &str, sign: char) -> Option<Vec<Vec<String>>> {
    let mut all = Vec::new();
    let mut row = vec![String::new()];
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(one) = chars.next() {
        let cell = row.last_mut()?;
        match one {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted || cell.is_empty() => quoted = !quoted,
            '\r' if !quoted && chars.peek() == Some(&'\n') => {}
            '\n' if !quoted => all.push(std::mem::replace(&mut row, vec![String::new()])),
            _ if one == sign && !quoted => row.push(String::new()),
            _ => cell.push(one),
        }
    }
    if row.len() > 1 || !row[0].is_empty() {
        all.push(row);
    }
    // A line with nothing in it is no row.
    all.retain(|row| row.len() > 1 || !row[0].is_empty());
    (!quoted).then_some(all)
}

/// What a file of values holds, as JSON would write it. None when it is none that is known, or not well written.
pub fn data(text: &str, name: &str, seals: Seals<'_>) -> Option<Shaped<Value>> {
    let ending = name.rsplit_once('.')?.1.to_ascii_lowercase();
    let value = match ending.as_str() {
        "json" => serde_json::from_str(text).ok()?,
        "jsonl" => Value::Array(
            text.lines()
                .filter(|line| !line.trim().is_empty())
                .map(|line| serde_json::from_str(line).ok())
                .collect::<Option<_>>()?,
        ),
        "toml" => of_toml(toml::from_str(text).ok()?),
        "xml" => of_xml(text)?,
        _ => return None,
    };
    covered(value, Hides::of(name), seals)
}

fn of_toml(value: toml::Value) -> Value {
    match value {
        toml::Value::String(said) => Value::String(said),
        toml::Value::Integer(one) => one.into(),
        toml::Value::Float(one) => one.into(),
        toml::Value::Boolean(one) => one.into(),
        toml::Value::Datetime(at) => Value::String(at.to_string()),
        toml::Value::Array(all) => all.into_iter().map(of_toml).collect(),
        toml::Value::Table(all) => all
            .into_iter()
            .map(|(name, one)| (name, of_toml(one)))
            .collect(),
    }
}

// With no way to name what is outside the file, and so many pieces at most: a few lines may ask for millions.
fn of_xml(text: &str) -> Option<Value> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: false,
        nodes_limit: MOST_NODES,
        ..Default::default()
    };
    let read = roxmltree::Document::parse_with_options(text, options).ok()?;
    of_node(read.root_element(), 0)
}

fn of_node(node: roxmltree::Node<'_, '_>, deep: usize) -> Option<Value> {
    if deep > DEEPEST {
        return None;
    }
    let mut inside = Vec::new();
    for one in node.children() {
        match one.text() {
            Some(said) if one.is_text() && !said.trim().is_empty() => inside.push(said.into()),
            _ if one.is_element() => inside.push(of_node(one, deep + 1)?),
            _ => {}
        }
    }
    let said: Map<String, Value> = node
        .attributes()
        .map(|one| (one.name().to_owned(), one.value().into()))
        .collect();
    let mut all = Map::new();
    all.insert("tag".into(), node.tag_name().name().into());
    all.insert("attributes".into(), said.into());
    all.insert("inside".into(), inside.into());
    Some(all.into())
}

/// The values are written a line for each, with its name beside it, and what the veil leaves of that line is what is
/// given of the value. It stays well written whatever was hidden, and a number may be a secret too.
fn covered(value: Value, hides: Hides, seals: Seals<'_>) -> Option<Shaped<Value>> {
    let written = serde_json::to_string_pretty(&value).ok()?;
    let shown = veiled(&written, hides, &seals(0)).text;
    let written: Vec<&str> = written.split('\n').collect();
    let shown: Vec<&str> = shown.split('\n').collect();
    if written.len() != shown.len() {
        return None;
    }
    let mut cover = Cover {
        written,
        shown,
        line: 0,
        nth: 0,
        given: 0,
        seals,
    };
    let given = cover.value(None, value);
    Some(Shaped {
        given,
        veiled: cover.given,
    })
}

struct Cover<'a> {
    written: Vec<&'a str>,
    shown: Vec<&'a str>,
    /// The line of the written text the value it is at begins on.
    line: usize,
    nth: usize,
    given: usize,
    seals: Seals<'a>,
}

impl Cover<'_> {
    fn value(&mut self, name: Option<&str>, value: Value) -> Value {
        match value {
            Value::Array(all) if !all.is_empty() => {
                let all = all
                    .into_iter()
                    .map(|one| {
                        self.line += 1;
                        self.value(None, one)
                    })
                    .collect();
                self.line += 1;
                Value::Array(all)
            }
            Value::Object(all) if !all.is_empty() => {
                let all = all
                    .into_iter()
                    .map(|(name, one)| {
                        self.line += 1;
                        let one = self.value(Some(&name), one);
                        (self.words(name), one)
                    })
                    .collect();
                self.line += 1;
                Value::Object(all)
            }
            Value::Array(_) | Value::Object(_) | Value::Null => value,
            one if self.changed() => {
                let left = self.left(name).unwrap_or_else(|| self.mark());
                self.given += left.matches(DOTS).count();
                Value::String(match one {
                    Value::String(_) => self.words(left),
                    _ => left,
                })
            }
            Value::String(said) => Value::String(self.words(said)),
            one => one,
        }
    }

    fn changed(&self) -> bool {
        self.written.get(self.line) != self.shown.get(self.line)
    }

    /// What the veil left of the value on this line. None when it says nothing clear, and then nothing is told.
    fn left(&self, name: Option<&str>) -> Option<String> {
        let line = self.shown.get(self.line)?.trim();
        let line = line.strip_suffix(',').unwrap_or(line);
        let said = match name {
            Some(name) => {
                let name = serde_json::to_string(name).ok()?;
                line.strip_prefix(name.as_str())?.strip_prefix(": ")?
            }
            None => line,
        };
        let left: String = serde_json::from_str(said).ok()?;
        left.contains(DOTS).then_some(left)
    }

    fn seal(&mut self) -> Seal {
        self.nth += 1;
        (self.seals)(self.nth)
    }

    fn mark(&mut self) -> String {
        let shown = veiled("A=b", Hides::Every, &self.seal()).text;
        shown.strip_prefix("A=").unwrap_or(DOTS).to_owned()
    }

    fn words(&mut self, mut said: String) -> String {
        let seal = self.seal();
        self.given += alone(&mut said, &seal);
        said
    }
}

#[cfg(test)]
#[path = "shaped_test.rs"]
mod tests;
