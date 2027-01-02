//! A script the person approved, named inside a piece. Only its name travels: each computer puts its own line there.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::Why;
use crate::docs::BODY_AT_MOST;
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

/// One half of a line, for a program that is started with no shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Half {
    Program,
    Args,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Called {
    /// What the line takes the place of, wherever the piece has it as a value that says nothing else.
    pub instead: String,
    /// One of whoever set the union. Nobody names another's.
    pub script: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    #[serde(default, skip_serializing_if = "Shell::usual")]
    pub windows: Shell,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gives: Option<Half>,
    /// Whether the value may say more around it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub within: bool,
}

impl Called {
    fn fits(&self) -> bool {
        let whole = self.windows.usual() && !self.within;
        (1..=LONGEST_MARK).contains(&self.instead.len())
            && !self.instead.chars().any(char::is_control)
            && scripts::may_be_named(&self.script, self.line.as_deref())
            && (self.gives.is_none() || whole)
    }
}

/// What a call puts in a piece.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Given {
    Text(String),
    List(Vec<String>),
}

/// A call of a piece, with what it puts there on this computer.
pub type Line = (Called, Given);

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
    line: &dyn Fn(&Called) -> Result<Given, Why>,
) -> Result<(String, Vec<Line>), Why> {
    let (mut said, mut lines) = (words.to_owned(), Vec::<Line>::new());
    for (span, text) in texts(words).into_iter().rev() {
        let alone = all.iter().find(|one| one.instead == text);
        let its = match alone {
            Some(one) => {
                // With nothing around it, it is the whole line.
                let one = Called {
                    within: false,
                    ..one.clone()
                };
                Some(given(&one, &mut lines, line)?)
            }
            None => around(&text, all, &mut lines, line)?,
        };
        let Some(its) = its else { continue };
        said.replace_range(span, &serde_json::to_string(&its).map_err(|_| Why::Unfit)?);
        if said.len() as u64 > BODY_AT_MOST {
            return Err(Why::TooBig);
        }
    }
    Ok((said, lines))
}

fn given(
    one: &Called,
    lines: &mut Vec<Line>,
    line: &dyn Fn(&Called) -> Result<Given, Why>,
) -> Result<Given, Why> {
    if let Some((_, its)) = lines.iter().find(|(known, _)| known == one) {
        return Ok(its.clone());
    }
    let its = line(one)?;
    lines.push((one.clone(), its.clone()));
    Ok(its)
}

/// A text with the line of each script it names among other words. What a line says is never looked into.
fn around(
    text: &str,
    all: &[Called],
    lines: &mut Vec<Line>,
    line: &dyn Fn(&Called) -> Result<Given, Why>,
) -> Result<Option<Given>, Why> {
    let (mut said, mut rest, mut any) = (String::new(), text, false);
    while let Some(next) = rest.chars().next() {
        let here = |one: &&Called| one.within && rest.starts_with(&one.instead);
        let longest = all.iter().filter(here).max_by_key(|one| one.instead.len());
        let long = match longest {
            Some(one) => {
                let Given::Text(its) = given(one, lines, line)? else {
                    return Err(Why::Unfit);
                };
                said.push_str(&its);
                any = true;
                one.instead.len()
            }
            None => {
                said.push(next);
                next.len_utf8()
            }
        };
        rest = &rest[long..];
        if any && said.len() as u64 > BODY_AT_MOST {
            return Err(Why::TooBig);
        }
    }
    Ok(any.then_some(Given::Text(said)))
}
