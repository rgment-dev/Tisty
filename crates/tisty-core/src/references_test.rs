use super::*;
use crate::event::{DocAdd, Event, LogAdd, Op, RecordAdd, StepAdd, TaskAdd, TaskPatch};
use crate::model::DocId;
use ulid::Ulid;

const PR: &str = "https://github.com/owner/repo/pull/3";
const WEB: &str = "https://example.com/spec";

fn me() -> DeviceId {
    DeviceId("dev_me".into())
}

struct Log {
    events: Vec<Event>,
}

impl Log {
    fn say(&mut self, op: Op) {
        let seconds = crate::door::AGENTS_WIDER_FROM.as_second() + self.events.len() as i64;
        self.events.push(Event::new(
            me(),
            jiff::Timestamp::from_second(seconds).unwrap(),
            op,
        ));
    }

    fn state(&self) -> State {
        State::replay(&self.events)
    }

    fn task(&mut self, title: &str) -> TaskId {
        let id = Ulid::generate();
        self.say(Op::TaskAdd {
            id,
            d: TaskAdd::new(title, "a0"),
        });
        id
    }

    fn step(&mut self, task: TaskId, text: &str) -> StepId {
        let step = Ulid::generate();
        self.say(Op::StepAdd {
            id: task,
            d: StepAdd {
                step,
                text: text.into(),
                order: format!("a{}", self.events.len()),
            },
        });
        step
    }

    fn note(&mut self, task: TaskId, body: &str) {
        self.say(Op::TaskLog {
            id: task,
            d: LogAdd::new(Ulid::generate(), body),
        });
    }

    fn doc(&mut self, file: &str, task_of: Option<TaskId>, step_of: Option<StepId>) -> DocId {
        let id = Ulid::generate();
        self.say(Op::DocAdd {
            id,
            d: DocAdd {
                step_of,
                wrote: None,
                guest: false,
                sown: false,
                made: None,
                by: None,
                said: None,
                file: file.into(),
                order: "a0".into(),
                folder: None,
                page_of: None,
                task_of,
                edited: None,
                born_open: false,
            },
        });
        id
    }

    fn put(&mut self, task: TaskId, asked: Asked) -> RefId {
        let Ok(Placed::Put { reference, ops, .. }) = put(&self.state(), task, asked, &me()) else {
            panic!("not put");
        };
        ops.into_iter().for_each(|op| self.say(op));
        reference
    }

    fn all(&self, task: TaskId) -> Vec<Gathered> {
        let state = self.state();
        gathered(&state, None, &state.tasks[&task])
    }
}

fn log() -> Log {
    Log { events: Vec::new() }
}

fn to(target: &str) -> Asked {
    Asked {
        target: Some(target.into()),
        ..Asked::default()
    }
}

#[test]
fn each_destination_is_listed_once_a_record_over_a_reference_over_a_link() {
    let mut log = log();
    let task = log.task("ship it");
    let branch = "https://example.com/both";
    log.put(task, to(branch));
    log.put(task, to(PR));
    let mut d = RecordAdd::new(Ulid::generate(), RecordKind::Pr, "Fix", RecordStage::Open);
    d.url = Some(PR.into());
    log.say(Op::TaskRecord { id: task, d });
    log.note(task, &format!("see <{PR}>, <{branch}> and <{WEB}>"));

    let mut from: Vec<_> = log
        .all(task)
        .into_iter()
        .map(|one| (one.target.unwrap(), one.from))
        .collect();
    from.sort_by(|a, b| a.0.cmp(&b.0));

    assert_eq!(
        from,
        [
            (branch.to_string(), Origin::Reference),
            (WEB.to_string(), Origin::Link),
            (PR.to_string(), Origin::Record),
        ]
    );
}

#[test]
fn a_loose_link_has_the_id_it_would_have_as_a_reference() {
    let mut log = log();
    let other = log.task("call the bank");
    log.doc("dev_me-0001", None, None);
    let targets = [
        WEB.to_string(),
        format!("tisty:task/{other}"),
        "tisty:doc/dev_me-0001".to_string(),
        "attachments/map-1a2b3c4d.png".to_string(),
    ];
    for target in targets {
        let mut alone = log.task("another");
        log.note(alone, &format!("[x]({target})"));
        let loose = log.all(alone)[0].id;
        alone = log.task("one more");

        assert_eq!(log.put(alone, to(&target)), loose, "{target}");
    }
}

#[test]
fn a_task_and_a_document_are_listed_by_their_name_of_today() {
    let mut log = log();
    let task = log.task("ship it");
    let other = log.task("call the bank");
    let doc = log.doc("dev_me-0001", None, None);
    log.put(task, to(&format!("tisty:task/{other}")));
    log.put(task, to("tisty:doc/dev_me-0001"));
    log.say(Op::TaskUpdate {
        id: other,
        d: TaskPatch {
            title: Some("call the notary".into()),
            ..TaskPatch::default()
        },
    });
    let mut state = log.state();
    state.docs.get_mut(&doc).unwrap().title = Some("The new plan".into());

    let titles: Vec<_> = gathered(&state, None, &state.tasks[&task])
        .into_iter()
        .map(|one| one.title.unwrap_or_default())
        .collect();

    assert_eq!(titles, ["call the notary", "The new plan"]);
}

#[test]
fn a_link_on_a_steps_page_is_listed_on_that_step() {
    let room = tempfile::tempdir().unwrap();
    let mut log = log();
    let task = log.task("ship it");
    let step = log.step(task, "write it");
    let file = crate::task_docs::file_at(task, 2);
    crate::docs::create_named(room.path(), &file, &format!("<{WEB}>\n")).unwrap();
    log.doc(&file, Some(task), Some(step));
    let state = log.state();

    let all = gathered(&state, Some(room.path()), &state.tasks[&task]);

    assert_eq!(
        all.iter()
            .map(|one| (one.target.as_deref(), one.step))
            .collect::<Vec<_>>(),
        [(Some(WEB), Some(step))]
    );
    assert_eq!(on_step(&all, step).count(), 1);
    assert!(gathered(&state, None, &state.tasks[&task]).is_empty());
}

#[test]
fn the_same_link_on_two_steps_is_the_tasks() {
    let mut log = log();
    let task = log.task("ship it");
    log.step(task, &format!("read <{WEB}>"));
    log.step(task, &format!("answer <{WEB}>"));

    let all = log.all(task);

    assert_eq!(all.len(), 1);
    assert_eq!(all[0].step, None);
}

#[test]
fn a_whole_counts_in_each_part_what_opening_the_part_lists() {
    let mut log = log();
    let whole = log.task("move house");
    let mut parts = Vec::new();
    for _ in 0..2 {
        let id = Ulid::generate();
        let mut d = TaskAdd::new("pack", "a0");
        d.part_of = Some(whole);
        log.say(Op::TaskAdd { id, d });
        parts.push(id);
    }
    log.put(parts[0], to(PR));
    log.put(parts[0], to(WEB));
    log.note(parts[0], &format!("<{WEB}> <https://example.com/more>"));
    log.put(parts[1], to(PR));
    let state = log.state();

    let counted = by_part(&state, None, whole);

    assert_eq!(counted.len(), 2);
    for one in counted {
        let mut kinds = BTreeMap::new();
        for held in gathered(&state, None, &state.tasks[&one.part]) {
            *kinds.entry(held.kind).or_insert(0) += 1;
        }
        assert_eq!(one.kinds, kinds);
    }
    assert!(gathered(&state, None, &state.tasks[&whole]).is_empty());
}

#[test]
fn a_comment_of_a_pull_request_is_not_the_pull_request() {
    let mut log = log();
    let task = log.task("ship it");
    log.note(task, &format!("<{PR}> <{PR}#discussion_r1>"));

    let all = log.all(task);

    assert_eq!(all.len(), 2);
    assert_ne!(all[0].id, all[1].id);
}

#[test]
fn a_closing_slash_or_the_case_of_the_host_doubles_nothing() {
    let mut log = log();
    let task = log.task("ship it");
    log.put(task, to(WEB));
    log.put(task, to("https://EXAMPLE.com/spec/"));
    log.note(
        task,
        "<https://Example.COM/spec> and <https://example.com/spec/>",
    );

    assert_eq!(log.all(task).len(), 1);
    assert_eq!(log.state().tasks[&task].referred.len(), 1);
}

const HASH: &str = "0123456789abcdef0123456789abcdef01234567";

#[test]
fn a_commit_inside_a_pull_request_is_kept_beside_it() {
    let mut log = log();
    let task = log.task("ship it");
    log.put(task, to(PR));
    log.put(task, to(&format!("{PR}/commits/{HASH}")));
    log.note(task, &format!("<{PR}/files> <{PR}/commits/abcdef0>"));

    let all = log.all(task);
    let kinds: Vec<RefKind> = all.iter().map(|one| one.kind).collect();

    assert_eq!(kinds, [RefKind::Pr, RefKind::Commit, RefKind::Pr]);
    assert_eq!(all[1].commit.as_deref(), Some(HASH));
    assert!(all[2].target.as_deref().unwrap().ends_with("abcdef0"));
}

#[test]
fn what_nobody_said_of_a_reference_or_a_link_is_read_from_its_address() {
    let mut log = log();
    let task = log.task("ship it");
    log.put(task, to("https://github.com/acme/app/commit/abcdef0123"));
    log.put(
        task,
        Asked {
            title: Some("The board".into()),
            ..to("https://www.figma.com/design/AbC123/Home-page")
        },
    );
    log.put(
        task,
        Asked {
            repo: Some("github.com/acme/app".into()),
            commit: Some(HASH.into()),
            ..Asked::default()
        },
    );
    log.note(
        task,
        "[https://acme.atlassian.net/browse/APP-7](https://acme.atlassian.net/browse/APP-7)",
    );

    let said: Vec<_> = log
        .all(task)
        .into_iter()
        .map(|one| (one.kind, one.title.unwrap(), one.repo))
        .collect();
    let repo = Some("github.com/acme/app".to_string());

    assert_eq!(
        said,
        [
            (RefKind::Commit, "app@abcdef0".into(), repo.clone()),
            (RefKind::Design, "The board".into(), None),
            (RefKind::Commit, "app@0123456".into(), repo),
            (RefKind::Ticket, "APP-7".into(), None),
        ]
    );
}

#[test]
fn every_kind_the_recogniser_gives_is_one_of_ours() {
    for (address, kind) in [
        ("https://github.com/acme/app/discussions/4", "discussion"),
        ("https://github.com/acme/app/tree/feat/login", "branch"),
        ("https://github.com/acme/app/actions/runs/9", "run"),
        ("https://github.com/acme/app/releases/tag/v1.2.0", "release"),
        ("https://docs.google.com/document/d/abc/edit", "page"),
        ("https://example.com/anything", "web"),
    ] {
        assert_eq!(web_kind(address).name(), kind, "{address}");
    }
}

#[test]
fn the_card_a_page_carries_of_a_part_is_no_link_of_the_whole() {
    let room = tempfile::tempdir().unwrap();
    let mut log = log();
    let whole = log.task("ship it");
    let part = Ulid::generate();
    let mut d = TaskAdd::new("write it", "a0");
    d.part_of = Some(whole);
    log.say(Op::TaskAdd { id: part, d });
    let other = log.task("call the bank");
    let file = crate::task_docs::file_at(whole, 1);
    let body = format!("![write it](tisty:task/{part})\n\n[bank](tisty:task/{other}) <{WEB}>\n");
    crate::docs::create_named(room.path(), &file, &body).unwrap();
    log.doc(&file, Some(whole), None);
    let state = log.state();

    let targets: Vec<_> = gathered(&state, Some(room.path()), &state.tasks[&whole])
        .into_iter()
        .filter_map(|one| one.target)
        .collect();

    assert_eq!(targets, [format!("tisty:task/{other}"), WEB.to_string()]);
}

#[test]
fn an_address_with_a_key_says_so_to_whoever_puts_it() {
    let key = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
    assert!(holds_a_key(&format!("https://example.com/p?token={key}")));
    assert!(!holds_a_key(WEB));
    assert!(!holds_a_key("https://bob@example.com/spec"));
    assert!(holds_a_key("https://example.com/search?session=fall"));
}

fn led(change: impl FnOnce(&mut Reference)) -> Reference {
    let mut one = Reference {
        id: Ulid::nil(),
        step: None,
        kind: "other".to_owned(),
        target: None,
        title: None,
        repo: None,
        branch: None,
        commit: None,
        agent: None,
        session: None,
        computer: None,
        notes: Vec::new(),
        at: Timestamp::UNIX_EPOCH,
        by: me(),
        via: None,
        again: None,
    };
    change(&mut one);
    one
}

#[test]
fn only_a_page_of_the_web_with_no_key_a_whole_commit_or_a_branch_goes_out() {
    let out = |target: &str| lets_out(&led(|one| one.target = Some(target.to_owned())));
    for page in [WEB, PR, "http://example.com", "HTTPS://Example.com/a#b"] {
        assert!(out(page), "{page}");
    }
    for kept in [
        r"C:\x",
        "C:/x",
        "/home/x",
        "~/x",
        r"\\server\x",
        "file:///x",
        "file://server/x",
        "vscode://file/C:/x",
        "attachments/plan-1a2b3c4d.pdf",
        "tisty://doc/pc-1",
        "notes.md",
        "",
        "https://bob@example.com/spec",
        "https://bob:secret@example.com/spec",
        "https://example.com/search?session=fall",
        "https://example.com/ghp_abcdefghijklmnopqrstuvwxyz0123456789",
    ] {
        assert!(!out(kept), "{kept}");
    }
    assert!(lets_out(&led(|one| one.commit = Some(HASH.to_owned()))));
    assert!(!lets_out(&led(|one| one.commit = Some("C:/x".to_owned()))));
    let branch = |said: &str| lets_out(&led(|one| one.branch = Some(said.to_owned())));
    assert!(branch("feat/one"));
    for kept in ["/home/x", r"C:\x", "~/x", " feat/one"] {
        assert!(!branch(kept), "{kept}");
    }
    assert!(lets_out(&led(|one| one.title = Some("said".to_owned()))));
}

#[test]
fn a_repository_goes_out_only_as_the_web_names_it() {
    let out = |said: &str| repo_out(&led(|one| one.repo = Some(said.to_owned())));
    assert_eq!(
        out("github.com/owner/repo").as_deref(),
        Some("github.com/owner/repo")
    );
    for folder in [
        r"C:\code\repo",
        "C:/code/repo",
        "/home/me/repo",
        "~/code/repo",
        r"\\server\code\repo",
        "file:///home/me/repo",
        "../code/repo",
        "./code/repo",
        "code/me/repo",
        "repo",
    ] {
        assert_eq!(out(folder), None, "{folder}");
    }
    assert_eq!(repo_out(&led(|_| {})), None);
}

#[test]
fn a_session_takes_no_title_from_its_branch() {
    let mut log = log();
    let task = log.task("ship it");
    log.put(
        task,
        Asked {
            agent: Some("codex".into()),
            session: Some("0f8e2c1a-1111-4222-8333-944455556666".into()),
            repo: Some("github.com/acme/app".into()),
            branch: Some("feat/x".into()),
            ..Asked::default()
        },
    );

    let all = log.all(task);

    assert_eq!((all[0].kind, &all[0].title), (RefKind::Session, &None));
    assert_eq!(all[0].branch.as_deref(), Some("feat/x"));
}

#[test]
fn the_commit_of_a_pull_request_is_found_in_a_repository_called_commits() {
    let address = format!("https://github.com/acme/commits/pull/12/commits/{HASH}");
    assert_eq!(web_kind(&address), RefKind::Commit);
}

#[test]
fn what_is_pending_in_a_part_is_counted_in_no_kind() {
    let mut log = log();
    let whole = log.task("move house");
    let part = Ulid::generate();
    let mut d = TaskAdd::new("pack", "a0");
    d.part_of = Some(whole);
    log.say(Op::TaskAdd { id: part, d });
    log.say(Op::TaskRecord {
        id: part,
        d: RecordAdd::new(
            Ulid::generate(),
            RecordKind::Pending,
            "boxes",
            RecordStage::Open,
        ),
    });
    log.put(part, to(WEB));
    let state = log.state();

    let counted = by_part(&state, None, whole);

    assert_eq!(gathered(&state, None, &state.tasks[&part]).len(), 2);
    assert_eq!(counted.len(), 1);
    assert_eq!(counted[0].kinds, BTreeMap::from([(RefKind::Web, 1)]));
}
