use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text, Who};
use crate::calls::docs::DRAWN_WITHIN_MS;
use crate::calls::things::Outcome;
use crate::calls::things::told::{INVALID, NEXT, NO_CLICK};

const SAID: &str = "Buy [stamps](https://example.org/stamps)";

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<TextsDraw>()?;
    made.method::<TextsOpenLink>()?;
    Ok(())
}

impl Described for TextsDraw {
    const TEXT: Text = Text {
        summary: "Draws a Markdown text the plugin already has, with no document behind it.",
        description: "The same HTML docs.draw gives, to be seen with words.css of the sdk: its formulas as MathML, its code in color and its diagrams drawn, in the light or dark Tisty wears now. What the text names is never opened, whether it is there or not: a document, a task, a file, a picture or a sound is a link with the words written in the text, a widget is its code, and nothing is asked of the internet. Put it on the page as it comes. A text said little by little is drawn whole again each time. htmlCharacters counts the characters of the HTML before its diagrams are drawn, so what arrives may be longer.",
        result: "drawn",
        refusals: &[
            INVALID,
            (
                Refused::TooBig,
                "What the text draws is more than Tisty hands over: give it in parts.",
            ),
        ],
        limits: &[
            ("textCharacters", LONGEST_LOOSE as u64),
            ("htmlCharacters", MOST_DRAWN_CHARACTERS as u64),
            ("timeoutMs", DRAWN_WITHIN_MS),
        ],
        ..NEXT
    };

    fn examples() -> Vec<Example<TextDrawn>> {
        vec![Example {
            name: "An answer with a link",
            args: json!({ "text": SAID }),
            value: TextDrawn {
                html: "<p>Buy <a data-link=\"4\" role=\"link\" tabindex=\"0\">stamps</a></p>"
                    .to_owned(),
            },
        }]
    }
}

impl Described for TextsOpenLink {
    const TEXT: Text = Text {
        summary: "Opens one link of a text texts.draw drew, by its number.",
        description: "Once for a click or a key in the frame that asks, within a second. An address of the internet or of mail is shown whole to the person first, each time, and they say whether it opens. A document, a task or a file opens only when the plugin already reaches it, and the answer is the same when it does not.",
        who: Who::Window,
        result: "opened",
        refusals: &[
            NO_CLICK,
            INVALID,
            (
                Refused::Missing,
                "No link of the text has that number, or it leads nowhere Tisty opens.",
            ),
            (Refused::Busy, "Another question is in front of the person."),
        ],
        limits: &[("textCharacters", LONGEST_LOOSE as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<Opened>> {
        vec![Example {
            name: "A link was pressed",
            args: json!({ "text": SAID, "link": 4 }),
            value: Opened {
                answer: Outcome::Done,
            },
        }]
    }
}
