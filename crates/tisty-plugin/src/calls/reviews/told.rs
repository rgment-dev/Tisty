use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::Maker;
use crate::calls::things::told::{
    AT, BEHIND, CHANGED, DENIED, DOC, FULL, INVALID, LOCKED, MISSING, NEXT, NO_CLICK,
};

fn thing(said: serde_json::Value) -> Thing {
    serde_json::from_value(said).expect("the example is a thing")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<ReviewsPropose>()?;
    made.method::<ReviewsList>()?;
    made.method::<ReviewsOpen>()?;
    made.method::<ReviewsOutcome>()?;
    made.method::<ReviewsDrop>()?;
    Ok(())
}

impl Described for ReviewsPropose {
    const TEXT: Text = Text {
        summary: "Proposes a change to a document, or a new one, without writing it.",
        description: "It waits until the person takes it or leaves it, on the computer where it was proposed. It answers done, and nothing waits, when the document says so already. Without docs.read it always answers waiting, so it tells nothing of the document, and one that cannot be taken the person can only leave.",
        result: "proposed",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            CHANGED,
            LOCKED,
            BEHIND,
            FULL,
            (
                Refused::TooBig,
                "It is longer than a document of Tisty may be.",
            ),
            (
                Refused::Unfit,
                "It cannot be proposed there, or it would change what the document is: its type, or what an agent takes it for.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "A change to a document",
            args: json!({ "of": { "doc": DOC }, "text": "# Trip\n\nBring the map.", "print": "c01d", "why": "The map was missing." }),
            value: Settled {
                answer: Outcome::Waiting,
                things: vec![],
                print: None,
                review: Some("r-41".to_owned()),
            },
        }]
    }
}

impl Described for ReviewsList {
    const TEXT: Text = Text {
        summary: "Lists what waits for the person to decide.",
        description: "The newest first. With reviews.read, of all that the plugin may read; with reviews.propose alone, only what it proposed itself. What is out of its reach is neither told nor counted. The clashes in the plugin's own mirrors come too. Where it lacks docs.read those of a document are not listed, nor is any where it lacks both mirror.in and files.read for the file: mirror.list then says that how it stands is unknown, and what the plugin lacks.",
        result: "reviews",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            (
                Refused::Unfit,
                "It is neither a document as a whole nor a folder.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<ReviewCard>>> {
        vec![Example {
            name: "One change",
            args: json!({}),
            value: Listed::whole(vec![ReviewCard {
                review: "r-41".to_owned(),
                kind: ReviewKind::Change,
                doc_kind: Some("doc".to_owned()),
                of: Some(thing(json!({ "doc": DOC }))),
                by: MadeBy {
                    kind: Maker::Agent,
                    name: Some("Helper".to_owned()),
                },
                computer: Some(ReviewComputer::This),
                at: AT.to_owned(),
                said: "A change to Trip".to_owned(),
                title: Some("Trip".to_owned()),
                print: "9f3a".to_owned(),
                why: Some("The map was missing.".to_owned()),
                notes: vec!["The document changed after this was proposed.".to_owned()],
                mine: false,
                mirror: None,
                place: None,
                fields: None,
                words_fields: None,
                before: Some(thing(json!({ "doc": DOC, "version": "77b0" }))),
                signs: Some(vec![ReviewSign::Network]),
            }]),
        }]
    }
}

impl Described for ReviewsOpen {
    const TEXT: Text = Text {
        summary: "Opens the window where the person decides.",
        description: "It may mark an answer to begin with, and the person decides. With reviews.propose alone it opens only what the plugin proposed itself. It never tells what they chose, but for a new document it may read: reviews.list no longer brings it once they have, and reviews.outcome tells how one of its own ended.",
        result: "opened",
        refusals: &[DENIED, NO_CLICK, INVALID, MISSING, CHANGED],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<ReviewOpened>> {
        vec![Example {
            name: "With one marked",
            args: json!({ "review": "r-41", "print": "9f3a", "suggest": "merge" }),
            value: ReviewOpened {
                answer: Outcome::Done,
                things: vec![],
            },
        }]
    }
}

impl Described for ReviewsOutcome {
    const TEXT: Text = Text {
        summary: "Tells how something the plugin itself proposed ended.",
        description: "It answers waiting until the person decides, then done or declined, with the new document if they took one the plugin may read, and nothing of what they saw or wrote. It answers only of what the plugin itself proposed. It can be asked for 90 days after they decide.",
        result: "outcome",
        refusals: &[
            DENIED,
            INVALID,
            (
                Refused::Missing,
                "It was taken back, what it was about is gone, or it is not the plugin's.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<ReviewOutcome>> {
        vec![Example {
            name: "One the person took",
            args: json!({ "review": "r-41" }),
            value: ReviewOutcome {
                answer: Outcome::Done,
                things: vec![
                    serde_json::from_value(json!({ "doc": "7q1f8k2a-0044" }))
                        .expect("the example is a thing"),
                ],
            },
        }]
    }
}

impl Described for ReviewsDrop {
    const TEXT: Text = Text {
        summary: "Takes back something the plugin itself proposed.",
        description: "",
        result: "dropped",
        refusals: &[
            DENIED,
            INVALID,
            (
                Refused::Missing,
                "It is not there any more, or it is not the plugin's.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "One that is no longer needed",
            args: json!({ "review": "r-41" }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![],
                print: None,
                review: None,
            },
        }]
    }
}
