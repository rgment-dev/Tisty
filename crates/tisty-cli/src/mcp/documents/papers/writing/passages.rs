use tisty_core::api::documents::docs;

/// Added under a heading means at the end of what that heading holds, not just below its line.
pub(super) fn under_a_heading(was: &str, under: &str, body: &str) -> Result<String, String> {
    let all = docs::headings(was);
    let hit = docs::sections_titled(was, under);

    let at = match hit.as_slice() {
        [one] => *one,
        [] => {
            return Err(match all.is_empty() {
                true => format!(
                    "this document has no headings at all, so there is no {under:?} to add under. \
                     Leave `under` out and it goes at the end."
                ),
                false => format!(
                    "no heading here reads {under:?}. These do:\n\n{}",
                    said_outline(was)
                ),
            });
        }
        many => {
            return Err(format!(
                "{} headings read {under:?}, and Tisty will not choose for you: lines {}. Name a \
                 `section` with `doc_edit` (`mode: \"patch\"`) instead.",
                many.len(),
                many.iter()
                    .map(|at| all[*at].0.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    };

    let (_, to) = docs::section_lines(was, at).ok_or("that heading went missing".to_string())?;
    let last = was.lines().count().max(1);
    let held = docs::lines_between(was, 1, to);
    let rest = docs::lines_between(was, to + 1, last);
    if !holds_together(was, &held, &rest) {
        return Err(
            "that heading could not be cut out cleanly, so nothing was added. Read the document \
             again and add under a heading its card from `workspace_read` (`view: \"card\"`) names."
                .to_string(),
        );
    }
    let ending = match was.contains("\r\n") {
        true => "\r\n",
        false => "\n",
    };
    let body = body
        .trim_end_matches('\n')
        .replace("\r\n", "\n")
        .replace('\n', ending);
    let list_goes_on = held
        .lines()
        .rev()
        .find(|one| !one.trim().is_empty())
        .is_some_and(an_item)
        && body
            .lines()
            .find(|one| !one.trim().is_empty())
            .is_some_and(an_item);
    match list_goes_on {
        true => Ok(format!(
            "{}{ending}{body}{ending}{rest}",
            held.trim_end_matches(['\r', '\n'])
        )),
        false => Ok(format!("{held}{ending}{body}{ending}{rest}")),
    }
}

fn heading_level(line: &str) -> Option<usize> {
    let marks = line.chars().take_while(|mark| *mark == '#').count();
    ((1..=6).contains(&marks) && line[marks..].starts_with([' ', '\t'])).then_some(marks)
}

// Only a heading as high as the section's own takes its place; a deeper one goes under it.
pub(in crate::mcp) fn takes_the_heading_s_place(new: &str, heading: &str) -> bool {
    let own = heading_level(heading).unwrap_or(1);
    new.lines()
        .find(|one| !one.trim().is_empty())
        .and_then(heading_level)
        .is_some_and(|level| level <= own)
}

pub(super) fn first_title(new: &str) -> Option<String> {
    let line = new.lines().find(|one| !one.trim().is_empty())?;
    let marks = heading_level(line)?;
    Some(line[marks..].trim().to_string())
}

fn an_item(line: &str) -> bool {
    let line = line.trim_start();
    if ["- ", "* ", "+ "].iter().any(|mark| line.starts_with(mark)) {
        return true;
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && (line[digits..].starts_with(". ") || line[digits..].starts_with(") "))
}

pub(in super::super) fn where_over(body: &str, old: &str) -> Vec<usize> {
    let first = match old.lines().find(|one| !one.trim().is_empty()) {
        Some(one) => one,
        None => return Vec::new(),
    };
    body.lines()
        .enumerate()
        .filter(|(_, line)| line.contains(first))
        .map(|(n, _)| n + 1)
        .collect()
}

/// The head and the tail of a splice are cut from the same document, so together they can never
/// be longer than it was. They were, once, and the document came back with a second copy of itself
/// pasted behind the edit.
pub(super) fn holds_together(body: &str, head: &str, tail: &str) -> bool {
    head.len() + tail.len() <= body.len()
}

/// The outline as a person would read it aloud, not as JSON.
pub(super) fn said_outline(body: &str) -> String {
    docs::outlined(body)
        .iter()
        .map(|one| {
            format!(
                "{}{}  ·  lines {}-{}, {} chars",
                "  ".repeat(one.level - 1),
                one.title,
                one.line,
                one.to,
                one.chars
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
