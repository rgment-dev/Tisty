//! What a task, a part or a step leans on, as an agent reads it: listed by kind, and one opened by its `ref`.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Map, Value, json};
use tisty_core::api::documents::attach;
use tisty_core::api::links::refs::DOC;
use tisty_core::api::mcp::{agent, resuming};
use tisty_core::api::tasks::record_link;
use tisty_core::api::tasks::references::{Gathered, Origin, RefId, RefKind, gathered};
use tisty_core::model::{StepId, Task, TaskId};
use tisty_core::{Event, Op, Paths, State};

use crate::mcp::kept::layer_refs::{Refs, referred_called, referred_names};
use crate::mcp::kept::naming_tasks::{kept_here, named_task};
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::when;
use crate::mcp::kept::{doc_names, hands};

/// The most of one kind an index lists before it counts the rest.
pub(in crate::mcp) const OF_A_KIND: usize = 5;
const SHORT_COMMIT: usize = 12;

/// Every reference of a task and every link its words hold, but what it keeps as a record.
pub(in crate::mcp) struct Listed {
    all: Vec<Gathered>,
    names: BTreeMap<RefId, String>,
}

/// How many of each kind come whole: those put on the task, and with what room they leave, the
/// links only its words hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::mcp) struct Most {
    pub(in crate::mcp) put: usize,
    pub(in crate::mcp) in_words: usize,
}

impl Most {
    pub(in crate::mcp) const EVERY: Self = Self {
        put: usize::MAX,
        in_words: usize::MAX,
    };
    pub(in crate::mcp) const INDEX: Self = Self {
        put: OF_A_KIND,
        in_words: OF_A_KIND,
    };
}

pub(in crate::mcp) struct Section {
    pub(in crate::mcp) text: String,
    pub(in crate::mcp) whole: Map<String, Value>,
}

impl Listed {
    pub(in crate::mcp) fn of(paths: &Paths, state: &State, task: &Task) -> Self {
        let docs = paths.docs();
        let mut all: Vec<Gathered> = gathered(state, Some(&docs), task)
            .into_iter()
            .filter(|one| one.from != Origin::Record)
            .collect();
        for one in &mut all {
            as_shown(state, one);
        }
        // Those put on it first, so what an index cuts is what its words already say.
        all.sort_by_key(|one| (one.kind, one.from == Origin::Link));
        let ids: Vec<RefId> = all.iter().map(|one| one.id).collect();
        Self {
            all,
            names: referred_names(&ids),
        }
    }

    pub(in crate::mcp) fn called(&self, said: &str) -> Option<&Gathered> {
        let ids: Vec<RefId> = self.all.iter().map(|one| one.id).collect();
        let id = referred_called(&ids, said)?;
        self.all.iter().find(|one| one.id == id)
    }

    pub(in crate::mcp) fn put_on(&self, step: StepId) -> usize {
        self.all
            .iter()
            .filter(|one| one.from == Origin::Reference && one.step == Some(step))
            .count()
    }

    fn name(&self, id: RefId) -> &str {
        self.names.get(&id).map_or("", String::as_str)
    }

    /// `pulls_apart` leaves out the pull requests only linked, which the index lists on their own.
    pub(in crate::mcp) fn on_the_task(
        &self,
        refs: &Refs,
        most: Most,
        pulls_apart: bool,
    ) -> Option<Section> {
        let these: Vec<&Gathered> = self
            .all
            .iter()
            .filter(|one| !(pulls_apart && one.from == Origin::Link && one.kind == RefKind::Pr))
            .collect();
        self.section(refs, &these, most, "References")
    }

    pub(in crate::mcp) fn on_a_step(
        &self,
        refs: &Refs,
        step: StepId,
        most: Most,
    ) -> Option<Section> {
        let these: Vec<&Gathered> = self
            .all
            .iter()
            .filter(|one| one.step == Some(step))
            .filter(|one| most.in_words > 0 || one.from == Origin::Reference)
            .collect();
        self.section(refs, &these, most, "Its references")
    }

    fn section(
        &self,
        refs: &Refs,
        these: &[&Gathered],
        most: Most,
        heading: &str,
    ) -> Option<Section> {
        if these.is_empty() {
            return None;
        }
        let mut lines = String::new();
        let mut listed = Vec::new();
        let mut left: BTreeMap<RefKind, usize> = BTreeMap::new();
        let mut shown: BTreeMap<RefKind, usize> = BTreeMap::new();
        for one in these {
            let so_far = shown.entry(one.kind).or_default();
            let room = match one.from {
                Origin::Link => most.in_words,
                _ => most.put,
            };
            if *so_far >= room {
                *left.entry(one.kind).or_default() += 1;
                continue;
            }
            *so_far += 1;
            let at = self.name(one.id);
            lines.push_str(&line_of(one, at, refs));
            listed.push(fields_of(one, at, refs));
        }
        let mut whole = Map::new();
        let mut text = match listed.is_empty() {
            true => format!("\n\n{heading}, {}", these.len()),
            false => format!("\n\n{heading}, {}; `ref` opens one:{lines}", these.len()),
        };
        if !left.is_empty() {
            let counts = counted(&left);
            text.push_str(&match listed.is_empty() {
                true => format!(": {counts}; `fields: [\"references\"]` lists them."),
                false => {
                    format!("\n({counts} not listed; `fields: [\"references\"]` lists every one.)")
                }
            });
            whole.insert("references_left".into(), by_name(&left));
        }
        whole.insert("references".into(), json!(listed));
        Some(Section { text, whole })
    }

    /// One reference whole, with how to reach what it points at.
    pub(in crate::mcp) fn opened(
        &self,
        paths: &Paths,
        (state, task): (&State, &Task),
        one: &Gathered,
        refs: &Refs,
        args: &Value,
        me: &tisty_core::DeviceId,
    ) -> Result<(String, Value), Refused> {
        let at = self.name(one.id);
        let mut kept = fields_of(one, at, refs);
        let link = doc_names::linked_task(&task.title, &task.id.to_string());
        kept["link_for_the_person"] = json!(link);
        let mut text = line_of(one, at, refs)
            .trim_start_matches("\n- ")
            .to_string();
        for (key, said) in [
            ("repo", &one.repo),
            ("branch", &one.branch),
            ("commit", &one.commit),
            ("agent", &one.agent),
        ] {
            if let Some(said) = said {
                kept[key] = json!(said);
                text.push_str(&format!("\n  {key} {said}"));
            }
        }
        if let Some(session) = &one.session {
            text.push_str(&format!("\n  session {}", session.as_str()));
        }
        if let (Some(at), Some(by)) = (one.at, one.by.as_ref()) {
            let by = hands::whose(state, by, one.via.as_deref(), at, me);
            kept["at"] = json!(when(at));
            text.push_str(&format!("\n  put {}", when(at)));
            if let Some(by) = by {
                kept["by"] = json!(by);
                text.push_str(&format!(", by {by}"));
            }
        }
        if let Some(reach) = reached(paths, one) {
            text.push_str(&format!("\n\n{reach}"));
            kept["reach"] = json!(reach);
        }
        if one.kind == RefKind::File
            && let Some(target) = &one.target
            && let Some(read) = super::note_files::of_note(
                paths,
                &format!("[{}]({target})", file_label(one)),
                args,
            )?
        {
            text.push_str(&read.text);
            kept["files"] = read.files;
            if let Some(next) = read.next {
                kept["next"] = json!(next);
            }
        }
        Ok((text, kept))
    }
}

/// For a task that reads whole: its words come with the links in them, so only a reader that asks
/// for the references by name has those listed too.
pub(in crate::mcp) fn beside_its_words(
    paths: &Paths,
    state: &State,
    task: &Task,
    asked: bool,
) -> Option<Section> {
    if !asked && task.referred.is_empty() {
        return None;
    }
    let most = match asked {
        true => Most::EVERY,
        false => Most {
            in_words: 0,
            ..Most::INDEX
        },
    };
    Listed::of(paths, state, task).on_the_task(&Refs::of(task), most, false)
}

pub(in crate::mcp) fn opened_on(
    paths: &Paths,
    state: &State,
    task: &Task,
    said: &str,
    args: &Value,
    me: &tisty_core::DeviceId,
) -> Result<(String, Value), Refused> {
    let referred = Listed::of(paths, state, task);
    let Some(one) = referred.called(said) else {
        return Err(Refused::Tool(format!(
            "`ref` opens a reference, or one step or record of a task kept in layers; {} has no \
             reference by that name and reads whole without `ref`.",
            named_task(state, task)
        )));
    };
    let (text, mut whole) =
        referred.opened(paths, (state, task), one, &Refs::of(task), args, me)?;
    whole["id"] = json!(task.id.to_string());
    Ok((format!("On {}: {text}", named_task(state, task)), whole))
}

/// The pull requests a task keeps as references, as its links name them.
pub(in crate::mcp) fn pulls_put_on(task: &Task) -> HashSet<(String, u64)> {
    task.referred
        .iter()
        .filter_map(|one| one.target.as_deref())
        .filter_map(|target| {
            let number = record_link::pull_number(target)?;
            Some((record_link::read(target)?.repo?, number))
        })
        .collect()
}

/// How many references each part holds, by kind, for its line in the mother.
pub(in crate::mcp) fn counted_on(state: &State, part: &Task) -> BTreeMap<RefKind, usize> {
    let mut kinds = BTreeMap::new();
    if part.referred.is_empty() {
        return kinds;
    }
    for one in gathered(state, None, part) {
        if one.from == Origin::Reference {
            *kinds.entry(one.kind).or_default() += 1;
        }
    }
    kinds
}

pub(in crate::mcp) fn counted(kinds: &BTreeMap<RefKind, usize>) -> String {
    kinds
        .iter()
        .map(|(kind, n)| format!("{n} {}", kind.name()))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(in crate::mcp) fn by_name(kinds: &BTreeMap<RefKind, usize>) -> Value {
    Value::Object(
        kinds
            .iter()
            .map(|(kind, n)| (kind.name().to_string(), json!(n)))
            .collect(),
    )
}

/// Every link of a task as `kept` tells it, a reference to what is out of sight with no label.
pub(in crate::mcp) fn every_link(state: &State, task: &Task) -> Vec<Value> {
    let put: HashSet<&str> = task
        .referred
        .iter()
        .filter_map(|one| one.target.as_deref())
        .collect();
    task.references()
        .into_iter()
        .map(|one| {
            let hidden = put.contains(one.target.as_str()) && out_of_sight(state, &one.target);
            json!({ "target": one.target, "label": one.label.filter(|_| !hidden) })
        })
        .collect()
}

/// The links of a task beside its references: only those its words hold and no list has named.
pub(in crate::mcp) fn unsaid_links(task: &Task, kept: &mut Map<String, Value>) {
    let put = task.referred.iter().filter_map(|one| one.target.clone());
    let said: HashSet<String> = kept
        .get("references")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|one| one["target"].as_str().map(str::to_string))
        .chain(put)
        .collect();
    let Some(Value::Array(links)) = kept.get_mut("kept") else {
        return;
    };
    links.retain(|one| !one["target"].as_str().is_some_and(|at| said.contains(at)));
    if links.is_empty() {
        kept.remove("kept");
    }
}

/// A title as an agent may read it: none of what the person keeps out of its sight.
pub(in crate::mcp) fn as_shown(state: &State, one: &mut Gathered) {
    let hidden = one
        .target
        .as_deref()
        .is_some_and(|at| out_of_sight(state, at));
    one.title = match hidden {
        true => None,
        false => one.title.as_deref().map(kept_here),
    };
}

/// A document the person hides, or that asks before it opens, is not in the state an agent reads.
pub(in crate::mcp) fn out_of_sight(state: &State, target: &str) -> bool {
    if let Some(said) = target.strip_prefix(DOC) {
        let named = |one: &&tisty_core::model::Kept| one.file == said || one.id.to_string() == said;
        // A task's page goes with its task.
        return match state.docs.values().find(named) {
            Some(kept) => state
                .of_a_task(kept)
                .is_some_and(|task| hidden(state, task)),
            None => true,
        };
    }
    target
        .strip_prefix("tisty:task/")
        .and_then(|id| id.parse::<TaskId>().ok())
        .is_some_and(|id| hidden(state, id))
}

pub(in crate::mcp) fn hidden(state: &State, task: TaskId) -> bool {
    state.tasks.get(&task).is_some_and(|one| one.hidden)
}

/// Every title a task's references to what is out of sight ever had, those taken off too.
pub(in crate::mcp) fn titles_kept_out(
    state: &State,
    log: &[Event],
    task: TaskId,
) -> HashSet<String> {
    let mut away: HashSet<RefId> = HashSet::new();
    let mut titles = HashSet::new();
    for one in log {
        let Op::TaskRef { id, d } = &one.op else {
            continue;
        };
        if *id != task {
            continue;
        }
        if d.target
            .as_deref()
            .is_some_and(|at| out_of_sight(state, at))
        {
            away.insert(d.reference);
        }
        if away.contains(&d.reference) {
            titles.extend(d.title.clone().flatten());
        }
    }
    titles
}

/// What a reference points at, in the fewest words that find it.
pub(in crate::mcp) fn what_of(one: &Gathered) -> String {
    let of = |repo: &Option<String>| {
        repo.as_ref()
            .map(|repo| format!(" of {repo}"))
            .unwrap_or_default()
    };
    match one {
        Gathered {
            target: Some(target),
            ..
        } => target.clone(),
        Gathered {
            session: Some(_), ..
        } => format!("a session of {}", client_of(one)),
        Gathered {
            commit: Some(commit),
            ..
        } => {
            let short: String = commit.chars().take(SHORT_COMMIT).collect();
            format!("commit `{short}`{}", of(&one.repo))
        }
        Gathered {
            branch: Some(branch),
            ..
        } if one.kind == RefKind::Worktree => format!("on `{branch}`{}", of(&one.repo)),
        Gathered {
            branch: Some(branch),
            ..
        } => format!("branch `{branch}`{}", of(&one.repo)),
        _ => one.title.clone().unwrap_or_default(),
    }
}

/// Its title, or what it points at where it has none; a session with none is its agent and its day.
pub(in crate::mcp) fn label_of(one: &Gathered) -> String {
    if let Some(title) = one.title.as_deref().filter(|said| !said.trim().is_empty()) {
        return title.to_string();
    }
    match (one.kind, one.at) {
        (RefKind::Session, Some(at)) => {
            let day = when(at);
            let day = day.split_whitespace().next().unwrap_or_default();
            format!("{}, {day}", client_of(one))
        }
        _ => what_of(one),
    }
}

fn client_of(one: &Gathered) -> String {
    one.agent
        .as_deref()
        .map_or_else(|| "an agent".to_string(), agent::client_named)
}

fn file_label(one: &Gathered) -> String {
    let said = one.title.clone().or_else(|| {
        one.target
            .as_deref()
            .and_then(attach::leaf_of)
            .map(str::to_string)
    });
    said.unwrap_or_default().replace(['[', ']'], " ")
}

fn line_of(one: &Gathered, at: &str, refs: &Refs) -> String {
    let label = label_of(one);
    let what = what_of(one);
    let mut told = format!("\n- {at} [{}] {label}", one.kind.name());
    if what != label && !what.is_empty() {
        told.push_str(&format!(" — {what}"));
    }
    if let Some(step) = one.step {
        told.push_str(&format!(" (step {})", refs.of_id(step)));
    }
    if one.from == Origin::Link {
        told.push_str(" (linked in its words)");
    }
    told
}

/// What a client that hands over only the structured answer needs to know of one.
pub(in crate::mcp) fn fields_of(one: &Gathered, at: &str, refs: &Refs) -> Value {
    let mut kept = json!({ "ref": at, "kind": one.kind.name(), "title": label_of(one) });
    if let Some(target) = &one.target {
        kept["target"] = json!(target);
    } else {
        for (key, said) in [
            ("repo", &one.repo),
            ("branch", &one.branch),
            ("commit", &one.commit),
            ("agent", &one.agent),
        ] {
            if let Some(said) = said {
                kept[key] = json!(said);
            }
        }
    }
    if let Some(session) = &one.session {
        kept["session"] = json!(session.as_str());
    }
    if let Some(step) = one.step {
        kept["step"] = json!(refs.of_id(step));
    }
    if one.from == Origin::Link {
        kept["in_its_words"] = json!(true);
    }
    kept
}

fn reached(paths: &Paths, one: &Gathered) -> Option<String> {
    let here = tisty_core::Config::load_or_init(paths)
        .ok()
        .map(|config| config.device_id);
    let on = match (&one.computer, &here) {
        (Some(there), Some(here)) if there == here => " on this computer",
        (Some(_), _) => " on another computer of the person",
        (None, _) => "",
    };
    let last = |target: &str| {
        target
            .rsplit(['/', ':'])
            .next()
            .unwrap_or(target)
            .to_string()
    };
    match (one.kind, &one.target) {
        (_, Some(target)) if target.contains("://") && !target.starts_with("tisty:") => Some(
            "To reach it, open its address yourself: Tisty never asked the network about it."
                .to_string(),
        ),
        (RefKind::File, Some(_)) => None,
        (_, Some(target)) if target.starts_with("tisty:task") => Some(format!(
            "`workspace_read` with `task` {:?} reads it.",
            last(target)
        )),
        (_, Some(target)) if target.starts_with("tisty:") => Some(format!(
            "`workspace_read` with `doc` {:?} reads it.",
            last(target)
        )),
        _ => apart(one, on),
    }
}

fn apart(one: &Gathered, on: &str) -> Option<String> {
    let clone = one
        .repo
        .as_ref()
        .map_or_else(|| "its repo".to_string(), Clone::clone);
    if let Some(session) = &one.session {
        let client = one.agent.as_deref().unwrap_or_default();
        return Some(match resuming::resume(client, session.as_str()) {
            Some(way) => format!(
                "It was held{on}. The person takes it up again with `{}`{}.",
                way.line(),
                if way.in_its_folder {
                    ", run from the folder it was held in"
                } else {
                    ""
                }
            ),
            None => format!(
                "It was held{on}, in {}; Tisty knows no command that takes it up.",
                client_of(one)
            ),
        });
    }
    if let Some(commit) = &one.commit {
        return Some(format!("In a clone of {clone}: `git show {commit}`."));
    }
    let branch = one.branch.as_ref()?;
    Some(match one.kind {
        RefKind::Worktree => format!(
            "It is a worktree of {clone}{on}: `git worktree list` in that clone gives the folder of \
             `{branch}`."
        ),
        _ => format!("In a clone of {clone}: `git fetch`, then `git switch {branch}`."),
    })
}

#[cfg(test)]
#[path = "reference_reading_test.rs"]
mod tests;
