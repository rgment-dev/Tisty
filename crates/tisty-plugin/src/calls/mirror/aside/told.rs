use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{AT, BARRED, DENIED, FULL, INVALID, MISSING, NEXT, NO_CLICK};

const ASIDE: &str = "01JH2Z8Q4W3N7RV5KX0M9TCDEF";
const SAYS: &str = "{ \"run\": \"lint --token [covered 1]\" }";

const UNAPPROVED: (Refused, &str) = (
    Refused::Unapproved,
    "The person gave that place for something else, and not to be written in.",
);
const STOPPED: (Refused, &str) = (
    Refused::NotRunning,
    "It is in a Linux distribution that is not running, and Tisty does not start it.",
);
const IN_A_CLOUD: (Refused, &str) = (
    Refused::Behind,
    "It is only in a cloud, and has not come down to this computer.",
);

fn file() -> Thing {
    serde_json::from_value(json!({ "place": "inbox", "file": "settings.json" }))
        .expect("the example is a thing")
}

fn part() -> AsidePart {
    serde_json::from_value(json!({ "kind": "item", "at": "steps.before" }))
        .expect("the example is a part")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<FilesSetAside>()?;
    made.method::<FilesPutBack>()?;
    made.method::<FilesForgetAside>()?;
    made.method::<FilesListAside>()?;
    Ok(())
}

impl Described for FilesSetAside {
    const TEXT: Text = Text {
        summary: "Takes out of a file a line or an item of a list the person wrote, and keeps it to give it back.",
        description: "The person is always asked first, over the exact change. Nothing else in the file changes, its comments included. The piece is kept on this computer alone, where no plugin reads it, and the person can give it back in Settings even without the plugin. It needs mirror.runnable for a file another program runs and for its settings, or mirror.obeyed for a text it obeys. What a mirror of Tisty put there is taken away with mirror.drop.",
        result: "aside",
        refusals: &[
            NO_CLICK,
            INVALID,
            UNAPPROVED,
            MISSING,
            BARRED,
            STOPPED,
            IN_A_CLOUD,
            (
                Refused::Unfit,
                "It cannot be set aside: the file has that piece more than once, a mirror put it there, it connects a server to an assistant, or the file is of no form Tisty can change by pieces.",
            ),
            (
                Refused::Changed,
                "The piece is not in the file any more, or the file changed while the person looked, so nothing was written.",
            ),
            FULL,
        ],
        limits: &[
            ("saysCharacters", LONGEST_SAYS as u64),
            ("aside", MOST_ASIDE as u64),
        ],
        ..NEXT
    };

    fn examples() -> Vec<Example<FileSetAside>> {
        let args = json!({ "of": { "place": "inbox", "file": "settings.json" }, "part": part(), "says": SAYS });
        vec![
            Example {
                name: "An item of a list",
                args: args.clone(),
                value: FileSetAside {
                    answer: Outcome::Done,
                    aside: Some(ASIDE.to_owned()),
                },
            },
            Example {
                name: "The person said no",
                args,
                value: FileSetAside {
                    answer: Outcome::Declined,
                    aside: None,
                },
            },
        ]
    }
}

impl Described for FilesPutBack {
    const TEXT: Text = Text {
        summary: "Gives back to its file a piece that files.setAside took out.",
        description: "The person is always asked first, over the exact change. When nothing else wrote in the file, it is left byte by byte as it was. When its place changed, they see where the piece would go now. When the file says it again already, nobody is asked, nothing is written, and it is set aside no more. It needs the permission setting it aside needed.",
        result: "back",
        refusals: &[
            NO_CLICK,
            INVALID,
            UNAPPROVED,
            MISSING,
            BARRED,
            STOPPED,
            IN_A_CLOUD,
            (
                Refused::Unfit,
                "A mirror of Tisty put one like it there, it connects a server to an assistant, or the file cannot take it as it is now.",
            ),
            (
                Refused::Changed,
                "The file changed while the person looked, so nothing was written.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "An item of a list",
            args: json!({ "aside": ASIDE }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![file()],
                print: None,
                review: None,
            },
        }]
    }
}

impl Described for FilesForgetAside {
    const TEXT: Text = Text {
        summary: "Stops keeping a piece that files.setAside took out, without giving it back to its file.",
        description: "The person is always asked first, over the whole piece with its passwords and keys covered, because after a yes Tisty cannot put it back. The file is neither read nor written, so it works when the file or its place is gone. A piece its file says again needs no question: files.putBack lets it go. It needs the permission setting it aside needed.",
        result: "forgotten",
        refusals: &[
            NO_CLICK,
            INVALID,
            MISSING,
            (
                Refused::Unfit,
                "Tisty cannot show the piece with its passwords and keys covered, so it does not ask.",
            ),
            (
                Refused::Changed,
                "The plugin, or what it may do, changed while the person looked, so the piece is still kept.",
            ),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "A piece whose file is gone",
            args: json!({ "aside": ASIDE }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![file()],
                print: None,
                review: None,
            },
        }]
    }
}

impl Described for FilesListAside {
    const TEXT: Text = Text {
        summary: "Lists the pieces the plugin set aside on this computer that are not back yet.",
        description: "Only its own, the oldest first, in pages. What each one says comes only with files.read and in a place the person lets the plugin read.",
        result: "aside",
        refusals: &[DENIED, INVALID],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<AsideCard>>> {
        vec![Example {
            name: "One the plugin may read",
            args: json!({}),
            value: Listed::whole(vec![AsideCard {
                aside: ASIDE.to_owned(),
                of: file(),
                part: part(),
                says: Some(SAYS.to_owned()),
                aside_at: AT.to_owned(),
                aside_said: "yesterday at 9:30".to_owned(),
            }]),
        }]
    }
}
