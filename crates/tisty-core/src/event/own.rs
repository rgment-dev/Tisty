use serde::{Deserialize, Serialize};
use serde_json::Value;
use ulid::Ulid;

use crate::model::{DocId, FolderId, TaskId};

/// The drawer a plugin reads and writes; any other is Tisty's, kept for that plugin and out of its reach.
pub const OWN: &str = "own";

const TASK: &str = "task:";
const DOC: &str = "doc:";
const ENTRY: &str = "entry:";
const FOLDER: &str = "folder:";

/// What a value hangs from, said as text: one a later version adds is kept as it came and never refuses the store.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Thing {
    Task(TaskId),
    Doc(DocId),
    Entry(DocId, String),
    Folder(FolderId),
    Unknown(String),
}

impl Thing {
    /// Whose delete takes the value along: an entry goes with its document.
    pub fn anchor(&self) -> Option<Ulid> {
        match self {
            Self::Task(id) | Self::Doc(id) | Self::Entry(id, _) | Self::Folder(id) => Some(*id),
            Self::Unknown(_) => None,
        }
    }

    pub(crate) fn moved_to(&self, id: Ulid) -> Self {
        match self {
            Self::Task(_) => Self::Task(id),
            Self::Doc(_) => Self::Doc(id),
            Self::Entry(_, entry) => Self::Entry(id, entry.clone()),
            Self::Folder(_) => Self::Folder(id),
            Self::Unknown(said) => Self::Unknown(said.clone()),
        }
    }

    fn known(said: &str) -> Option<Self> {
        let id = |said: &str| said.parse::<Ulid>().ok();
        if let Some(said) = said.strip_prefix(TASK) {
            return id(said).map(Self::Task);
        }
        if let Some(said) = said.strip_prefix(DOC) {
            return id(said).map(Self::Doc);
        }
        if let Some(said) = said.strip_prefix(FOLDER) {
            return id(said).map(Self::Folder);
        }
        let (doc, entry) = said.strip_prefix(ENTRY)?.split_once('/')?;
        (!entry.is_empty())
            .then(|| id(doc).map(|doc| Self::Entry(doc, entry.to_owned())))
            .flatten()
    }
}

impl From<String> for Thing {
    fn from(said: String) -> Self {
        Self::known(&said).unwrap_or(Self::Unknown(said))
    }
}

impl From<Thing> for String {
    fn from(thing: Thing) -> Self {
        thing.to_string()
    }
}

impl std::fmt::Display for Thing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Task(id) => write!(f, "{TASK}{id}"),
            Self::Doc(id) => write!(f, "{DOC}{id}"),
            Self::Entry(id, entry) => write!(f, "{ENTRY}{id}/{entry}"),
            Self::Folder(id) => write!(f, "{FOLDER}{id}"),
            Self::Unknown(said) => f.write_str(said),
        }
    }
}

/// A plugin as the log knows it. One the person installed by hand can take any id, so it never shares with the one
/// published under that id.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Whose {
    pub plugin: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub loose: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "Value")]
pub struct OwnKept {
    #[serde(flatten)]
    pub whose: Whose,
    pub drawer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<Thing>,
    pub key: String,
    /// Left out when the key is let go; null is a value like any other.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
}

/// Everything of one plugin, or of one of its drawers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "Value")]
pub struct OwnLetGo {
    #[serde(flatten)]
    pub whose: Whose,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drawer: Option<String>,
}

fn text(said: &Value, name: &str) -> Option<String> {
    said.get(name)?.as_str().map(str::to_owned)
}

// Read as said and never refused: a known operation that fails to parse refuses the whole store. One with no plugin,
// drawer or key keeps nothing.
impl From<&Value> for Whose {
    fn from(said: &Value) -> Self {
        Self {
            plugin: text(said, "plugin").unwrap_or_default(),
            // Said in an unknown way it is still not the published one.
            loose: said
                .get("loose")
                .is_some_and(|one| *one != Value::Bool(false)),
        }
    }
}

impl From<Value> for OwnKept {
    fn from(said: Value) -> Self {
        // A thing said in an unknown way is still a thing: read as none, its value would pass for a loose one.
        let of = match said.get("of") {
            None | Some(Value::Null) => None,
            Some(Value::String(one)) => Some(Thing::from(one.clone())),
            Some(other) => Some(Thing::Unknown(other.to_string())),
        };
        Self {
            whose: Whose::from(&said),
            drawer: text(&said, "drawer").unwrap_or_default(),
            of,
            key: text(&said, "key").unwrap_or_default(),
            value: said.get("value").cloned(),
        }
    }
}

impl From<Value> for OwnLetGo {
    fn from(said: Value) -> Self {
        Self {
            whose: Whose::from(&said),
            // Said in an unknown way it names a drawer nobody has, and never all of them.
            drawer: match said.get("drawer") {
                None | Some(Value::Null) => None,
                Some(one) => Some(one.as_str().unwrap_or_default().to_owned()),
            },
        }
    }
}
