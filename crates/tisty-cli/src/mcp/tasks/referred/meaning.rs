use tisty_core::api::documents::{address, attach};
use tisty_core::api::links::refs::extract;
use tisty_core::api::mcp::agent;
use tisty_core::api::tasks::link_kind::{mistaken, recognise};
use tisty_core::api::tasks::record_link::is_full_commit;
use tisty_core::api::tasks::references::{self, RefKind};
use tisty_core::model::{Task, TaskId};

use super::Plan;
use super::naming::step_called;
use crate::mcp::kept::laying_out;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::telling::speaking_through;
use crate::mcp::tasks::reference_items::{Added, is_an_address};

impl<'a> Plan<'a> {
    pub(super) fn meant(&self, id: TaskId, one: &Added) -> Result<references::Asked, Refused> {
        let task = self.task(id)?;
        let place = one.place;
        let step = match &one.step {
            Some(said) => Some(
                step_called(task, said)
                    .map_err(|why| place.refused(why))?
                    .id,
            ),
            None => None,
        };
        let mut asked = references::Asked {
            step,
            kind: one.kind,
            title: one.title.clone(),
            repo: one.repo.clone(),
            agent: one.agent.clone(),
            ..references::Asked::default()
        };
        let target = one.target.as_str();
        if is_an_address(target) {
            asked.target = Some(target.to_string());
            return Ok(asked);
        }
        let named = one.kind.or_else(|| read_alone(target, one.repo.as_deref()));
        let needs_repo = |what: &str| {
            place.refused(match place.changes() {
                true => format!(
                    "{target:?} is {what}, and this reference names no repo: send its URL instead."
                ),
                false => format!(
                    "{target:?} is {what}, so it needs `repo`: `host/owner/name`, as its web \
                     address names it."
                ),
            })
        };
        match named {
            Some(RefKind::Commit) => {
                if !is_full_commit(target) {
                    return Err(place.refused(format!(
                        "{target:?} is not a whole commit: send its full hash, as `git rev-parse` \
                         prints it, or its URL."
                    )));
                }
                asked.commit = Some(target.to_string());
                if one.repo.is_none() {
                    return Err(needs_repo("a commit's hash"));
                }
            }
            Some(kind @ (RefKind::Branch | RefKind::Worktree)) => {
                asked.branch = Some(target.to_string());
                if one.repo.is_none() {
                    return Err(needs_repo("a branch's name"));
                }
                asked.computer = (kind == RefKind::Worktree).then(|| self.here.clone());
            }
            Some(RefKind::Session) => {
                let mine = speaking_through();
                let own = one.agent.is_none();
                let Some(client) = one.agent.clone().or(mine) else {
                    return Err(place.refused(
                        "a session needs `agent`, the client it is of, such as `claude-code` or \
                         `codex`: yours did not say its name.",
                    ));
                };
                let client = agent::client_id(&client).map_or(client, str::to_string);
                asked.agent = Some(client);
                asked.session = Some(target.to_string());
                asked.computer = own.then(|| self.here.clone());
            }
            Some(RefKind::Doc) => {
                let file = target.strip_suffix(".md").unwrap_or(target);
                asked.target = Some(address::of_file(file));
            }
            Some(RefKind::Task) => asked.target = Some(address::of_task(target)),
            Some(RefKind::File) => {
                let (at, label) = self.attachment(task, target).ok_or_else(|| {
                    place.refused(format!(
                        "{target:?} is no attachment here: `file_transfer` (`action: \"attach\"`) \
                         brings the file first, and its answer gives the name, `at`."
                    ))
                })?;
                asked.target = Some(at);
                asked.title = asked.title.or(label);
            }
            Some(RefKind::Other) => {
                asked.title = Some(match &one.title {
                    Some(title) if title != target => format!("{title}: {target}"),
                    _ => target.to_string(),
                });
            }
            Some(kind) => {
                return Err(place.refused(format!(
                    "a {} is told by its URL, and {target:?} is none. Send its URL, or keep it as \
                     a line of text with `kind: \"other\"`.",
                    kind.name()
                )));
            }
            None if is_full_commit(target) => return Err(needs_repo("a commit's hash")),
            None => {
                return Err(place.refused(format!(
                    "{target:?} does not say what it is: send `kind`, one of `branch`, `worktree`, \
                     `session`, `file` or `other`, or its URL."
                )));
            }
        }
        Ok(asked)
    }

    // By the name it is kept under, or by the one its note shows it with.
    fn attachment(&self, task: &Task, said: &str) -> Option<(String, Option<String>)> {
        let sought = tisty_core::text::folded(said);
        let mut words: Vec<&str> = task.log.iter().map(|one| one.body.as_str()).collect();
        words.extend(task.description.as_deref());
        let linked = words
            .iter()
            .flat_map(|body| extract(body))
            .filter(|one| attach::names_an_attachment(&one.target))
            .find(|one| {
                attach::leaf_of(&one.target) == attach::leaf_of(said).or(Some(said))
                    || one
                        .label
                        .as_deref()
                        .is_some_and(|label| tisty_core::text::folded(label) == sought)
            });
        if let Some(one) = linked {
            return Some((attach::canonical(&one.target)?, one.label));
        }
        let at = match attach::names_an_attachment(said) {
            true => attach::canonical(said)?,
            false => attach::canonical(&format!("attachments/{said}"))?,
        };
        let also = laying_out::synced_place(self.paths).ok().flatten();
        attach::found_within(&at, self.paths.data(), also.as_deref()).map(|_| (at, None))
    }
}

// A commit seen inside a pull request is a commit, though its address is the pull request's.
pub(super) fn read_apart(said: RefKind, target: &str) -> Option<&'static str> {
    let within = ["/commits/", "/changes/"]
        .iter()
        .any(|one| target.contains(one));
    mistaken(said.name(), target).filter(|_| !(said == RefKind::Commit && within))
}

fn read_alone(target: &str, repo: Option<&str>) -> Option<RefKind> {
    if target.starts_with("attachments/") {
        return Some(RefKind::File);
    }
    match RefKind::read(recognise(target, repo).kind) {
        RefKind::Other => None,
        kind => Some(kind),
    }
}

#[cfg(test)]
#[path = "meaning_test.rs"]
mod tests;
