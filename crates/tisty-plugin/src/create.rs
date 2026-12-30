use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tisty_markdown::{front, idea_words, vocab};

use crate::Refusal;
use crate::contributes::{Block, bad, key_well_formed, keyed, title};
use crate::guide::TONGUES;
use crate::manifest::{Manifest, hidden_or_reordering};
use crate::package::Package;

pub const FOLDER: &str = "starts";
pub const MOST: usize = 3;
pub const MOST_STARTS: usize = 12;
pub const LONGEST_START: usize = 16 * 1024;

const KIND: &str = "create";
const LONGEST_PATH: usize = 120;
pub(crate) const LONGEST_FOLDER: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Create {
    pub id: String,
    pub title: String,
    /// The block it writes. Without one, each of its starts is the text of a whole document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<Home>,
    pub starts: Vec<Start>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Home {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hue: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    pub id: String,
    pub title: String,
    pub source: String,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct SaidCreate {
    id: String,
    title: String,
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    language: String,
    // A `serde(default)` would tell a default that 1.0 never had.
    #[cfg(tisty_flag = "plugin_api_next")]
    language: Option<String>,
    #[serde(default)]
    folder: Option<SaidHome>,
    starts: Vec<SaidStart>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct SaidHome {
    title: String,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    hue: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct SaidStart {
    id: String,
    title: String,
    source: String,
}

impl SaidCreate {
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    fn language(&self) -> Option<&str> {
        Some(&self.language)
    }

    #[cfg(tisty_flag = "plugin_api_next")]
    fn language(&self) -> Option<&str> {
        self.language.as_deref()
    }

    /// Whether it starts a document and no block of the plugin.
    pub(crate) fn whole(&self) -> bool {
        self.language().is_none()
    }
}

pub(crate) fn read(said: Vec<SaidCreate>, blocks: &[Block]) -> Result<Vec<Create>, Refusal> {
    keyed(said, KIND, MOST, |one| {
        let language = one.language().map(str::to_owned);
        let declared = |wanted: &String| blocks.iter().any(|block| block.language == *wanted);
        if !language.as_ref().is_none_or(declared) {
            return Err(bad(
                KIND,
                &one.id,
                "it writes a block the plugin does not declare",
            ));
        }
        if one.starts.is_empty() {
            return Err(bad(KIND, &one.id, "it has nothing to start from"));
        }
        let folder = one
            .folder
            .map(|home| homed(home, KIND, &one.id))
            .transpose()?;
        let starts = keyed(one.starts, "starts", MOST_STARTS, |start| {
            if !placed(&start.source) {
                return Err(bad(
                    "starts",
                    &start.id,
                    "its source is not a file of the package, right under starts/",
                ));
            }
            Ok((
                start.id.clone(),
                Start {
                    title: title(start.title, "starts", &start.id)?,
                    source: start.source,
                    id: start.id,
                },
            ))
        })?;
        Ok((
            one.id.clone(),
            Create {
                title: title(one.title, KIND, &one.id)?,
                language,
                folder,
                starts,
                id: one.id,
            },
        ))
    })
}

pub(crate) fn homed(said: SaidHome, kind: &'static str, key: &str) -> Result<Home, Refusal> {
    if !said.icon.as_deref().is_none_or(vocab::icon) || !said.hue.as_deref().is_none_or(vocab::hue)
    {
        return Err(bad(
            kind,
            key,
            "its folder's icon or hue is not one of Tisty's",
        ));
    }
    if !names_a_folder(&said.title) {
        return Err(bad(
            kind,
            key,
            "its folder's title is over 40 characters or has a slash",
        ));
    }
    Ok(Home {
        title: title(said.title, kind, key)?,
        icon: said.icon,
        hue: said.hue,
    })
}

pub(crate) fn names_a_folder(said: &str) -> bool {
    said.chars().count() <= LONGEST_FOLDER && !said.contains('/')
}

fn placed(path: &str) -> bool {
    let Some((name, ending)) = path
        .strip_prefix(FOLDER)
        .and_then(|rest| rest.strip_prefix('/'))
        .and_then(|name| name.split_once('.'))
    else {
        return false;
    };
    path.len() <= LONGEST_PATH && key_well_formed(name) && key_well_formed(ending)
}

pub fn in_tongue(path: &str, tongue: &str) -> Option<String> {
    let (name, ending) = path.split_once('.')?;
    TONGUES
        .contains(&tongue)
        .then(|| format!("{name}.{tongue}.{ending}"))
}

pub fn is_start(path: &str) -> bool {
    path.strip_prefix(FOLDER)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// Why a text may not be a whole document, or nothing when it may. The document is the person's: it is of no type but
/// one of the plugin's, and the title is the one they write.
fn unfit(said: &str, plugin: &str) -> Option<&'static str> {
    let (header, rest) = parted(said);
    let own = |kind: &String| {
        let (owner, name) = kind.split_once('/').unwrap_or_default();
        owner == plugin && !name.is_empty()
    };
    let says = |wanted: &str| {
        let keys = header.lines().filter_map(|line| line.split_once(':'));
        let mut keys = keys.map(|(key, _)| key.trim().trim_matches(['"', '\'']).trim());
        keys.any(|key| key.eq_ignore_ascii_case(wanted))
    };
    let fields = front::fields(said);
    let mut kinds = (fields.iter())
        .filter(|one| one.key.eq_ignore_ascii_case(front::KIND))
        .flat_map(|one| &one.values);
    let foreign = says(front::AGENT)
        || front::diary(said)
        || front::brainstorm(said)
        || !kinds.all(own)
        || said.lines().any(|line| idea_words(line).is_some());
    let first = rest.lines().find(|line| !line.trim().is_empty());
    if front::past(said) {
        Some("a header longer than Tisty reads")
    } else if foreign {
        Some("a type that is not the plugin's own")
    } else if says("title") || first.is_some_and(|line| line.starts_with("# ")) {
        Some("a title, which is for the person to write")
    } else {
        None
    }
}

fn text(file: &str, bytes: &[u8]) -> Result<String, Refusal> {
    let bad = |why: &'static str| Refusal::BadStart {
        file: file.to_owned(),
        why,
    };
    if bytes.len() > LONGEST_START {
        return Err(bad("too long"));
    }
    let said = std::str::from_utf8(bytes).map_err(|_| bad("not UTF-8"))?;
    if said
        .chars()
        .any(|c| (c.is_control() && !matches!(c, '\n' | '\r' | '\t')) || hidden_or_reordering(c))
    {
        return Err(bad("control or hidden characters"));
    }
    if said.trim().is_empty() {
        return Err(bad("empty"));
    }
    let said = said.replace("\r\n", "\n").replace('\r', "\n");
    Ok(format!("{}\n", said.trim_end_matches('\n')))
}

pub(crate) fn judged(manifest: &Manifest, package: &Package) -> Result<(), Refusal> {
    let creates = manifest.contributes.create.iter();
    let starts = creates.flat_map(|one| one.starts.iter().map(move |start| (one, start)));
    for (create, start) in starts {
        if !package.files().contains_key(&start.source) {
            return Err(Refusal::EntryMissing(start.source.clone()));
        }
        let said = TONGUES
            .iter()
            .filter_map(|tongue| in_tongue(&start.source, tongue));
        for file in std::iter::once(start.source.clone())
            .chain(said.filter(|file| package.files().contains_key(file)))
        {
            let bytes = package.starts().get(&file).ok_or(Refusal::BadStart {
                file: file.clone(),
                why: "not read with the package",
            })?;
            let said = text(&file, bytes)?;
            let whole = create.language.is_none();
            if let Some(why) = whole.then(|| unfit(&said, &manifest.id)).flatten() {
                return Err(Refusal::BadStart { file, why });
            }
        }
    }
    Ok(())
}

pub fn source_of(
    manifest: &Manifest,
    starts: &BTreeMap<String, Vec<u8>>,
    create: &str,
    start: &str,
    tongue: &str,
) -> Option<String> {
    let start = manifest
        .contributes
        .create
        .iter()
        .find(|one| one.id == create)?
        .starts
        .iter()
        .find(|one| one.id == start)?;
    let (file, bytes) = in_tongue(&start.source, tongue)
        .and_then(|file| starts.get_key_value(&file))
        .or_else(|| starts.get_key_value(&start.source))?;
    text(file, bytes).ok()
}

/// The header of a document apart from the rest of it, since its title goes between the two.
pub fn parted(source: &str) -> (&str, &str) {
    let (header, rest) = source.split_at(front::span(source).map_or(0, |at| at.end));
    (header, rest.trim_matches('\n'))
}

pub fn fenced(language: &str, source: &str) -> String {
    let longest = source
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}{language}\n{source}{fence}")
}

#[cfg(test)]
#[path = "create_test.rs"]
mod tests;
