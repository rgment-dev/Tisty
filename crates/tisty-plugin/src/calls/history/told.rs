use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{
    AT, BARRED, BEHIND, BUSY, CHANGED, DENIED, DOC, FULL, INVALID, LOCKED, MISSING, NEXT, NO_CLICK,
};
use crate::calls::things::{Maker, Outcome};

type Said = (Refused, &'static str);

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
        description: "The person sees what is kept in Settings, and may delete it there. A plugin that may not read the document is not told which version it is, and names none.",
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
        summary: "Lists the versions there are of a document, the latest first.",
        description: "It needs what reading the document needs. Of one of a type kept apart, as the diary, only with docs.private for it.",
        result: "versions",
        refusals: &[DENIED, INVALID, MISSING, BEHIND, NO_DOC],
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
        summary: "Reads what a document said in one of its versions.",
        description: "It needs what reading the document needs. Passwords and keys come covered.",
        result: "version",
        refusals: &[DENIED, INVALID, MISSING, BEHIND, NO_DOC],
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
        summary: "Tells how two documents, versions or texts differ, line by line.",
        description: "Documents, versions of them or loose words, in any mix. It needs what reading each of them needs.",
        result: "differences",
        refusals: &[
            (Refused::Denied, "The plugin may not read one of them."),
            INVALID,
            MISSING,
            BARRED,
            BEHIND,
            (
                Refused::Unfit,
                "One of them is neither a document as a whole nor loose words.",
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
        description: "It needs what reading the document needs. Tisty shows the person how they differ, and they decide. What it says now is kept as one more version.",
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
