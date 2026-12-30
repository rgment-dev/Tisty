use serde::{Deserialize, Serialize};

use super::files::LONGEST_BYTES;
use super::things::{FileName, Outcome, Thing};
use super::{Call, Few, Line, Maybe, Text};
pub use crate::accounts::SIGN_IN;
use crate::family::{Family, asks, delicate, narrowed, permission};
use crate::permission::{Class, Narrowing};

pub const LONGEST_ADDRESS: usize = 2_000;
pub const LONGEST_WHY: usize = 200;
pub const LONGEST_CLIENT: usize = 300;
pub const LONGEST_SCOPE: usize = 300;
pub const MOST_SCOPES: usize = 20;
pub const LONGEST_WAIT_SECONDS: u32 = 600;
pub const LONGEST_NEXT: usize = 64;
pub const LONGEST_FETCHED: usize = 20 * 1024 * 1024;
/// All it brings in files and in the parts of a form.
pub const LONGEST_BROUGHT: usize = 20 * 1024 * 1024;
pub const MOST_PARTS: usize = 50;
pub const LONGEST_PART_NAME: usize = 200;

pub const SITE: &str = "network.site";
pub const LOCAL: &str = "network.local";

pub const FAMILY: Family = Family {
    permissions: &[
        permission(SITE, Class::Risky).ready(),
        delicate(LOCAL, Class::Risky).ready(),
        narrowed(SIGN_IN, Class::Risky, Narrowing::RequiredAccounts).ready(),
    ],
    doors: &[
        asks("network.askSite", &[SITE, LOCAL]).ready(),
        asks("network.signIn", &[SIGN_IN]).ready(),
    ],
};

/// The form network.fetch gives an answer in.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum AnswerForm {
    /// Its words as they are, however many: a long one comes in parts.
    Text,
    /// Its bytes, as of an image or any other file.
    Bytes,
    /// Its words as Markdown, also from a page of HTML: a long one comes in parts.
    Markdown,
    /// What a calendar holds.
    Events,
    /// Its values, from JSON, JSONL, TOML and XML: a tag of XML comes with its attributes and what is inside.
    Data,
}

/// One part of a form, with one of text, bytes and file.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SentPart {
    /// What the server calls the part.
    pub name: Line<LONGEST_PART_NAME>,
    /// What it says, up to 500 KB of text.
    #[serde(default)]
    pub text: Maybe<String>,
    /// What it holds, in base64.
    #[serde(default)]
    pub bytes: Maybe<Text<LONGEST_BYTES>>,
    /// The file it holds, as files.list names it.
    #[serde(default)]
    pub file: Maybe<Thing>,
    /// What the file is called, with its ending, which also tells its type. Left out, one of file keeps its own name, and text or bytes go as no file.
    #[serde(default)]
    pub file_name: Maybe<FileName>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NetworkAskSite {
    /// The address to propose. Left out, the person writes it.
    #[serde(default)]
    pub address: Maybe<Text<LONGEST_ADDRESS>>,
    /// What the plugin wants it for, on one line. The person reads it.
    pub why: Line<LONGEST_WHY>,
}

/// The site the person gave.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct SiteGiven {
    /// How it ended.
    pub answer: Outcome,
    /// The address, for network.fetch, or null when they said no. Every page of its site is given with it, on that very port.
    pub address: Option<String>,
    /// Whether it is this computer or the person's own network.
    pub local: bool,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetworkSignIn {
    /// Which of the accounts in the manifest: its own signInAt.
    pub sign_in_at: Text<LONGEST_ADDRESS>,
    /// The name the service gave the author for the plugin. Never a secret.
    pub client: Text<LONGEST_CLIENT>,
    /// What to ask the service for, in its own words.
    #[serde(default)]
    pub scopes: Maybe<Few<Text<LONGEST_SCOPE>, MOST_SCOPES>>,
}

/// The account the person signed in to.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct SignedIn {
    /// How it ended.
    pub answer: Outcome,
    /// Its name for network.fetch, which puts the key by itself, or null when they said no.
    pub account: Option<String>,
}

impl Call for NetworkAskSite {
    const NAME: &'static str = "network.askSite";
    type Value = SiteGiven;
}

impl Call for NetworkSignIn {
    const NAME: &'static str = "network.signIn";
    type Value = SignedIn;
}

#[cfg(feature = "contract")]
pub(super) mod told;
