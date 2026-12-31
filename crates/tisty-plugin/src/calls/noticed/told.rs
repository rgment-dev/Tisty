use serde_json::json;

use super::*;
use crate::calls::contract::{Described, Example, Made, Text, Who};
use crate::calls::things::told::NEXT;

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<PlacesChanged>()?;
    Ok(())
}

impl Described for PlacesChanged {
    const TEXT: Text = Text {
        summary: "Tells the plugin that something may have changed in a folder the person gave it.",
        description: "It never says what: read the place again. files.hear is not enough: it is for folders given for good to be read, so without files.read too nothing is ever told. With no page open, Tisty opens the one out of sight. Many changes come as one, seconds after the last, and a folder that never rests is told minutes apart. It comes once as well each time Tisty starts to listen, since it may have changed before. On a network, on another disk or in a Linux distribution it may take half a minute or more, and one that is not running is left alone. A file where a program keeps passwords or keys is never told of. On Windows the folders above one it listens to cannot be renamed meanwhile.",
        who: Who::Plugin,
        result: "nothing",
        refusals: &[],
        limits: &[
            ("timeoutMs", HEARD_WITHIN_MS),
            ("placesHeard", MOST_HEARD as u64),
        ],
        ..NEXT
    };
    const ALSO: &'static [&'static str] = &["files.read"];

    fn examples() -> Vec<Example<()>> {
        vec![Example {
            name: "A folder of notes",
            args: json!({ "place": "inbox" }),
            value: (),
        }]
    }
}
