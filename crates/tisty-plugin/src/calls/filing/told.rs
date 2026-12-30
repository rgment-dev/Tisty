use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{BEHIND, BUSY, DENIED, DOC, ID, INVALID, LOCKED, MISSING, NEXT};
use crate::calls::things::{Outcome, Thing};

fn thing(said: serde_json::Value) -> Thing {
    serde_json::from_value(said).expect("the example is a thing")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<DocsSetFields>()?;
    made.method::<DocsMove>()?;
    made.method::<DocsCreateFolder>()?;
    Ok(())
}

impl Described for DocsSetFields {
    const TEXT: Text = Text {
        summary: "Changes the fields and the tags of documents, and leaves their words alone.",
        description: "All of them, or none. The person is told once, with a way to undo it. The fields that say what a document is, such as kind, are not a plugin's to change, and tags have addTags and removeTags.",
        result: "written, or could be with try",
        refusals: &[
            DENIED,
            (
                Refused::Invalid,
                "A field is not one a plugin may change, or does not take that. data.field names it.",
            ),
            MISSING,
            LOCKED,
            (
                Refused::Changed,
                "A document says something else than its print names. None changed.",
            ),
            (
                Refused::Unfit,
                "A document is not one whose header a plugin may change.",
            ),
            BEHIND,
            BUSY,
            (Refused::TooBig, "A document would pass 500 KB."),
        ],
        limits: &[("itemsAtOnce", MOST_MOVED as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "One field and a tag",
            args: json!({ "items": [{ "id": DOC, "fields": { "status": "ready", "due": null }, "addTags": ["trip"] }] }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![thing(json!({ "doc": DOC }))],
                print: Some("c01d".to_owned()),
                review: None,
            },
        }]
    }
}

impl Described for DocsMove {
    const TEXT: Text = Text {
        summary: "Moves documents to a folder, changes their order or puts them away.",
        description: "All of them, or none. The person is told once, with a way to undo it.",
        result: "moved",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            LOCKED,
            (
                Refused::Unfit,
                "A document does not go there, or it would come within a permission that does not reach it where it is.",
            ),
            BEHIND,
        ],
        limits: &[("itemsAtOnce", MOST_MOVED as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "Into a folder",
            args: json!({ "ids": [DOC], "folder": ID }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![thing(json!({ "doc": DOC }))],
                print: None,
                review: None,
            },
        }]
    }
}

impl Described for DocsCreateFolder {
    const TEXT: Text = Text {
        summary: "Makes a folder.",
        description: "The person is told, with a way to undo it. One with that name in the same place is not made twice: it is told as made.",
        result: "created",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            LOCKED,
            (
                Refused::Unfit,
                "No folder of a plugin's goes there, or it is one of Tisty's own.",
            ),
            BEHIND,
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "One with an icon",
            args: json!({ "name": "Trips", "icon": "map" }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![thing(json!({ "folder": ID }))],
                print: None,
                review: None,
            },
        }]
    }
}
