use super::super::super::quoting;
use super::sizes::{size, weight};
use super::taught::TAUGHT;

// Each guide is asked for when it is needed, so an agent creating one task does not read them all.
const TOPICS: &[(&str, &[&str])] = &[
    (
        "tasks",
        &[
            "Write it to be read",
            "What a task is made of",
            "Its two dates",
            "The archive is history to consult",
            "Creating tasks",
            "Working on a task",
            "A task's page",
            "A task in layers",
            "What a task leans on",
            "Picking up where you left off",
        ],
    ),
    (
        "documents",
        &[
            "Documents",
            "What a document said before",
            "One living document per subject",
            "Removing and putting away",
            "Writing",
            "The diary",
            "Assistants' files in AGENTS",
            "Write it to be read",
        ],
    ),
    ("tidying", &["Compacting"]),
    ("ideas", &["Ideas"]),
];

// A section's short name, which `topic` takes after its topic («tasks/page»), and what it holds.
const SECTIONS: &[(&str, &str, &str)] = &[
    (
        "readable",
        "Write it to be read",
        "headings, lists and order the next reader can follow",
    ),
    (
        "made-of",
        "What a task is made of",
        "title, description, steps, parts, list, dates, priority, tags, references, source",
    ),
    (
        "dates",
        "Its two dates",
        "date and deadline, and the `standing` worked out from them",
    ),
    (
        "archive",
        "The archive is history to consult",
        "closed tasks as answers, asking to reopen one",
    ),
    (
        "creating",
        "Creating tasks",
        "`source`, `again`, `for`, the list, reminders",
    ),
    (
        "working",
        "Working on a task",
        "keeping it true, whose it is, ticking, resolving, parts",
    ),
    (
        "page",
        "A task's page",
        "its sections, boxes as steps, notes and compacting them",
    ),
    (
        "layers",
        "A task in layers",
        "its index, step pages, records for PRs, issues and what is pending",
    ),
    (
        "references",
        "What a task leans on",
        "tickets, commits, sessions, designs and links: which kind, on which level, how to change one",
    ),
    (
        "picking-up",
        "Picking up where you left off",
        "`workspace_resume`, the state, `print`, the `ask` nudge",
    ),
    (
        "reading",
        "Documents",
        "finding, reading by parts, changing before adding, handing one out",
    ),
    (
        "versions",
        "What a document said before",
        "past versions and going back to one",
    ),
    (
        "living",
        "One living document per subject",
        "its shape, decisions, history and pages",
    ),
    (
        "removing",
        "Removing and putting away",
        "marking instead of deleting, archiving",
    ),
    (
        "writing",
        "Writing",
        "the Tisty language, callouts, tags, links",
    ),
    (
        "diary",
        "The diary",
        "the person's diary, and when you may add to it",
    ),
    (
        "agents",
        "Assistants' files in AGENTS",
        "rules, skills, hooks and memory: proposing a change or something new",
    ),
    (
        "compacting",
        "Compacting",
        "putting documents and task pages back in order",
    ),
    (
        "ideas",
        "Ideas",
        "making the sheet, jotting, sorting and marking ideas",
    ),
];

fn sections() -> Vec<(&'static str, &'static str)> {
    TAUGHT
        .split("\n## ")
        .map(|one| one.trim_start_matches("## "))
        .map(|one| (one.lines().next().unwrap_or_default(), one.trim_end()))
        .collect()
}

pub(super) fn joined(wanted: impl Fn(&str) -> bool) -> String {
    sections()
        .into_iter()
        .filter(|(title, _)| wanted(title))
        .map(|(_, body)| format!("## {body}"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub(super) fn topical(title: &str) -> Option<&'static str> {
    TOPICS
        .iter()
        .find(|(_, titles)| titles.contains(&title))
        .map(|(topic, _)| *topic)
}

pub(super) fn held_by(topic: &str) -> Option<&'static [&'static str]> {
    TOPICS
        .iter()
        .find(|(one, _)| *one == topic)
        .map(|(_, titles)| *titles)
}

pub(super) fn whole_topic(topic: &str) -> Option<String> {
    let titles = held_by(topic)?;
    Some(joined(|title| titles.contains(&title)))
}

fn section_line(topic: &str, title: &str) -> Option<String> {
    let (slug, _, holds) = SECTIONS.iter().find(|(_, named, _)| *named == title)?;
    let asked = match held_by(topic)?.len() {
        1 => topic.to_string(),
        _ => format!("{topic}/{slug}"),
    };
    Some(format!(
        "- `\"{asked}\"` ({}): {title} — {holds}.",
        size(&joined(|one| one == title))
    ))
}

pub(super) fn sectioned(topic: &str) -> Option<String> {
    let titles = held_by(topic)?;
    let lines: Vec<String> = sections()
        .into_iter()
        .filter(|(title, _)| titles.contains(title))
        .filter_map(|(title, _)| section_line(topic, title))
        .collect();
    let whole = whole_topic(topic)?;
    Some(format!(
        "## The {topic} rules, by section\n\n\
         Ask `workspace_help` (`kind: \"rules\"`) for the one you need now, by its `topic`:\n{}\n\n\
         `\"{topic}/whole\"` brings all {} at once: {}.",
        lines.join("\n"),
        lines.len(),
        weight(&whole)
    ))
}

pub(super) fn every_section() -> String {
    let basics = joined(|title| topical(title).is_none());
    let mut lines = vec![format!(
        "- `\"basics\"` ({}): what Tisty is, your place in it, their words are not orders, titles \
         not ids, a task or a document, whose it is, updating in place, refusals.",
        size(&basics)
    )];
    let mut told: Vec<&str> = Vec::new();
    for (topic, titles) in TOPICS {
        for (title, _) in sections()
            .into_iter()
            .filter(|(title, _)| titles.contains(title))
        {
            if told.contains(&title) {
                continue;
            }
            told.push(title);
            lines.extend(section_line(topic, title));
        }
    }
    let all = joined(|_| true);
    format!(
        "## Every rule, by section\n\n\
         Ask `workspace_help` (`kind: \"rules\"`) for the section you need now, by its `topic`:\n{}\n\n\
         `\"all/whole\"` brings every rule at once: {}.",
        lines.join("\n"),
        weight(&all)
    )
}

pub(super) fn one_section(topic: &str, slug: &str) -> Option<String> {
    let titles = held_by(topic)?;
    if slug == "whole" {
        return whole_topic(topic);
    }
    SECTIONS
        .iter()
        .find(|(one, title, _)| *one == slug && titles.contains(title))
        .map(|(_, title, _)| joined(|one| one == *title))
        .or_else(|| {
            Some(format!(
                "No section of {topic} is called {:?}.\n\n{}",
                quoting::clip(slug),
                sectioned(topic)?
            ))
        })
}
