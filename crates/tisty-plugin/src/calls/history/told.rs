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
const TOO_BIG: Said = (Refused::TooBig, "The file is larger than Tisty keeps.");
const NOT_RUNNING: Said = (
    Refused::NotRunning,
    "The place is in a Linux distribution that is not running.",
);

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
        summary: "Keeps a version of a document or of a file of a place.",
        description: "The person sees what is kept of a document in Settings, and may delete it there. history.keep is enough. Of a document of a type kept apart, docs.private for that type is asked for too. A plugin that may read neither the document nor its history is not told which version it is nor whether it had another name, which stays. Nor may it pass a version of a document to give it a name. With history.read too, it may read the version it kept, which says what the item said then. That of a file of a place chosen for good to read or to write stays on this computer, with those Tisty keeps each time it writes over it: 20 of them, and 20 more with a name. A place only to bring from takes mirror.in, and a mirror of the plugin that keeps the file now. For a file, history.keep is asked for with no folder and when is only now: to keep one each time it changes, call this each time places.changed tells of its folder, which takes files.hear and files.read.",
        result: "kept",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            BARRED,
            BEHIND,
            BUSY,
            FULL,
            TOO_BIG,
            UNAPPROVED,
            NOT_RUNNING,
            (
                Refused::Unfit,
                "It is neither a document as a whole nor a file of a place with text in it, or it is a file where a program keeps passwords or keys, or that version of the file has another name.",
            ),
        ],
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
        description: "history.read is enough. Of a document of a type kept apart, docs.private for that type is asked for too. Held to a folder, or beside a docs.read held to one, it reaches no further than that folder. Of a file of a place chosen for good to read or to write, those Tisty kept each time it wrote over it, which stay on this computer. A place only to bring from takes mirror.in, and a mirror of the plugin that keeps the file now. None that came from a document whose history it may not see. When the plugin does not read the file, none that came from a document that is nowhere any more either, nor, held to a folder, from no document. Those left out are not told of. Versions that read the same once their passwords and keys are covered are told as one. They are given though the place does not open now; with none to give, it is refused by what keeps the place from opening. Those of a file cannot be watched.",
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
                first: false,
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
        description: "history.read is enough. Of a document of a type kept apart, docs.private for that type is asked for too. A file of a place only to bring from takes mirror.in, and a mirror of the plugin that keeps the file now. A version that says what the document says now is missing for a plugin that may not read it, unless it kept it. Passwords and keys come covered.",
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
        description: "Documents, files of a place, versions of them, what is proposed or loose words, in any mix. A version needs what history.get needs for it, and no more. What a document or a file says now needs what reading it needs, and no history.read; something proposed, that the plugin proposed it itself or reviews.read. A file that waits in a mirror of the plugin is compared by its review, as its document would say it, once the plugin was told of that review. Next to a document that a mirror of the plugin keeps in it, a file is compared without the header the mirror puts there. All but loose words are compared with their passwords and keys covered, so a password or key that changed is not told.",
        result: "differences",
        refusals: &[
            (Refused::Denied, "The plugin may not read one of them."),
            INVALID,
            MISSING,
            (
                Refused::Changed,
                "What waits in the mirror changed while it was read.",
            ),
            BARRED,
            BEHIND,
            UNAPPROVED,
            NOT_RUNNING,
            (
                Refused::Unfit,
                "One of them is neither a document as a whole, nor a file of a place, nor something proposed, nor what waits in a mirror, nor loose words, or it waits to go out to its file, or the mirror keeps only a piece of that file, or it is not text, or it is a file where a program keeps passwords or keys.",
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
        summary: "Proposes to go back to a version of a document or of a file of a place.",
        description: "For a document, history.restore is enough. Of a document of a type kept apart, docs.private for that type is asked for too. Tisty shows the person how they differ, and they decide. What it says now is kept as one more version. The print of what it says after comes only to who may read it, and going back to what it says already is missing for who may not, unless it kept that version and has history.read. A file is written, so it has to be of a place chosen for good to write in it, with mirror.out, or with mirror.obeyed or mirror.runnable when another program obeys it or runs it.",
        result: "restored",
        refusals: &[
            NO_CLICK,
            INVALID,
            MISSING,
            BARRED,
            CHANGED,
            LOCKED,
            BEHIND,
            TOO_BIG,
            (
                Refused::Unfit,
                "It is neither a document as a whole nor a file of a place with text in it, or going back would change what the document is: its type, or what an agent takes it for.",
            ),
            UNAPPROVED,
            NOT_RUNNING,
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
