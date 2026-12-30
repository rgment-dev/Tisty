//! A file as rows or as values, each with its secrets under a mark. What it says is looked at as it was written and
//! again as it is read: a secret behind an escape or between doubled quotes shows only the second time.

use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::ics::{self, Day, Unread};
use crate::veiled::{Hides, Seal, veiled};

const MOST_NODES: u32 = 200_000;
const MOST_VALUES: usize = 300_000;
const DEEPEST: usize = 100;
const MOST_CELLS: usize = 1_000_000;
/// No secret that tells itself is as short.
const TOO_SHORT: usize = 8;
const DOTS: &str = "••••••••";

#[derive(Debug, Clone, PartialEq)]
pub struct Shaped<T> {
    pub given: T,
    /// How many secrets are under a mark in it.
    pub veiled: usize,
}

/// Why a file comes in no such form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unshaped {
    /// It is not one, or it is not well written, or it would not be with its secrets covered.
    Unfit,
    /// It opens into more than anybody could look at.
    TooMuch,
}

/// A seal for each piece looked at by itself, so that no two marks have the same number.
pub type Seals<'a> = &'a dyn Fn(usize) -> Seal;

/// The rows of a file of cells, whichever sign parts them.
pub fn table(
    text: &str,
    name: &str,
    seals: Seals<'_>,
) -> Result<Shaped<Vec<Vec<String>>>, Unshaped> {
    let sign = match ending(name).as_str() {
        "csv" => parted_by(text),
        "tsv" | "tab" => '\t',
        _ => return Err(Unshaped::Unfit),
    };
    if text.matches([sign, '\n']).count() > MOST_CELLS {
        return Err(Unshaped::TooMuch);
    }
    let shown = veiled(text, Hides::of(name), &seals(0));
    let mut all = rows(&shown.text, sign).ok_or(Unshaped::Unfit)?;
    // A mark that took a sign with it would move the cells after it.
    let long = |all: &[Vec<String>]| all.iter().map(Vec::len).collect::<Vec<_>>();
    if long(&all) != long(&rows(text, sign).ok_or(Unshaped::Unfit)?) {
        return Err(Unshaped::Unfit);
    }
    let mut given = shown.found.len();
    let mut nth = 0;
    for cell in all.iter_mut().flatten() {
        nth += 1;
        given += alone(cell, &seals(nth));
    }
    Ok(Shaped {
        given: all,
        veiled: given,
    })
}

fn ending(name: &str) -> String {
    let ending = name.rsplit_once('.').map(|(_, one)| one);
    ending.unwrap_or_default().to_ascii_lowercase()
}

/// The events of a calendar, told on this clock.
pub fn events(
    text: &str,
    name: &str,
    seals: Seals<'_>,
    now: &jiff::ZonedDateTime,
) -> Result<Shaped<Vec<Day>>, Unshaped> {
    let shown = veiled(text, Hides::of(name), &seals(0));
    let mut calendar = ics::read(&shown.text).map_err(|why| match why {
        Unread::NotACalendar => Unshaped::Unfit,
        Unread::TooBig | Unread::TooMany => Unshaped::TooMuch,
    })?;
    let mut given = shown.found.len();
    let mut nth = 0;
    for item in &mut calendar.items {
        // A line folded in the middle of a word is whole only now, and what is made of it is made covered.
        let uid = item.uid.as_mut();
        let said = [&mut item.summary, &mut item.location, &mut item.description];
        for one in said.into_iter().chain(uid) {
            nth += 1;
            given += alone(one, &seals(nth));
        }
    }
    Ok(Shaped {
        given: ics::days(&calendar, now).ok_or(Unshaped::TooMuch)?,
        veiled: given,
    })
}

fn alone(said: &mut String, seal: &Seal) -> usize {
    if said.len() < TOO_SHORT {
        return 0;
    }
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

/// What a file of values holds, as JSON would write it.
pub fn data(text: &str, name: &str, seals: Seals<'_>) -> Result<Shaped<Value>, Unshaped> {
    let ending = ending(name);
    let hides = Hides::of(name);
    let value = values(text, &ending).ok_or(Unshaped::Unfit)?;
    if counted(&value) > MOST_VALUES {
        return Err(Unshaped::TooMuch);
    }
    // Written as JSON it loses what gave some of them away: how it was written, and in which order.
    let shown = veiled(text, hides, &seals(0));
    let left = match shown.found.is_empty() {
        true => None,
        false => Some(
            values(&shown.text, &ending)
                .or_else(|| values(&quoted(&shown.text), &ending))
                .ok_or(Unshaped::Unfit)?,
        ),
    };
    let mut given = covered(value.clone(), hides, seals).ok_or(Unshaped::Unfit)?;
    if let Some(left) = left {
        let mut more = 0;
        joined(&mut given.given, &value, left, &mut more).ok_or(Unshaped::Unfit)?;
        given.veiled += more;
    }
    Ok(given)
}

fn values(text: &str, ending: &str) -> Option<Value> {
    match ending {
        "json" => serde_json::from_str(text).ok(),
        "jsonl" => text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str(line).ok())
            .collect::<Option<Vec<Value>>>()
            .map(Value::Array),
        "toml" if !opens_deep(text) => of_toml(toml::from_str(text).ok()?, 0),
        "xml" => of_xml(text),
        _ => None,
    }
}

// A number under a mark is no number, and only between quotes is it well written.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (at, _) in text.match_indices(DOTS) {
        let bare = text[..at].trim_end().ends_with([':', '=', '[', ',']);
        if at < from || !bare {
            continue;
        }
        let rest = &text[at..];
        let ends = rest
            .find([',', '}', ']', '\n', '\r', ' ', '#'])
            .unwrap_or(rest.len());
        out.push_str(&text[from..at]);
        out.push('"');
        out.push_str(&rest[..ends]);
        out.push('"');
        from = at + ends;
    }
    out.push_str(&text[from..]);
    out
}

fn counted(value: &Value) -> usize {
    let mut waiting = vec![value];
    let mut all = 0;
    while let Some(one) = waiting.pop() {
        all += 1;
        match one {
            Value::Array(some) => waiting.extend(some),
            Value::Object(some) => waiting.extend(some.values()),
            _ => {}
        }
    }
    all
}

/// What the veil left of the file itself stands wherever it says less than the file did. None when the two do not
/// have the same shape, and then nobody knows which is which.
fn joined(given: &mut Value, was: &Value, left: Value, more: &mut usize) -> Option<()> {
    match (given, was, left) {
        (Value::Array(given), Value::Array(was), Value::Array(left)) => {
            let same = given.len() == was.len() && was.len() == left.len();
            let mut all = given.iter_mut().zip(was).zip(left);
            same.then(|| all.try_for_each(|((given, was), left)| joined(given, was, left, more)))?
        }
        (Value::Object(given), Value::Object(was), Value::Object(left)) => {
            if given.len() != was.len() || !was.keys().eq(left.keys()) {
                return None;
            }
            // A name that is a secret has its mark by now, so its value is told by where it stands.
            let marked = !was.keys().eq(given.keys());
            if marked {
                return left
                    .iter()
                    .all(|(name, one)| was.get(name) == Some(one))
                    .then_some(());
            }
            let mut all = given.values_mut().zip(was.values()).zip(left);
            all.try_for_each(|((given, was), (_, left))| joined(given, was, left, more))
        }
        (_, was, left) if *was == left => Some(()),
        (given, _, Value::String(left)) if left.contains(DOTS) => {
            // Both saw something in it, and each may show what the other covers.
            let twice = given.as_str().is_some_and(|one| one.contains(DOTS));
            if !twice {
                *more += left.matches(DOTS).count();
                *given = Value::String(left);
            } else if given.as_str().map(unnumbered) != Some(unnumbered(&left)) {
                *given = Value::String(marks_of(&left));
            }
            Some(())
        }
        _ => None,
    }
}

fn number_ends(after: &str) -> usize {
    let ends = after.find(|one: char| !one.is_ascii_alphanumeric());
    ends.unwrap_or(after.len())
}

// What is left when nothing but the marks is told.
fn marks_of(said: &str) -> String {
    let marks = said
        .split(DOTS)
        .skip(1)
        .map(|one| format!("{DOTS}{}", &one[..number_ends(one)]));
    marks.collect::<Vec<_>>().join(" ")
}

fn unnumbered(said: &str) -> String {
    let mut parts = said.split(DOTS);
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |all, one| all + DOTS + &one[number_ends(one)..])
}

// Each dot of a name opens a table inside another, and enough of them end the program that reads them.
fn opens_deep(text: &str) -> bool {
    let (mut within, mut dots, mut deep) = (Vec::new(), 0, 0);
    let mut rest = text;
    while let Some(one) = rest.chars().next() {
        rest = match one {
            '"' | '\'' => past_string(rest, one),
            '#' => &rest[rest.find('\n').unwrap_or(rest.len())..],
            _ => &rest[one.len_utf8()..],
        };
        match one {
            '.' => dots += 1,
            '{' | '[' => {
                within.push(dots + 1);
                deep += dots + 1;
                dots = 0;
            }
            '}' | ']' => {
                deep -= within.pop().unwrap_or(0);
                dots = 0;
            }
            ',' | '\n' => dots = 0,
            _ => {}
        }
        if deep + dots > DEEPEST {
            return true;
        }
    }
    false
}

/// What follows a string of TOML. One of a line ends with it, closed or not.
fn past_string(text: &str, quote: char) -> &str {
    let three: String = [quote; 3].iter().collect();
    let many = text.starts_with(&three);
    let shut = if many { three.as_str() } else { &three[..1] };
    let mut rest = &text[shut.len()..];
    loop {
        if let Some(after) = rest.strip_prefix(shut) {
            // One of many lines may end with a quote or two of its own.
            return if many {
                after.trim_start_matches(quote)
            } else {
                after
            };
        }
        let mut chars = rest.chars();
        match chars.next() {
            None => return "",
            Some('\n') if !many => return rest,
            Some('\\') if quote == '"' && (many || !chars.as_str().starts_with('\n')) => {
                chars.next();
            }
            Some(_) => {}
        }
        rest = chars.as_str();
    }
}

fn of_toml(value: toml::Value, deep: usize) -> Option<Value> {
    if deep > DEEPEST {
        return None;
    }
    Some(match value {
        toml::Value::String(said) => Value::String(said),
        toml::Value::Integer(one) => one.into(),
        toml::Value::Float(one) => one.into(),
        toml::Value::Boolean(one) => one.into(),
        toml::Value::Datetime(at) => Value::String(at.to_string()),
        toml::Value::Array(all) => all
            .into_iter()
            .map(|one| of_toml(one, deep + 1))
            .collect::<Option<_>>()?,
        toml::Value::Table(all) => all
            .into_iter()
            .map(|(name, one)| Some((name, of_toml(one, deep + 1)?)))
            .collect::<Option<_>>()?,
    })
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
    let shown = veiled(&written, hides, &seals(1)).text;
    let written: Vec<&str> = written.split('\n').collect();
    let shown: Vec<&str> = shown.split('\n').collect();
    if written.len() != shown.len() {
        return None;
    }
    let mut cover = Cover {
        written,
        shown,
        line: 0,
        nth: 1,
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

/// Whether a drawing asks for more strokes than it seems to: a piece used by another that is used in turn grows by
/// itself, and a few lines would hold for minutes whoever draws them.
pub fn draws_too_much(svg: &[u8]) -> bool {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        nodes_limit: MOST_NODES,
        ..Default::default()
    };
    let Ok(text) = str::from_utf8(svg) else {
        return true;
    };
    let Ok(read) = roxmltree::Document::parse_with_options(text, options) else {
        return true;
    };
    let named = read
        .descendants()
        .filter_map(|one| Some((one.attribute("id")?, one)))
        .collect();
    let mut weights = Weights {
        named,
        known: HashMap::new(),
    };
    weights
        .of(read.root_element(), 0)
        .is_none_or(|all| all > MOST_STROKES)
}

const MOST_STROKES: u64 = 100_000;

struct Weights<'a> {
    named: HashMap<&'a str, roxmltree::Node<'a, 'a>>,
    known: HashMap<roxmltree::NodeId, u64>,
}

impl<'a> Weights<'a> {
    /// None past how deep anybody draws.
    fn of(&mut self, node: roxmltree::Node<'a, 'a>, deep: usize) -> Option<u64> {
        if let Some(known) = self.known.get(&node.id()) {
            return Some(*known);
        }
        if deep > DEEPEST {
            return None;
        }
        // One that comes back to itself is drawn once by nobody.
        self.known.insert(node.id(), 1);
        let mut all: u64 = 1;
        for one in node.attributes() {
            let said = one.value().trim();
            let to = match one.name() {
                "href" => said.strip_prefix('#'),
                _ => said
                    .split_once("url(")
                    .and_then(|(_, rest)| rest.split_once(')'))
                    .and_then(|(to, _)| to.trim().trim_matches(['"', '\'']).strip_prefix('#')),
            };
            if let Some(used) = to.and_then(|to| self.named.get(to).copied()) {
                all = all.saturating_add(self.of(used, deep + 1)?);
            }
        }
        for one in node.children().filter(roxmltree::Node::is_element) {
            all = all.saturating_add(self.of(one, deep + 1)?);
        }
        self.known.insert(node.id(), all);
        Some(all)
    }
}

#[cfg(test)]
#[path = "shaped_test.rs"]
mod tests;
