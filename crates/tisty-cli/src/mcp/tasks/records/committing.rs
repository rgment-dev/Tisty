use serde_json::{Value, json};
use tisty_core::Paths;
use tisty_core::api::mcp::local_git::{CommitAt, commit_at};
use tisty_core::api::tasks::record_link::repo_of;
use tisty_core::model::{Record, RecordKind, Task};

use super::asking::Asked;
use crate::mcp::kept::refused::Refused;
use crate::mcp::tasks::saying::git_label;

// A commit the clone does not know is held once; one only on this computer is said, with where the one it replaces lives.
pub(super) fn commit_placed(
    paths: &Paths,
    task: &Task,
    held: Option<&Record>,
    asked: &Asked,
) -> Result<Option<(String, &'static str)>, Refused> {
    let Some(commit) = asked.commit.as_deref() else {
        return Ok(None);
    };
    let kept = held.and_then(|one| one.commit.as_deref());
    if asked.kind.or(held.map(|one| one.kind)) != Some(RecordKind::Pr) || kept == Some(commit) {
        return Ok(None);
    }
    let Some(repo) = asked
        .repo()
        .or_else(|| held.and_then(|one| one.url.as_deref().and_then(repo_of).or(one.repo.clone())))
    else {
        return Ok(None);
    };
    let Some(root) = git_label::folder(paths.cache(), &repo) else {
        return Ok(None);
    };
    let deadline = git_label::deadline();
    let short = git_label::short(commit);
    // Where the new commit lives is in the git label read after writing; this says only what it lacks.
    match commit_at(&root, commit, deadline) {
        CommitAt::Missing if git_label::held_before(task.id, commit) => Ok(Some((
            " It is filed as you sent it again.".to_string(),
            "missing",
        ))),
        CommitAt::Missing => Err(Refused::Tool(format!(
            "`{short}` is not a commit this computer's clone of {repo} knows, as of its last \
             `git fetch`, so it is held this once. Nothing was written. Check it with `git \
             rev-parse HEAD` on the PR's branch; if it was pushed from another computer, run `git \
             fetch` and send it again; if it lives only there, say so in the `body` and send it, \
             and it is filed."
        ))),
        CommitAt::OnlyHere => Ok(Some((
            kept.filter(|one| commit_at(&root, one, deadline) == CommitAt::Remote)
                .map(|one| {
                    format!(
                        " `{}`, the commit it replaces, is on the remote.",
                        git_label::short(one)
                    )
                })
                .unwrap_or_default(),
            "only_here",
        ))),
        CommitAt::Remote | CommitAt::Unchecked => Ok(None),
    }
}

pub(super) fn placed_said(mut answer: Value, line: &str, at: &str) -> Value {
    if let Some(text) = answer["content"][0]["text"].as_str() {
        answer["content"][0]["text"] = json!(format!("{text}{line}"));
    }
    if let Some(said) = answer["structuredContent"]["said"].as_str() {
        answer["structuredContent"]["said"] = json!(format!("{said}{line}"));
    }
    if answer["structuredContent"].is_object() {
        answer["structuredContent"]["commit_at"] = json!(at);
    }
    answer
}

pub(super) fn git_asked(asked: &Asked, held: Option<&Record>) -> Option<git_label::Asked> {
    let kind = asked.kind.or(held.map(|one| one.kind));
    let kept = |field: fn(&Record) -> Option<String>| held.and_then(field);
    (kind == Some(RecordKind::Pr) && asked.stage.open()).then(|| git_label::Asked {
        repo: asked.repo().or_else(|| kept(|one| one.repo.clone())),
        branch: asked
            .branch
            .clone()
            .or_else(|| kept(|one| one.branch.clone())),
        commit: asked
            .commit
            .clone()
            .or_else(|| kept(|one| one.commit.clone())),
        url: asked.url.clone().or_else(|| kept(|one| one.url.clone())),
    })
}
