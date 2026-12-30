use tisty_markdown::front::{self, Put};
use tisty_plugin::calls::things::{FieldRead, FieldsRead};

/// What the header at the top of a text says, or nothing when it is past what Tisty reads.
pub fn of(text: &str) -> Option<FieldsRead> {
    let all = front::written(text)?.into_iter();
    Some(FieldsRead(all.map(|(key, put)| (key, read(put))).collect()))
}

/// The same of the header the words under that one begin with, when they begin with one.
pub fn in_the_words(text: &str) -> Option<FieldsRead> {
    of(&text[front::inner(text)?..])
}

fn read(put: Put) -> FieldRead {
    match put {
        Put::Bare(one) => match one.parse() {
            Ok(number) => FieldRead::Number(number),
            Err(_) => FieldRead::Yes(one == "true"),
        },
        Put::Words(words) => FieldRead::Words(words),
        Put::Several(all) => FieldRead::Several(all),
    }
}

#[cfg(test)]
#[path = "plugin_bridge_fields_test.rs"]
mod tests;
