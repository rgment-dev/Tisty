use tisty_core::State;
use tisty_core::api::links::brainstorm::{self, IDEA_AT_MOST};
use tisty_core::event::Idea;

use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::sights::is_sheet;

pub(in crate::mcp) fn keeps_every_idea(
    state: &State,
    which: &str,
    before: &str,
    after: &str,
) -> Result<(), Refused> {
    if !is_sheet(before) {
        return match is_sheet(after) {
            true => Err(Refused::Tool(format!(
                "`brainstorm: on` would turn {} into an Ideas sheet, and a sheet is only ever \
                 made new with `doc_create`, as `workspace_help` (`kind: \"rules\"`, `topic: \
                 \"ideas\"`) says. Leave that line out. Nothing was written.",
                doc_named(state, which)
            ))),
            false => Ok(()),
        };
    }
    let named = doc_named(state, which);
    if !is_sheet(after) {
        return Err(Refused::Tool(format!(
            "{named} is the person's Ideas sheet, and `brainstorm: on` in its properties is what \
             makes it so. Keep that line. Nothing was written."
        )));
    }
    let marks: Vec<&Idea> = state
        .docs
        .values()
        .find(|one| one.file == which)
        .map(|kept| kept.ideas_flagged.iter().map(|one| &one.idea).collect())
        .unwrap_or_default();
    let mut left: Vec<Idea> = brainstorm::ideas_on(after);
    let mut lost: Vec<Idea> = Vec::new();
    for one in brainstorm::ideas_on(before) {
        let kept_whole = left.iter().position(|kept| *kept == one);
        let reworded = || {
            left.iter().position(|kept| {
                kept.heading == one.heading && (one.text.is_empty() || !kept.text.is_empty())
            })
        };
        if kept_whole.is_none() && marks.contains(&&one) {
            return Err(Refused::Tool(format!(
                "«{}» on {named} carries a mark waiting for the person, and its words stay as \
                 they are until they take it. Nothing was written.",
                one.text
            )));
        }
        match kept_whole.or_else(reworded) {
            Some(at) => {
                left.remove(at);
            }
            None => lost.push(one),
        }
    }
    if let Some(gone) = lost.first() {
        return Err(Refused::Tool(format!(
            "{named} is the person's Ideas sheet, and this write would take {} idea(s) off it or \
             leave them without their words, «{}» first. Taking an idea off is theirs: mark it \
             with `doc_annotate` (`action: \"flag\"`), `docs: [\"{which}#{}\"]`, or file it in a \
             document or a task, which takes it off as the window does. Nothing was written.",
            lost.len(),
            gone.text,
            gone.heading
        )));
    }
    let now = brainstorm::ideas_on(after);
    if let Some(long) = now
        .iter()
        .find(|one| one.text.chars().count() > IDEA_AT_MOST)
    {
        return Err(Refused::Tool(format!(
            "an idea fits in {IDEA_AT_MOST} characters, as in the window, and «{}» would hold {}. \
             Say it in fewer words. Nothing was written.",
            long.heading,
            long.text.chars().count()
        )));
    }
    Ok(())
}

pub(in crate::mcp) fn brings_back_no_idea(
    state: &State,
    which: &str,
    now: &str,
    back: &str,
) -> Result<(), Refused> {
    if !is_sheet(back) {
        return Ok(());
    }
    let here: Vec<String> = brainstorm::ideas_on(now)
        .into_iter()
        .map(|one| one.heading)
        .collect();
    let again = brainstorm::ideas_on(back)
        .into_iter()
        .find(|one| !here.contains(&one.heading));
    match again {
        Some(idea) => Err(Refused::Tool(format!(
            "going back would put «{}» on {} again, after it left for a task, a document or the \
             person's own hand. Nothing was changed: edit the passage that is wrong instead.",
            idea.text,
            doc_named(state, which)
        ))),
        None => Ok(()),
    }
}
