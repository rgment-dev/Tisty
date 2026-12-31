use tisty_core::api::links::brainstorm::IDEA_AT_MOST;

use crate::mcp::kept::refused::Refused;

const IDEAS_AT_ONCE: usize = 50;

pub(super) fn ideas_in(said: &str) -> Result<Vec<String>, Refused> {
    let mut each = Vec::new();
    let said = said.replace('\r', "");
    let paragraphs: Vec<Vec<&str>> = said
        .split("\n\n")
        .map(|paragraph| {
            paragraph
                .lines()
                .map(str::trim)
                .filter(|one| !one.is_empty())
                .collect()
        })
        .collect();
    // A number and a dot open a list only with items to count, unlike «1984. Read it again».
    let a_list = |lines: &[&str]| {
        lines.iter().all(|one| listed(one).is_some())
            && (lines.len() > 1 || lines.first().is_some_and(|one| bulleted(one)))
    };
    for (at, lines) in paragraphs.iter().enumerate() {
        if lines
            .iter()
            .any(|line| headed(line) || tisty_markdown::idea_words(line).is_some())
        {
            return Err(Refused::Tool(
                "each idea's `> [!IDEA]` line, with the minute it came and its colour, is Tisty's \
                 to write, and a heading has no place on the Ideas sheet. Send the ideas alone: one per \
                 paragraph, or one per item of a list. Nothing was written."
                    .into(),
            ));
        }
        // A line that opens a list with a colon only says what the ideas under it are.
        let intro = lines
            .first()
            .is_some_and(|line| line.ends_with(':') && listed(line).is_none());
        let items = |from: usize| lines[from..].iter().filter_map(|line| listed(line));
        if a_list(lines) {
            each.extend(items(0).map(str::to_string));
        } else if intro && lines.len() > 1 && lines[1..].iter().all(|line| listed(line).is_some()) {
            each.extend(items(1).map(str::to_string));
        } else if !(intro
            && lines.len() == 1
            && paragraphs.get(at + 1).is_some_and(|next| a_list(next)))
            && !lines.is_empty()
        {
            each.push(lines.join("\n"));
        }
    }
    let mut each: Vec<String> = each.into_iter().map(quotes_dropped).collect();
    each.retain(|one| !one.is_empty());
    if each.is_empty() {
        return Err(Refused::Tool(
            "there is no idea in that `content`. Nothing was written.".into(),
        ));
    }
    if each.len() > IDEAS_AT_ONCE {
        return Err(Refused::Tool(format!(
            "{} ideas is more than the {IDEAS_AT_ONCE} one call takes. Send them in rounds. \
             Nothing was written.",
            each.len()
        )));
    }
    let long: Vec<String> = each
        .iter()
        .filter(|one| one.chars().count() > IDEA_AT_MOST)
        .map(|one| {
            format!(
                "«{}…» ({})",
                one.chars().take(40).collect::<String>(),
                one.chars().count()
            )
        })
        .collect();
    if !long.is_empty() {
        return Err(Refused::Tool(format!(
            "an idea fits in {IDEA_AT_MOST} characters, as in the window, and these are longer: \
             {}. Say each in fewer words, or keep the longer thought in a document of its own. \
             Nothing was written.",
            long.join(", ")
        )));
    }
    Ok(each)
}

fn headed(line: &str) -> bool {
    let hashes = line.chars().take_while(|one| *one == '#').count();
    (1..=6).contains(&hashes)
        && line[hashes..]
            .chars()
            .next()
            .is_none_or(char::is_whitespace)
}

const BULLETS: [&str; 3] = ["- ", "* ", "+ "];

fn listed(line: &str) -> Option<&str> {
    let rest = BULLETS
        .iter()
        .find_map(|mark| line.strip_prefix(mark))
        .or_else(|| {
            let (number, rest) = line.split_once(". ")?;
            number.chars().all(|c| c.is_ascii_digit()).then_some(rest)
        })?;
    let rest = ["[ ] ", "[x] ", "[X] "]
        .iter()
        .find_map(|box_| rest.strip_prefix(box_))
        .unwrap_or(rest);
    Some(rest.trim())
}

fn bulleted(line: &str) -> bool {
    BULLETS.iter().any(|mark| line.starts_with(mark))
}

// An idea is sent as words: a quote's marks would quote it twice on its note.
fn quotes_dropped(idea: String) -> String {
    idea.lines()
        .map(|line| line.trim_start_matches('>').trim_start())
        .collect::<Vec<_>>()
        .join("\n")
}
