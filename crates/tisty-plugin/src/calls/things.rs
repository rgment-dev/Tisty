use std::collections::BTreeMap;

use serde::de::{Deserializer, Error};
use serde::{Deserialize, Serialize};

use super::docs::{LONGEST_DOC_ID, LONGEST_ENTRY};
use super::{Few, Id, Line, Maybe, Text, Words};

pub const LONGEST_PLACE: usize = 64;
pub const LONGEST_PATH: usize = 1_000;
pub const LONGEST_FILE_NAME: usize = 200;
pub const LONGEST_VERSION: usize = 100;
pub const LONGEST_REVIEW: usize = 64;
pub const LONGEST_MIRROR: usize = 64;
pub const LONGEST_KEY: usize = 128;
pub const LONGEST_LOOSE: usize = 200_000;
pub const LONGEST_FIELD: usize = 64;
pub const LONGEST_FIELD_VALUE: usize = 1_000;
pub const LONGEST_TAG: usize = 100;
pub const LONGEST_KIND: usize = 200;
pub const MOST_TAGS: usize = 50;
pub const MOST_FIELDS: usize = 50;
pub const MOST_FIELD_VALUES: usize = 100;
// Those of the selection a filter becomes.
pub const MOST_WANTED: usize = 10;
pub const LONGEST_WANTED: usize = 500;
pub const MOST_WAYS: usize = 20;
pub const MOST_KINDS: usize = 20;
pub const MOST_COMPUTERS: usize = 2;
pub const MOST_THINGS: usize = 50;

// A link on the way may still lead out: whoever opens it looks.
/// A path from where it starts, with /. It goes neither up nor elsewhere.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(transparent)
)]
pub struct Inside(Text<LONGEST_PATH>);

impl Inside {
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl<'de> Deserialize<'de> for Inside {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let said = Text::deserialize(from)?;
        match said.as_str().split('/').any(leaves) {
            true => Err(D::Error::custom("path")),
            false => Ok(Self(said)),
        }
    }
}

fn leaves(step: &str) -> bool {
    let drive = step.as_bytes().get(1) == Some(&b':');
    drive || matches!(step, "" | "." | "..") || step.contains(['\\', '\n', '\t'])
}

/// The name of a file, with its ending and with no folder.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(inline, transparent)
)]
pub struct FileName(Text<LONGEST_FILE_NAME>);

impl FileName {
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl<'de> Deserialize<'de> for FileName {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let said = Text::deserialize(from)?;
        match leaves(said.as_str()) || said.as_str().contains('/') {
            true => Err(D::Error::custom("name")),
            false => Ok(Self(said)),
        }
    }
}

/// One thing of the person's or of the plugin's. Every call of 1.1 takes and gives things this same way. Naming one gives no right over it: a call never hands over what the plugin could not read by itself.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(untagged, deny_unknown_fields)]
pub enum Thing {
    /// A document, or one entry of it.
    Doc {
        /// The id of the document, as docs.list gives it.
        doc: Text<LONGEST_DOC_ID>,
        /// One of its entries, as docs.listEntries names it.
        #[serde(
            default,
            deserialize_with = "said",
            skip_serializing_if = "Option::is_none"
        )]
        #[cfg_attr(feature = "contract", schemars(with = "Text<LONGEST_ENTRY>"))]
        entry: Option<Text<LONGEST_ENTRY>>,
        /// It as it was then, by the name history.list gives that version.
        #[serde(
            default,
            deserialize_with = "said",
            skip_serializing_if = "Option::is_none"
        )]
        #[cfg_attr(feature = "contract", schemars(with = "Text<LONGEST_VERSION>"))]
        version: Option<Text<LONGEST_VERSION>>,
    },
    /// A task.
    Task {
        /// The id of the task, as tasks.list gives it.
        task: Id,
    },
    /// A folder of Tisty.
    Folder {
        /// The id of the folder, as docs.listFolders gives it.
        folder: Id,
    },
    /// A place outside Tisty the person chose, or a file or a folder in it.
    Place {
        /// The place, as places.list names it. Never where it is.
        place: Text<LONGEST_PLACE>,
        /// The file or the folder in it, by its path from the place, with /. Left out, the place itself.
        #[serde(
            default,
            deserialize_with = "said",
            skip_serializing_if = "Option::is_none"
        )]
        #[cfg_attr(feature = "contract", schemars(with = "Inside"))]
        file: Option<Inside>,
        /// It as it was then, by the name history.list gives that version.
        #[serde(
            default,
            deserialize_with = "said",
            skip_serializing_if = "Option::is_none"
        )]
        #[cfg_attr(feature = "contract", schemars(with = "Text<LONGEST_VERSION>"))]
        version: Option<Text<LONGEST_VERSION>>,
    },
    /// A file kept inside Tisty.
    Attached {
        /// The file, as files.list names it.
        attached: Inside,
        /// It as it was then, by the name history.list gives that version.
        #[serde(
            default,
            deserialize_with = "said",
            skip_serializing_if = "Option::is_none"
        )]
        #[cfg_attr(feature = "contract", schemars(with = "Text<LONGEST_VERSION>"))]
        version: Option<Text<LONGEST_VERSION>>,
    },
    /// What the plugin keeps for itself.
    Own {
        /// Its key, as store.set took it.
        own: Text<LONGEST_KEY>,
        /// It as it was then, by the name history.list gives that version.
        #[serde(
            default,
            deserialize_with = "said",
            skip_serializing_if = "Option::is_none"
        )]
        #[cfg_attr(feature = "contract", schemars(with = "Text<LONGEST_VERSION>"))]
        version: Option<Text<LONGEST_VERSION>>,
    },
    /// A conversation with an agent.
    Talk {
        /// The conversation, as talks.list names it.
        talk: Id,
    },
    /// What waits for the person to decide: what is proposed, or the side from outside of a clash.
    Review {
        /// Which one, as reviews.list names it.
        review: Text<LONGEST_REVIEW>,
    },
    /// A script of the plugin's own that the person approved.
    Script {
        /// Its name, as processes.keep took it.
        script: FileName,
    },
    /// What a mirror would write in one of its files. Only to be read.
    Mirrored {
        /// The mirror, by its name.
        mirror: Text<LONGEST_MIRROR>,
        /// What it would write there: a document, a task or own data.
        #[serde(deserialize_with = "written")]
        of: Box<Thing>,
        /// The file.
        to: PlacedFile,
    },
    /// Loose words, which are nowhere yet.
    Text {
        /// The words.
        text: Words<LONGEST_LOOSE>,
    },
}

/// A file of a place outside Tisty.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PlacedFile {
    /// The place, as places.list names it. Never where it is.
    pub place: Text<LONGEST_PLACE>,
    /// The file, by its path from the place, with /.
    pub file: Inside,
}

/// What a mirror takes outwards, and nothing else.
fn written<'de, D: Deserializer<'de>>(from: D) -> Result<Box<Thing>, D::Error> {
    let of = Box::<Thing>::deserialize(from)?;
    match *of {
        Thing::Doc { .. } | Thing::Task { .. } | Thing::Own { .. } => Ok(of),
        _ => Err(D::Error::custom("of")),
    }
}

/// Left out is nothing said; null is refused, as in any other argument.
fn said<'de, D: Deserializer<'de>, T: Deserialize<'de>>(from: D) -> Result<Option<T>, D::Error> {
    T::deserialize(from).map(Some)
}

/// What one field of the header of a document says.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(untagged)]
pub enum FieldValue {
    Yes(bool),
    Number(f64),
    Words(Line<LONGEST_FIELD_VALUE>),
    Several(Few<Line<LONGEST_FIELD_VALUE>, MOST_FIELD_VALUES>),
}

/// What is said of each field, by its name.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Named<T, const MOST: usize = MOST_FIELDS>(pub BTreeMap<String, T>);

pub type Fields = Named<FieldValue>;

impl<'de, T: Deserialize<'de>, const MOST: usize> Deserialize<'de> for Named<T, MOST> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let all = BTreeMap::<String, T>::deserialize(from)?;
        if all.len() > MOST {
            return Err(D::Error::custom("many"));
        }
        let fits = |name: &String| {
            (1..=LONGEST_FIELD).contains(&name.chars().count())
                && !name.contains([':', '#'])
                && !name.chars().any(char::is_control)
                && name.trim() == name
        };
        match all.keys().all(fits) {
            true => Ok(Self(all)),
            false => Err(D::Error::custom("name")),
        }
    }
}

/// Whose computer a folder is for.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ComputerOf {
    /// This one.
    This,
    /// None in particular.
    Everyone,
}

/// How a header says whose computer its document is for.
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ComputerMark {
    /// The field that says it.
    pub field: Line<LONGEST_FIELD>,
    /// How it says it, with {computer} where it names the computer, as on-{computer}.
    #[serde(rename = "as")]
    pub says: Line<LONGEST_WANTED>,
}

/// What a field has to say.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum FieldWanted {
    One(Line<LONGEST_WANTED>),
    Any(Few<Line<LONGEST_WANTED>, MOST_WAYS>),
}

/// What a header says, by the name of each field, as docs.setFields takes it.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct FieldsRead(pub BTreeMap<String, FieldRead>);

/// The same as a [`FieldValue`], as long as the person wrote it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(untagged)]
pub enum FieldRead {
    Yes(bool),
    Number(f64),
    Words(String),
    Several(Vec<String>),
}

/// Which documents: those that meet all of what it says.
#[derive(Debug, Default, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Filter {
    /// The id of a folder, for what is in it and in those below it.
    #[serde(default)]
    pub folder: Maybe<Id>,
    /// The id of a document, for its pages.
    #[serde(default)]
    pub parent: Maybe<Text<LONGEST_DOC_ID>>,
    /// Any of these types, as the manifest that declares each names it, or diary, ideas and doc for Tisty's own.
    #[serde(default)]
    pub kinds: Maybe<Few<Text<LONGEST_KIND>, MOST_KINDS>>,
    /// The tags it wears, all of them, without #.
    #[serde(default)]
    pub tags: Maybe<Few<Line<LONGEST_TAG>, MOST_TAGS>>,
    /// Whose computer its folder is for, any of these. Left out, any computer.
    #[serde(default)]
    pub computers: Maybe<Few<ComputerOf, MOST_COMPUTERS>>,
    /// What in its header also says whose computer it is for. One that has that field goes only where its folder says the same computer, or none when the field names none. One without it goes as its folder. It counts only with computers.
    #[serde(default)]
    pub marked: Maybe<Box<ComputerMark>>,
    /// Whether only those first kept in Tisty on this computer, wherever they are now.
    #[serde(default, rename = "madeHere")]
    pub made_here: bool,
    /// What its fields say, each the very same words or words with named parts, as {who}/notes/{name}. A part takes no /, and only the last one, as {name...}, takes the rest. Several are any of them, with the same parts.
    #[serde(default)]
    pub fields: Maybe<Named<FieldWanted, MOST_WANTED>>,
    /// What else a field may say, by its name, beside what fields asks of it: words or patterns, up to 20, or none. A document where it says anything else is held, neither in nor out, as a later version may write what this one does not know. So is one where it says two things that fit what fields or marked ask of it.
    #[serde(default)]
    pub beside: Maybe<Named<Few<Line<LONGEST_WANTED>, MOST_WAYS>, MOST_WANTED>>,
    /// The fields that tell which document goes before the others of its group. It leaves none out.
    #[serde(default)]
    pub head: Maybe<Named<FieldWanted, MOST_WANTED>>,
}

/// How a write or a question to the person ended. None of them is an error.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// It is done.
    Done,
    /// It is kept, and nothing changes until the person decides. reviews.list tells it.
    Waiting,
    /// The person said no.
    Declined,
}

/// How a write ended.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct Settled {
    /// How it ended.
    pub answer: Outcome,
    /// What it made or changed, once done. Empty otherwise.
    pub things: Vec<Thing>,
    /// Names what the one thing it wrote said right after, to send with the next write. When nothing had to change, what it
    /// says. Null when there is none, or several.
    pub print: Option<String>,
    /// What reviews.open takes to show it, while it waits. Null otherwise.
    pub review: Option<String>,
}

/// How opening something of Tisty's ended. Never what the person saw there.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct Opened {
    /// How it ended.
    pub answer: Outcome,
}

/// Whose hand did something.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Maker {
    /// The person's.
    Person,
    /// A plugin's.
    Plugin,
    /// An agent's.
    Agent,
    /// It came from outside Tisty.
    Outside,
}

/// Who did something.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct MadeBy {
    /// Whose hand.
    pub kind: Maker,
    /// What the plugin or the agent is called, or null.
    pub name: Option<String>,
}

/// What a thing says, in words.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct ThingRead {
    /// The thing.
    pub of: Thing,
    /// What it says, or this part of it.
    pub text: String,
    /// Names what it says, to send with a write.
    pub print: String,
    /// How many passwords or keys are covered in it.
    pub veiled: u32,
    /// What to send back as after for the part that follows, or null when this is the last.
    pub next: Option<String>,
}

#[cfg(feature = "contract")]
mod schema {
    use std::borrow::Cow;

    use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};

    use super::{
        FieldRead, FieldValue, FieldWanted, FieldsRead, LONGEST_FIELD, LONGEST_FIELD_VALUE,
        LONGEST_WANTED, MOST_FIELD_VALUES, MOST_WAYS, Named,
    };

    impl<T: JsonSchema, const MOST: usize> JsonSchema for Named<T, MOST> {
        fn inline_schema() -> bool {
            true
        }

        fn schema_name() -> Cow<'static, str> {
            format!("Named_{MOST}_{}", T::schema_name()).into()
        }

        fn json_schema(made: &mut SchemaGenerator) -> Schema {
            json_schema!({
                "type": "object",
                "maxProperties": MOST,
                "propertyNames": { "minLength": 1, "maxLength": LONGEST_FIELD },
                "additionalProperties": made.subschema_for::<T>(),
            })
        }
    }

    impl JsonSchema for FieldsRead {
        fn schema_name() -> Cow<'static, str> {
            "FieldsRead".into()
        }

        fn json_schema(made: &mut SchemaGenerator) -> Schema {
            json_schema!({
                "description": "What a header says, by the name of each field, as docs.setFields takes it.",
                "type": "object",
                "additionalProperties": made.subschema_for::<FieldRead>(),
            })
        }
    }

    impl JsonSchema for FieldRead {
        fn inline_schema() -> bool {
            true
        }

        fn schema_name() -> Cow<'static, str> {
            "FieldRead".into()
        }

        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            json_schema!({
                "type": ["string", "number", "boolean", "array"],
                "items": { "type": "string" },
            })
        }
    }

    impl JsonSchema for FieldWanted {
        fn inline_schema() -> bool {
            true
        }

        fn schema_name() -> Cow<'static, str> {
            "FieldWanted".into()
        }

        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            json_schema!({
                "type": ["string", "array"],
                "maxLength": LONGEST_WANTED,
                "maxItems": MOST_WAYS,
                "items": { "type": "string", "maxLength": LONGEST_WANTED },
            })
        }
    }

    impl JsonSchema for FieldValue {
        fn inline_schema() -> bool {
            true
        }

        fn schema_name() -> Cow<'static, str> {
            "FieldValue".into()
        }

        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            json_schema!({
                "type": ["string", "number", "boolean", "array"],
                "maxLength": LONGEST_FIELD_VALUE,
                "maxItems": MOST_FIELD_VALUES,
                "items": { "type": "string", "maxLength": LONGEST_FIELD_VALUE },
            })
        }
    }
}

#[cfg(feature = "contract")]
pub(super) mod told;

#[cfg(test)]
#[path = "things_test.rs"]
mod tests;
