use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::Outcome;
use crate::calls::things::told::{
    AT, BEHIND, BUSY, CHANGED, DENIED, DOC, FULL, INVALID, LOCKED, MISSING, NEXT, Said,
};

const UNFIT: Said = (
    Refused::Unfit,
    "It is not a place whose words a plugin may change.",
);

fn thing(said: serde_json::Value) -> Thing {
    serde_json::from_value(said).expect("the example is a thing")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<DraftsHold>()?;
    made.method::<DraftsGet>()?;
    made.method::<DraftsSave>()?;
    made.method::<DraftsDrop>()?;
    Ok(())
}

impl Described for DraftsHold {
    const TEXT: Text = Text {
        summary: "Holds what the person is writing, so nothing is lost before it is saved.",
        description: "For a document, an entry, the block a window has open, or an entry that is not there yet. Tisty shares it among windows: what two of them type is put together where it fits, and is two drafts where it does not. Once the page closes it does what whenClosed says. Each place needs its own permission: docs.write for a document or an entry, which the plugin has to read too, ui.blocks or blocks.write for a block and docs.add for what is not there yet.",
        result: "draft",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            LOCKED,
            BEHIND,
            UNFIT,
            (Refused::TooBig, "It is longer than a document takes."),
            FULL,
        ],
        limits: &[("textCharacters", LONGEST_HELD as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<DraftCard>> {
        vec![
            Example {
                name: "An entry",
                args: json!({ "to": { "of": { "doc": DOC, "entry": "e-3" } }, "text": "Slept well", "print": "c01d" }),
                value: DraftCard {
                    draft: "d-7".to_owned(),
                    to: DraftFor::Of {
                        of: thing(json!({ "doc": DOC, "entry": "e-3" })),
                    },
                    text: "Slept well".to_owned(),
                    print: "5e1f".to_owned(),
                    at: AT.to_owned(),
                    state: DraftState::Same,
                    when_closed: WhenClosed::Save,
                    whole: false,
                },
            },
            Example {
                name: "An entry that is not there yet",
                args: json!({ "draft": "d-8", "to": { "kind": "dreams/night" }, "text": "A long bridge" }),
                value: DraftCard {
                    draft: "d-8".to_owned(),
                    to: DraftFor::New {
                        kind: serde_json::from_value(json!("dreams/night"))
                            .expect("the example is a type"),
                        title: None,
                        note: false,
                    },
                    text: "A long bridge".to_owned(),
                    print: "b71d".to_owned(),
                    at: AT.to_owned(),
                    state: DraftState::Same,
                    when_closed: WhenClosed::Save,
                    whole: false,
                },
            },
            Example {
                name: "A new entry for one document",
                args: json!({ "to": { "doc": DOC }, "text": "Buy bread" }),
                value: DraftCard {
                    draft: "d-9".to_owned(),
                    to: DraftFor::Into {
                        doc: serde_json::from_value(json!(DOC)).expect("the example is a document"),
                    },
                    text: "Buy bread".to_owned(),
                    print: "a2c4".to_owned(),
                    at: AT.to_owned(),
                    state: DraftState::Same,
                    when_closed: WhenClosed::Save,
                    whole: false,
                },
            },
        ]
    }
}

impl Described for DraftsGet {
    const TEXT: Text = Text {
        summary: "Lists what the plugin holds and has not saved.",
        description: "The last one written goes last. What lost its place comes too. Those of a place the plugin lacks the permission for do not.",
        result: "drafts",
        refusals: &[DENIED, INVALID, MISSING],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<DraftCard>>> {
        vec![Example {
            name: "Those of a document",
            args: json!({ "of": { "doc": DOC } }),
            value: Listed::whole(vec![DraftCard {
                draft: "d-7".to_owned(),
                to: DraftFor::Of {
                    of: thing(json!({ "doc": DOC, "entry": "e-3" })),
                },
                text: "Slept well".to_owned(),
                print: "5e1f".to_owned(),
                at: AT.to_owned(),
                state: DraftState::Same,
                when_closed: WhenClosed::Save,
                whole: false,
            }]),
        }]
    }
}

impl Described for DraftsSave {
    const TEXT: Text = Text {
        summary: "Saves what is held.",
        description: "If somebody else wrote meanwhile, Tisty puts both together and changes no byte nobody touched. When it cannot, or the draft is whole, it answers waiting and the draft stays. An entry of a type no plugin rewrites whole goes in only when the person typed all that is held. A block needs blocks.write: without it the draft stays.",
        result: "saved",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            LOCKED,
            BEHIND,
            CHANGED,
            BUSY,
            UNFIT,
            (Refused::TooBig, "The document would pass 500 KB."),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "It went in",
            args: json!({ "draft": "d-7" }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![thing(json!({ "doc": DOC, "entry": "e-3" }))],
                print: Some("77ab".to_owned()),
                review: None,
            },
        }]
    }
}

impl Described for DraftsDrop {
    const TEXT: Text = Text {
        summary: "Lets go of what is held, without saving it.",
        description: "",
        result: "dropped",
        refusals: &[DENIED, INVALID, MISSING],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "One of them",
            args: json!({ "draft": "d-7" }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![],
                print: None,
                review: None,
            },
        }]
    }
}
