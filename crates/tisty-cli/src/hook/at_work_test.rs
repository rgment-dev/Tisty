use serde_json::{Value, json};

use super::super::world::{REPO, a_repo, git};
use super::*;

const OWN: &str = "0f8e2c1a-1111-4222-8333-944455556666";
const OTHER: &str = "7a6b5c4d-2222-4333-8444-a55566667777";
const BRANCH: &str = "feat/main-one";

fn heard(value: Value) -> Heard {
    Heard::read(value.to_string().as_bytes())
}

fn at(client: Client, payload: Value) -> AtWork {
    AtWork::of(client, &heard(payload), None).unwrap()
}

fn id(client: &str, said: &str) -> SessionId {
    SessionId::read(client, said).unwrap()
}

fn asked(folder: &Path) -> Option<Checkout> {
    checkout(&heard(json!({ "cwd": folder.to_str().unwrap() })))
}

fn linked(folder: &Path) -> bool {
    in_a_worktree(&heard(json!({ "cwd": folder.to_str().unwrap() })))
}

#[test]
fn a_session_of_its_own_is_the_one_to_resume() {
    for client in [Client::ClaudeCode, Client::Codex] {
        let work = at(client, json!({ "session_id": OWN }));
        assert_eq!(work.client, client.id());
        assert_eq!(work.parent, None, "{client:?}");
        assert!(!work.subagent, "{client:?}");
        assert_eq!(work.resumable(), &id(client.id(), OWN), "{client:?}");
    }
}

#[test]
fn a_subagent_sharing_its_session_id_is_resumed_through_that_session() {
    for client in [Client::ClaudeCode, Client::Codex] {
        let work = at(client, json!({ "session_id": OWN, "agent_id": "a1b2" }));
        assert!(work.subagent, "{client:?}");
        assert_eq!(work.parent, None, "{client:?}");
        assert_eq!(work.resumable(), &id(client.id(), OWN), "{client:?}");
    }
}

#[test]
fn a_subagent_with_an_id_of_its_own_is_resumed_through_the_one_that_called_it() {
    for (client, field) in [
        (Client::Factory, "calling_session_id"),
        (Client::OpenCode, "parent_session_id"),
    ] {
        let work = at(client, json!({ "session_id": "ses_x", field: "ses_top" }));
        assert!(work.subagent, "{client:?}");
        assert_eq!(work.id, id(client.id(), "ses_x"));
        assert_eq!(work.resumable(), &id(client.id(), "ses_top"));
    }
}

#[test]
fn a_parent_tied_at_the_start_is_remembered_by_calls_that_do_not_name_it() {
    let said = heard(json!({ "session_id": "ses_x" }));
    let work = AtWork::of(Client::OpenCode, &said, Some("ses_top")).unwrap();
    assert!(work.subagent);
    assert_eq!(work.resumable(), &id("opencode", "ses_top"));
}

#[test]
fn an_antigravity_conversation_that_is_its_own_root_has_no_parent() {
    let work = at(
        Client::Antigravity,
        json!({ "conversationId": OWN, "rootConversationId": OWN }),
    );
    assert_eq!(work.parent, None);
    assert!(!work.subagent);
}

#[test]
fn an_antigravity_conversation_under_another_is_resumed_from_the_root() {
    let work = at(
        Client::Antigravity,
        json!({ "conversationId": OWN, "rootConversationId": OTHER }),
    );
    assert!(work.subagent);
    assert_eq!(work.resumable(), &id("antigravity", OTHER));
}

#[test]
fn copilot_is_a_subagent_only_when_it_names_the_agent_above_it() {
    let alone = at(
        Client::Copilot,
        json!({ "sessionId": OWN, "agentId": "a1" }),
    );
    assert!(!alone.subagent);
    let under = at(
        Client::Copilot,
        json!({ "sessionId": OWN, "agentId": "a1", "parentAgentId": "a0" }),
    );
    assert!(under.subagent);
    assert_eq!(under.parent, None);
    assert_eq!(under.resumable(), &id("copilot", OWN));
}

#[test]
fn a_claude_code_hook_running_inside_cursor_speaks_for_cursor_and_its_ids() {
    let inside = at(
        Client::ClaudeCode,
        json!({ "session_id": "abc123", "cursor_version": "1.0" }),
    );
    assert_eq!(inside.client, "cursor");
    assert_eq!(inside.id, id("cursor", "abc123"));
    let outside = heard(json!({ "session_id": "abc123" }));
    assert_eq!(AtWork::of(Client::ClaudeCode, &outside, None), None);
}

#[test]
fn a_call_without_a_usable_session_id_speaks_for_no_one() {
    for payload in [
        json!({}),
        json!({ "session_id": "" }),
        json!({ "session_id": "--yolo" }),
        json!({ "session_id": 7 }),
    ] {
        let said = heard(payload.clone());
        assert_eq!(
            AtWork::of(Client::OpenCode, &said, Some("ses_top")),
            None,
            "{payload}"
        );
    }
}

#[test]
fn a_parent_that_is_not_an_id_is_dropped_and_the_session_stands_for_itself() {
    let said = heard(json!({ "session_id": OWN, "parent_session_id": "-r" }));
    let work = AtWork::of(Client::ClaudeCode, &said, Some("a;b")).unwrap();
    assert_eq!(work.parent, None);
    assert!(!work.subagent);
    assert_eq!(work.resumable(), &id("claude-code", OWN));
}

#[test]
fn the_main_checkout_is_told_by_its_repo_and_branch() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    a_repo(&repo, BRANCH);
    assert_eq!(
        asked(&repo),
        Some(Checkout {
            repo: Some(REPO.to_string()),
            branch: Some(BRANCH.to_string()),
        })
    );
    assert!(!linked(&repo));
    let under = repo.join("src").join("deep");
    std::fs::create_dir_all(&under).unwrap();
    assert_eq!(asked(&under), asked(&repo));
}

#[test]
fn a_linked_worktree_is_the_same_repo_on_its_own_branch() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    a_repo(&repo, BRANCH);
    let tree = tmp.path().join("tree");
    git(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "feat/other",
            tree.to_str().unwrap(),
        ],
    );
    assert_eq!(
        asked(&tree),
        Some(Checkout {
            repo: Some(REPO.to_string()),
            branch: Some("feat/other".to_string()),
        })
    );
    assert!(linked(&tree));
}

#[test]
fn a_git_folder_kept_elsewhere_is_no_worktree() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("module");
    let kept = tmp.path().join("kept");
    std::fs::create_dir_all(&repo).unwrap();
    git(
        &repo,
        &["init", "-q", "--separate-git-dir", kept.to_str().unwrap()],
    );
    assert!(repo.join(".git").is_file());
    assert!(asked(&repo).is_some());
    assert!(!linked(&repo));
}

#[test]
fn a_detached_head_names_no_branch() {
    let tmp = tempfile::tempdir().unwrap();
    a_repo(tmp.path(), BRANCH);
    git(tmp.path(), &["checkout", "-q", "--detach"]);
    let there = asked(tmp.path()).unwrap();
    assert_eq!(there.branch, None);
    assert_eq!(there.repo.as_deref(), Some(REPO));
}

#[test]
fn outside_a_repo_or_with_no_folder_there_is_no_checkout() {
    let tmp = tempfile::tempdir().unwrap();
    assert_eq!(asked(tmp.path()), None);
    assert_eq!(asked(&tmp.path().join("missing")), None);
    for payload in [json!({}), json!({ "cwd": "" }), json!({ "cwd": "   " })] {
        assert_eq!(checkout(&heard(payload.clone())), None, "{payload}");
    }
}

#[test]
fn a_checkout_never_carries_the_folder_it_was_found_in() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("someones-own-folder");
    a_repo(&repo, BRANCH);
    let said = format!("{:?}", asked(&repo).unwrap());
    let above = tmp.path().file_name().unwrap().to_str().unwrap();
    assert!(!said.contains("someones-own-folder"), "{said}");
    assert!(!said.contains(above), "{said}");
}

#[test]
fn a_worktree_deleted_inside_its_repo_is_not_told_as_the_repo_above_it() {
    let tmp = tempfile::tempdir().unwrap();
    a_repo(tmp.path(), BRANCH);
    assert!(asked(tmp.path()).is_some());
    assert_eq!(asked(&tmp.path().join("trees").join("gone")), None);
}
