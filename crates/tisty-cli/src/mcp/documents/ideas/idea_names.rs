use tisty_core::api::links::brainstorm;

pub(super) fn named_idea(which: &str) -> Option<(&str, &str)> {
    which
        .split_once('#')
        .map(|(doc, heading)| (doc.trim(), bare_heading(heading)))
}

fn bare_heading(heading: &str) -> &str {
    brainstorm::heading_named(heading)
}

pub(in crate::mcp) fn names_an_idea(which: &str) -> bool {
    named_idea(which).is_some()
}
