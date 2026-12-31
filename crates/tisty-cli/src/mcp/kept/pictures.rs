use serde_json::{Value, json};

pub(in crate::mcp) const MAYBE_SHOWN: usize = 5;
pub(in crate::mcp) const SAID_SHOWN: usize = 3;

pub(in crate::mcp) fn pictures_asked(unshown: &[String], fix: &str) -> Value {
    let named: Vec<String> = unshown
        .iter()
        .take(SAID_SHOWN)
        .map(|one| format!("{one:?}"))
        .collect();
    let said = format!(
        "What does {}{} show? The words in a picture's brackets are all an agent or a screen \
         reader knows of it, and a file's name says nothing: {fix}.",
        named.join(", "),
        more(unshown.len(), SAID_SHOWN)
    );
    let pictures: Vec<&String> = unshown.iter().take(MAYBE_SHOWN).collect();
    json!({ "pictures": pictures, "said": said })
}

pub(in crate::mcp) fn more(all: usize, shown: usize) -> String {
    match all.saturating_sub(shown) {
        0 => String::new(),
        left => format!(" and {left} more"),
    }
}
