use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{NotRun, Ready};
use crate::processes::{Ends, Held, Ran, SAID_AT_MOST, Sink};

const MARKS: &str = "script-said";
const MARK_LASTS: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const OUTPUT_AT_MOST: usize = 1024 * 1024;
const SAID_CHARS: usize = 2_000;
const HOLE: &str = "{{errors}}";
const HOLE_IN_JSON: &str = "{{errors:json}}";

/// What a line answers when these conditions hold. The first one that holds is the one that answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<When>,
    /// None, and the script does not run.
    pub rows: Option<Vec<Row>>,
}

/// Something of the caller's that is there, or is not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct When {
    pub of: Of,
    pub there: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Of {
    /// A field at the top of the JSON it sends in.
    Field(String),
    /// A variable of its own environment.
    Var(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub on: On,
    pub output: Answer,
    pub errors: Answer,
    /// None keeps the script's own, and is 0 when it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<Repeat>,
    /// Whether, as its author says, it stops what the caller was about to do.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stops: bool,
}

/// How the script ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum On {
    Code(i32),
    /// Any code that no other row names, and none at all.
    AnyOther,
    Late,
    NotRun,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Answer {
    /// What the script wrote there.
    AsIs,
    Nothing,
    Text {
        /// Where it says `{{errors}}` go the script's own errors, and `{{errors:json}}` fits them in a JSON string.
        text: String,
        /// What goes there when the script wrote no errors.
        silent: String,
        /// Whether those errors go without the spaces and line ends around them.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        trim: bool,
    },
}

/// Keeps an answer from coming again and again. Kept back, the caller is told nothing and all is well.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repeat {
    pub times: Times,
    /// The fields of what the caller sends in that tell one of its rounds from another.
    pub by: Vec<String>,
    /// The field where the caller itself says whether it had this answer just before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Times {
    Once,
    NotTwice,
}

/// What the caller sent in, as far as a table looks at it.
pub struct Asked<'a> {
    /// The key of the line it called.
    pub line: &'a str,
    pub fields: Value,
    pub var: &'a dyn Fn(&str) -> bool,
    /// Where what was said before is remembered.
    pub cache: &'a Path,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub output: Vec<u8>,
    pub errors: Vec<u8>,
    pub code: Option<i32>,
    /// Whether the row it is of stops the caller, as its author says. One held back stops nothing.
    pub stops: bool,
}

/// How a script ended, and what its caller is given for it.
pub struct Settled {
    pub ran: Result<Ran, NotRun>,
    /// With no row for that end, just what the script wrote, and the end is still to be told.
    pub reply: Reply,
    pub answered: bool,
}

/// Whether choosing among these, or answering by them, takes reading what the caller sends in.
pub fn reads(tables: &[Table]) -> bool {
    tables.iter().any(|one| {
        let by_field = |when: &When| matches!(when.of, Of::Field(_));
        let repeats = |row: &Row| row.repeat.is_some();
        one.when.iter().any(by_field) || one.rows.iter().flatten().any(repeats)
    })
}

/// Nothing goes out as it comes: until the script ends nobody knows which row answers.
pub fn settled(
    ready: Result<Ready, NotRun>,
    rows: &[Row],
    asked: &Asked<'_>,
    input: Box<dyn Read + Send>,
    asked_at: Instant,
    held: Held<'_>,
) -> Settled {
    let (output, errors) = (Sink::of(OUTPUT_AT_MOST), Sink::of(SAID_AT_MOST));
    let ends = Ends {
        input,
        output: Box::new(output.clone()),
        errors: Box::new(errors.clone()),
    };
    let stopped = held.stopped;
    let ran = ready.and_then(|ready| ready.through(asked_at, held, ends));
    let on = match &ran {
        // Nothing is said, so no round is taken for one that was.
        _ if stopped() => None,
        Ok(ran) if ran.timed_out => Some(On::Late),
        Ok(ran) => Some(ran.code.map_or(On::AnyOther, On::Code)),
        // The person's own choice, and nothing the caller is to hear of.
        Err(NotRun::Paused) => None,
        Err(_) => Some(On::NotRun),
    };
    let (output, errors) = (output.told().bytes, errors.told().bytes);
    match on.and_then(|on| asked.reply(rows, on, &output, &errors)) {
        Some(reply) => Settled {
            ran,
            reply,
            answered: true,
        },
        None => Settled {
            ran,
            reply: Reply {
                output,
                errors,
                code: None,
                stops: false,
            },
            answered: false,
        },
    }
}

impl Asked<'_> {
    fn holds(&self, when: &When) -> bool {
        let there = match &when.of {
            Of::Field(name) => self.fields.get(name).is_some_and(|one| !one.is_null()),
            Of::Var(name) => (self.var)(name),
        };
        there == when.there
    }

    pub fn table<'t>(&self, tables: &'t [Table]) -> Option<&'t Table> {
        let holds = |one: &&Table| one.when.iter().all(|when| self.holds(when));
        tables.iter().find(holds)
    }

    // None when nothing of what it goes by came in: then no round can be told from another.
    fn mark(&self, on: On, by: &[String]) -> Option<PathBuf> {
        let said: Vec<Option<&Value>> = by.iter().map(|name| self.fields.get(name)).collect();
        said.iter().flatten().next()?;
        let whole = serde_json::to_vec(&(self.line, on, said)).ok()?;
        Some(self.cache.join(MARKS).join(crate::attach::printed(&whole)))
    }

    fn says(&self, row: &Row) -> bool {
        let Some(repeat) = &row.repeat else {
            return true;
        };
        let told = repeat.told.as_ref();
        if let Some(told) = told.and_then(|name| self.fields.get(name)?.as_bool()) {
            return !told;
        }
        let mark = self.mark(row.on, &repeat.by);
        match repeat.times {
            Times::Once => mark.is_none_or(|at| claimed(&at).unwrap_or(true)),
            // With no way to know, saying it could go on without end.
            Times::NotTwice => mark.is_some_and(|at| claimed(&at).unwrap_or(false)),
        }
    }

    /// None when no row speaks of that end.
    pub fn reply(&self, rows: &[Row], on: On, output: &[u8], errors: &[u8]) -> Option<Reply> {
        let row = rows.iter().find(|one| one.on == on).or_else(|| {
            let ended = matches!(on, On::Code(_) | On::AnyOther);
            rows.iter().find(|one| ended && one.on == On::AnyOther)
        });
        let says = row.is_some_and(|row| self.says(row));
        self.let_go(rows, row.filter(|_| says));
        let row = row?;
        if !says {
            return Some(Reply {
                output: Vec::new(),
                errors: Vec::new(),
                code: Some(0),
                stops: false,
            });
        }
        let own = match on {
            On::Code(code) => Some(code),
            // Something ended it before it gave one, and that is never all well.
            On::AnyOther => Some(1),
            On::Late | On::NotRun => None,
        };
        Some(Reply {
            output: row.output.filled(output, errors),
            errors: row.errors.filled(errors, errors),
            code: row.code.map(i32::from).or(own).or(Some(0)),
            stops: row.stops,
        })
    }

    // Any other end in between, and what was said is no longer the last thing said.
    fn let_go(&self, rows: &[Row], said: Option<&Row>) {
        for row in rows {
            let Some(repeat) = &row.repeat else { continue };
            if repeat.times == Times::NotTwice
                && said != Some(row)
                && let Some(at) = self.mark(row.on, &repeat.by)
            {
                let _ = std::fs::remove_file(at);
            }
        }
    }
}

// Whether it was not there yet, taken in one step: two calls at once must not both be the first.
fn claimed(at: &Path) -> std::io::Result<bool> {
    if let Some(folder) = at.parent() {
        std::fs::create_dir_all(folder)?;
    }
    match std::fs::File::create_new(at) {
        Ok(_) => Ok(true),
        Err(why) if why.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(why) => Err(why),
    }
}

pub fn swept(cache: &Path, now: SystemTime) {
    for at in super::listed(&cache.join(MARKS)) {
        let old = std::fs::metadata(&at)
            .and_then(|one| one.modified())
            .is_ok_and(|made| now.duration_since(made).is_ok_and(|age| age > MARK_LASTS));
        if old {
            let _ = std::fs::remove_file(at);
        }
    }
}

impl Answer {
    fn filled(&self, own: &[u8], errors: &[u8]) -> Vec<u8> {
        match self {
            Self::AsIs => own.to_vec(),
            Self::Nothing => Vec::new(),
            Self::Text { text, silent, trim } => {
                let said = String::from_utf8_lossy(errors);
                let said: String = match said.trim() {
                    "" => silent.clone(),
                    bare if *trim => bare.chars().take(SAID_CHARS).collect(),
                    _ => said.chars().take(SAID_CHARS).collect(),
                };
                let quoted = Value::from(said.as_str()).to_string();
                let inside = &quoted[1..quoted.len() - 1];
                // Cut at the holes and not replaced one after the other: what the script wrote may hold one itself.
                text.split(HOLE)
                    .map(|part| part.replace(HOLE_IN_JSON, inside))
                    .collect::<Vec<_>>()
                    .join(&said)
                    .into_bytes()
            }
        }
    }
}

#[cfg(test)]
#[path = "answers_test.rs"]
mod tests;
