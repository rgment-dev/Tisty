use super::*;
use tisty_core::event::{Body, DocAdd, LogAdd, RecordAdd, Said, StepAdd, TaskAdd, TaskPatch};
use tisty_core::model::{RecordKind, RecordStage};
use ulid::Ulid;

const MR: &str = "https://gl.example/mr/7";
const PR: &str = "https://github.com/o/r/pull/9";
const UUID: &str = "0f8e2c1a-1111-4222-8333-944455556666";

fn opened(room: &Path) -> Session {
    let paths = tisty_core::Paths::new(room.join("data"), room.join("config"));
    Session::at(paths).unwrap()
}

fn tasked(session: &mut Session, title: &str) -> TaskId {
    let id = Ulid::generate();
    session
        .commit(Op::TaskAdd {
            id,
            d: TaskAdd::new(title, "a0"),
        })
        .unwrap();
    id
}

fn part(session: &mut Session, whole: TaskId, title: &str) -> TaskId {
    let id = Ulid::generate();
    let mut d = TaskAdd::new(title, "a1");
    d.part_of = Some(whole);
    session.commit(Op::TaskAdd { id, d }).unwrap();
    id
}

fn stepped(session: &mut Session, task: TaskId, order: &str) -> StepId {
    let step = Ulid::generate();
    session
        .commit(Op::StepAdd {
            id: task,
            d: StepAdd {
                step,
                text: "measure".into(),
                order: order.into(),
            },
        })
        .unwrap();
    step
}

fn papered(session: &mut Session, body: &str, of: impl Fn(&mut DocAdd)) -> (Ulid, String) {
    let device = session.store.device().clone();
    let made = tisty_core::docs::create(&session.paths.docs(), &device, body).unwrap();
    let mut d = DocAdd {
        file: made.id.clone(),
        order: "a".to_string(),
        ..Default::default()
    };
    of(&mut d);
    let id = Ulid::generate();
    session.commit(Op::DocAdd { id, d }).unwrap();
    (id, made.id)
}

fn recorded(session: &mut Session, task: TaskId, kind: RecordKind, url: Option<&str>) {
    let mut d = RecordAdd::new(Ulid::generate(), kind, "a record", RecordStage::Open);
    d.url = url.map(str::to_string);
    session.commit(Op::TaskRecord { id: task, d }).unwrap();
}

fn text(said: &str) -> Typed {
    Typed {
        text: said.to_string(),
        ..Typed::default()
    }
}

fn of_kind(kind: &str, said: &str) -> Typed {
    Typed {
        kind: Some(kind.to_string()),
        ..text(said)
    }
}

fn titled(said: &str, title: &str) -> Typed {
    Typed {
        title: Some(title.to_string()),
        ..text(said)
    }
}

fn add(session: &mut Session, task: TaskId, said: &str) -> Told {
    put(session, task, None, &text(said)).unwrap()
}

fn said(session: &Session, task: TaskId) -> serde_json::Value {
    serde_json::to_value(listed(session, task).unwrap()).unwrap()
}

fn own(session: &Session, task: TaskId) -> Vec<serde_json::Value> {
    said(session, task)["own"].as_array().unwrap().clone()
}

fn targets(session: &Session, task: TaskId) -> Vec<String> {
    own(session, task)
        .iter()
        .map(|one| one["target"].as_str().unwrap().to_string())
        .collect()
}

fn id_of_only(session: &Session, task: TaskId) -> Ulid {
    let all = own(session, task);
    assert_eq!(all.len(), 1, "{all:?}");
    all[0]["id"].as_str().unwrap().parse().unwrap()
}

fn refusal<T: std::fmt::Debug>(answer: Answer<T>) -> &'static str {
    answer.unwrap_err().code
}

fn looked(session: &Session, task: TaskId, typed: Typed) -> Read {
    read(session, task, None, &typed).unwrap()
}

#[test]
fn a_web_link_is_listed_as_a_reference_and_noted_for_older_builds() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");

    put(&mut session, id, None, &titled(MR, "MR 7")).unwrap();

    let all = own(&session, id);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["from"], "reference");
    assert_eq!(all[0]["kind"], "web");
    assert_eq!(all[0]["target"], MR);
    assert_eq!(all[0]["title"], "MR 7");
    let log = &session.state.tasks[&id].log;
    assert_eq!(log.len(), 1);
    assert!(log[0].backing);
}

#[test]
fn a_link_with_parentheses_is_kept_whole() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let wiki = "https://en.wikipedia.org/wiki/Rust_(programming_language)";

    put(&mut session, id, None, &titled(wiki, "Rust [lang]")).unwrap();

    assert_eq!(targets(&session, id), [wiki]);
}

#[test]
fn the_same_link_a_second_time_is_refused_and_listed_once() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    add(&mut session, id, MR);

    let again = put(&mut session, id, None, &text(&format!("  {MR}  ")));

    assert_eq!(refusal(again), "referAlready");
    assert_eq!(targets(&session, id), [MR]);
    assert_eq!(session.state.tasks[&id].log.len(), 1);
}

#[test]
fn a_link_loses_its_user_and_password_and_is_the_same_link_without_them() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let clean = "https://gl.example/mr/7_(b)?q=a%20b#n";
    add(
        &mut session,
        id,
        "https://ana:hunter2@gl.example/mr/7_(b)?q=a%20b#n",
    );

    for other in ["https://ghp_token@gl.example/mr/7_(b)?q=a%20b#n", clean] {
        let again = put(&mut session, id, None, &text(other));
        assert_eq!(refusal(again), "referAlready", "{other}");
    }

    assert_eq!(targets(&session, id), [clean]);
    let note = &session.state.tasks[&id].log[0].body;
    assert!(!note.contains("hunter2"), "{note}");
}

#[test]
fn a_title_that_repeats_the_address_brings_no_password_into_the_note() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let said = "https://ana:hunter2@gl.example/mr/7";

    put(&mut session, id, None, &titled(said, MR)).unwrap();

    assert!(!session.state.tasks[&id].log[0].body.contains("hunter2"));
}

#[test]
fn a_key_taken_out_of_an_address_is_told_as_cut_and_one_that_stays_as_left() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let token = "ghp_FAKEsecretTOKEN1234567890abcdefgh";

    let cut = add(
        &mut session,
        id,
        &format!("https://ci.example/run?token={token}"),
    );
    let password = add(&mut session, id, "https://ana:hunter2@gl.example/mr/8");
    let left = add(
        &mut session,
        id,
        &format!("https://ci.example/runs/{token}"),
    );
    let plain = add(&mut session, id, "https://ci.example/run?page=2");

    assert_eq!(cut.key, Some(KeySeen::Cut));
    assert_eq!(password.key, Some(KeySeen::Cut));
    assert_eq!(left.key, Some(KeySeen::Left));
    assert_eq!(
        serde_json::to_value(cut).unwrap(),
        serde_json::json!({ "key": "cut" })
    );
    assert_eq!(
        serde_json::to_value(left).unwrap(),
        serde_json::json!({ "key": "left" })
    );
    assert_eq!(serde_json::to_value(plain).unwrap(), serde_json::json!({}));
}

#[test]
fn links_written_on_the_page_of_the_task_and_of_a_step_are_listed() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let step = stepped(&mut session, id, "a0");
    put(&mut session, id, None, &titled(MR, "MR 7")).unwrap();
    let page = format!("See [seven]({MR}) and [design](https://gl.example/page).\n");
    papered(&mut session, &page, |d| d.task_of = Some(id));
    papered(&mut session, "See <https://gl.example/step>.\n", |d| {
        d.step_of = Some(step);
    });

    let all = own(&session, id);

    assert_eq!(all.len(), 3, "{all:?}");
    let written: Vec<&serde_json::Value> = all.iter().filter(|one| one["from"] == "link").collect();
    assert_eq!(written.len(), 2);
    let on_step = all
        .iter()
        .find(|one| one["target"] == "https://gl.example/step")
        .unwrap();
    assert_eq!(on_step["step"], step.to_string());
}

#[test]
fn a_later_turn_of_a_routine_reads_the_links_of_the_page_it_shares() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let first = tasked(&mut session, "watering");
    let second = Ulid::generate();
    let mut d = TaskAdd::new("watering", "a1");
    d.after = Some(first);
    session.commit(Op::TaskAdd { id: second, d }).unwrap();
    papered(&mut session, "See <https://gl.example/guide>.\n", |d| {
        d.task_of = Some(first);
    });

    assert_eq!(targets(&session, second), ["https://gl.example/guide"]);
}

#[test]
fn a_page_lists_neither_its_own_task_nor_its_parts() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let other = tasked(&mut session, "review contract");
    let piece = part(&mut session, id, "measure");
    let page = format!(
        "![measure](tisty:task/{piece})\n\n[here](tisty:task/{id}#measure) and [other](tisty:task/{other})\n"
    );
    papered(&mut session, &page, |d| d.task_of = Some(id));

    assert_eq!(targets(&session, id), [format!("tisty:task/{other}")]);
}

#[test]
fn a_document_and_a_task_read_with_their_current_titles() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let other = tasked(&mut session, "review contract");
    let (doc, file) = papered(&mut session, "# Signed contract\n", |_| {});
    let d = Said {
        title: "Signed contract".into(),
        ..Said::default()
    };
    session.commit(Op::DocSaid { id: doc, d }).unwrap();

    add(&mut session, id, &format!("tisty:doc/{file}"));
    add(&mut session, id, &format!("tisty:task/{other}"));

    let all = own(&session, id);
    let kinds: Vec<(&str, &str)> = all
        .iter()
        .map(|one| {
            (
                one["kind"].as_str().unwrap(),
                one["title"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        [("doc", "Signed contract"), ("task", "review contract")]
    );
    assert!(all.iter().all(|one| one.get("gone").is_none()));
    assert!(all.iter().all(|one| one.get("away").is_none()));
}

#[test]
fn a_document_named_by_its_id_and_by_its_file_is_one_reference() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let (doc, file) = papered(&mut session, "# Signing notes\n", |_| {});

    add(&mut session, id, &format!("tisty:doc/{doc}"));
    let by_file = put(&mut session, id, None, &text(&format!("tisty:doc/{file}")));

    assert_eq!(refusal(by_file), "referAlready");
    assert_eq!(targets(&session, id), [format!("tisty:doc/{file}")]);
}

#[test]
fn a_task_cannot_point_at_itself() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");

    let itself = put(&mut session, id, None, &text(&format!("tisty:task/{id}")));

    assert_eq!(refusal(itself), "referItself");
    assert!(own(&session, id).is_empty());
}

#[test]
fn a_task_or_document_that_does_not_exist_is_refused() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let nowhere = Ulid::generate();

    for missing in [
        format!("tisty:task/{nowhere}"),
        "tisty:doc/missing.md".into(),
    ] {
        let refused = put(&mut session, id, None, &text(&missing));
        assert_eq!(refusal(refused), "referNoTarget", "{missing}");
    }
    let lost = put(&mut session, nowhere, None, &text(MR));

    assert_eq!(refusal(lost), "notATaskId");
    assert_eq!(refusal(listed(&session, nowhere)), "notATaskId");
    assert!(own(&session, id).is_empty());
}

#[test]
fn only_web_addresses_are_taken_as_links_and_paths_are_told_apart() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");

    for bad in ["ftp://files.example/a", "not a url", "https://"] {
        let refused = put(&mut session, id, None, &text(bad));
        assert_eq!(refusal(refused), "referNotALink", "{bad}");
    }
    for path in [
        r"C:\reports\x.txt",
        "D:/reports",
        "/home/x/notes",
        "~/x",
        r"\\server\x",
        "file:///etc/passwd",
    ] {
        let refused = put(&mut session, id, None, &text(path));
        assert_eq!(refusal(refused), "referAPath", "{path}");
    }
    assert!(own(&session, id).is_empty());
}

#[test]
fn a_closed_task_still_takes_references() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    session.commit(Op::TaskDone { id, filled: false }).unwrap();

    add(&mut session, id, MR);

    assert_eq!(targets(&session, id), [MR]);
}

#[test]
fn a_dropped_or_hidden_task_takes_no_references() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let dropped = tasked(&mut session, "dropped");
    let hidden = tasked(&mut session, "hidden");
    session.commit(Op::TaskDrop { id: dropped }).unwrap();
    session.commit(Op::TaskHide { id: hidden }).unwrap();

    for id in [dropped, hidden] {
        assert_eq!(
            refusal(put(&mut session, id, None, &text(MR))),
            "referPutAway"
        );
        assert_eq!(looked(&session, id, text(MR)).refused, Some("referPutAway"));
    }
}

#[test]
fn a_record_is_not_listed_and_its_link_is_refused_as_already_recorded() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    recorded(&mut session, id, RecordKind::Pr, Some(PR));

    let again = put(&mut session, id, None, &text(PR));

    assert_eq!(refusal(again), "referRecorded");
    assert_eq!(
        looked(&session, id, text(PR)).refused,
        Some("referRecorded")
    );
    assert!(own(&session, id).is_empty());
}

#[test]
fn the_list_is_sorted_by_kind() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let other = tasked(&mut session, "review contract");

    add(&mut session, id, &format!("tisty:task/{other}"));
    add(&mut session, id, "https://example.com/spec");
    add(&mut session, id, "https://github.com/o/r/issues/4");
    add(&mut session, id, PR);

    let kinds: Vec<String> = own(&session, id)
        .iter()
        .map(|one| one["kind"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(kinds, ["pr", "issue", "web", "task"]);
}

#[test]
fn reading_tells_the_kind_and_the_title_and_writes_nothing() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");

    let told = looked(&session, id, text(PR));

    assert_eq!(told.kind, RefKind::read("pr"));
    assert_eq!(told.title, link_kind::recognise(PR, None).title);
    assert_eq!(told.refused, None);
    assert!(session.state.tasks[&id].referred.is_empty());
    assert!(session.state.tasks[&id].log.is_empty());
}

#[test]
fn reading_says_why_it_would_not_be_taken() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    add(&mut session, id, MR);
    let session_of = |said: &str| Typed {
        agent: Some("claude-code".into()),
        ..of_kind("session", said)
    };

    for (typed, code) in [
        (text("   "), "referNothing"),
        (text("some words"), "referNotALink"),
        (text(r"C:\x"), "referAPath"),
        (text("/home/x"), "referAPath"),
        (text("~/x"), "referAPath"),
        (text(r"\\server\x"), "referAPath"),
        (text("file:notes"), "referAPath"),
        (text(MR), "referAlready"),
        (of_kind("branch", "a..b"), "referNotABranch"),
        (of_kind("commit", "abc"), "referNotACommit"),
        (session_of("not-a-uuid"), "referNotASession"),
    ] {
        let words = typed.text.clone();
        assert_eq!(looked(&session, id, typed).refused, Some(code), "{words}");
    }
    let lost = read(&session, Ulid::generate(), None, &text(MR));
    assert_eq!(refusal(lost), "notATaskId");
}

#[test]
fn words_alone_are_taken_for_the_kinds_that_need_no_link() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let hash = "0123456789abcdef0123456789abcdef01234567";

    put(&mut session, id, None, &of_kind("ticket", "ABC-123")).unwrap();
    put(&mut session, id, None, &text(hash)).unwrap();
    put(&mut session, id, None, &of_kind("branch", "feat/a")).unwrap();
    put(&mut session, id, None, &of_kind("worktree", "feat/b")).unwrap();

    let all = own(&session, id);
    let find = |kind: &str| all.iter().find(|one| one["kind"] == kind).unwrap().clone();
    assert_eq!(find("ticket")["title"], "ABC-123");
    assert_eq!(find("commit")["commit"], hash);
    assert_eq!(find("branch")["branch"], "feat/a");
    assert_eq!(find("worktree")["branch"], "feat/b");
    assert_eq!(all.len(), 4);
}

#[test]
fn a_pasted_resume_line_becomes_a_session_of_this_computer() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let line = format!("  claude   --resume {UUID}  ");

    let told = looked(&session, id, text(&line));
    put(&mut session, id, None, &text(&line)).unwrap();

    assert_eq!(told.kind, RefKind::read("session"));
    assert_eq!(told.agent.as_deref(), Some("claude-code"));
    assert_eq!(told.refused, None);
    let held = &session.state.tasks[&id].referred[0];
    assert_eq!(held.computer.as_ref(), Some(&session.config.device_id));
    let all = own(&session, id);
    assert_eq!(all[0]["kind"], "session");
    assert_eq!(all[0]["session"], UUID);
    assert_eq!(all[0]["agent"], "claude-code");
    assert_eq!(
        all[0]["resume"],
        serde_json::json!({
            "line": format!("claude --resume {UUID}"),
            "in_its_folder": false,
        })
    );
    assert!(all[0].get("elsewhere").is_none());
}

#[test]
fn a_session_of_another_computer_names_it_and_offers_no_resume() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let asked = Asked {
        agent: Some("claude-code".into()),
        session: Some(UUID.into()),
        computer: Some(DeviceId("dev_other".into())),
        ..Asked::default()
    };
    let by = session.config.device_id.clone();
    let Placed::Put { ops, .. } = pointing::put(&session.state, id, asked, &by).unwrap() else {
        panic!("not put");
    };
    session.commit_all(ops).unwrap();

    let all = own(&session, id);

    assert_eq!(
        all[0]["elsewhere"],
        session.state.called(&DeviceId("dev_other".into()))
    );
    assert!(all[0].get("resume").is_none());
}

#[test]
fn a_link_put_on_a_second_step_is_raised_to_the_task() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let one = stepped(&mut session, id, "a0");
    let two = stepped(&mut session, id, "a1");

    let first = put(&mut session, id, Some(one), &text(MR)).unwrap();
    assert!(!first.raised);
    assert_eq!(own(&session, id)[0]["step"], one.to_string());
    let seen = read(&session, id, Some(two), &text(MR)).unwrap();
    let second = put(&mut session, id, Some(two), &text(MR)).unwrap();

    assert_eq!(seen.refused, None);
    assert!(second.raised);
    assert!(own(&session, id)[0].get("step").is_none());
}

#[test]
fn a_change_takes_another_kind_and_title_and_an_empty_title_clears_it() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let page = "https://example.com/spec";
    put(&mut session, id, None, &titled(page, "Spec")).unwrap();
    let held = id_of_only(&session, id);

    let typed = Typed {
        kind: Some("design".into()),
        title: Some("  Mockup ".into()),
        ..Typed::default()
    };
    change(&mut session, id, held, &typed).unwrap();
    let all = own(&session, id);
    assert_eq!(all[0]["kind"], "design");
    assert_eq!(all[0]["title"], "Mockup");
    assert_eq!(all[0]["target"], page);

    change(&mut session, id, held, &titled("", "")).unwrap();
    assert_eq!(session.state.tasks[&id].referred[0].title, None);
    assert_ne!(own(&session, id)[0]["title"], "Mockup");
}

#[test]
fn a_change_of_words_moves_the_address_of_a_link_and_tells_of_a_key() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    add(&mut session, id, MR);
    let held = id_of_only(&session, id);
    let secret = "https://ci.example/run?token=ghp_FAKEsecretTOKEN1234567890abcdefgh";

    let told = change(&mut session, id, held, &text(secret)).unwrap();

    assert_eq!(told.key, Some(KeySeen::Cut));
    assert_eq!(targets(&session, id), ["https://ci.example/run"]);
}

#[test]
fn a_change_of_words_renames_a_branch_and_a_commit() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let piece = tasked(&mut session, "other");
    let old = "0123456789abcdef0123456789abcdef01234567";
    let new = "abcdef0123456789abcdef0123456789abcdef01";
    put(&mut session, id, None, &of_kind("branch", "feat/a")).unwrap();
    put(&mut session, piece, None, &text(old)).unwrap();

    let held = id_of_only(&session, id);
    change(&mut session, id, held, &text("feat/b")).unwrap();
    let held = id_of_only(&session, piece);
    change(&mut session, piece, held, &text(new)).unwrap();

    assert_eq!(own(&session, id)[0]["branch"], "feat/b");
    assert_eq!(own(&session, piece)[0]["commit"], new);
}

#[test]
fn a_change_of_a_reference_that_is_gone_is_refused() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");

    let gone = change(&mut session, id, Ulid::generate(), &titled("", "x"));

    assert_eq!(refusal(gone), "referGone");
}

#[test]
fn a_reference_moves_to_a_step_back_to_the_task_and_to_the_whole() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let whole = tasked(&mut session, "move house");
    let piece = part(&mut session, whole, "pack");
    let step = stepped(&mut session, piece, "a0");
    add(&mut session, piece, MR);
    let held = id_of_only(&session, piece);
    let by = session.config.device_id.clone();
    let carried = |session: &mut Session, to: TaskId, on: Option<StepId>| {
        let ops = pointing::carry(&session.state, piece, held, to, on, &by).unwrap();
        kept(session, ops).unwrap();
    };

    carried(&mut session, piece, Some(step));
    assert_eq!(own(&session, piece)[0]["step"], step.to_string());
    carried(&mut session, piece, None);
    assert!(own(&session, piece)[0].get("step").is_none());
    carried(&mut session, whole, None);

    assert!(own(&session, piece).is_empty());
    assert_eq!(targets(&session, whole), [MR]);
}

#[test]
fn a_removed_reference_leaves_the_list() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    add(&mut session, id, MR);
    let held = id_of_only(&session, id);
    let by = session.config.device_id.clone();

    let ops = pointing::remove(&session.state, id, held, &by).unwrap();
    kept(&mut session, ops).unwrap();

    assert!(own(&session, id).is_empty());
}

#[test]
fn a_whole_counts_what_each_part_holds_by_kind_and_leaves_pending_out() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let whole = tasked(&mut session, "move house");
    let full = part(&mut session, whole, "pack");
    let waiting = part(&mut session, whole, "wait");
    add(&mut session, full, "https://example.com/a");
    add(&mut session, full, "https://example.com/b");
    recorded(&mut session, full, RecordKind::Pr, Some(PR));
    recorded(&mut session, waiting, RecordKind::Pending, None);

    let told = said(&session, whole);

    assert_eq!(
        told["parts"],
        serde_json::json!([{
            "part": full.to_string(),
            "kinds": { "pr": 1, "web": 2 },
        }])
    );
}

#[test]
fn a_document_that_is_put_away_or_no_longer_there_says_so() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let (doc, file) = papered(&mut session, "# Certificates\n", |_| {});
    add(&mut session, id, &format!("tisty:doc/{file}"));

    session.commit(Op::DocArchive { id: doc }).unwrap();
    assert_eq!(own(&session, id)[0]["away"], true);
    assert!(own(&session, id)[0].get("gone").is_none());

    session.commit(Op::DocDelete { id: doc }).unwrap();
    assert_eq!(own(&session, id)[0]["gone"], true);
}

#[test]
fn a_file_is_weighed_and_said_gone_once_it_is_not_there() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let held = session.paths.data().join("attachments");
    std::fs::create_dir_all(&held).unwrap();
    std::fs::write(held.join("note-0123abcd.png"), b"twelve bytes").unwrap();
    add(&mut session, id, "attachments/note-0123abcd.png");

    let all = own(&session, id);
    assert_eq!(all[0]["kind"], "file");
    assert_eq!(all[0]["bytes"], 12);
    assert!(all[0].get("gone").is_none());

    std::fs::remove_file(held.join("note-0123abcd.png")).unwrap();
    let all = own(&session, id);
    assert_eq!(all[0]["gone"], true);
    assert!(all[0].get("bytes").is_none());
}

#[test]
fn the_list_names_the_resumable_agents_and_those_it_holds() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let typed = Typed {
        agent: Some("cursor".into()),
        ..of_kind("session", "abc-123")
    };
    put(&mut session, id, None, &typed).unwrap();

    let agents = said(&session, id)["agents"].clone();

    for client in resuming::clients().chain(["cursor"]) {
        assert_eq!(agents[client], agent::client_named(client), "{client}");
    }
    assert!(own(&session, id)[0].get("resume").is_none());
}

#[test]
fn a_document_or_a_task_put_without_a_title_keeps_the_one_it_has_and_shows_the_current_one() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let other = tasked(&mut session, "review contract");
    let (doc, file) = papered(&mut session, "# Signed contract\n", |_| {});
    let say = |session: &mut Session, title: &str| {
        let d = Said {
            title: title.into(),
            ..Said::default()
        };
        session.commit(Op::DocSaid { id: doc, d }).unwrap();
    };
    say(&mut session, "Signed contract");
    add(&mut session, id, &format!("tisty:doc/{file}"));
    add(&mut session, id, &format!("tisty:task/{other}"));

    say(&mut session, "Renamed contract");
    let d = TaskPatch {
        title: Some("renamed task".into()),
        ..Default::default()
    };
    session.commit(Op::TaskUpdate { id: other, d }).unwrap();

    let kept: Vec<Option<&str>> = session.state.tasks[&id]
        .referred
        .iter()
        .map(|one| one.title.as_deref())
        .collect();
    assert_eq!(kept, [Some("Signed contract"), Some("review contract")]);
    let shown: Vec<serde_json::Value> = own(&session, id)
        .iter()
        .map(|one| one["title"].clone())
        .collect();
    assert_eq!(shown, ["Renamed contract", "renamed task"]);
}

#[test]
fn a_task_with_one_note_and_two_references_counts_one_in_its_journal() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let d = LogAdd::new(Ulid::generate(), "called them");
    session.commit(Op::TaskLog { id, d }).unwrap();

    add(&mut session, id, MR);
    add(&mut session, id, "https://x.test/b");

    let task = &session.state.tasks[&id];
    assert_eq!(task.log.iter().filter(|one| one.backing).count(), 2);
    assert_eq!(task.volume.journal, 1);
}

#[test]
fn reading_names_an_agent_only_when_the_pasted_line_names_it() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let typed = Typed {
        agent: Some("claude-code".into()),
        ..of_kind("session", UUID)
    };

    let bare = looked(&session, id, typed);
    let line = looked(&session, id, text(&format!("codex resume {UUID}")));

    assert_eq!((bare.refused, bare.agent), (None, None));
    assert_eq!(line.agent.as_deref(), Some("codex"));
}

#[test]
fn adding_a_task_again_after_a_rename_is_refused_and_keeps_the_title_it_had() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let other = tasked(&mut session, "review contract");
    let target = format!("tisty:task/{other}");
    add(&mut session, id, &target);
    let d = TaskPatch {
        title: Some("renamed task".into()),
        ..Default::default()
    };
    session.commit(Op::TaskUpdate { id: other, d }).unwrap();

    let again = put(&mut session, id, None, &text(&target));

    assert_eq!(refusal(again), "referAlready");
    let held = &session.state.tasks[&id].referred[0];
    assert_eq!(held.title.as_deref(), Some("review contract"));
}

#[test]
fn a_task_put_by_its_address_link_keeps_its_title_cut_to_three_hundred_characters() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let other = tasked(&mut session, &"a".repeat(400));

    add(&mut session, id, &format!("tisty://task?id={other}"));

    let held = &session.state.tasks[&id].referred[0];
    assert_eq!(held.title.as_deref(), Some("a".repeat(300).as_str()));
}

#[test]
fn a_pull_request_only_written_in_the_description_is_listed_until_a_record_holds_it() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let d = Body {
        body: Some(format!("see [nine]({PR})")),
    };
    session.commit(Op::TaskDescribe { id, d }).unwrap();

    let all = own(&session, id);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["from"], "link");
    assert_eq!(all[0]["kind"], "pr");
    assert_eq!(all[0]["title"], "nine");

    recorded(&mut session, id, RecordKind::Pr, Some(PR));

    assert!(own(&session, id).is_empty());
}

#[test]
fn a_put_leaves_the_description_alone_and_takes_a_blank_title_as_none() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let d = Body {
        body: Some("the page".into()),
    };
    session.commit(Op::TaskDescribe { id, d }).unwrap();

    put(&mut session, id, None, &titled(MR, "  ")).unwrap();

    let task = &session.state.tasks[&id];
    assert_eq!(task.description.as_deref(), Some("the page"));
    assert_eq!(task.referred[0].title, None);
}

#[test]
fn a_part_referred_to_by_hand_is_listed() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let piece = part(&mut session, id, "measure");

    add(&mut session, id, &format!("tisty:task/{piece}"));

    assert_eq!(targets(&session, id), [format!("tisty:task/{piece}")]);
}

#[test]
fn a_document_linked_only_on_a_page_shows_its_current_title_over_the_words_of_the_link() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let (doc, file) = papered(&mut session, "# Signed contract\n", |_| {});
    let d = Said {
        title: "Signed contract".into(),
        ..Said::default()
    };
    session.commit(Op::DocSaid { id: doc, d }).unwrap();
    papered(
        &mut session,
        &format!("See [draft](tisty:doc/{file}).\n"),
        |d| d.task_of = Some(id),
    );

    assert_eq!(own(&session, id)[0]["title"], "Signed contract");
}

#[test]
fn what_is_only_a_name_keeps_its_words_beside_the_title_and_never_repeats_them() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let named = |kind: &str, words: &str, title: &str| Typed {
        title: Some(title.into()),
        ..of_kind(kind, words)
    };

    for typed in [
        named("ticket", "REC-41", "Fix the pump"),
        named("release", "v2.0", "v2.0 goes out"),
        named("other", "blue folder", "Receipts"),
    ] {
        put(&mut session, id, None, &typed).unwrap();
    }

    let mut titles: Vec<String> = own(&session, id)
        .iter()
        .map(|one| one["title"].as_str().unwrap().to_string())
        .collect();
    titles.sort();
    assert_eq!(
        titles,
        [
            "REC-41 · Fix the pump",
            "blue folder · Receipts",
            "v2.0 goes out"
        ]
    );
}

#[test]
fn a_link_already_on_the_task_is_not_told_as_raised_when_a_step_names_it() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let step = stepped(&mut session, id, "a0");
    add(&mut session, id, MR);

    let told = put(&mut session, id, Some(step), &titled(MR, "MR 7")).unwrap();

    assert!(!told.raised);
}

fn told_of(session: &Session, task: TaskId) -> Vec<String> {
    let log = tisty_core::store::read_all(session.paths.store()).unwrap();
    let story = tisty_core::api::tasks::story::story(&log, task);
    serde_json::to_value(&story.pages)
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|page| page["chapter"].as_str().unwrap().to_string())
        .filter(|one| one != "born")
        .collect()
}

#[test]
fn a_reference_asked_for_again_with_a_title_is_told_and_counted_once() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let whole = tasked(&mut session, "launch");
    let id = part(&mut session, whole, "report");
    add(&mut session, id, MR);

    put(&mut session, id, None, &titled(MR, "MR 7")).unwrap();

    assert_eq!(told_of(&session, id), ["joined", "referred", "rereferred"]);
    assert_eq!(own(&session, id).len(), 1);
    assert_eq!(
        said(&session, whole)["parts"][0]["kinds"],
        serde_json::json!({ "web": 1 })
    );
    let task = &session.state.tasks[&id];
    assert!(task.log.len() > 1);
    assert!(task.log.iter().all(|entry| entry.backing));
    assert_eq!(task.journal_count(), 0);
}

#[test]
fn a_session_kept_by_itself_and_completed_later_is_one_row_and_no_note() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let id = tasked(&mut session, "report");
    let by = session.config.device_id.clone();
    let bare = Asked {
        kind: Some(RefKind::Session),
        agent: Some("claude-code".into()),
        session: Some(UUID.into()),
        computer: Some(by.clone()),
        ..Asked::default()
    };
    let whole = Asked {
        title: Some("Fix the pump".into()),
        branch: Some("fix/pump".into()),
        ..bare.clone()
    };

    for asked in [bare, whole.clone(), whole] {
        let Placed::Put { ops, .. } = pointing::put(&session.state, id, asked, &by).unwrap() else {
            panic!("a session is no record");
        };
        kept(&mut session, ops).unwrap();
    }

    assert_eq!(told_of(&session, id), ["referred", "rereferred"]);
    let rows = own(&session, id);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["title"], "Fix the pump");
    assert!(rows[0]["resume"]["line"].as_str().unwrap().ends_with(UUID));
    assert_eq!(session.state.tasks[&id].journal_count(), 0);
}
