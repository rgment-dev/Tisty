use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{BEHIND, BUSY, DENIED, DOC, ID, INVALID, LOCKED, MISSING, NEXT};
use crate::calls::things::{Outcome, Thing};

const WAITS_FULL: (Refused, &str) = (
    Refused::Full,
    "Too much of the plugin waits for the person already.",
);

fn thing(said: serde_json::Value) -> Thing {
    serde_json::from_value(said).expect("the example is a thing")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<DocsSetFields>()?;
    made.method::<DocsMove>()?;
    made.method::<DocsCreateFolder>()?;
    made.method::<DocsRemoveEntries>()?;
    Ok(())
}

impl Described for DocsSetFields {
    const TEXT: Text = Text {
        summary: "Changes the fields, the tags and the folder of documents, and leaves their words alone.",
        description: "All of them, or none. The person is told once, with a way to undo it. The fields that say what a document is, such as kind, are not a plugin's to change, and tags have addTags and removeTags. Any change to the header of a document written for an assistant, whom it is for among them, is shown to the person first with every file it reaches, and only for a plugin let into the folder of assistants itself: then nothing of the call is written before they say yes, and there is no undo. With no click or key of the person, a plugin with reviews.propose leaves it waiting for them, and the answer names it in review; they read it as it would be when they open it. A try says nothing of a place that is already taken, only the call itself does.",
        result: "written",
        refusals: &[
            DENIED,
            (
                Refused::Invalid,
                "A field is not one a plugin may change, or does not take that, or removeTags names a tag written in the words. data.field names it.",
            ),
            MISSING,
            LOCKED,
            (
                Refused::Changed,
                "A document says something else than its print names. None changed.",
            ),
            (
                Refused::Unfit,
                "A document is not one whose header a plugin may change, or does not go in that folder, or a file it would reach already says something else and leaveTaken was not sent.",
            ),
            BEHIND,
            BUSY,
            (Refused::TooBig, "A document would pass 500 KB."),
            WAITS_FULL,
            (
                Refused::Failed,
                "Tisty could not write or move them. If it could not put back those it had written either, some did change: read them again.",
            ),
        ],
        limits: &[("itemsAtOnce", MOST_FIELDED as u64)],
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
        description: "All of them, or none. The person is told once, with a way to undo it. Taking one out of the archive needs docs.locked too: without it, it is out of the reach of the plugin. One an assistant obeys goes only for a plugin let into the folder of assistants itself, and the person is shown first where it goes and who reads it there: then nothing of the call is done before they say yes, and there is no undo. With no click or key of the person, a plugin with reviews.propose leaves it waiting for them, and the answer names it in review; they read it as it would be when they open it.",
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
            WAITS_FULL,
            (Refused::Failed, "Tisty could not save it. None moved."),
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

impl Described for DocsRemoveEntries {
    const TEXT: Text = Text {
        summary: "Takes entries out of a document, one or several at once.",
        description: "All of them, or none. Tisty asks nothing: it tells the person how many went and from which document, with a way to undo it that puts each back in its place, beside whatever was written since. A whole entry goes with its heading, and a day with the last of its pieces. No other byte of the document changes, but for the blank lines they leave behind. In a type no plugin rewrites whole, only right after a click or a key in the sheet of the plugin. docs.deleteEntry asks first.",
        result: "removed",
        refusals: &[
            DENIED,
            (
                Refused::Invalid,
                "One of them is not named as docs.listEntries names them, or is there twice.",
            ),
            (
                Refused::Missing,
                "There is no such document or no such entry, or it is out of the reach of the plugin.",
            ),
            LOCKED,
            (
                Refused::Changed,
                "One of them says something else than its print names. None went.",
            ),
            (
                Refused::Unfit,
                "The document is not one whose entries a plugin may take out.",
            ),
            BEHIND,
            (
                Refused::Busy,
                "Someone else is writing there right now, and still was after Tisty waited.",
            ),
        ],
        limits: &[("itemsAtOnce", MOST_MOVED as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "Two notes",
            args: json!({ "id": DOC, "entries": [{ "entry": "e4k2m9x7qa", "print": "c01d" }, { "entry": "e7p1r3s5tb", "print": "a77e" }] }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![thing(json!({ "doc": DOC }))],
                print: Some("b52f".to_owned()),
                review: None,
            },
        }]
    }
}
