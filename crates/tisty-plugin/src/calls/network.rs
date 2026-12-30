use serde::{Deserialize, Serialize};

use super::things::Outcome;
use super::{Call, Few, Line, Maybe, Text};
use crate::family::{Family, asks, delicate, permission};
use crate::permission::Class;

pub const LONGEST_ADDRESS: usize = 2_000;
pub const LONGEST_WHY: usize = 200;
pub const LONGEST_CLIENT: usize = 300;
pub const LONGEST_SCOPE: usize = 300;
pub const MOST_SCOPES: usize = 20;

pub const SITE: &str = "network.site";
pub const LOCAL: &str = "network.local";
const SIGN_IN: &str = "network.signIn";

pub const FAMILY: Family = Family {
    permissions: &[
        permission(SITE, Class::Risky).ready(),
        delicate(LOCAL, Class::Risky).ready(),
        permission(SIGN_IN, Class::Risky),
    ],
    doors: &[
        asks("network.askSite", &[SITE, LOCAL]).ready(),
        asks("network.signIn", &[SIGN_IN]),
    ],
};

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
    /// Where the person signs in, an https address of the service.
    pub sign_in_at: Text<LONGEST_ADDRESS>,
    /// Where Tisty then asks for the key, an https address of the service.
    pub key_from: Text<LONGEST_ADDRESS>,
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
