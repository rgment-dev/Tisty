use tisty_core::api::mcp::agent::veils_in;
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

const VEIL: &str = "••••••••";

/// The text with its secrets under a veil that leaves each line its place in the header.
pub fn covered(text: &str) -> String {
    let veils = veils_in(text);
    let lines = text.split('\n').map(|line| {
        match veils.contains_key(line.strip_suffix('\r').unwrap_or(line)) {
            true => veiled(line),
            false => line.to_owned(),
        }
    });
    lines.collect::<Vec<_>>().join("\n")
}

fn veiled(line: &str) -> String {
    let flat = line.trim_start();
    let inset = &line[..line.len() - flat.len()];
    if flat.starts_with("- ") {
        return format!("{inset}- {VEIL}");
    }
    match flat.split_once(':') {
        Some((key, _)) if veils_in(key).is_empty() => format!("{inset}{key}: {VEIL}"),
        Some(_) => format!("{inset}{VEIL}: {VEIL}"),
        None => format!("{inset}{VEIL}"),
    }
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
