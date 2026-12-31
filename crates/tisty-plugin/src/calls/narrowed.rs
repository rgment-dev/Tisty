use serde::Deserialize;

use super::{Maybe, Text};
use crate::manifest::{DIARY, Reach};

const LONGEST: usize = 1_000;

/// One of the permissions a manifest may ask for more than once, told apart by the one field it narrows it with. Empty, the
/// one it does not narrow.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(extend("maxProperties" = 1))
)]
#[serde(deny_unknown_fields)]
pub struct Narrowed {
    /// The type of document, such as diary.
    #[serde(default)]
    pub kind: Maybe<Text<LONGEST>>,
    /// The folder of the person's.
    #[serde(default)]
    pub folder: Maybe<Text<LONGEST>>,
    /// The list of tasks.
    #[serde(default)]
    pub list: Maybe<Text<LONGEST>>,
    /// The folder of Tisty's own.
    #[serde(default)]
    pub root: Maybe<Text<LONGEST>>,
    /// One of the sites.
    #[serde(default)]
    pub host: Maybe<Text<LONGEST>>,
    /// What it hears of.
    #[serde(default)]
    pub event: Maybe<Text<LONGEST>>,
}

impl Narrowed {
    /// Whether it says one way to narrow at most, as the manifest does.
    pub fn is_one(&self) -> bool {
        let all = [
            &self.kind,
            &self.folder,
            &self.list,
            &self.root,
            &self.host,
            &self.event,
        ];
        all.iter().filter(|one| one.0.is_some()).count() <= 1
    }

    pub fn fits(&self, declared: &Reach) -> bool {
        let is = |said: &Maybe<Text<LONGEST>>, one: &str| {
            said.0.as_ref().is_some_and(|said| said.as_str() == one)
        };
        match declared {
            Reach::Everything => *self == Self::default(),
            Reach::Diary => is(&self.kind, DIARY),
            Reach::Type(kind) => is(&self.kind, kind),
            Reach::Folder(folder) => is(&self.folder, folder),
            Reach::List(list) => is(&self.list, list),
            Reach::Root(root) => is(&self.root, root.name()),
            Reach::Hosts(hosts) => hosts.iter().any(|one| is(&self.host, one)),
            Reach::Event(event) => is(&self.event, event),
        }
    }
}

#[cfg(test)]
#[path = "narrowed_test.rs"]
mod tests;
