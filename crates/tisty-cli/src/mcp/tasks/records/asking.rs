use serde_json::{Value, json};
use tisty_core::api::tasks::record_link::{
    is_full_commit, keepable, names_someone, repo_named, repo_of, without_someone,
};
use tisty_core::api::tasks::references::RefKind;
use tisty_core::api::tasks::relay;
use tisty_core::model::{RecordKind, RecordStage, StepId, Task};

use super::filing::TITLE_AT_MOST;
use crate::mcp::kept::asked::text;
use crate::mcp::kept::layer_refs::{Refs, kind_word};
use crate::mcp::kept::refused::Refused;

const RECORD_TAKES: [&str; 8] = [
    "kind", "stage", "title", "url", "ref", "repo", "branch", "commit",
];

pub(super) struct Asked {
    pub(super) kind: Option<RecordKind>,
    pub(super) stage: RecordStage,
    pub(super) title: Option<String>,
    pub(super) url: Option<String>,
    pub(super) by_ref: Option<String>,
    pub(super) repo: Option<String>,
    pub(super) branch: Option<String>,
    pub(super) commit: Option<String>,
}

impl Asked {
    pub(super) fn repo(&self) -> Option<String> {
        self.url
            .as_deref()
            .and_then(repo_of)
            .or_else(|| self.repo.clone())
    }

    pub(super) fn pull_only(&self) -> bool {
        self.repo.is_some() || self.branch.is_some() || self.commit.is_some()
    }
}

pub(super) fn asked(args: &Value) -> Result<Asked, Refused> {
    let Some(record) = args.get("record").and_then(Value::as_object) else {
        return Err(Refused::Tool(
            "`record` is an object: `kind`, `stage`, `url`, `ref`, `branch`, `commit`.".into(),
        ));
    };
    if let Some(stray) = record
        .keys()
        .find(|key| !RECORD_TAKES.contains(&key.as_str()))
    {
        return Err(Refused::Tool(format!(
            "`{stray}` is not something `record` takes. It takes: {}. Without `title`, its title \
             is the body's first line.",
            RECORD_TAKES.join(", ")
        )));
    }
    let word = |name: &str| {
        record
            .get(name)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|one| !one.is_empty())
            .map(str::to_string)
    };
    let Some(stage) = word("stage") else {
        return Err(Refused::Tool(
            "`record` needs `stage`: `open`, `failed`, `fixed`, `merged`, `solved` or `discarded`."
                .into(),
        ));
    };
    let stage: RecordStage = serde_json::from_value(json!(stage)).map_err(|_| {
        Refused::Tool(format!(
            "{stage:?} is no stage: `open`, `failed`, `fixed`, `merged`, `solved` or `discarded`."
        ))
    })?;
    let kind = match word("kind") {
        Some(said) => Some(serde_json::from_value(json!(said)).map_err(|_| {
            match RefKind::ALL.into_iter().find(|one| one.name() == said) {
                Some(kind) => only_a_reference(kind, args, word("url").as_deref()),
                None => Refused::Tool(format!("{said:?} is no kind: `pr`, `issue` or `pending`.")),
            }
        })?),
        None => None,
    };
    let title = word("title");
    if let Some(title) = title.as_deref()
        && (title.contains(['\n', '\r']) || title.chars().count() > TITLE_AT_MOST)
    {
        return Err(Refused::Tool(format!(
            "`title` names the record in one line of at most {TITLE_AT_MOST} characters; the \
             body says why. Nothing was written."
        )));
    }
    let url = word("url");
    if let Some(url) = url.as_deref().filter(|one| names_someone(one)) {
        return Err(Refused::Tool(format!(
            "this `url` carries a name, a password or a key: what is written here reaches every \
             computer of the person, so write it without them, as `{}`. Nothing was written.",
            without_someone(url)
        )));
    }
    if let Some(url) = url.as_deref().filter(|one| !keepable(one)) {
        return Err(Refused::Tool(format!(
            "{url:?} is not a web link: `url` is the record's `https://` address. A local path is \
             never kept, since what is written here reaches every computer of the person. Nothing \
             was written."
        )));
    }
    let repo = match word("repo") {
        Some(said) => Some(repo_named(&said).ok_or_else(|| {
            Refused::Tool(format!(
                "{said:?} is not a repo: `repo` is `host/owner/repo`, as its web address names \
                 it, never a local path. Nothing was written."
            ))
        })?),
        None => None,
    };
    let branch = word("branch");
    if let Some(branch) = branch
        .as_deref()
        .filter(|one| !relay::record::is_branch(one))
    {
        return Err(Refused::Tool(format!(
            "{branch:?} is not a branch name: letters, digits and `-_./+#@`, at most {} \
             characters. Nothing was written.",
            relay::record::BRANCH_AT_MOST
        )));
    }
    let commit = word("commit").map(|one| one.to_ascii_lowercase());
    if let Some(commit) = commit.as_deref().filter(|one| !is_full_commit(one)) {
        return Err(Refused::Tool(format!(
            "{commit:?} is not a whole commit: `commit` is the full hash of the PR's last commit, \
             40 characters, as `git rev-parse HEAD` prints it. Nothing was written."
        )));
    }
    Ok(Asked {
        kind,
        stage,
        title,
        url,
        by_ref: word("ref"),
        repo,
        branch,
        commit,
    })
}

// A ticket or a page filed as an issue would go first in what is up next, with nobody here to end it.
pub(super) fn not_its_kind(
    task: &Task,
    step: Option<StepId>,
    kind: RecordKind,
    url: &str,
    seen: &str,
) -> Refused {
    let said = kind_word(kind);
    let said = with_article(said);
    if matches!(seen, "pr" | "issue") {
        return Refused::Tool(format!(
            "{url} reads as {}, not {said}. Nothing was written. File it as `kind: {seen:?}`.",
            with_article(seen)
        ));
    }
    let on = step
        .map(|one| format!(", \"step\": {:?}", Refs::of(task).of_id(one)))
        .unwrap_or_default();
    Refused::Tool(format!(
        "{url} reads as {}, not {said}: a record follows this task's own PR or issue to its end, \
         and an open one goes first in what is up next. Nothing was written. Keep it as a \
         reference: `task_update` with `task` {} and `add_references`: [{{\"target\": {url:?}{on}}}]. \
         If the kind is read wrong and this task must see it through, file it as `kind: \
         \"pending\"` with the link in the `body`.",
        with_article(seen),
        task.id
    ))
}

fn with_article(kind: &str) -> String {
    let article = match kind.starts_with(['a', 'e', 'i', 'o']) {
        true => "an",
        false => "a",
    };
    format!("{article} {kind}")
}

fn only_a_reference(kind: RefKind, args: &Value, url: Option<&str>) -> Refused {
    let task = text(args, "task").unwrap_or_default();
    let target = url.map_or_else(|| "…".to_string(), str::to_string);
    let on = text(args, "step")
        .map(|one| format!(", \"step\": {one:?}"))
        .unwrap_or_default();
    Refused::Tool(format!(
        "{} is a reference, with no stage: a record is a `pr`, an `issue` or something `pending` \
         that this task must see to its end. Nothing was written. Keep it with `task_update`: \
         `task` {task} and `add_references`: [{{\"target\": {target:?}, \"kind\": {:?}{on}}}].",
        with_article(kind.name()),
        kind.name()
    ))
}

pub(super) fn fits(kind: RecordKind, asked: &Asked) -> Result<(), Refused> {
    if !kind.takes(asked.stage) {
        return Err(Refused::Tool(
            match kind {
                RecordKind::Pr => {
                    "A pull request takes `open`, `failed`, `fixed`, `merged` or `discarded`."
                }
                RecordKind::Issue | RecordKind::Pending => {
                    "An issue or a pending item takes `open`, `solved` or `discarded`."
                }
            }
            .into(),
        ));
    }
    if kind != RecordKind::Pr && asked.pull_only() {
        return Err(Refused::Tool(
            "`repo`, `branch` and `commit` belong to a pull request; an issue or a pending item \
             takes none of them. A branch with no pull request yet is `kind: \"pr\"` with `repo`, \
             `branch` and `commit` and no `url`: it reads as a branch until its `url` comes. \
             Nothing was written."
                .into(),
        ));
    }
    Ok(())
}
