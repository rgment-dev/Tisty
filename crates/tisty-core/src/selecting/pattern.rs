use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tisty_markdown::front::{Field, VALUE_AT_MOST};

use crate::event::DeviceId;

pub const LONGEST_PART: usize = 40;
pub const MOST_PARTS: usize = 8;
pub const MOST_FIELDS: usize = 10;
pub const MOST_WAYS: usize = 20;
const REST: &str = "...";
const COMPUTER: &str = "computer";

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unfit {
    #[error("it is empty or too long")]
    Length,
    #[error("a brace opens or closes nothing; a brace of the text itself is written twice")]
    Brace,
    #[error("a part is named with 1 to 40 letters, digits, dashes or underscores")]
    Name,
    #[error("it has too many parts")]
    TooManyParts,
    #[error("two parts stand together, so nothing says where one ends")]
    Together,
    #[error("only the last part, with nothing after it, may take the rest")]
    RestNotLast,
    #[error("two parts go by one name")]
    Repeated,
    #[error("it asks for too many fields")]
    TooManyFields,
    #[error("a field takes 1 to 20 patterns, and all of them name the same parts")]
    Ways,
    #[error("a field takes at most 20 other patterns beside what is asked of it")]
    Beside,
    #[error("a mark names a field and says the computer once, as on-{{computer}}")]
    Mark,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Part {
    name: String,
    /// Takes slashes too, up to the end.
    rest: bool,
    after: String,
}

/// What a value has to say: the very same words, or words with named parts, as `{who}/notes/{name}`.
/// A part is never empty and stays within one step of a path; `{name...}`, only at the end, takes them all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Pattern {
    said: String,
    opens: String,
    parts: Vec<Part>,
}

impl Pattern {
    pub fn read(said: &str) -> Result<Self, Unfit> {
        if said.is_empty() || said.chars().count() > VALUE_AT_MOST {
            return Err(Unfit::Length);
        }
        let (mut opens, mut parts) = (String::new(), Vec::<Part>::new());
        let mut left = said;
        while let Some(at) = left.find(['{', '}']) {
            let (before, from) = left.split_at(at);
            let words = match parts.last_mut() {
                Some(part) => &mut part.after,
                None => &mut opens,
            };
            words.push_str(before);
            if let Some(after) = from.strip_prefix("{{").or_else(|| from.strip_prefix("}}")) {
                words.push_str(&from[..1]);
                left = after;
                continue;
            }
            let (inside, after) = from
                .strip_prefix('{')
                .and_then(|one| one.split_once('}'))
                .ok_or(Unfit::Brace)?;
            if parts
                .last()
                .is_some_and(|one| !one.rest && one.after.is_empty())
            {
                return Err(Unfit::Together);
            }
            let name = inside.strip_suffix(REST).unwrap_or(inside);
            if !named(name) {
                return Err(Unfit::Name);
            }
            if parts.iter().any(|one| one.name == name) {
                return Err(Unfit::Repeated);
            }
            parts.push(Part {
                name: name.to_owned(),
                rest: name.len() != inside.len(),
                after: String::new(),
            });
            left = after;
        }
        match parts.last_mut() {
            Some(part) => part.after.push_str(left),
            None => opens.push_str(left),
        }
        if parts.len() > MOST_PARTS {
            return Err(Unfit::TooManyParts);
        }
        let ends = parts.len().saturating_sub(1);
        let early = |(at, one): (usize, &Part)| one.rest && (at < ends || !one.after.is_empty());
        if parts.iter().enumerate().any(early) {
            return Err(Unfit::RestNotLast);
        }
        Ok(Self {
            said: said.to_owned(),
            opens,
            parts,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.said
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(|one| one.name.as_str())
    }

    /// The folder that every path it says is in, or nothing when they share none.
    pub(crate) fn folder(&self) -> &str {
        self.opens.rsplit_once('/').map_or("", |(folder, _)| folder)
    }

    /// The value it says with these parts, or nothing when one is missing.
    fn filled(&self, parts: &BTreeMap<String, String>) -> Option<String> {
        let mut said = self.opens.clone();
        for one in &self.parts {
            said.push_str(parts.get(&one.name)?);
            said.push_str(&one.after);
        }
        Some(said)
    }

    /// What each part takes of a value, or nothing when the value does not say this. Each part ends at the first
    /// place it can, which finds a way whenever there is one, as none crosses a slash.
    pub fn caught<'a>(&'a self, value: &'a str) -> Option<Vec<(&'a str, &'a str)>> {
        let mut left = value.strip_prefix(self.opens.as_str())?;
        let Some((last, others)) = self.parts.split_last() else {
            return left.is_empty().then(Vec::new);
        };
        let mut caught = Vec::with_capacity(self.parts.len());
        for part in others {
            let first = left.chars().next()?.len_utf8();
            let at = first + left[first..].find(&part.after)?;
            caught.push((part.name.as_str(), &left[..at]));
            left = &left[at + part.after.len()..];
        }
        caught.push((last.name.as_str(), left.strip_suffix(last.after.as_str())?));
        let fits = |(part, (_, taken)): (&Part, &(&str, &str))| {
            !taken.is_empty() && (part.rest || !taken.contains('/'))
        };
        self.parts.iter().zip(&caught).all(fits).then_some(caught)
    }
}

fn named(name: &str) -> bool {
    (1..=LONGEST_PART).contains(&name.chars().count())
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
}

impl TryFrom<String> for Pattern {
    type Error = Unfit;

    fn try_from(said: String) -> Result<Self, Unfit> {
        Self::read(&said)
    }
}

impl From<Pattern> for String {
    fn from(one: Pattern) -> Self {
        one.said
    }
}

/// What a field may say: one pattern, or any of several that name the same parts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Ways {
    One(Pattern),
    Any(Vec<Pattern>),
}

impl Ways {
    fn all(&self) -> &[Pattern] {
        match self {
            Self::One(one) => std::slice::from_ref(one),
            Self::Any(all) => all,
        }
    }

    fn names(&self) -> BTreeSet<&str> {
        self.all().iter().flat_map(Pattern::names).collect()
    }

    fn fits(&self) -> bool {
        let names = self.names();
        (1..=MOST_WAYS).contains(&self.all().len())
            && self.all().iter().all(|one| one.parts.len() == names.len())
    }

    // Whole words said beside each other are all meant.
    fn many(&self, values: &[&str]) -> bool {
        let fits = |value: &&&str| {
            let mut all = self.all().iter();
            all.any(|one| one.caught(value).is_some_and(|taken| !taken.is_empty()))
        };
        values.iter().filter(fits).collect::<BTreeSet<_>>().len() > 1
    }

    /// Whole words hold by any value of the field. Parts are taken only when one value alone fits, however many times it
    /// is said, so nobody has to guess which one was meant.
    fn caught<'a>(&'a self, values: &[&'a str]) -> Option<Vec<(&'a str, &'a str)>> {
        let mut seen = BTreeSet::new();
        let mut fitting = values
            .iter()
            .filter(|value| seen.insert(**value))
            .filter_map(|value| self.all().iter().find_map(|one| one.caught(value)));
        let first = fitting.next()?;
        (first.is_empty() || fitting.next().is_none()).then_some(first)
    }
}

/// The fields a header has to have and what each says. All of them hold at once.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "BTreeMap<String, Ways>", into = "BTreeMap<String, Ways>")]
pub struct Wanted(BTreeMap<String, Ways>);

impl Wanted {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.values().flat_map(Ways::names)
    }

    /// What a header with these parts says in each field, or the first one that lacks a part or may say several things.
    pub(crate) fn filled(
        &self,
        parts: &BTreeMap<String, String>,
    ) -> Result<Vec<(&str, String)>, &str> {
        let said = self.0.iter().map(|(key, ways)| match ways.all() {
            [one] => Ok((key.as_str(), one.filled(parts).ok_or(key.as_str())?)),
            _ => Err(key.as_str()),
        });
        said.collect()
    }

    /// Whether each field says what is asked of it, be it once or several times.
    pub(super) fn said_by(&self, fields: &[Field]) -> bool {
        self.0.iter().all(|(key, ways)| {
            let mut there = fields
                .iter()
                .filter(|one| one.key.eq_ignore_ascii_case(key))
                .flat_map(|one| &one.values);
            there.any(|value| ways.all().iter().any(|one| one.caught(value).is_some()))
        })
    }

    /// Every part by its name, or nothing when a field is missing or says something else.
    pub fn caught(&self, fields: &[Field]) -> Option<BTreeMap<String, String>> {
        let mut all = BTreeMap::new();
        for (key, ways) in &self.0 {
            let values: Vec<&str> = fields
                .iter()
                .filter(|one| one.key.eq_ignore_ascii_case(key))
                .flat_map(|one| one.values.iter().map(String::as_str))
                .collect();
            all.extend(
                ways.caught(&values)?
                    .into_iter()
                    .map(|(name, value)| (name.to_owned(), value.to_owned())),
            );
        }
        Some(all)
    }
}

/// What else some fields may say beside what is asked of them. Any other word in one of them is one nobody here knows,
/// as a later Tisty or plugin may write.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    try_from = "BTreeMap<String, Vec<Pattern>>",
    into = "BTreeMap<String, Vec<Pattern>>"
)]
pub struct Beside(BTreeMap<String, Vec<Pattern>>);

impl Beside {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether one of its fields says twice, and not alike, what is asked of it. Nobody can tell which was meant.
    pub(super) fn torn(&self, wanted: &Wanted, fields: &[Field]) -> bool {
        wanted.0.iter().any(|(key, ways)| {
            let there = fields
                .iter()
                .filter(|field| field.key.eq_ignore_ascii_case(key));
            let values: Vec<&str> = there
                .flat_map(|field| field.values.iter().map(String::as_str))
                .collect();
            self.names(key) && ways.many(&values)
        })
    }

    pub(super) fn names(&self, field: &str) -> bool {
        self.0.keys().any(|key| key.eq_ignore_ascii_case(field))
    }

    /// Whether one of its fields says something that is neither asked for nor allowed.
    pub(super) fn strange(&self, wanted: &Wanted, fields: &[Field]) -> bool {
        fields.iter().any(|field| {
            let same = |key: &String| field.key.eq_ignore_ascii_case(key);
            let Some((_, others)) = self.0.iter().find(|(key, _)| same(key)) else {
                return false;
            };
            let asked = wanted.0.iter().find(|(key, _)| same(key));
            let known: Vec<&Pattern> = asked
                .into_iter()
                .flat_map(|(_, ways)| ways.all())
                .chain(others)
                .collect();
            let is_known = |value: &String| known.iter().any(|one| one.caught(value).is_some());
            !field.values.iter().all(is_known)
        })
    }
}

impl TryFrom<BTreeMap<String, Vec<Pattern>>> for Beside {
    type Error = Unfit;

    fn try_from(said: BTreeMap<String, Vec<Pattern>>) -> Result<Self, Unfit> {
        if said.len() > MOST_FIELDS {
            return Err(Unfit::TooManyFields);
        }
        if said.values().any(|all| all.len() > MOST_WAYS) {
            return Err(Unfit::Beside);
        }
        match apart(said.keys()) {
            true => Ok(Self(said)),
            false => Err(Unfit::Repeated),
        }
    }
}

impl From<Beside> for BTreeMap<String, Vec<Pattern>> {
    fn from(one: Beside) -> Self {
        one.0
    }
}

// A header reads its fields whatever their case, so two that differ only in it are one.
fn apart<'a>(mut keys: impl Iterator<Item = &'a String>) -> bool {
    let mut seen = BTreeSet::new();
    keys.all(|key| seen.insert(key.to_ascii_lowercase()))
}

/// Which field of a header names a computer, and how: `on-{computer}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Marking", into = "Marking")]
pub struct ComputerMark {
    field: String,
    says: Pattern,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Marking {
    field: String,
    #[serde(rename = "as")]
    says: Pattern,
}

impl ComputerMark {
    pub fn new(field: String, says: Pattern) -> Result<Self, Unfit> {
        // A name no header can have would find no mark in any, and every document would go as one that names no computer.
        let there = !field.is_empty() && field.trim() == field && !field.contains([':', '#', '\n']);
        match there && says.names().eq([COMPUTER]) {
            true => Ok(Self { field, says }),
            false => Err(Unfit::Mark),
        }
    }

    pub(super) fn is_in(&self, fields: &[Field]) -> bool {
        let mut keys = fields.iter().map(|one| &one.key);
        keys.any(|key| key.eq_ignore_ascii_case(&self.field))
    }

    pub(super) fn field(&self) -> &str {
        &self.field
    }

    fn computers<'a>(&'a self, values: &[&'a str]) -> BTreeSet<&'a str> {
        let taken = values.iter().filter_map(|value| self.says.caught(value));
        taken.flatten().map(|(_, computer)| computer).collect()
    }

    /// Whether a header names several computers, and the one of the folder is one of them or none.
    pub(super) fn torn(&self, fields: &[Field], folder: Option<&DeviceId>) -> bool {
        let there = fields
            .iter()
            .filter(|one| one.key.eq_ignore_ascii_case(&self.field));
        let values: Vec<&str> = there
            .flat_map(|one| one.values.iter().map(String::as_str))
            .collect();
        let said = self.computers(&values);
        said.len() > 1 && folder.is_none_or(|one| said.contains(one.0.as_str()))
    }

    /// Whether a header and the folder of its document say the same computer. One without the field goes as its folder.
    pub(super) fn agrees(&self, fields: &[Field], folder: Option<&DeviceId>) -> bool {
        if !self.is_in(fields) {
            return true;
        }
        let there = fields
            .iter()
            .filter(|one| one.key.eq_ignore_ascii_case(&self.field));
        let values: Vec<&str> = there
            .flat_map(|one| one.values.iter().map(String::as_str))
            .collect();
        self.computers(&values) == folder.iter().map(|one| one.0.as_str()).collect()
    }
}

impl TryFrom<Marking> for ComputerMark {
    type Error = Unfit;

    fn try_from(Marking { field, says }: Marking) -> Result<Self, Unfit> {
        Self::new(field, says)
    }
}

impl From<ComputerMark> for Marking {
    fn from(ComputerMark { field, says }: ComputerMark) -> Self {
        Self { field, says }
    }
}

impl TryFrom<BTreeMap<String, Ways>> for Wanted {
    type Error = Unfit;

    fn try_from(said: BTreeMap<String, Ways>) -> Result<Self, Unfit> {
        if said.len() > MOST_FIELDS {
            return Err(Unfit::TooManyFields);
        }
        if !said.values().all(Ways::fits) {
            return Err(Unfit::Ways);
        }
        let mut seen = BTreeSet::new();
        let once = said
            .values()
            .flat_map(Ways::names)
            .all(|one| seen.insert(one))
            && apart(said.keys());
        match once {
            true => Ok(Self(said)),
            false => Err(Unfit::Repeated),
        }
    }
}

impl From<Wanted> for BTreeMap<String, Ways> {
    fn from(one: Wanted) -> Self {
        one.0
    }
}

#[cfg(test)]
#[path = "pattern_test.rs"]
mod tests;
