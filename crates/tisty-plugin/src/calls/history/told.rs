use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{
    AT, BARRED, BEHIND, BUSY, CHANGED, DENIED, DOC, FULL, INVALID, LOCKED, MISSING, NEXT, NO_CLICK,
};
use crate::calls::things::{Maker, Outcome};

type Said = (Refused, &'static str);

const UNAPPROVED: Said = (
    Refused::Unapproved,
    "The person did not choose that place for this, or it leads somewhere else now.",
);
const NOT_RUNNING: Said = (
    Refused::NotRunning,
    "The place is in a Linux distribution that is not running.",
);
const NO_DOC: Said = (Refused::Unfit, "It is not a document as a whole.");

fn thing(said: serde_json::Value) -> Thing {
    serde_json::from_value(said).expect("the example is a thing")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<HistoryKeep>()?;
    made.method::<HistoryList>()?;
    made.method::<HistoryGet>()?;
    made.method::<HistoryCompare>()?;
    made.method::<HistoryRestore>()?;
    Ok(())
}

impl Described for HistoryKeep {
    const TEXT: Text = Text {
        summary: "Keeps a version of a document.",
        description: "The person sees what is kept in Settings, and may delete it there.",
        result: "kept",
        refusals: &[DENIED, INVALID, MISSING, BEHIND, BUSY, FULL, NO_DOC],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "One with a name",
            args: json!({ "of": { "doc": DOC }, "name": "Before the cut" }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![thing(json!({ "doc": DOC, "version": "v12" }))],
                print: None,
                review: None,
            },
        }]
    }
}

impl Described for HistoryList {
    const TEXT: Text = Text {
        summary: "Lists the versions there are of a document or of a file of a place, the latest first.",
        description: "It needs what reading it needs. Of a document of a type kept apart, as the diary, only with docs.private for it. Of a file of a place chosen for good, those Tisty kept each time it wrote over it, which stay on this computer: for them, history.read is asked for with no folder. They are given though the place does not open now; with none to give, it is refused by what keeps the place from opening. Those of a file cannot be watched.",
        result: "versions",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            BARRED,
            BEHIND,
            UNAPPROVED,
            NOT_RUNNING,
            (
                Refused::Unfit,
                "It is neither a document as a whole nor a file of a place, or it is where a program keeps passwords or keys, or it lies outside the place by a link.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<VersionCard>>> {
        vec![Example {
            name: "One version",
            args: json!({ "of": { "doc": DOC } }),
            value: Listed::whole(vec![VersionCard {
                of: thing(json!({ "doc": DOC, "version": "v12" })),
                name: Some("Before the cut".to_owned()),
                at: AT.to_owned(),
                bytes: 1_204,
                by: Some(MadeBy {
                    kind: Maker::Person,
                    name: None,
                }),
            }]),
        }]
    }
}

impl Described for HistoryGet {
    const TEXT: Text = Text {
        summary: "Reads what a document or a file of a place said in one of its versions.",
        description: "It needs what reading it needs. Passwords and keys come covered.",
        result: "version",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            BEHIND,
            UNAPPROVED,
            (
                Refused::Unfit,
                "It is neither a document as a whole nor a file of a place, or it is not text, or it is a file where a program keeps passwords or keys.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<ThingRead>> {
        vec![Example {
            name: "A document as it was",
            args: json!({ "of": { "doc": DOC, "version": "v12" } }),
            value: ThingRead {
                of: thing(json!({ "doc": DOC, "version": "v12" })),
                text: "# Trip".to_owned(),
                print: "c01d".to_owned(),
                veiled: 0,
                next: None,
            },
        }]
    }
}

impl Described for HistoryCompare {
    const TEXT: Text = Text {
        summary: "Tells how two documents, files, versions or texts differ, line by line.",
        description: "Documents, files of a place, versions of them or loose words, in any mix. It needs what reading each of them needs. A file outside Tisty is compared with its passwords and keys covered, so one that changed is not told.",
        result: "differences",
        refusals: &[
            (Refused::Denied, "The plugin may not read one of them."),
            INVALID,
            MISSING,
            BARRED,
            BEHIND,
            UNAPPROVED,
            NOT_RUNNING,
            (
                Refused::Unfit,
                "One of them is neither a document as a whole, nor a file of a place, nor loose words, or it is not text, or it is a file where a program keeps passwords or keys.",
            ),
            (
                Refused::TooBig,
                "One of them is larger than Tisty compares.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Compared>> {
        vec![Example {
            name: "A version against what it says now",
            args: json!({ "was": { "doc": DOC, "version": "v12" }, "now": { "doc": DOC } }),
            value: Compared {
                items: vec![Difference {
                    change: LineChange::Added,
                    text: "Bring the map.".to_owned(),
                    was: None,
                    now: Some(4),
                }],
                endings: false,
                cut: false,
                veiled: 0,
                next: None,
            },
        }]
    }
}

impl Described for HistoryRestore {
    const TEXT: Text = Text {
        summary: "Proposes to go back to a version of a document.",
        description: "It needs what reading the document needs. Tisty shows the person how they differ, and they decide. What it says now is kept as one more version. A copy of a file of a place cannot be gone back to yet.",
        result: "restored",
        refusals: &[
            NO_CLICK,
            INVALID,
            MISSING,
            BARRED,
            CHANGED,
            LOCKED,
            BEHIND,
            (
                Refused::Unfit,
                "It is not a document as a whole, or going back would change what the document is: its type, or what an agent takes it for.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "The person said yes",
            args: json!({ "of": { "doc": DOC, "version": "v12" } }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![thing(json!({ "doc": DOC }))],
                print: Some("c01d".to_owned()),
                review: None,
            },
        }]
    }
}
