//! What the parts of one file were turned into, put together.

use std::collections::BTreeMap;

use serde_json::Value;

use super::Why;

pub const MOST_ONES: usize = 5_000;
const LONGEST_KEY: usize = 200;

/// One document a part turns into.
#[derive(Debug, Clone, PartialEq)]
pub struct One {
    /// What tells it apart from the others of its file, or `None` when the file is only one.
    pub key: Option<String>,
    pub text: String,
    pub fields: BTreeMap<String, Value>,
}

/// Those with one key are one, in the order they came. `most` is how much one may say.
pub fn joined(parts: Vec<Vec<One>>, most: usize) -> Result<Vec<One>, Why> {
    let mut all: Vec<One> = Vec::new();
    let mut places: BTreeMap<Option<String>, usize> = BTreeMap::new();
    for one in parts.into_iter().flatten() {
        if !one.key.as_deref().is_none_or(is_a_key) || one.text.contains('\0') {
            return Err(Why::Bad);
        }
        match places.get(&one.key) {
            Some(nth) => {
                let there = &mut all[*nth];
                if !there.text.is_empty() && !there.text.ends_with('\n') && !one.text.is_empty() {
                    there.text.push('\n');
                }
                there.text.push_str(&one.text);
                there.fields.extend(one.fields);
            }
            None => {
                places.insert(one.key.clone(), all.len());
                all.push(one);
            }
        }
    }
    // A file that is only one is not several as well.
    let mixed = all.len() > 1 && places.contains_key(&None);
    let long = all.iter().any(|one| one.text.len() > most);
    match mixed || long || all.len() > MOST_ONES {
        true => Err(Why::Bad),
        false => Ok(all),
    }
}

fn is_a_key(key: &str) -> bool {
    !key.trim().is_empty()
        && key.chars().count() <= LONGEST_KEY
        && !key.chars().any(char::is_control)
}
