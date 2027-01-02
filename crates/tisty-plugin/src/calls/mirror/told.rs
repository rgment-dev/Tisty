use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text, Who};
use crate::calls::things::Outcome;
use crate::calls::things::told::{
    BARRED, BUSY, CHANGED, DENIED, DOC, FULL, ID, INVALID, MISSING, NEXT, NO_CLICK,
};

const OTHER: &str = "plan-9d2c";

fn thing(said: serde_json::Value) -> Thing {
    serde_json::from_value(said).expect("the example is a thing")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<MirrorSet>()?;
    made.method::<MirrorList>()?;
    made.method::<MirrorRun>()?;
    made.method::<MirrorPause>()?;
    made.method::<MirrorDrop>()?;
    made.method::<MirrorShape>()?;
    super::aside::told::all(made)
}

impl Described for MirrorSet {
    const TEXT: Text = Text {
        summary: "Keeps things of Tisty and files outside it in step, in one way or both.",
        description: "Tisty watches both sides, puts them together and asks the person only for what clashes. All the mirrors are kept, or none, after one question that says both sides, the way and how many files. Outwards, only what the person wrote goes by itself: the rest waits for their yes, unless they loosened it for that mirror. Of a piece only its own words change: what was there and is not the mirror's is never written over, and once the piece goes all the rest stays. A document left with no words empties no file, and a file left with none empties no document. When a field or the title changes, the document goes to its new file and the old one is taken away, with a copy kept. Inwards it needs mirror.in, outwards mirror.out, mirror.obeyed too for texts another program reads and obeys, and mirror.runnable for what it runs and its settings. Tisty tells those by where each file ends up, every time it writes. It cannot know them all, so the question always shows the files.",
        result: "set",
        refusals: &[
            NO_CLICK,
            INVALID,
            MISSING,
            BARRED,
            (
                Refused::Unfit,
                "One of them cannot be kept, and nothing was: a path that leaves its place, a file that would need mirror.obeyed or mirror.runnable, one that takes no such piece, or one Tisty never touches. With a filter, such a file only waits.",
            ),
            (
                Refused::TooBig,
                "A file they would bring is larger than Tisty takes, or they say too much to be kept.",
            ),
            (
                Refused::Changed,
                "One of the mirrors, its place or what the plugin may do changed while the person looked, so nothing was kept.",
            ),
            (
                Refused::Full,
                "There are too many mirrors, or another one already keeps a file of these.",
            ),
        ],
        limits: &[("mirrors", MOST_AT_ONCE as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<MirrorsSet>> {
        vec![
            Example {
                name: "The documents of a folder, by what a field says",
                args: json!({ "mirrors": [{ "from": { "every": { "folder": ID, "fields": { "status": "ready" } } }, "to": [{ "place": "inbox", "path": "{status}/{title}.md" }], "way": "out" }] }),
                value: MirrorsSet {
                    answer: Outcome::Done,
                    mirrors: vec!["notes".to_owned()],
                    changes: vec![MirrorChange {
                        of: Some(thing(json!({ "doc": DOC }))),
                        to: thing(json!({ "place": "inbox", "file": "trip.md" })),
                        does: MirrorDoes::Create,
                    }],
                    more: false,
                },
            },
            Example {
                name: "What would change, with nothing written",
                args: json!({ "mirrors": [{ "from": { "things": [{ "doc": DOC }] }, "to": [{ "place": "inbox", "path": "settings.json", "part": { "kind": "key", "at": "notes.trip" } }], "way": "out" }], "try": true }),
                value: MirrorsSet {
                    answer: Outcome::Done,
                    mirrors: vec![],
                    changes: vec![MirrorChange {
                        of: Some(thing(json!({ "doc": DOC }))),
                        to: thing(json!({ "place": "inbox", "file": "settings.json" })),
                        does: MirrorDoes::Create,
                    }],
                    more: false,
                },
            },
            Example {
                name: "What a program wrote in its own files waits, and what the person writes goes at once",
                args: json!({ "mirrors": [{ "mirror": "drafts", "from": { "every": { "folder": ID } }, "to": [{ "place": "inbox", "path": "{title}.md", "takes": "body", "head": "<!-- Kept by Tisty -->\n" }], "way": "both", "asks": { "out": false, "in": true } }] }),
                value: MirrorsSet {
                    answer: Outcome::Done,
                    mirrors: vec!["drafts".to_owned()],
                    changes: vec![],
                    more: false,
                },
            },
            Example {
                name: "A folder of Tisty and one outside, where a new file becomes a document",
                args: json!({ "mirrors": [{ "from": { "things": [{ "folder": ID }] }, "to": [{ "place": "inbox", "path": "{title}.md" }], "way": "both", "new": true }] }),
                value: MirrorsSet {
                    answer: Outcome::Done,
                    mirrors: vec!["shared".to_owned()],
                    changes: vec![MirrorChange {
                        of: None,
                        to: thing(json!({ "place": "inbox", "file": "trip.md" })),
                        does: MirrorDoes::Create,
                    }],
                    more: false,
                },
            },
            Example {
                name: "A file that comes to Tisty, in the folder the person chooses",
                args: json!({ "mirrors": [{ "from": { "things": [{ "place": "inbox", "file": "log.md" }] }, "way": "in" }] }),
                value: MirrorsSet {
                    answer: Outcome::Done,
                    mirrors: vec!["log".to_owned()],
                    changes: vec![],
                    more: false,
                },
            },
        ]
    }
}

impl Described for MirrorList {
    const TEXT: Text = Text {
        summary: "Lists what the plugin's mirrors keep in step, and how each thing stands.",
        description: "Each comes with the worst of its files, why, and what can be done, in the person's language. How a file stands, when it changed and what was left behind are told only where the plugin has mirror.in or files.read. A mirror with nothing to keep is told too, on its own. One with no yes of the person on this computer, as one set on another, names the places that wait for it, and mirror.set asks for it again. When two documents go to one file, neither is written.",
        result: "mirrors",
        refusals: &[DENIED, INVALID, MISSING],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<MirrorCard>>> {
        vec![
            Example {
                name: "One that clashes",
                args: json!({ "of": { "doc": DOC } }),
                value: Listed::whole(vec![MirrorCard {
                    mirror: "notes".to_owned(),
                    of: Some(thing(json!({ "doc": DOC }))),
                    way: MirrorWay::Both,
                    state: MirrorState::ChangedBoth,
                    said: "It changed here and in the file.".to_owned(),
                    may: vec![MirrorMay::Review, MirrorMay::Pause, MirrorMay::Drop],
                    paused: vec![],
                    review: Some("r-41".to_owned()),
                    ends: vec![MirrorEnd {
                        to: thing(json!({ "place": "inbox", "file": "trip.md" })),
                        part: None,
                        state: MirrorState::ChangedBoth,
                        why: MirrorWhy::Both,
                        review: Some("r-41".to_owned()),
                        asks: None,
                        stopped: None,
                        against: None,
                        rivals: vec![],
                        changed_at: Some("2027-01-10T09:30:00Z".to_owned()),
                        said: "It changed here and in the file.".to_owned(),
                    }],
                }]),
            },
            Example {
                name: "A mirror of a folder with nothing in it",
                args: json!({ "mirror": "folder" }),
                value: Listed::whole(vec![MirrorCard {
                    mirror: "folder".to_owned(),
                    of: None,
                    way: MirrorWay::Out,
                    state: MirrorState::InStep,
                    said: "It has nothing to keep yet.".to_owned(),
                    may: vec![MirrorMay::Pause, MirrorMay::Drop],
                    paused: vec![],
                    review: None,
                    ends: vec![],
                }]),
            },
        ]
    }
}

impl Described for MirrorRun {
    const TEXT: Text = Text {
        summary: "Looks at the mirrors and brings them up to date now.",
        description: "Tisty already does it by itself soon after something changes, and this does what it would do and nothing else: what is paused stays paused, and what waits for the person goes on waiting and is told so. It is told of the plugin's own mirrors, or of the one and the thing it names. One round at a time, and one every two seconds.",
        result: "ran",
        refusals: &[DENIED, INVALID, MISSING, BUSY, FULL],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<MirrorRan>> {
        vec![Example {
            name: "All of them",
            args: json!({}),
            value: MirrorRan {
                answer: Outcome::Done,
                changes: vec![],
                more: false,
            },
        }]
    }
}

impl Described for MirrorPause {
    const TEXT: Text = Text {
        summary: "Pauses the plugin's mirrors on this computer, or goes on with them.",
        description: "A whole mirror, one thing of it, one of its places, or that thing there. To go on takes back the pause of that very thing and no other: one of a part of it stays. What the person paused only they let go on, and then it answers waiting. The person sees it in Settings, and may do the same there.",
        result: "paused",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            (
                Refused::Unfit,
                "It is a part of what is paused whole, so it goes on only with all of it.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "One of them",
            args: json!({ "mirror": "notes", "paused": true }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![],
                print: None,
                review: None,
            },
        }]
    }
}

impl Described for MirrorDrop {
    const TEXT: Text = Text {
        summary: "Undoes a mirror, takes some things out of it, or takes away the files of those or of one place, only if the person agrees.",
        description: "What it kept in Tisty stays, and so does a file somebody changed since Tisty wrote it. With of or place, the mirror goes on for all the rest. With remove, mirror.pause brings back what was let go. Without it, only the person does, in Settings: until then mirror.list shows it as paused by them, and a file that differs from its document by then clashes and is not written over. Several things are one question and go all or none: one that is missing, or that has a file that cannot go, refuses them all before the person is asked. A plugin that may not read those files is not told so: the person sees it, and it answers declined. Of anything else, the question says which files stay and why, and the answer does not.",
        result: "dropped",
        refusals: &[
            NO_CLICK,
            INVALID,
            MISSING,
            (
                Refused::Unfit,
                "The mirror only brings what its files say, so they are not its to take away. Or one of several things has a file that cannot go now, and none was taken.",
            ),
            CHANGED,
            BUSY,
        ],
        limits: &[("of", MOST_AT_ONCE as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![
            Example {
                name: "The files stay",
                args: json!({ "mirror": "notes" }),
                value: Settled {
                    answer: Outcome::Done,
                    things: vec![],
                    print: None,
                    review: None,
                },
            },
            Example {
                name: "One document leaves it and its file stays",
                args: json!({ "mirror": "notes", "of": { "doc": DOC } }),
                value: Settled {
                    answer: Outcome::Done,
                    things: vec![],
                    print: None,
                    review: None,
                },
            },
            Example {
                name: "The file of one document goes",
                args: json!({ "mirror": "notes", "of": { "doc": DOC }, "place": "inbox", "remove": true }),
                value: Settled {
                    answer: Outcome::Done,
                    things: vec![],
                    print: None,
                    review: None,
                },
            },
            Example {
                name: "The files of several documents go",
                args: json!({ "mirror": "notes", "of": [{ "doc": DOC }, { "doc": OTHER }], "remove": true }),
                value: Settled {
                    answer: Outcome::Done,
                    things: vec![],
                    print: None,
                    review: None,
                },
            },
        ]
    }
}

impl Described for MirrorShape {
    const TEXT: Text = Text {
        summary: "Turns a piece of a file into Markdown, or back.",
        description: "Only of a mirror that says shaped, for a format Tisty does not know. The plugin keeps nothing between two pieces: Tisty cuts, joins and keeps.",
        who: Who::Plugin,
        result: "shaped",
        refusals: &[(
            Refused::Unfit,
            "The plugin does not know what to do with the piece. data.reason says why, for the person.",
        )],
        limits: &[
            ("timeoutMs", SHAPED_WITHIN_MS),
            ("textCharacters", LONGEST_SHAPED as u64),
            ("items", MOST_SHAPED as u64),
            ("keyCharacters", LONGEST_SHAPED_KEY as u64),
        ],
        ..NEXT
    };

    fn examples() -> Vec<Example<Shaped>> {
        vec![Example {
            name: "One line of a log",
            args: json!({ "mirror": "notes", "of": { "place": "inbox", "file": "log.jsonl" }, "text": "{\"said\":\"Hello\"}", "into": "markdown" }),
            value: Shaped {
                items: vec![ShapedOne {
                    key: None,
                    text: "Hello".to_owned(),
                    fields: crate::calls::things::Named(std::collections::BTreeMap::new()),
                }],
            },
        }]
    }
}
