//! A script the person approved, named inside a piece. Only its name travels: each computer puts its own line there.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::Why;
use crate::pieces::{Kind, Piece, texts};
use crate::scripts;

pub const MOST_CALLS: usize = 8;
const LONGEST_MARK: usize = 64;

/// How the line is written for a program of Windows. Anywhere else it is for `sh`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shell {
    Cmd,
    Powershell,
    #[default]
    Sh,
}

impl Shell {
    fn usual(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Called {
    /// The value whose place the line takes, wherever the piece has it and it says nothing else.
    pub instead: String,
    /// One of whoever set the union. Nobody names another's.
    pub script: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    #[serde(default, skip_serializing_if = "Shell::usual")]
    pub windows: Shell,
}

impl Called {
    fn fits(&self) -> bool {
        (1..=LONGEST_MARK).contains(&self.instead.len())
            && !self.instead.chars().any(char::is_control)
            && scripts::may_be_named(&self.script, self.line.as_deref())
    }
}

/// A call of a piece, with the line it has on this computer.
pub type Line = (Called, String);

pub(super) fn fit(all: &[Called], part: Option<&Piece>) -> bool {
    let of_json = |one: &Piece| matches!(one.kind, Kind::Key | Kind::Item);
    let marks: BTreeSet<&str> = all.iter().map(|one| one.instead.as_str()).collect();
    all.is_empty()
        || part.is_some_and(of_json)
            && all.len() <= MOST_CALLS
            && marks.len() == all.len()
            && all.iter().all(Called::fits)
}

/// The piece with the line of each script it names. One that names none is left as it is, whoever approved what.
pub(super) fn filled(
    words: &str,
    all: &[Called],
    line: &dyn Fn(&Called) -> Result<String, Why>,
) -> Result<(String, Vec<Line>), Why> {
    let (mut said, mut lines) = (words.to_owned(), Vec::<Line>::new());
    for (span, text) in texts(words).into_iter().rev() {
        let Some(one) = all.iter().find(|one| one.instead == text) else {
            continue;
        };
        let known = lines.iter().find(|(known, _)| known == one);
        let its = match known {
            Some((_, its)) => its.clone(),
            None => {
                let its = line(one)?;
                lines.push((one.clone(), its.clone()));
                its
            }
        };
        said.replace_range(span, &serde_json::Value::from(its).to_string());
    }
    Ok((said, lines))
}
