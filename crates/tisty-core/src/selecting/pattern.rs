use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tisty_markdown::front::{Field, VALUE_AT_MOST};

pub const LONGEST_PART: usize = 40;
pub const MOST_PARTS: usize = 8;
pub const MOST_FIELDS: usize = 10;
const REST: &str = "...";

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

/// The fields a header has to have and what each says. All of them hold at once.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    try_from = "BTreeMap<String, Pattern>",
    into = "BTreeMap<String, Pattern>"
)]
pub struct Wanted(BTreeMap<String, Pattern>);

impl Wanted {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Every part by its name, or nothing when a field is missing or says something else. Of a field with several
    /// values, the first that fits.
    pub fn caught(&self, fields: &[Field]) -> Option<BTreeMap<String, String>> {
        let mut all = BTreeMap::new();
        for (key, pattern) in &self.0 {
            let caught = fields
                .iter()
                .filter(|one| one.key.eq_ignore_ascii_case(key))
                .flat_map(|one| &one.values)
                .find_map(|value| pattern.caught(value))?;
            all.extend(
                caught
                    .into_iter()
                    .map(|(name, value)| (name.to_owned(), value.to_owned())),
            );
        }
        Some(all)
    }
}

impl TryFrom<BTreeMap<String, Pattern>> for Wanted {
    type Error = Unfit;

    fn try_from(said: BTreeMap<String, Pattern>) -> Result<Self, Unfit> {
        if said.len() > MOST_FIELDS {
            return Err(Unfit::TooManyFields);
        }
        let mut seen = BTreeSet::new();
        let mut keys = BTreeSet::new();
        let once = said
            .values()
            .flat_map(Pattern::names)
            .all(|one| seen.insert(one))
            && said.keys().all(|key| keys.insert(key.to_ascii_lowercase()));
        match once {
            true => Ok(Self(said)),
            false => Err(Unfit::Repeated),
        }
    }
}

impl From<Wanted> for BTreeMap<String, Pattern> {
    fn from(one: Wanted) -> Self {
        one.0
    }
}

#[cfg(test)]
#[path = "pattern_test.rs"]
mod tests;
