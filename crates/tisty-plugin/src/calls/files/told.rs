use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{AT, BARRED, DENIED, DOC, FULL, INVALID, MISSING, NEXT, NO_CLICK};

const UNAPPROVED: (Refused, &str) = (
    Refused::Unapproved,
    "The person gave that place for something else, and not to be read.",
);
const STOPPED: (Refused, &str) = (
    Refused::NotRunning,
    "It is in a Linux distribution that is not running, and Tisty does not start it.",
);

const SWAPPED: (Refused, &str) = (
    Refused::Changed,
    "It, or what the person lets the plugin read there, changed while it was looked at.",
);

fn thing(said: serde_json::Value) -> Thing {
    serde_json::from_value(said).expect("the example is a thing")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<PlacesAsk>()?;
    made.method::<PlacesList>()?;
    made.method::<FilesList>()?;
    made.method::<FilesRead>()?;
    made.method::<FilesAdd>()?;
    Ok(())
}

const UNLOOKED: (Refused, &str) = (
    Refused::Busy,
    "Tisty has not yet looked at what each document uses. Ask again in a few seconds.",
);

impl Described for PlacesAsk {
    const TEXT: Text = Text {
        summary: "Asks the person for files or a folder outside Tisty.",
        description: "Choosing is giving: there is no second question, and the picker says what the plugin will do there. The plugin gets a name for each, never where it is.",
        result: "chosen",
        refusals: &[
            NO_CLICK,
            INVALID,
            (Refused::Missing, "The plugin has no such place."),
            (
                Refused::Changed,
                "The plugin, or what it may do, changed while the person looked, so no place was given.",
            ),
        ],
        limits: &[("suggestedMost", MOST_SUGGESTED as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<PlacesChosen>> {
        vec![
            Example {
                name: "A folder to read and to write in",
                args: json!({ "kind": "folder", "uses": ["read", "out"], "suggest": [{ "place": "inbox", "at": "{home}/Notes" }] }),
                value: PlacesChosen {
                    answer: Outcome::Done,
                    items: vec![PlaceCard {
                        place: "inbox".to_owned(),
                        title: "Notes".to_owned(),
                        kind: PlaceKind::Folder,
                        uses: vec![PlaceUse::Read, PlaceUse::Out],
                        once: false,
                        state: PlaceState::Ready,
                        suggested: Some("inbox".to_owned()),
                        distro: None,
                    }],
                },
            },
            Example {
                name: "The person said no",
                args: json!({ "kind": "files", "uses": ["read"], "once": true, "endings": ["ics"] }),
                value: PlacesChosen {
                    answer: Outcome::Declined,
                    items: vec![],
                },
            },
        ]
    }
}

impl Described for PlacesList {
    const TEXT: Text = Text {
        summary: "Lists the places outside Tisty the person chose for the plugin.",
        description: "Each says how it stands on this computer now: one whose folder is gone, or whose Linux distribution is not running, comes too.",
        result: "places",
        refusals: &[INVALID],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<PlaceCard>>> {
        vec![Example {
            name: "One whose folder is not there",
            args: json!({}),
            value: Listed::whole(vec![PlaceCard {
                place: "inbox".to_owned(),
                title: "Notes".to_owned(),
                kind: PlaceKind::Folder,
                uses: vec![PlaceUse::Read],
                once: false,
                state: PlaceState::Missing,
                suggested: Some("inbox".to_owned()),
                distro: None,
            }]),
        }]
    }
}

impl Described for FilesList {
    const TEXT: Text = Text {
        summary: "Lists the files of a place, a document, a task or a folder.",
        description: "Those of a place need files.read, or files.pick when it is files chosen for once, and those kept inside Tisty need files.attached. What a link leads out to, what keeps passwords or keys and what the system asks the person about are left out. A page may come with fewer files, even none, and still have a next. A file kept inside Tisty that is also used by something the person hid from plugins, a locked document or a private one without its permission, is hidden with it. A file just put in a document takes a few seconds to be told, and the call waits while Tisty has not yet looked at what each document uses. Sizes, dates and types come in the person's language too.",
        result: "files",
        refusals: &[
            DENIED,
            INVALID,
            UNAPPROVED,
            MISSING,
            BARRED,
            STOPPED,
            SWAPPED,
            (
                Refused::Unfit,
                "It is where a program keeps passwords or keys, or it lies outside the place by a link.",
            ),
        ],
        limits: &[("itemsAtOnce", MOST_LISTED as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<FileCard>>> {
        vec![Example {
            name: "The files of a document",
            args: json!({ "of": { "doc": DOC } }),
            value: Listed::whole(vec![FileCard {
                of: thing(json!({ "attached": "attachments/map-1a2b3c4d.png" })),
                name: "map.png".to_owned(),
                media: "image/png".to_owned(),
                media_said: "PNG image".to_owned(),
                bytes: 48_211,
                size_said: "48 KB".to_owned(),
                changed_at: Some(AT.to_owned()),
                changed_said: Some("today 09:30".to_owned()),
            }]),
        }]
    }
}

impl Described for FilesRead {
    const TEXT: Text = Text {
        summary: "Reads a file, in the form the plugin asks for.",
        description: "Tisty knows the formats, so the plugin does not. A file of a place needs files.read, or files.pick when it is files chosen for once; one kept inside Tisty needs files.attached for a preview and files.attached-content for the rest, and is hidden with anything that uses it and the person hid from plugins. Passwords and keys come covered, and veiled counts them. With secrets.pass the person is asked, however long they take, whether they come covered, are left out or come as they are, and what they say holds for that file while the page stays open and the file does not change, unless they choose to keep it for longer: once they come as they are, veiled no longer counts them. It covers what it knows, and a password made of common words may still show. The name of a file kept inside Tisty holds a short print of all it says, so a very weak password that is the only thing covered could be guessed from it. The print tells whether that file changed on this computer, and serves for nothing else. Bytes that read as text come covered too, and a file that mixes two ways to write letters is refused when one of them would uncover something.",
        result: "file",
        refusals: &[
            DENIED,
            INVALID,
            UNAPPROVED,
            MISSING,
            BARRED,
            STOPPED,
            (
                Refused::Behind,
                "It is only in a cloud, and has not come down to this computer.",
            ),
            (
                Refused::Unfit,
                "It does not come in that form, it is where a program keeps passwords or keys, or it lies outside the place by a link.",
            ),
            (
                Refused::TooBig,
                "It is larger than Tisty reads in that form, or it would open into far more than it is.",
            ),
            SWAPPED,
            UNLOOKED,
            (
                Refused::Declined,
                "It holds a password or a key, and the person chose to leave it out.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<FileRead>> {
        vec![
            Example {
                name: "A calendar",
                args: json!({ "of": { "place": "inbox", "file": "2026/trip.ics" }, "form": "events" }),
                value: FileRead {
                    of: thing(json!({ "place": "inbox", "file": "2026/trip.ics" })),
                    content: FileContent::Events {
                        items: vec![FileEvent {
                            id: "trip-1".to_owned(),
                            title: "Flight to Lima".to_owned(),
                            starts_at: "2026-12-21T09:30".to_owned(),
                            ends_at: Some("2026-12-21T13:10".to_owned()),
                            location: None,
                            text: None,
                        }],
                    },
                    print: "9f2c".to_owned(),
                    veiled: 0,
                    unchecked: false,
                    next: None,
                },
            },
            Example {
                name: "Words with a key covered",
                args: json!({ "of": { "place": "inbox", "file": "setup.md" }, "form": "text" }),
                value: FileRead {
                    of: thing(json!({ "place": "inbox", "file": "setup.md" })),
                    content: FileContent::Text {
                        text: "API_KEY=[covered 1]".to_owned(),
                    },
                    print: "77ab".to_owned(),
                    veiled: 1,
                    unchecked: false,
                    next: None,
                },
            },
        ]
    }
}

impl Described for FilesAdd {
    const TEXT: Text = Text {
        summary: "Keeps a file inside Tisty, and tells how to show it in a document.",
        description: "The person is told, with a way to undo it while nothing uses it. It is in no document until something writes what cite says. The same bytes the plugin brought before, or already sees, are not kept twice, and then nobody is told.",
        result: "added",
        refusals: &[
            DENIED,
            (
                Refused::Invalid,
                "The name or what it holds is missing or not well formed, both from and bytes come, or the name ends otherwise than the file of the place.",
            ),
            UNAPPROVED,
            MISSING,
            BARRED,
            STOPPED,
            (
                Refused::Behind,
                "The file of the place is only in a cloud, or another computer of the person has a newer Tisty.",
            ),
            SWAPPED,
            (
                Refused::Unfit,
                "It is where a program keeps passwords or keys, it is a file of variables, it lies outside the place by a link, or from is neither words nor a file of a place.",
            ),
            (Refused::TooBig, "It is larger than 25 MiB."),
            FULL,
        ],
        limits: &[
            ("bytesCharacters", LONGEST_BYTES as u64),
            ("bytes", LARGEST_ADDED),
            ("filesADay", MOST_ADDED_A_DAY as u64),
            ("bytesADay", BYTES_ADDED_A_DAY),
        ],
        ..NEXT
    };

    fn examples() -> Vec<Example<FileAdded>> {
        vec![Example {
            name: "A short text",
            args: json!({ "name": "list.txt", "from": { "text": "Bread" } }),
            value: FileAdded {
                answer: Outcome::Done,
                things: vec![thing(
                    json!({ "attached": "attachments/list-9c56a1f0b27e4d38.txt" }),
                )],
                cite: Some("![list.txt](list-9c56a1f0b27e4d38.txt)".to_owned()),
            },
        }]
    }
}
