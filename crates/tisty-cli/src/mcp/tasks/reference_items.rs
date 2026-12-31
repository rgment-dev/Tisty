//! What a call says of its references, read and checked before any of it is written.

use serde_json::Value;
use tisty_core::api::sharing::secrets_out::REMOVED;
use tisty_core::api::tasks::references::RefKind;

use crate::mcp::kept::asked;
use crate::mcp::kept::asked::strings;
use crate::mcp::kept::refused::Refused;

pub(in crate::mcp) const ADD: &str = "add_references";
pub(in crate::mcp) const CHANGE: &str = "change_references";
pub(in crate::mcp) const REMOVE: &str = "remove_references";
pub(in crate::mcp) const KEYS: [&str; 3] = [ADD, CHANGE, REMOVE];
pub(in crate::mcp) const ON_A_NEW_TASK: &str = "references";

pub(in crate::mcp) const AT_MOST: usize = 32;
const EACH_AT_MOST: usize = 2_000;
const ADDS: [&str; 6] = ["target", "kind", "title", "step", "repo", "agent"];
const CHANGES: [&str; 6] = ["ref", "kind", "title", "target", "step", "to"];

/// Which entry of which list, so a refusal names the one to mend among many.
#[derive(Debug, Clone, Copy)]
pub(in crate::mcp) struct Place {
    key: &'static str,
    at: usize,
}

impl Place {
    pub(in crate::mcp) fn changes(self) -> bool {
        self.key == CHANGE
    }
    pub(in crate::mcp) fn refused(self, why: impl std::fmt::Display) -> Refused {
        Refused::Tool(format!(
            "`{}`, entry {}: {why} Nothing was written.",
            self.key,
            self.at + 1
        ))
    }
}

#[derive(Debug, Clone)]
pub(in crate::mcp) struct Added {
    pub(in crate::mcp) place: Place,
    pub(in crate::mcp) target: String,
    pub(in crate::mcp) kind: Option<RefKind>,
    pub(in crate::mcp) title: Option<String>,
    pub(in crate::mcp) step: Option<String>,
    pub(in crate::mcp) repo: Option<String>,
    pub(in crate::mcp) agent: Option<String>,
}

#[derive(Debug, Clone)]
pub(in crate::mcp) struct Changed {
    pub(in crate::mcp) place: Place,
    pub(in crate::mcp) reference: String,
    pub(in crate::mcp) kind: Option<RefKind>,
    pub(in crate::mcp) title: Option<String>,
    pub(in crate::mcp) target: Option<String>,
    /// Null is the task itself.
    pub(in crate::mcp) step: Option<Option<String>>,
    pub(in crate::mcp) to: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(in crate::mcp) struct Items {
    pub(in crate::mcp) add: Vec<Added>,
    pub(in crate::mcp) change: Vec<Changed>,
    pub(in crate::mcp) remove: Vec<(Place, String)>,
}

impl Items {
    pub(in crate::mcp) fn on_a_task(args: &Value) -> Result<Self, Refused> {
        let add = added(args, ADD)?;
        let mut change = Vec::new();
        for (place, one) in entries(args, CHANGE, &CHANGES)? {
            let Some(reference) = word(place, one, "ref")? else {
                return Err(place.refused(
                    "it needs `ref`, the `ref-…` that `workspace_read` lists under References.",
                ));
            };
            let step = match one.get("step") {
                Some(Value::Null) => Some(None),
                Some(_) => word(place, one, "step")?.map(Some),
                None => None,
            };
            let named = kind(place, one)?;
            let changed = Changed {
                place,
                reference,
                kind: named,
                title: titled(place, one)?,
                target: match word(place, one, "target")? {
                    Some(said) => Some(fit_to_point_at(place, said, named)?),
                    None => None,
                },
                step,
                to: word(place, one, "to")?,
            };
            if changed.says_nothing() {
                return Err(place.refused(
                    "it says nothing to change: send `kind`, `title`, `target`, `step` or `to`.",
                ));
            }
            change.push(changed);
        }
        let remove = strings(args, REMOVE)?;
        fits(REMOVE, remove.len())?;
        Ok(Self {
            add,
            change,
            remove: remove
                .into_iter()
                .enumerate()
                .map(|(at, said)| (Place { key: REMOVE, at }, said))
                .collect(),
        })
    }

    pub(in crate::mcp) fn on_a_new_one(args: &Value) -> Result<Self, Refused> {
        Ok(Self {
            add: added(args, ON_A_NEW_TASK)?,
            ..Self::default()
        })
    }

    pub(in crate::mcp) fn is_empty(&self) -> bool {
        self.add.is_empty() && self.change.is_empty() && self.remove.is_empty()
    }
}

impl Changed {
    fn says_nothing(&self) -> bool {
        self.kind.is_none()
            && self.title.is_none()
            && self.target.is_none()
            && self.step.is_none()
            && self.to.is_none()
    }
}

fn added(args: &Value, key: &'static str) -> Result<Vec<Added>, Refused> {
    let mut all = Vec::new();
    for (place, one) in entries(args, key, &ADDS)? {
        let Some(target) = word(place, one, "target")? else {
            return Err(place.refused("it needs `target`: its URL, or what `target` takes."));
        };
        let named = kind(place, one)?;
        all.push(Added {
            place,
            target: fit_to_point_at(place, target, named)?,
            kind: named,
            title: titled(place, one)?,
            step: word(place, one, "step")?,
            repo: word(place, one, "repo")?,
            agent: word(place, one, "agent")?,
        });
    }
    Ok(all)
}

type Fields = serde_json::Map<String, Value>;

fn entries<'a>(
    args: &'a Value,
    key: &'static str,
    takes: &[&str],
) -> Result<Vec<(Place, &'a Fields)>, Refused> {
    let Some(given) = args.get(key).filter(|one| !one.is_null()) else {
        return Ok(Vec::new());
    };
    let Some(all) = given.as_array() else {
        return Err(Refused::Tool(format!(
            "`{key}` is a list of references, each a set of fields: {}. Nothing was written.",
            takes.join(", ")
        )));
    };
    fits(key, all.len())?;
    all.iter()
        .enumerate()
        .map(|(at, one)| {
            let place = Place { key, at };
            let Some(one) = one.as_object() else {
                return Err(place.refused(format!(
                    "it is a set of fields, not {}: {}.",
                    asked::came_as(one),
                    takes.join(", ")
                )));
            };
            match one.keys().find(|key| !takes.contains(&key.as_str())) {
                Some(stray) => Err(place.refused(format!(
                    "`{stray}` is not something it takes. It takes: {}.",
                    takes.join(", ")
                ))),
                None => Ok((place, one)),
            }
        })
        .collect()
}

fn fits(key: &str, sent: usize) -> Result<(), Refused> {
    match sent > AT_MOST {
        true => Err(Refused::Tool(format!(
            "{sent} is more than the {AT_MOST} `{key}` one call takes. Nothing was written: send \
             them in rounds."
        ))),
        false => Ok(()),
    }
}

fn word(place: Place, one: &Fields, key: &str) -> Result<Option<String>, Refused> {
    let said = match one.get(key) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(said)) => said.trim(),
        Some(other) => {
            return Err(place.refused(format!(
                "`{key}` takes text, and what came was {}.",
                asked::came_as(other)
            )));
        }
    };
    if said.chars().count() > EACH_AT_MOST {
        return Err(place.refused(format!(
            "`{key}` is longer than the {EACH_AT_MOST} characters Tisty keeps."
        )));
    }
    if said.chars().any(char::is_control) {
        return Err(place.refused(format!("`{key}` is one line of plain text.")));
    }
    Ok((!said.is_empty()).then(|| said.to_string()))
}

fn kind(place: Place, one: &Fields) -> Result<Option<RefKind>, Refused> {
    let Some(said) = word(place, one, "kind")? else {
        return Ok(None);
    };
    RefKind::ALL
        .into_iter()
        .find(|one| one.name() == said)
        .map(Some)
        .ok_or_else(|| {
            let all: Vec<&str> = RefKind::ALL.iter().map(|one| one.name()).collect();
            place.refused(format!("{said:?} is no kind: {}.", all.join(", ")))
        })
}

fn titled(place: Place, one: &Fields) -> Result<Option<String>, Refused> {
    word(place, one, "title")?
        .map(|said| no_folder(place, "title", said))
        .transpose()
}

// A link that is a key itself, as a webhook's, has nothing left to lead to once it is taken out.
fn fit_to_point_at(place: Place, said: String, kind: Option<RefKind>) -> Result<String, Refused> {
    let whole = said.replace(REMOVED, "");
    if whole.len() < said.len() && is_an_address(&whole) {
        return Err(place.refused(
            "`target` is a link that is a key itself, and a key is never kept: say what it is in \
             words, with `kind: \"other\"`, and tell the person to revoke it if it is live.",
        ));
    }
    let opens_as_one = said.split_whitespace().next().is_some_and(is_an_address);
    if opens_as_one && !is_an_address(&said) && kind != Some(RefKind::Other) {
        return Err(place.refused(
            "`target` is one address alone, and a space ends it: write each space of it as `%20`, \
             put its name in `title`, or keep a line of text with `kind: \"other\"`.",
        ));
    }
    no_folder(place, "target", said)
}

fn no_folder(place: Place, key: &str, said: String) -> Result<String, Refused> {
    match leads_into_a_computer(&said) {
        true => Err(place.refused(format!(
            "`{key}` holds a path of this computer, and what is written here reaches every \
             computer of the person: say it without the path, or bring the file with \
             `file_transfer` (`action: \"attach\"`)."
        ))),
        false => Ok(said),
    }
}

// Where the systems keep a person's files: `/api/users` in a title is a route, not a folder.
const ROOTS: [&str; 14] = [
    "/home/",
    "/Users/",
    "/root/",
    "/mnt/",
    "/media/",
    "/Volumes/",
    "/private/",
    "/tmp/",
    "/var/",
    "/etc/",
    "/opt/",
    "/usr/",
    "/srv/",
    "/proc/",
];

fn leads_into_a_computer(said: &str) -> bool {
    said.split(|one: char| one.is_whitespace() || "`\"'()[]{}<>,;|«»“”".contains(one))
        .any(|word| {
            let bytes = word.as_bytes();
            let on_a_drive = bytes.len() > 2
                && bytes[0].is_ascii_alphabetic()
                && bytes[1] == b':'
                && matches!(bytes[2], b'\\' | b'/');
            on_a_drive
                || ["file:/", "\\\\", "~/", "~\\"]
                    .iter()
                    .any(|one| word.starts_with(one))
                || ROOTS.iter().any(|one| word.starts_with(one))
        })
}

pub(in crate::mcp) fn is_an_address(said: &str) -> bool {
    (said.contains("://") || said.starts_with("tisty:")) && !said.contains(char::is_whitespace)
}
