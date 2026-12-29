use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{
    BEHIND, DENIED, DOC, FULL, ID, INVALID, LOCKED, MISSING, NEXT, OFF,
};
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
        summary: "Changes the fields and the tags of a document, and leaves its words alone.",
        description: "The person is told, with a way to undo it.",
        result: "written",
        refusals: &[
            DENIED,
            (
                Refused::Invalid,
                "A field is not one a plugin may change, or does not take that. data.field names it.",
            ),
            MISSING,
            LOCKED,
            BEHIND,
            OFF,
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "One field and a tag",
            args: json!({ "id": DOC, "fields": { "status": "ready", "due": null }, "addTags": ["trip"] }),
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
        refusals: &[DENIED, INVALID, MISSING, LOCKED, BEHIND, OFF],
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
        refusals: &[DENIED, INVALID, MISSING, BEHIND, OFF, FULL],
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
