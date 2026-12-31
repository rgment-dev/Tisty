use tisty_core::State;
use tisty_core::api::links::refs;

use super::named::named_all;

pub(in crate::mcp) fn left_loose(
    state: &State,
    which: &str,
    was: &str,
    whole: &str,
) -> Vec<String> {
    let before = refs::papers(was);
    let after = refs::papers(whole);
    let Some(kept) = state.docs.values().find(|one| one.file == which) else {
        return Vec::new();
    };
    state
        .pages_of(kept.id)
        .into_iter()
        .map(|one| one.file.clone())
        .filter(|file| before.contains(file) && !after.contains(file))
        .collect()
}

pub(in crate::mcp) fn named_twice(state: &State, which: &str, whole: &str) -> Vec<String> {
    let Some(kept) = state.docs.values().find(|one| one.file == which) else {
        return Vec::new();
    };
    let lines = refs::paper_lines(whole);
    state
        .pages_of(kept.id)
        .into_iter()
        .map(|one| one.file.clone())
        .filter(|file| lines.iter().filter(|(one, _)| one == file).count() > 1)
        .collect()
}

pub(in crate::mcp) fn twice_words(state: &State, twice: &[String]) -> String {
    if twice.is_empty() {
        return String::new();
    }
    let (names, reads) = match twice.len() {
        1 => ("the line naming", "it is read where it is named first"),
        _ => ("the lines naming", "each is read where it is named first"),
    };
    format!(
        " Now {names} {} stands in more than one place, and {reads}, so the later one draws a \
         way in that leads nowhere new. Take it out with another `doc_edit` (`mode: \"patch\"`).",
        named_all(state, twice)
    )
}

pub(in crate::mcp) fn loose_words(state: &State, loose: &[String]) -> String {
    if loose.is_empty() {
        return String::new();
    }
    let (took, still, put) = match loose.len() {
        1 => (
            "the line that named",
            "it is still a page",
            "its line where it belongs",
        ),
        _ => (
            "the lines that named",
            "they are still pages",
            "their lines where they belong",
        ),
    };
    format!(
        " It also took out {took} {}: nothing in this document points there now, though {still} \
         of it. If you are moving {}, write {put} with another `doc_edit` (`mode: \"patch\"`), \
         or put {} in place with `doc_organize` (`action: \"add_page\"`) and `after`. If the cut \
         was a mistake, `doc_edit` (`mode: \"restore\"`) puts the passage back as it was.",
        named_all(state, loose),
        match loose.len() {
            1 => "it",
            _ => "them",
        },
        match loose.len() {
            1 => "it",
            _ => "each",
        }
    )
}
