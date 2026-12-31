use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::answers::{Answer, Of, Table};
use super::{LOADS_MORE, OWNER_VAR, WITHIN_VAR};
use crate::event::Thing;

pub const LINES_AT_MOST: usize = 32;
pub const TABLES_AT_MOST: usize = 8;
pub const ROWS_AT_MOST: usize = 16;
pub const CONDITIONS_AT_MOST: usize = 8;
pub const VARS_AT_MOST: usize = 16;
pub const TEXT_AT_MOST: usize = 4_000;
pub const NAME_AT_MOST: usize = 64;

/// How it is run and what it answers, which the person sees beside the script: any change asks them again.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Manner {
    /// It works in the folder of whoever calls it, whichever that is.
    pub where_called: bool,
    /// The variables that load code and that it goes on taking from whoever calls it.
    pub keeps: BTreeSet<String>,
    /// Each a line of its own to call it with. With none there is one, and it hands on all as it comes.
    pub lines: Vec<Line>,
    /// What it hangs from, and is taken back with once that is deleted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<Thing>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub name: String,
    /// What the script finds in its environment when this line calls it.
    #[serde(default)]
    pub vars: BTreeMap<String, String>,
    /// With none, all is handed on as it comes.
    #[serde(default)]
    pub answers: Vec<Table>,
    /// The field of what the caller sends in that says what the call is for, kept with each run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
}

impl Manner {
    pub(super) fn plain(&self) -> bool {
        *self == Self::default()
    }

    /// The first part of it that cannot be, by what it is called where it is asked for.
    pub fn amiss(&self) -> Option<&'static str> {
        let names: BTreeSet<&str> = self.lines.iter().map(|one| one.name.as_str()).collect();
        let kept = |one: &String| LOADS_MORE.contains(&one.as_str());
        if !self.keeps.iter().all(kept) {
            return Some("keeps");
        }
        if self.lines.len() > LINES_AT_MOST || names.len() != self.lines.len() {
            return Some("lines");
        }
        self.lines.iter().find_map(Line::amiss)
    }

    pub(super) fn fits(&self) -> bool {
        self.amiss().is_none()
    }
}

pub(super) fn fits_line(name: &str) -> bool {
    let plain = |one: u8| one.is_ascii_lowercase() || one.is_ascii_digit() || one == b'-';
    (1..=NAME_AT_MOST).contains(&name.len()) && !name.starts_with('-') && name.bytes().all(plain)
}

// Where the system or a shell looks for what it runs, and what a program reads its first words from.
const NEVER_SET: [&str; 28] = [
    "PATH",
    "PATHEXT",
    "WSLENV",
    "SYSTEMROOT",
    "WINDIR",
    "COMSPEC",
    "HOME",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "IFS",
    "SHELLOPTS",
    "BASHOPTS",
    "CLASSPATH",
    "_JAVA_OPTIONS",
    "JDK_JAVA_OPTIONS",
    "PROMPT_COMMAND",
    "LESSOPEN",
    "LESSCLOSE",
    "MAKEFILES",
    "MAKEFLAGS",
    "GNUMAKEFLAGS",
    "GCONV_PATH",
    "GOFLAGS",
    "PHPRC",
    "PHP_INI_SCAN_DIR",
    "BUNDLE_GEMFILE",
    "BUN_OPTIONS",
];
// Whole families, since each program adds to its own.
const NEVER_BEGINS: [&str; 22] = [
    "LD_",
    "DYLD_",
    "GIT_",
    "PS",
    "COR_",
    "CORECLR_",
    "DOTNET_",
    "XDG_",
    "PYTHON",
    "PERL",
    "RUBY",
    "JAVA_",
    "NPM_CONFIG_",
    "OPENSSL_",
    "LUA_",
    "RUSTC_",
    "CARGO_",
    "MAVEN_",
    "GRADLE_",
    "SSH_",
    "COMPLUS_",
    "R_PROFILE",
];

// What Tisty's own programs read, as they run or as they are built: a script may call one of them.
const TISTY_READS: [&str; 38] = [
    "TISTY_ALL_OFFICIALS",
    "TISTY_BUILD",
    "TISTY_CACHE",
    "TISTY_CLOUD_POLICY_KEY",
    "TISTY_COMPILER_LOG",
    "TISTY_CONFIG",
    "TISTY_DATA",
    "TISTY_FEED_KEY",
    "TISTY_FEED_PQ_KEY",
    "TISTY_FEED_PQ_KEY_SPARE",
    "TISTY_FLAGS",
    "TISTY_GIT_READ_MS",
    "TISTY_GIT_WAIT_MS",
    "TISTY_GOOGLE_ANDROID_CLIENT_ID",
    "TISTY_GOOGLE_CLIENT_ID",
    "TISTY_GOOGLE_CLIENT_SECRET",
    "TISTY_GUARD_AGENT",
    "TISTY_GUARD_LEASH",
    "TISTY_GUARD_OF",
    "TISTY_HANDED_FROM",
    "TISTY_ISOLATION_OUT",
    "TISTY_ISOLATION_PROBE",
    "TISTY_ISOLATION_TRIAL",
    "TISTY_LOG",
    "TISTY_MAPS",
    "TISTY_MICROSOFT_CLIENT_ID",
    "TISTY_PATH",
    "TISTY_PROFILE",
    "TISTY_REAL_GUARD",
    "TISTY_SEEN",
    "TISTY_UPLOAD_KEYSTORE",
    "TISTY_UPLOAD_KEY_ALIAS",
    "TISTY_UPLOAD_KEY_PASSWORD",
    "TISTY_UPLOAD_STORE_PASSWORD",
    "TISTY_VERSION_CODE",
    "TISTY_VERSION_NAME",
    OWNER_VAR,
    WITHIN_VAR,
];
const GIVEN_BEGINS: &str = "TISTY_";

/// Whether a script run once may be given a value under that name: one that only a script reads.
pub fn may_be_given(name: &str) -> bool {
    let plain = |one: u8| one.is_ascii_uppercase() || one.is_ascii_digit() || one == b'_';
    let rest = name.strip_prefix(GIVEN_BEGINS).unwrap_or_default();
    !rest.is_empty()
        && name.len() <= NAME_AT_MOST
        && rest.bytes().all(plain)
        && !TISTY_READS.contains(&name)
}

// One that says where code is loaded from would let an author run more than the person read.
fn fits_var(name: &str) -> bool {
    let plain = |one: u8| one.is_ascii_uppercase() || one.is_ascii_digit() || one == b'_';
    (1..=NAME_AT_MOST).contains(&name.len())
        && !name.starts_with(|one: char| one.is_ascii_digit())
        && name.bytes().all(plain)
        && ![OWNER_VAR, WITHIN_VAR].contains(&name)
        && !NEVER_SET.contains(&name)
        && !LOADS_MORE.contains(&name)
        && !NEVER_BEGINS.iter().any(|begins| name.starts_with(begins))
}

fn fits_text(text: &str) -> bool {
    text.chars().count() <= TEXT_AT_MOST && !text.contains('\0')
}

impl Line {
    fn amiss(&self) -> Option<&'static str> {
        let var = |(name, said): (&String, &String)| fits_var(name) && fits_text(said);
        if !fits_line(&self.name) {
            return Some("line");
        }
        if self.about.as_ref().is_some_and(|one| !fits_named(one)) {
            return Some("about");
        }
        if self.vars.len() > VARS_AT_MOST || !self.vars.iter().all(var) {
            return Some("vars");
        }
        let answers = self.answers.len() <= TABLES_AT_MOST && self.answers.iter().all(fits_table);
        (!answers).then_some("answers")
    }
}

fn fits_named(name: &str) -> bool {
    (1..=NAME_AT_MOST).contains(&name.chars().count())
}

fn fits_table(table: &Table) -> bool {
    let named = |name: &String| fits_named(name);
    let rows = table.rows.as_deref().unwrap_or_default();
    let ends: Vec<_> = rows.iter().map(|one| one.on).collect();
    let once = |at: usize| !ends[..at].contains(&ends[at]);
    table.when.len() <= CONDITIONS_AT_MOST
        && table.when.iter().all(|one| match &one.of {
            Of::Field(name) | Of::Var(name) => named(name),
        })
        && rows.len() <= ROWS_AT_MOST
        && (0..ends.len()).all(once)
        && rows.iter().all(|row| {
            let said = [&row.output, &row.errors].into_iter().all(|one| match one {
                Answer::Text { text, silent, .. } => fits_text(text) && fits_text(silent),
                Answer::AsIs | Answer::Nothing => true,
            });
            said && row.repeat.as_ref().is_none_or(|one| {
                (1..=CONDITIONS_AT_MOST).contains(&one.by.len())
                    && one.by.iter().chain(&one.told).all(named)
            })
        })
}

#[cfg(test)]
#[path = "manner_test.rs"]
mod tests;
