use std::path::Path;

use serde_json::{Value, json};
use tisty_core::Op;
use tisty_core::api::tasks::references::{self, Asked, Placed, RefKind, Reference};
use tisty_core::event::LogAdd;
use ulid::Ulid;

use super::super::marks::{Session, printed, sweep};
use super::super::world::{REPO, World, a_repo, git, text_of};
use super::*;

const ONE: &str = "0f8e2c1a-1111-4222-8333-944455556666";
const TWO: &str = "7a6b5c4d-2222-4333-8444-a55566667777";
const AT: i128 = 1_700_000_000_000_000_000;
const SECOND: i128 = 1_000_000_000;
const MINUTE: i128 = 60 * SECOND;

fn write_in(session: &str, task: &str, folder: &Path) -> Value {
    json!({
        "session_id": session,
        "tool_name": "mcp__tisty__task_note",
        "tool_input": { "task": task },
        "cwd": folder.display().to_string(),
    })
}

fn wrote(world: &World, client: Client, heard: &Value, at: i128) {
    assert_eq!(world.run(client, "tool", heard, at), None);
}

fn claude(world: &World, session: &str, task: &str, at: i128) {
    wrote(
        world,
        Client::ClaudeCode,
        &write_in(session, task, &world.repo),
        at,
    );
}

fn of_kind(world: &World, task: &str, kind: RefKind) -> Vec<Reference> {
    world
        .referred(task)
        .into_iter()
        .filter(|one| one.kind() == kind)
        .collect()
}

fn the_session(world: &World, task: &str) -> Reference {
    let mut all = of_kind(world, task, RefKind::Session);
    assert_eq!(all.len(), 1, "{all:?}");
    all.remove(0)
}

fn session_said(one: &Reference) -> (&str, &str) {
    (
        one.agent.as_deref().unwrap_or_default(),
        one.session.as_deref().unwrap_or_default(),
    )
}

#[test]
fn the_first_write_notes_the_session_once_on_each_task_it_writes() {
    let world = World::new();
    let first = world.task("first");
    let other = world.task("other");

    claude(&world, ONE, &first, AT);
    claude(&world, ONE, &first, AT + SECOND);
    claude(&world, ONE, &first, AT + 60 * MINUTE);

    assert_eq!(world.referrings(&first).len(), 1);
    let kept = the_session(&world, &first);
    assert_eq!(session_said(&kept), ("claude-code", ONE));
    assert_eq!(kept.computer, Some(world.computer()));
    assert_eq!(kept.repo.as_deref(), Some(REPO));
    assert_eq!(kept.branch.as_deref(), Some("feat/x"));
    assert_eq!(kept.title, None);
    assert!(of_kind(&world, &first, RefKind::Worktree).is_empty());
    assert!(world.referrings(&other).is_empty());

    claude(&world, ONE, &other, AT + 61 * MINUTE);

    assert_eq!(world.referrings(&other).len(), 1);
    assert_eq!(world.referrings(&first).len(), 1);
}

#[test]
fn a_task_named_by_its_id_and_then_by_its_title_is_noted_once_even_after_the_branch_changed() {
    let world = World::new();
    let task = world.task("Ship the export");
    claude(&world, ONE, &task, AT);
    git(&world.repo, &["checkout", "-q", "-b", "feat/y"]);

    claude(&world, ONE, "Ship the export", AT + MINUTE);

    assert_eq!(world.referrings(&task).len(), 1);
}

#[test]
fn a_task_named_by_its_title_is_noted() {
    let world = World::new();
    let task = world.task("Ship the export");

    claude(&world, ONE, "Ship the export", AT);

    assert_eq!(session_said(&the_session(&world, &task)).1, ONE);
}

#[test]
fn a_refused_call_and_a_read_note_nothing() {
    let world = World::new();
    let task = world.task("t");
    let mut refused = write_in(ONE, &task, &world.repo);
    refused["tool_response"] = json!({ "isError": true });
    let mut read = write_in(ONE, &task, &world.repo);
    read["tool_name"] = json!("mcp__tisty__workspace_read");

    wrote(&world, Client::ClaudeCode, &refused, AT);
    wrote(&world, Client::ClaudeCode, &read, AT + SECOND);
    assert!(world.referrings(&task).is_empty());

    let mut accepted = write_in(ONE, &task, &world.repo);
    accepted["tool_response"] = json!({ "isError": false });
    wrote(&world, Client::ClaudeCode, &accepted, AT + 2 * SECOND);
    assert_eq!(world.referrings(&task).len(), 1);
}

#[test]
fn a_created_task_is_noted_by_the_id_its_answer_carries() {
    let world = World::new();
    let task = world.task("just made");
    let heard = json!({
        "session_id": ONE,
        "tool_name": "mcp__tisty__task_create",
        "tool_input": { "title": "just made" },
        "tool_response": { "structuredContent": { "id": task } },
        "cwd": world.repo.display().to_string(),
    });

    wrote(&world, Client::ClaudeCode, &heard, AT);

    assert_eq!(session_said(&the_session(&world, &task)).1, ONE);
}

#[test]
fn a_closed_task_is_noted_and_a_dropped_hidden_or_unknown_one_is_not() {
    let world = World::new();
    let closed = world.task("closed");
    let hidden = world.task("hidden");
    let dropped = world.task("dropped");
    world.close(&closed);
    world.hide(&hidden);
    world.does(vec![Op::TaskDrop {
        id: dropped.parse().unwrap(),
    }]);
    let unknown = Ulid::generate().to_string();

    for (at, task) in [&closed, &hidden, &dropped, &unknown].iter().enumerate() {
        claude(&world, ONE, task, AT + at as i128 * SECOND);
    }

    assert_eq!(world.referrings(&closed).len(), 1);
    for task in [&hidden, &dropped, &unknown] {
        assert!(world.referrings(task).is_empty(), "{task}");
    }
}

#[test]
fn with_no_agent_let_in_nothing_is_noted_and_nothing_is_asked() {
    let world = World::new();
    let task = world.task("t");
    let file = world.paths.config_file();
    let let_in = std::fs::read_to_string(&file).unwrap();
    let shut: String = let_in
        .lines()
        .filter(|line| !line.starts_with("agent_id"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_ne!(shut, let_in);
    std::fs::write(&file, &shut).unwrap();
    let before = world.events().len();

    claude(&world, ONE, &task, AT);

    assert_eq!(world.events().len(), before);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), shut);
    std::fs::write(&file, let_in).unwrap();
    claude(&world, ONE, &task, AT + SECOND);
    assert_eq!(world.referrings(&task).len(), 1);
}

#[test]
fn turn_hooks_turned_off_note_nothing() {
    let world = World::new();
    let task = world.task("t");
    let file = world.paths.config_file();
    let on = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("turn_hooks = false\n{on}")).unwrap();

    claude(&world, ONE, &task, AT);
    assert!(world.referrings(&task).is_empty());

    std::fs::write(&file, on).unwrap();
    claude(&world, ONE, &task, AT + SECOND);
    assert_eq!(world.referrings(&task).len(), 1);
}

#[test]
fn a_claude_code_subagent_notes_its_session_with_no_branch_and_no_worktree() {
    let world = World::new();
    let task = world.task("t");
    let tree = world.worktree("tree", "feat/sub");
    let mut heard = write_in(ONE, &task, &tree);
    heard["agent_id"] = json!("a1b2");

    wrote(&world, Client::ClaudeCode, &heard, AT);

    let kept = the_session(&world, &task);
    assert_eq!(session_said(&kept), ("claude-code", ONE));
    assert_eq!(kept.branch, None);
    assert_eq!(world.referrings(&task).len(), 1);
}

#[test]
fn a_factory_child_notes_the_session_that_called_it_and_the_parent_adds_nothing() {
    let world = World::new();
    let task = world.task("t");
    let tree = world.worktree("tree", "feat/sub");
    let start = json!({
        "session_id": "ses_child",
        "calling_session_id": "ses_top",
        "source": "startup",
        "cwd": tree.display().to_string(),
    });
    world.run(Client::Factory, "start", &start, AT);

    wrote(
        &world,
        Client::Factory,
        &write_in("ses_child", &task, &tree),
        AT + SECOND,
    );

    let kept = the_session(&world, &task);
    assert_eq!(session_said(&kept), ("factory", "ses_top"));
    assert_eq!(kept.branch, None);
    assert_eq!(world.referrings(&task).len(), 1);

    wrote(
        &world,
        Client::Factory,
        &write_in("ses_top", &task, &world.repo),
        AT + 2 * SECOND,
    );
    assert_eq!(world.referrings(&task).len(), 1);
}

#[test]
fn an_antigravity_conversation_under_another_notes_the_one_at_the_root() {
    let world = World::new();
    let task = world.task("t");
    let heard = json!({
        "conversationId": TWO,
        "rootConversationId": ONE,
        "cwd": world.repo.display().to_string(),
        "toolCall": {
            "name": "call_mcp_tool",
            "args": {
                "ServerName": "tisty",
                "ToolName": "task_note",
                "Arguments": { "task": task },
            },
        },
    });

    wrote(&world, Client::Antigravity, &heard, AT);

    assert_eq!(
        session_said(&the_session(&world, &task)),
        ("antigravity", ONE)
    );
    assert_eq!(world.referrings(&task).len(), 1);
}

fn borrowed_hook(session: &str, task: &str, folder: &Path) -> Value {
    let mut heard = write_in(session, task, folder);
    heard["cursor_version"] = json!("1.0");
    heard
}

fn cursors_own(session: &str, task: &str, folder: &Path) -> Value {
    json!({
        "conversation_id": session,
        "cursor_version": "1.0",
        "tool_name": "MCP:task_note",
        "tool_input": { "task": task },
        "workspace_roots": [folder.display().to_string()],
    })
}

#[test]
fn the_two_hooks_of_a_conversation_inside_cursor_note_it_once_whichever_comes_first() {
    for borrowed_first in [true, false] {
        let world = World::new();
        let task = world.task("t");
        let mut both = [
            (Client::ClaudeCode, borrowed_hook(ONE, &task, &world.repo)),
            (Client::Cursor, cursors_own(ONE, &task, &world.repo)),
        ];
        if !borrowed_first {
            both.reverse();
        }

        for (at, (client, heard)) in both.iter().enumerate() {
            wrote(&world, *client, heard, AT + at as i128);
        }

        assert_eq!(world.referrings(&task).len(), 1, "{borrowed_first}");
        assert_eq!(session_said(&the_session(&world, &task)), ("cursor", ONE));
    }
}

#[test]
fn the_two_hooks_of_a_conversation_running_at_once_note_it_once() {
    let world = World::new();
    for round in 0..8 {
        let task = world.task(&format!("t{round}"));
        let both = [
            (Client::ClaudeCode, borrowed_hook(ONE, &task, &world.repo)),
            (Client::Cursor, cursors_own(ONE, &task, &world.repo)),
        ];
        let gate = std::sync::Barrier::new(both.len());

        std::thread::scope(|scope| {
            for (client, heard) in &both {
                let (world, gate) = (&world, &gate);
                scope.spawn(move || {
                    gate.wait();
                    wrote(world, *client, heard, AT);
                });
            }
        });

        assert_eq!(world.referrings(&task).len(), 1, "round {round}");
    }
}

#[test]
fn a_hook_that_read_its_clock_first_leaves_the_try_of_its_twin_alone() {
    let world = World::new();
    let task = world.task("t");
    let root = Session::noted(world.paths.cache(), ONE);
    let key = format!("noting-{}", printed(&format!("session {task}")));
    assert!(root.claim_at(&key, AT + SECOND / 1000));

    claude(&world, ONE, &task, AT);

    assert!(world.referrings(&task).is_empty());
}

#[test]
fn a_first_write_from_a_linked_worktree_notes_the_session_and_the_worktree_together() {
    let world = World::new();
    let task = world.task("t");
    let tree = world.worktree("tree", "feat/other");

    wrote(&world, Client::ClaudeCode, &write_in(ONE, &task, &tree), AT);

    let written = world.referrings(&task);
    assert_eq!(written.len(), 2);
    assert!(written[0].batch.is_some());
    assert_eq!(written[0].batch, written[1].batch);
    let trees = of_kind(&world, &task, RefKind::Worktree);
    assert_eq!(trees.len(), 1);
    assert_eq!(trees[0].repo.as_deref(), Some(REPO));
    assert_eq!(trees[0].branch.as_deref(), Some("feat/other"));
    assert_eq!(trees[0].computer, Some(world.computer()));
    assert_eq!(
        the_session(&world, &task).branch.as_deref(),
        Some("feat/other")
    );
}

#[test]
fn a_session_that_moves_to_a_worktree_adds_it_then_and_once() {
    let world = World::new();
    let task = world.task("t");
    claude(&world, ONE, &task, AT);
    let tree = world.worktree("tree", "feat/other");

    wrote(
        &world,
        Client::ClaudeCode,
        &write_in(ONE, &task, &tree),
        AT + SECOND,
    );
    wrote(
        &world,
        Client::ClaudeCode,
        &write_in(ONE, &task, &tree),
        AT + 60 * MINUTE,
    );

    assert_eq!(world.referrings(&task).len(), 2);
    assert_eq!(of_kind(&world, &task, RefKind::Worktree).len(), 1);
    assert_eq!(the_session(&world, &task).branch.as_deref(), Some("feat/x"));
}

#[test]
fn a_detached_worktree_is_noted_once_it_has_a_branch() {
    let world = World::new();
    let task = world.task("t");
    let tree = world.worktree("tree", "feat/other");
    git(&tree, &["checkout", "-q", "--detach"]);

    wrote(&world, Client::ClaudeCode, &write_in(ONE, &task, &tree), AT);

    assert_eq!(the_session(&world, &task).branch, None);
    assert_eq!(world.referrings(&task).len(), 1);

    git(&tree, &["checkout", "-q", "feat/other"]);
    let later = write_in(ONE, &task, &tree);
    wrote(&world, Client::ClaudeCode, &later, AT + 6 * MINUTE);

    assert_eq!(of_kind(&world, &task, RefKind::Worktree).len(), 1);
    assert_eq!(world.referrings(&task).len(), 2);
}

#[test]
fn a_branch_references_refuse_never_costs_the_session() {
    let world = World::new();
    let task = world.task("t");
    let other = world.repo.with_file_name("spaced");
    a_repo(&other, "feat/a\u{a0}b");

    wrote(
        &world,
        Client::ClaudeCode,
        &write_in(ONE, &task, &other),
        AT,
    );

    let kept = the_session(&world, &task);
    assert_eq!(session_said(&kept), ("claude-code", ONE));
    assert_eq!(kept.computer, Some(world.computer()));
    assert_eq!(kept.repo.as_deref(), Some(REPO));
    assert_eq!(kept.branch, None);
}

fn starts(world: &World, title: Option<&str>, at: i128) {
    let mut heard = json!({
        "session_id": ONE,
        "source": "startup",
        "cwd": world.repo.display().to_string(),
    });
    if let Some(title) = title {
        heard["session_title"] = json!(title);
    }
    world.run(Client::ClaudeCode, "start", &heard, at);
}

#[test]
fn the_title_said_at_the_start_is_kept_cut_and_without_its_credentials() {
    let world = World::new();
    let task = world.task("t");
    let secret = "ghp_FAKEsecretTOKEN1234567890abcdefgh";
    starts(
        &world,
        Some(&format!("Fix {secret} {}", "word ".repeat(60))),
        AT,
    );

    claude(&world, ONE, &task, AT + SECOND);

    let title = the_session(&world, &task).title.unwrap();
    assert!(title.starts_with("Fix "), "{title}");
    assert!(!title.contains("ghp_FAKE"), "{title}");
    assert!((100..=120).contains(&title.chars().count()), "{title}");
}

#[test]
fn a_later_start_with_no_title_forgets_it() {
    let world = World::new();
    let named = world.task("named");
    let unnamed = world.task("unnamed");
    starts(&world, Some("Export work"), AT);
    claude(&world, ONE, &named, AT + SECOND);

    starts(&world, None, AT + MINUTE);
    claude(&world, ONE, &unnamed, AT + 2 * MINUTE);

    assert_eq!(
        the_session(&world, &named).title.as_deref(),
        Some("Export work")
    );
    assert_eq!(the_session(&world, &unnamed).title, None);
}

#[test]
fn the_opening_names_the_session_that_wrote_and_never_the_one_starting() {
    for (starting, named) in [(TWO, true), (ONE, false)] {
        let world = World::new();
        let task = world.task("Ship the export");
        claude(&world, ONE, &task, AT);
        let start = json!({
            "session_id": starting,
            "source": "resume",
            "cwd": world.repo.display().to_string(),
        });

        let said = world.run(Client::ClaudeCode, "start", &start, AT + MINUTE);

        let said = text_of(said);
        assert!(said.contains("Ship the export"), "{said}");
        let line = format!("Its last session: Claude Code `{ONE}` on this computer");
        assert_eq!(said.contains(&line), named, "{said}");
    }
}

#[test]
fn a_busy_store_is_tried_again_only_after_five_minutes() {
    let world = World::new();
    let task = world.task("t");
    let agent = world.config().agent_id.unwrap();
    let held = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(world.paths.store().join(&agent.0).join(".lock"))
        .unwrap();
    held.try_lock().unwrap();

    claude(&world, ONE, &task, AT);
    held.unlock().unwrap();
    assert!(world.referrings(&task).is_empty());

    claude(&world, ONE, &task, AT + 5 * MINUTE - SECOND);
    assert!(world.referrings(&task).is_empty());

    claude(&world, ONE, &task, AT + 5 * MINUTE + SECOND);
    assert_eq!(world.referrings(&task).len(), 1);
}

fn taken_off(world: &World, task: &str) {
    let kept = the_session(world, task);
    let ops = references::remove(
        &world.state(),
        task.parse().unwrap(),
        kept.id,
        &world.computer(),
    )
    .unwrap();
    world.does(ops);
    assert!(world.referred(task).is_empty());
}

#[test]
fn a_reference_taken_off_stays_off_weeks_later_once_the_turns_are_swept() {
    let world = World::new();
    let task = world.task("Ship the export");
    claude(&world, ONE, &task, AT);
    taken_off(&world, &task);
    let turns = world.paths.cache().join("turns").join(ONE);
    assert!(turns.is_dir());
    let month = std::time::Duration::from_secs(30 * 24 * 60 * 60);

    sweep(world.paths.cache(), std::time::SystemTime::now() + month);
    assert!(!turns.exists());
    claude(&world, ONE, &task, AT + 60 * MINUTE);

    assert!(world.referred(&task).is_empty());
}

#[test]
fn a_reference_taken_off_is_not_put_back_by_naming_the_task_by_its_title() {
    let world = World::new();
    let task = world.task("Ship the export");
    claude(&world, ONE, &task, AT);
    taken_off(&world, &task);

    claude(&world, ONE, "Ship the export", AT + 60 * MINUTE);

    assert!(world.referred(&task).is_empty());
    assert_eq!(world.referrings(&task).len(), 2);
}

#[test]
fn a_reference_the_person_took_off_is_not_put_back_by_the_same_session() {
    let world = World::new();
    let task = world.task("t");
    claude(&world, ONE, &task, AT);
    let kept = the_session(&world, &task);
    let ops = references::remove(
        &world.state(),
        task.parse().unwrap(),
        kept.id,
        &world.computer(),
    )
    .unwrap();
    world.does(ops);

    claude(&world, ONE, &task, AT + 60 * MINUTE);

    assert!(world.referred(&task).is_empty());
}

fn noted_from_claude_code(world: &World, task: &str) {
    world.agent_does(
        "claude-code",
        Op::TaskLog {
            id: task.parse().unwrap(),
            d: LogAdd::new(Ulid::generate(), "the real write"),
        },
    );
}

fn told_to_another(world: &World) -> String {
    crate::mcp::opening(&world.paths, "cursor", &crate::mcp::Ours::default()).unwrap()
}

#[test]
fn noting_a_session_moves_nothing_and_leaves_the_real_writer_named() {
    let world = World::new();
    let written = world.task("Really written");
    let untouched = world.task("Only signed");
    noted_from_claude_code(&world, &written);
    let tree = world.worktree("tree", "feat/other");

    for task in [&written, &untouched] {
        wrote(&world, Client::Codex, &write_in(TWO, task, &tree), AT);
        assert_eq!(world.referrings(task).len(), 2);
    }

    let said = told_to_another(&world);
    assert!(said.contains("by Claude Code"), "{said}");
    assert!(!said.contains("by Codex"), "{said}");
    assert!(!said.contains("Only signed"), "{said}");
}

#[test]
fn completing_a_reference_already_there_moves_nothing_either() {
    let world = World::new();
    let task = world.task("Really written");
    noted_from_claude_code(&world, &task);
    let asked = Asked {
        kind: Some(RefKind::Session),
        agent: Some("codex".into()),
        session: Some(TWO.into()),
        ..Asked::default()
    };
    let Placed::Put { ops, .. } = references::put(
        &world.state(),
        task.parse().unwrap(),
        asked,
        &world.computer(),
    )
    .unwrap() else {
        panic!("put as a reference");
    };
    world.does(ops);
    assert!(told_to_another(&world).contains("by Claude Code"));

    wrote(
        &world,
        Client::Codex,
        &write_in(TWO, &task, &world.repo),
        AT,
    );
    assert_eq!(the_session(&world, &task).computer, Some(world.computer()));

    let said = told_to_another(&world);
    assert!(said.contains("by Claude Code"), "{said}");
    assert!(!said.contains("by Codex"), "{said}");
}

#[test]
fn a_title_that_named_no_task_is_not_looked_up_again_for_five_minutes() {
    let world = World::new();

    claude(&world, ONE, "Ship it", AT);
    let task = world.task("Ship it");
    claude(&world, ONE, "Ship it", AT + MINUTE);
    assert!(world.referrings(&task).is_empty());
    claude(&world, ONE, "Ship it", AT + 6 * MINUTE);

    assert_eq!(world.referrings(&task).len(), 1);
}
