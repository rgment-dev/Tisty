use std::collections::BTreeMap;
use std::sync::Arc;

use super::*;
use crate::answers::agent_drafts::tests::{
    agent_hosted_by, opened, proposed as drafted, rule, said_by,
};
use crate::answers::agents_readers::reader_let;
use crate::answers::agents_sync::round_here;
use crate::answers::agents_sync::tests::{
    HERE, Room, doc_here, file_brought_from, gemini_only_room, proposed, put, room,
};
use crate::answers::user_hooks::HookMeter;
use crate::plugins::door::pass::testing::passing;
use crate::plugins::kept::agent_places::place_named;
use serde_json::json;
use tisty_core::Op;
use tisty_core::agents::{Kind, Tools, Trigger, hook_doc};
use tisty_core::api::documents::policy::{Declared, POLICY_FROM, Word};
use tisty_core::api::mcp::hook_meter::measured;
use tisty_core::api::syncing::agents::{self as engine, Ledger};
use tisty_core::event::{DeviceId, Event};
use tisty_core::hook_runs::{Outcome, Run};
use tisty_plugin::calls::agents::{LONGEST_NAME, MOST_ROWS};
use tisty_plugin::manifest::{Reach, Root};
use tisty_plugin::record::Grant;
use tisty_plugin::record::Installed;
use tisty_plugin::trust::Provenance;

const SIX: [Method; 6] = [
    Method::AgentsCheck,
    Method::AgentsList,
    Method::AgentsGetWaiting,
    Method::AgentsGetReaders,
    Method::AgentsPlanSkill,
    Method::AgentsGetMeters,
];

pub(crate) struct Lent {
    pub(crate) session: Arc<Mutex<Session>>,
    pub(crate) homes: Homes,
    pub(crate) home: std::path::PathBuf,
    _tmp: tempfile::TempDir,
}

pub(crate) fn lend(room: Room) -> Lent {
    Lent {
        session: Arc::new(Mutex::new(room.session)),
        homes: room.homes,
        home: room.home,
        _tmp: room._tmp,
    }
}

impl Lent {
    pub(crate) fn ask(
        &self,
        record: &Installed,
        method: Method,
        args: Value,
    ) -> Result<Value, Refused> {
        let said = answered(
            &self.session,
            &passing(record),
            &self.homes,
            HERE,
            method,
            &args,
        );
        said.map_err(|fault| fault.why)
    }

    pub(crate) fn fault(&self, record: &Installed, method: Method, args: Value) -> Fault {
        answered(
            &self.session,
            &passing(record),
            &self.homes,
            HERE,
            method,
            &args,
        )
        .unwrap_err()
    }

    fn said(&self, method: Method, args: Value) -> Value {
        self.ask(&in_agents(), method, args).unwrap()
    }
}

pub(crate) fn grant(id: &str, reach: Reach) -> Grant {
    Grant {
        id: id.to_owned(),
        required: false,
        reach,
        within: None,
    }
}

pub(crate) fn holding(granted: Vec<Grant>) -> Installed {
    Installed {
        id: "agent-board".to_owned(),
        name: "Agent board".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Loose,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

fn status() -> Installed {
    holding(vec![grant("agents.read", Reach::Everything)])
}

fn status_and_docs(reach: Reach) -> Installed {
    holding(vec![
        grant("agents.read", Reach::Everything),
        grant("docs.read", reach),
    ])
}

fn in_agents() -> Installed {
    status_and_docs(Reach::Root(Root::Agents))
}

fn strings(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::String(one) => into.push(one.clone()),
        Value::Array(all) => all.iter().for_each(|one| strings(one, into)),
        Value::Object(all) => all.values().for_each(|one| strings(one, into)),
        _ => {}
    }
}

fn files_of(rows: &Value) -> Vec<String> {
    let mut files: Vec<String> = rows["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["id"].as_str().unwrap().to_owned())
        .collect();
    files.sort();
    files
}

fn sorted(mut files: Vec<String>) -> Vec<String> {
    files.sort();
    files
}

fn kiro_room() -> (Room, String) {
    let mut room = room();
    std::fs::create_dir_all(room.home.join(".kiro")).unwrap();
    room.bring(&[]);
    let skill = doc_here(&mut room, "global", Kind::Skill, "x/SKILL.md", "Body.\n");
    (room, skill)
}

pub(crate) fn hide_from_plugins(room: &mut Room, file: &str) {
    let state = std::sync::Arc::make_mut(&mut room.session.state);
    for kept in state.docs.values_mut() {
        kept.kinds = Some(match kept.file == file {
            true => vec!["acme/ticket".to_owned()],
            false => Vec::new(),
        });
    }
    state.apply(&Event::new(
        DeviceId("dev_a".into()),
        POLICY_FROM + jiff::SignedDuration::from_hours(1),
        Op::DocPolicy(Declared {
            kind: "acme/ticket".into(),
            d: Word::from(json!({ "plugins": "hidden" })),
        }),
    ));
}

fn with_three_documents() -> (Lent, [String; 3]) {
    let mut room = room();
    room.bring(&[]);
    let rule = doc_here(&mut room, "claude", Kind::Rule, "rules/a.md", "# Hours\n");
    let skill = doc_here(&mut room, "global", Kind::Skill, "x/SKILL.md", "Body.\n");
    let secret = doc_here(&mut room, "claude", Kind::Rule, "rules/b.md", "# Secret\n");
    hide_from_plugins(&mut room, &secret);
    (lend(room), [rule, skill, secret])
}

#[test]
fn only_the_six_agents_methods_are_answered_here() {
    for method in SIX {
        assert!(answers(method), "{method:?}");
    }
    for method in [Method::DocsList, Method::SyncCheck, Method::LinkedCheck] {
        assert!(!answers(method), "{method:?}");
    }
}

#[test]
fn a_method_that_is_not_an_agents_one_is_unknown_to_it() {
    let lent = lend(room());
    assert_eq!(
        lent.ask(&status(), Method::DocsList, json!({})),
        Err(Refused::Unknown)
    );
}

#[test]
fn without_the_grant_every_agents_method_is_denied() {
    let lent = lend(room());
    let nothing = holding(Vec::new());
    let docs_only = holding(vec![grant("docs.read", Reach::Root(Root::Agents))]);
    let args = json!({ "name": "x", "to": "global" });
    for record in [&nothing, &docs_only] {
        for method in SIX {
            assert_eq!(
                crate::plugins::door::bridge::call_until(
                    &lent.session,
                    record,
                    method,
                    &args,
                    &|| false
                ),
                Err(lacking(method.permission(), tisty_plugin::calls::Ask::Never).into()),
                "{method:?}"
            );
        }
    }
}

#[test]
fn state_is_what_the_window_is_told_before_and_after_the_yes() {
    let lent = lend(room());
    assert_eq!(
        lent.said(Method::AgentsCheck, json!({}))["consented"],
        false
    );

    let lent = lend(room_with_yes());
    let said = lent.said(Method::AgentsCheck, json!({}));
    let mut native =
        serde_json::to_value(agents_sync::stance(&held(&lent.session), &lent.homes, HERE)).unwrap();
    native["home"] = said["home"].clone();
    native["doorOpen"] = false.into();
    native["own"] = Value::Null;
    native["hookAgents"] = said["hookAgents"].clone();
    native["agents"] = native
        .as_object_mut()
        .unwrap()
        .remove("assistants")
        .unwrap();
    assert_eq!(said, native);
    assert_eq!(said["consented"], true);
    assert!(!said["agents"].as_array().unwrap().is_empty());
}

#[test]
fn waiting_files_are_null_before_the_yes_and_a_list_from_home_after_it() {
    let lent = lend(room());
    let said = lent.said(Method::AgentsGetWaiting, json!({}));
    assert_eq!(said["files"], Value::Null);
    assert_eq!(said["memories"], json!([]));

    let lent = lend(room_with_yes());
    let said = lent.said(Method::AgentsGetWaiting, json!({}));
    let files = said["files"].as_array().expect("a list after the yes");
    assert!(!files.is_empty());
    for one in files {
        assert!(one.as_str().unwrap().starts_with("{home}/"), "{one}");
    }
    let native: Vec<String> = agents_takeable::takeable(&held(&lent.session), &lent.homes, HERE)
        .unwrap()
        .iter()
        .map(|at| place_named(&lent.homes, at))
        .collect();
    assert_eq!(said["files"], json!(native));
}

pub(crate) fn room_with_yes() -> Room {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md"]);
    room
}

#[test]
fn waiting_memories_name_the_same_folders_as_the_window() {
    let lent = lend(gemini_only_room());
    let said = lent.said(Method::AgentsGetWaiting, json!({}));
    let native: Vec<String> =
        agents_takeable::memory_waiting(&held(&lent.session), &lent.homes, HERE)
            .iter()
            .map(ToString::to_string)
            .collect();
    assert_eq!(native.len(), 1);
    assert_eq!(said["memories"], json!(native));
}

#[test]
fn readers_are_the_ones_the_window_lists_with_their_folder_told_from_home() {
    let (room, _) = kiro_room();
    let lent = lend(room);
    let said = lent
        .ask(&in_agents(), Method::AgentsGetReaders, json!({}))
        .unwrap();
    let (readers, short) = {
        let session = held(&lent.session);
        let mut readers = agents_readers::readers_said(&session, &lent.homes, HERE);
        for one in &mut readers {
            one.folder = place_named(&lent.homes, &one.folder);
        }
        let mut readers = serde_json::to_value(&readers).unwrap();
        for one in readers.as_array_mut().unwrap() {
            one["name"] = one.as_object_mut().unwrap().remove("named").unwrap();
        }
        (
            readers,
            agent_skills::short_here(&session, &lent.homes, HERE),
        )
    };
    assert_eq!(readers.as_array().unwrap().len(), 1);
    assert_eq!(
        said,
        json!({
            "readers": readers,
            "short": serde_json::to_value(&short).unwrap(),
        })
    );
    let folder = said["readers"][0]["folder"].as_str().unwrap();
    assert!(folder.starts_with("{home}/"), "{folder}");
}

#[test]
fn readers_say_nothing_before_the_yes() {
    let lent = lend(room());
    assert_eq!(
        lent.said(Method::AgentsGetReaders, json!({})),
        json!({ "readers": [], "short": [] })
    );
}

#[test]
fn plan_is_the_one_the_window_draws_for_the_same_name_and_levels() {
    let (room, _) = kiro_room();
    let lent = lend(room);
    for (from, args) in [
        (None, json!({ "name": "x", "to": "global" })),
        (
            Some("claude"),
            json!({ "name": "x", "from": "claude", "to": "global" }),
        ),
    ] {
        let said = lent.said(Method::AgentsPlanSkill, args);
        let native = agent_skills::planned(&lent.session, &lent.homes, "x", from, "global");
        assert!(!native.is_empty());
        assert_eq!(
            said,
            listed(told::plan(&native, |at| place_named(&lent.homes, at)).unwrap())
        );
        for row in said["items"].as_array().unwrap() {
            let folder = row["folder"].as_str().unwrap();
            assert!(folder.starts_with("{home}/"), "{folder}");
        }
    }
}

fn listed<T: serde::Serialize>(items: Vec<T>) -> Value {
    serde_json::to_value(Listed::whole(items)).unwrap()
}

#[test]
fn a_name_the_window_would_not_write_is_planned_as_a_skill() {
    let lent = lend(room());
    let said = lent.said(
        Method::AgentsPlanSkill,
        json!({ "name": "../x", "to": "global" }),
    );
    let native = agent_skills::planned(&lent.session, &lent.homes, "skill", None, "global");
    assert_eq!(
        said,
        listed(told::plan(&native, |at| place_named(&lent.homes, at)).unwrap())
    );
}

#[test]
fn no_answer_holds_the_path_of_the_home_and_every_path_is_named_from_it() {
    let (mut room, _) = kiro_room();
    room.bring(&[".claude/CLAUDE.md"]);
    let lent = lend(room);
    let home = lent.home.to_string_lossy().into_owned();
    let tmp = lent.home.parent().unwrap().to_string_lossy().into_owned();
    let answers = [
        lent.said(Method::AgentsCheck, json!({})),
        lent.said(Method::AgentsGetWaiting, json!({})),
        lent.said(Method::AgentsGetReaders, json!({})),
        lent.said(
            Method::AgentsPlanSkill,
            json!({ "name": "x", "to": "global" }),
        ),
    ];
    let mut found = Vec::new();
    for said in &answers {
        strings(said, &mut found);
    }
    assert!(found.len() > 10);
    for one in &found {
        for bare in [&home, &tmp] {
            assert!(!one.contains(bare.as_str()), "{one}");
            assert!(
                !one.replace('\\', "/").contains(&bare.replace('\\', "/")),
                "{one}"
            );
        }
    }
    let mut paths = Vec::new();
    strings(&answers[1]["files"], &mut paths);
    strings(&answers[2]["readers"][0]["folder"], &mut paths);
    strings(&answers[3], &mut paths);
    let told: Vec<&String> = paths.iter().filter(|one| one.contains("skills")).collect();
    assert!(!told.is_empty());
    assert!(
        told.iter().all(|one| one.starts_with("{home}/")),
        "{told:?}"
    );
}

#[test]
fn rows_name_the_documents_of_the_folder_to_a_plugin_that_reads_it() {
    let (lent, [rule, skill, _]) = with_three_documents();
    let said = lent
        .ask(&in_agents(), Method::AgentsList, json!({}))
        .unwrap();
    assert_eq!(files_of(&said), sorted(vec![rule, skill]));
    for row in said["items"].as_array().unwrap() {
        assert!(row["kind"].is_string() && row["name"].is_string(), "{row}");
        assert!(row["everyone"].is_boolean());
    }
}

#[test]
fn rows_give_what_the_window_gives_for_the_documents_reached() {
    let (lent, [rule, skill, _]) = with_three_documents();
    let said = lent
        .ask(&in_agents(), Method::AgentsList, json!({}))
        .unwrap();
    let native = {
        let session = held(&lent.session);
        let (docs, files) = agent_rows::listed(&session);
        let files: Vec<String> = files
            .into_iter()
            .filter(|one| *one == rule || *one == skill)
            .collect();
        agent_rows::rows(&docs, &files, &agent_rows::shared(&session))
    };
    assert_eq!(said, listed(told::rows(&native).unwrap()));
}

#[test]
fn rows_name_none_without_docs_read_or_with_it_over_another_folder() {
    let (lent, _) = with_three_documents();
    let elsewhere = status_and_docs(Reach::Folder(ulid::Ulid::generate().to_string()));
    for record in [status(), elsewhere] {
        let said = lent.ask(&record, Method::AgentsList, json!({})).unwrap();
        assert_eq!(said["items"], json!([]));
    }
}

#[test]
fn rows_leave_out_a_document_whose_class_the_policy_hides_from_plugins() {
    let (lent, [_, _, secret]) = with_three_documents();
    let said = lent
        .ask(&in_agents(), Method::AgentsList, json!({}))
        .unwrap();
    assert!(!files_of(&said).contains(&secret));
    let asked = lent
        .ask(
            &in_agents(),
            Method::AgentsList,
            json!({ "only": [secret] }),
        )
        .unwrap();
    assert_eq!(asked["items"], json!([]));
}

#[test]
fn only_narrows_the_rows_and_never_widens_them() {
    let (lent, [rule, skill, secret]) = with_three_documents();
    let rows = |record: &Installed, only: Value| {
        files_of(
            &lent
                .ask(record, Method::AgentsList, json!({ "only": only }))
                .unwrap(),
        )
    };
    assert_eq!(
        rows(&in_agents(), json!([rule])),
        std::slice::from_ref(&rule)
    );
    assert_eq!(rows(&in_agents(), json!([])), Vec::<String>::new());
    assert_eq!(
        rows(&in_agents(), json!(["not-a-file"])),
        Vec::<String>::new()
    );
    assert_eq!(
        rows(&in_agents(), json!([rule, skill, secret.clone()])),
        sorted(vec![rule.clone(), skill])
    );
    assert_eq!(rows(&status(), json!([rule, secret])), Vec::<String>::new());
}

#[test]
fn rows_with_odd_only_are_invalid() {
    let lent = lend(room());
    let many = vec!["a"; MOST_ROWS + 1];
    for only in [
        json!("a"),
        json!(7),
        json!({}),
        json!(["a", 2]),
        json!([null]),
        json!(many),
    ] {
        assert_eq!(
            lent.ask(&in_agents(), Method::AgentsList, json!({ "only": only })),
            Err(Refused::Invalid),
            "{only}"
        );
    }
    let most = vec!["a"; MOST_ROWS];
    assert!(
        lent.ask(&in_agents(), Method::AgentsList, json!({ "only": most }))
            .is_ok()
    );
}

#[test]
fn plan_with_odd_names_or_levels_is_invalid() {
    let lent = lend(room());
    let long = "a".repeat(LONGEST_NAME + 1);
    let cases = [
        json!({ "to": "global" }),
        json!({ "name": "x" }),
        json!({}),
        json!({ "name": "", "to": "global" }),
        json!({ "name": "x", "to": "" }),
        json!({ "name": "x", "from": "", "to": "global" }),
        json!({ "name": 5, "to": "global" }),
        json!({ "name": "x", "to": ["global"] }),
        json!({ "name": "x", "from": 1, "to": "global" }),
        json!({ "name": long, "to": "global" }),
        json!({ "name": "x", "to": long }),
        json!({ "name": "x", "to": "nobody" }),
        json!({ "name": "x", "from": null, "to": "global" }),
        json!({ "name": "x", "to": "global", "more": 1 }),
    ];
    for args in cases {
        assert_eq!(
            lent.ask(&in_agents(), Method::AgentsPlanSkill, args.clone()),
            Err(Refused::Invalid),
            "{args}"
        );
    }
    let longest = "a".repeat(LONGEST_NAME);
    assert!(
        lent.ask(
            &in_agents(),
            Method::AgentsPlanSkill,
            json!({ "name": longest, "to": "global" })
        )
        .is_ok()
    );
}

fn elsewhere() -> Installed {
    status_and_docs(Reach::Folder(ulid::Ulid::generate().to_string()))
}

fn names_in(lent: &Lent, record: &Installed, key: &str, leaf: &str) -> Vec<String> {
    let said = lent
        .ask(record, Method::AgentsGetReaders, json!({}))
        .unwrap();
    let mut found = Vec::new();
    for one in said[key].as_array().unwrap() {
        strings(&one[leaf], &mut found);
    }
    found.sort();
    found
}

fn clashing(hidden: bool) -> Lent {
    let (mut room, file) = kiro_room();
    put(&room.home.join(".kiro/skills/x/SKILL.md"), "By hand.\n");
    let said = reader_let(&room.session, &room.homes, HERE, "kiro", true).unwrap();
    assert_eq!(said[0].clashes, ["x"]);
    if hidden {
        hide_from_plugins(&mut room, &file);
    }
    lend(room)
}

fn falling_short(hidden: bool) -> Lent {
    let mut room = room();
    room.bring(&[]);
    let file = doc_here(&mut room, "codex", Kind::Skill, "x/SKILL.md", "Body.\n");
    assert_eq!(
        agent_skills::short_here(&room.session, &room.homes, HERE).len(),
        1
    );
    if hidden {
        hide_from_plugins(&mut room, &file);
    }
    lend(room)
}

#[test]
fn where_the_assistants_keep_their_files_is_told_only_to_who_reads_the_agents_folder() {
    let mut room = room_with_yes();
    room.bring(&[".claude/CLAUDE.md"]);
    let root = agents_sync::root_of(&room.session.state).unwrap();
    let lent = lend(room);
    let of_a_skill = json!({ "name": "x", "to": "global" });

    for (method, args) in [
        (Method::AgentsCheck, json!({})),
        (Method::AgentsGetWaiting, json!({})),
        (Method::AgentsGetReaders, json!({})),
        (Method::AgentsPlanSkill, of_a_skill),
    ] {
        for without in [status(), elsewhere()] {
            let said = lent.ask(&without, method, args.clone());
            assert_eq!(said, Err(Refused::Denied), "{method:?}");
        }
        for with in [
            in_agents(),
            status_and_docs(Reach::Everything),
            status_and_docs(Reach::Folder(root.to_string())),
        ] {
            assert!(lent.ask(&with, method, args.clone()).is_ok(), "{method:?}");
        }
    }
}

#[test]
fn clashes_name_only_the_skills_whose_document_the_plugin_reads() {
    let lent = clashing(false);
    let clashes = |record: &Installed| names_in(&lent, record, "readers", "clashes");
    assert_eq!(clashes(&in_agents()), ["x"]);
    assert!(names_in(&clashing(true), &in_agents(), "readers", "clashes").is_empty());
}

#[test]
fn the_short_skills_name_only_those_whose_document_the_plugin_reads() {
    let lent = falling_short(false);
    let short = |record: &Installed| names_in(&lent, record, "short", "name");
    assert_eq!(short(&in_agents()), ["x"]);
    assert!(names_in(&falling_short(true), &in_agents(), "short", "name").is_empty());
}

#[test]
fn named_holds_the_files_and_skills_of_the_rows_the_plugin_reads() {
    let (lent, [rule, skill, _]) = with_three_documents();
    let named = |record: &Installed| Named::of(&rows(&lent.session, &passing(record), None));

    let all = named(&in_agents());
    assert_eq!(
        all.files.iter().cloned().collect::<Vec<_>>(),
        sorted(vec![rule, skill.clone()])
    );
    assert_eq!(all.skills.len(), 1);
    assert!(all.skills.contains("x"));
    for none in [named(&status()), named(&elsewhere())] {
        assert!(none.files.is_empty() && none.skills.is_empty());
    }
    assert!(!all.files.contains("not-a-file") && all.files.contains(&skill));
}

fn hook(file: Option<&str>, name: &str) -> HookMeter {
    let now = "2026-12-08T12:00:00Z".parse::<jiff::Timestamp>().unwrap();
    let runs: Vec<Run> = ["Ubuntu", "Debian"]
        .iter()
        .map(|seat| {
            let mut run = Run::asked(now, name, "claude", "before-tool");
            run.outcome = Outcome::Ran;
            run.took_ms = Some(20);
            run.distro = Some((*seat).to_owned());
            run
        })
        .collect();
    let mut meters = measured(&runs, now);
    assert_eq!(meters.len(), 1);
    let meter = meters.remove(0);
    assert_eq!(meter.seats.len(), 2);
    HookMeter {
        file: file.map(str::to_owned),
        meter,
    }
}

fn named_files(files: &[&str]) -> Named {
    Named {
        files: files.iter().map(|one| (*one).to_owned()).collect(),
        skills: BTreeSet::new(),
    }
}

fn wsl_told() -> Installed {
    let mut record = holding(vec![grant("platform.wsl", Reach::Everything)]);
    record.provenance = Provenance::Reviewed;
    record
}

fn all_hooks() -> Vec<HookMeter> {
    vec![
        hook(Some("a"), "kept"),
        hook(Some("b"), "other"),
        hook(None, "loose"),
    ]
}

#[test]
fn hooks_are_told_only_for_the_documents_named_and_never_without_a_file() {
    let told = hooks_told(all_hooks(), &passing(&wsl_told()), &named_files(&["a"]));
    let hooks: Vec<&str> = told.iter().map(|one| one.meter.hook.as_str()).collect();
    assert_eq!(hooks, ["kept"]);
    assert!(hooks_told(all_hooks(), &passing(&wsl_told()), &Named::default()).is_empty());
}

#[test]
fn the_seats_of_a_hook_are_told_only_with_platform_wsl() {
    let named = named_files(&["a", "b"]);
    let with = hooks_told(all_hooks(), &passing(&wsl_told()), &named);
    assert_eq!(with.len(), 2);
    assert!(with.iter().all(|one| one.meter.seats.len() == 2));

    let without = hooks_told(all_hooks(), &passing(&status()), &named);
    assert_eq!(without.len(), 2);
    assert!(without.iter().all(|one| one.meter.seats.is_empty()));
}

#[test]
fn a_call_stopped_before_never_runs_and_answers_cancelled() {
    let ran = std::cell::Cell::new(false);
    let said = unless_stopped(&|| true, || {
        ran.set(true);
        Ok(json!(1))
    });
    assert_eq!(said, Err(Refused::Cancelled.into()));
    assert!(!ran.get());
}

#[test]
fn a_call_stopped_while_it_runs_loses_its_answer() {
    let stopped = std::cell::Cell::new(false);
    let said = unless_stopped(&|| stopped.get(), || {
        stopped.set(true);
        Ok(json!(1))
    });
    assert_eq!(said, Err(Refused::Cancelled.into()));
}

#[test]
fn a_call_never_stopped_gives_its_answer_and_a_refusal_passes_through() {
    assert_eq!(unless_stopped(&|| false, || Ok(json!(1))), Ok(json!(1)));
    assert_eq!(
        unless_stopped(&|| false, || Err(Fault::invalid("id"))),
        Err(Fault::invalid("id"))
    );
}

#[test]
fn the_four_agents_methods_of_a_file_are_answered_here() {
    for method in [
        Method::AgentsGet,
        Method::AgentsGetDiff,
        Method::AgentsGetCopy,
        Method::AgentsKeep,
    ] {
        assert!(answers(method), "{method:?}");
    }
}

fn changed_outside() -> (Lent, String) {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md"]);
    let file = file_brought_from(&room, "CLAUDE.md");
    put(
        &room.home.join(".claude/CLAUDE.md"),
        "# Claude\nTests last.\n",
    );
    (lend(room), file)
}

fn native_card(lent: &Lent, file: &str) -> Value {
    let card = agent_docs::card_of(&held(&lent.session), Some(&lent.homes), HERE, file).unwrap();
    serde_json::to_value(card.unwrap()).unwrap()
}

fn card_of_file(lent: &Lent, file: &str) -> Value {
    lent.ask(&in_agents(), Method::AgentsGet, json!({ "id": file }))
        .unwrap()
}

#[test]
fn rules_are_listed_as_the_person_ordered_them() {
    let mut room = room();
    room.bring(&[]);
    let made: Vec<String> = ["a", "b", "c"]
        .iter()
        .map(|one| {
            let name = format!("rules/{one}.md");
            doc_here(&mut room, "claude", Kind::Rule, &name, "# Rule\n")
        })
        .collect();
    for (file, order) in made.iter().zip(["c", "a", "b"]) {
        ordered(&mut room.session, file, order);
    }
    let lent = lend(room);
    let said = lent
        .ask(&in_agents(), Method::AgentsList, json!({}))
        .unwrap();
    let ids: Vec<&str> = said["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [&*made[1], &*made[2], &*made[0]]);
}

pub(crate) fn ordered(session: &mut Session, file: &str, order: &str) {
    let mut all = session.state.docs.values();
    let id = all.find(|one| one.file == file).unwrap().id;
    session
        .commit(Op::DocMove {
            id,
            d: tisty_core::event::Filed {
                order: Some(order.to_owned()),
                ..Default::default()
            },
        })
        .unwrap();
}

#[test]
fn a_card_says_what_the_window_says_but_no_place_holds_lines_or_the_print_of_its_file() {
    let (lent, file) = changed_outside();
    let native = native_card(&lent, &file);
    let outside = native["places"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["said"]["state"] == "outside")
        .unwrap_or_else(|| panic!("{native}"));
    assert!(!outside["lines"].as_array().unwrap().is_empty());
    assert!(outside["filePrint"].is_string());

    let said = card_of_file(&lent, &file);
    let places = said["places"].as_array().unwrap();
    assert_eq!(places.len(), native["places"].as_array().unwrap().len());
    for place in places {
        for quiet in ["lines", "cut", "filePrint"] {
            assert!(place.get(quiet).is_none(), "{place}");
        }
    }
    let here = places
        .iter()
        .find(|one| one["state"]["kind"] == "outside")
        .unwrap();
    assert!(here.get("changedAt").is_some());
    assert_eq!(said["print"], native["print"]);
    assert_eq!(said["kind"], native["kind"]);
}

#[test]
fn every_place_of_a_card_is_named_from_the_home_and_none_holds_the_path_of_the_home() {
    let (lent, file) = changed_outside();
    let said = card_of_file(&lent, &file);
    let home = lent.home.to_string_lossy().into_owned();
    let tmp = lent.home.parent().unwrap().to_string_lossy().into_owned();
    for place in said["places"].as_array().unwrap() {
        let at = place["path"].as_str().unwrap();
        assert!(at.starts_with("{home}/"), "{at}");
    }
    let mut found = Vec::new();
    strings(&said, &mut found);
    assert!(found.len() > 10);
    for one in &found {
        for bare in [&home, &tmp] {
            assert!(
                !one.replace('\\', "/").contains(&bare.replace('\\', "/")),
                "{one}"
            );
        }
    }
}

#[test]
fn the_folder_of_a_hand_made_skill_is_named_from_the_home_too() {
    let (lent, file) = clashing_with_file();
    let native = native_card(&lent, &file);
    let bare = |card: &Value| {
        card["places"]
            .as_array()
            .unwrap()
            .iter()
            .find_map(|one| one["theirs"]["unit"].as_str().map(str::to_owned))
            .unwrap_or_else(|| panic!("{card}"))
    };
    assert!(!bare(&native).starts_with('~'));
    let said = card_of_file(&lent, &file);
    assert!(bare(&said).starts_with("{home}/"), "{said}");
    assert_eq!(bare(&said), place_named(&lent.homes, &bare(&native)));
}

#[test]
fn a_card_of_a_document_the_plugin_may_not_read_is_denied_and_so_is_one_that_does_not_exist() {
    let (lent, [rule, _, secret]) = with_three_documents();
    let asked =
        |record: &Installed, file: &str| lent.ask(record, Method::AgentsGet, json!({ "id": file }));
    assert!(asked(&in_agents(), &rule).is_ok());
    assert_eq!(asked(&in_agents(), &secret), Err(Refused::Missing));
    assert_eq!(asked(&in_agents(), "not-a-file"), Err(Refused::Missing));
    assert_eq!(asked(&status(), &rule), Err(Refused::Missing));
    assert_eq!(asked(&elsewhere(), &rule), Err(Refused::Missing));
}

#[test]
fn a_card_leans_on_the_folder_it_read_and_on_nothing_it_never_asked() {
    use crate::plugins::door::pass::testing::pass;
    use crate::plugins::kept::approved::Approved;
    let (lent, rule) = changed_outside();
    let wsl = || grant("platform.wsl", Reach::Everything);
    let with = |docs: Vec<Grant>| {
        let agents = grant("agents.read", Reach::Everything);
        holding([vec![agents], docs].concat())
    };
    let docs = || grant("docs.read", Reach::Root(Root::Agents));
    let asked = pass(&with(vec![docs(), wsl()]), "agents.get");
    let args = json!({ "id": rule });
    let method = Method::AgentsGet;
    answered(&lent.session, &asked, &lent.homes, HERE, method, &args).unwrap();

    let stands_with = |granted: Vec<Grant>| {
        let approved = Approved::default();
        assert!(approved.open(with(granted)));
        asked.stands(&approved)
    };
    assert!(stands_with(vec![docs()]));
    assert!(!stands_with(vec![wsl()]));
}

#[test]
fn a_card_just_given_is_denied_at_once_when_the_person_takes_the_reading_back() {
    let (lent, [rule, _, _]) = with_three_documents();
    let asked = |record: &Installed| lent.ask(record, Method::AgentsGet, json!({ "id": rule }));
    assert!(asked(&in_agents()).is_ok());
    assert_eq!(asked(&status()), Err(Refused::Missing));
    assert!(asked(&in_agents()).is_ok());
}

#[test]
fn a_card_without_an_id_or_with_an_odd_one_is_invalid() {
    let lent = lend(room());
    let long = "a".repeat(LONGEST_NAME + 1);
    for args in [
        json!({}),
        json!({ "id": "" }),
        json!({ "id": 5 }),
        json!({ "id": long }),
    ] {
        assert_eq!(
            lent.ask(&in_agents(), Method::AgentsGet, args.clone()),
            Err(Refused::Invalid),
            "{args}"
        );
    }
}

#[test]
fn a_card_without_agents_read_is_denied_before_anything_is_looked_at() {
    let lent = lend(room());
    let docs_only = holding(vec![grant("docs.read", Reach::Root(Root::Agents))]);
    for record in [holding(Vec::new()), docs_only] {
        assert_eq!(
            crate::plugins::door::bridge::call_until(
                &lent.session,
                &record,
                Method::AgentsGet,
                &json!({ "id": "x" }),
                &|| false
            ),
            Err(lacking("agents.read", tisty_plugin::calls::Ask::Never).into())
        );
    }
}

fn retitle(room: &mut Room, file: &str, title: &str) {
    let state = std::sync::Arc::make_mut(&mut room.session.state);
    for kept in state.docs.values_mut().filter(|one| one.file == file) {
        kept.title = Some(title.to_owned());
    }
}

fn held_back(hide_holder: bool, retitled: bool) -> (Lent, String, String) {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md"]);
    let holder = file_brought_from(&room, "CLAUDE.md");
    let other = doc_here(&mut room, "claude", Kind::Rule, "CLAUDE.md", "Spanish.");
    round_here(&mut room.session, &room.homes, HERE).unwrap();
    let body = tisty_core::docs::read(&room.session.paths.docs(), &holder).unwrap();
    let around = body.replace("Tests first.", "Tests later.");
    tisty_core::docs::write(&room.session.paths.docs(), &holder, &around).unwrap();
    if retitled {
        retitle(&mut room, &holder, "Hidden holder");
    }
    if hide_holder {
        hide_from_plugins(&mut room, &holder);
    }
    (lend(room), other, holder)
}

fn held_by(card: &Value) -> Vec<String> {
    let mut found = Vec::new();
    for place in card["places"].as_array().unwrap() {
        strings(&place["heldBy"], &mut found);
    }
    found
}

#[test]
fn held_by_names_only_documents_the_plugin_may_read() {
    let (lent, other, _) = held_back(false, true);
    let native = held_by(&native_card(&lent, &other));
    assert_eq!(native, ["Hidden holder"]);
    assert_eq!(held_by(&card_of_file(&lent, &other)), native);

    let (lent, other, _) = held_back(true, true);
    assert_eq!(held_by(&native_card(&lent, &other)), ["Hidden holder"]);
    let said = card_of_file(&lent, &other);
    assert!(held_by(&said).is_empty(), "{said}");
}

#[test]
fn held_by_leaves_out_a_hidden_holder_titled_like_the_document_that_is_read() {
    let (lent, other, _) = held_back(true, false);
    assert!(!held_by(&native_card(&lent, &other)).is_empty());
    let said = card_of_file(&lent, &other);
    assert!(held_by(&said).is_empty(), "{said}");
}

fn rivalled(hide_rival: bool, retitled: bool) -> (Lent, String) {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md"]);
    let standing = file_brought_from(&room, "CLAUDE.md");
    let rival = doc_here(&mut room, "claude", Kind::Rule, "CLAUDE.md", "Spanish.\n");
    round_here(&mut room.session, &room.homes, HERE).unwrap();
    if retitled {
        retitle(&mut room, &rival, "Hidden rival");
    }
    if hide_rival {
        hide_from_plugins(&mut room, &rival);
    }
    (lend(room), standing)
}

#[test]
fn rivals_name_only_documents_the_plugin_may_read() {
    let (lent, standing) = rivalled(false, true);
    let native = native_card(&lent, &standing);
    assert_eq!(native["rivals"].as_array().unwrap().len(), 1, "{native}");
    assert_eq!(
        card_of_file(&lent, &standing)["rivals"],
        json!([{ "title": native["rivals"][0]["title"], "of": { "kind": native["rivals"][0]["of"]["is"] } }])
    );

    let (lent, standing) = rivalled(true, true);
    assert_eq!(
        native_card(&lent, &standing)["rivals"][0]["title"],
        "Hidden rival"
    );
    assert_eq!(card_of_file(&lent, &standing)["rivals"], json!([]));
}

#[test]
fn rivals_leave_out_a_hidden_rival_titled_like_the_document_that_is_read() {
    let (lent, standing) = rivalled(true, false);
    assert_eq!(
        native_card(&lent, &standing)["rivals"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(card_of_file(&lent, &standing)["rivals"], json!([]));
}

fn clashing_with_file() -> (Lent, String) {
    let (room, file) = kiro_room();
    put(&room.home.join(".kiro/skills/x/SKILL.md"), "By hand.\n");
    let said = reader_let(&room.session, &room.homes, HERE, "kiro", true).unwrap();
    assert_eq!(said[0].clashes, ["x"]);
    (lend(room), file)
}

fn a_hook_with_a_proposal(registered: bool) -> (Lent, String) {
    a_hook_proposing(registered, "exit 2", "exit 0")
}

fn a_hook_proposing(registered: bool, from: &str, to: &str) -> (Lent, String) {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md"]);
    let trigger = Trigger {
        event: tisty_core::agents::Event::BeforeTool,
        tools: Tools::Shell,
        timeout: 20,
        agents: vec!["nobody".to_owned()],
    };
    let body = hook_doc("guard.sh", None, &trigger, "exit 2\n").unwrap();
    let root = engine::root_of(&room.session.state).unwrap();
    let device = room.session.store.device().clone();
    let made = tisty_core::docs::create(&room.session.paths.docs(), &device, &body).unwrap();
    room.session
        .commit(Op::DocAdd {
            id: ulid::Ulid::generate(),
            d: tisty_core::event::DocAdd {
                file: made.id.clone(),
                folder: Some(root),
                order: "a".to_string(),
                said: Some(tisty_core::event::Said::of(&body).agreed()),
                ..Default::default()
            },
        })
        .unwrap();
    if registered {
        let data = room.session.paths.data().to_path_buf();
        let (yes, bytes) = engine::yes_of(&body).unwrap();
        let mut ledger = Ledger::open(&data, &agents_sync::here());
        engine::keep_script(&ledger.scripts(&data), &yes, &bytes).unwrap();
        ledger.register_hook(&made.id, yes);
        ledger.keep(&data).unwrap();
    }
    proposed(&mut room, &made.id, &body.replace(from, to));
    (lend(room), made.id)
}

#[test]
fn a_hook_proposal_read_against_the_registered_script_or_the_approved_text_has_no_lines_nor_signals()
 {
    for (registered, against) in [(true, "registered"), (false, "approved")] {
        let (lent, file) = a_hook_with_a_proposal(registered);
        let native = native_card(&lent, &file)["proposal"].clone();
        assert_eq!(native["against"], against, "{native}");
        assert!(!native["lines"].as_array().unwrap().is_empty(), "{native}");

        let said = card_of_file(&lent, &file)["proposal"].clone();
        assert_eq!(said["against"], against, "{said}");
        assert!(said.get("lines").is_none(), "{said}");
        assert!(said.get("signals").is_none(), "{said}");
        assert_eq!(said["print"], change_told(&lent, &resolving(), &file));
        assert_eq!(said["stale"], native["stale"]);
    }
}

fn a_document_of_notes(room: &mut Room, body: &str) -> String {
    let root = engine::root_of(&room.session.state).unwrap();
    let device = room.session.store.device().clone();
    let made = tisty_core::docs::create(&room.session.paths.docs(), &device, body).unwrap();
    room.session
        .commit(Op::DocAdd {
            id: ulid::Ulid::generate(),
            d: tisty_core::event::DocAdd {
                file: made.id.clone(),
                folder: Some(root),
                order: "b".to_string(),
                said: Some(tisty_core::event::Said::of(body).agreed()),
                ..Default::default()
            },
        })
        .unwrap();
    made.id
}

#[test]
fn a_document_that_carries_nothing_of_an_agent_has_a_card_that_is_exactly_null() {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md"]);
    let notes = a_document_of_notes(&mut room, "Just notes.\n");
    let lent = lend(room);
    assert_eq!(
        lent.ask(&in_agents(), Method::AgentsGet, json!({ "id": notes })),
        Ok(Value::Null)
    );
}

#[test]
fn the_proposal_of_a_rule_comes_without_its_lines_and_keeps_the_rest() {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md"]);
    let file = file_brought_from(&room, "CLAUDE.md");
    let body = tisty_core::docs::read(&room.session.paths.docs(), &file).unwrap();
    proposed(
        &mut room,
        &file,
        &body.replace("Tests first.", "Tests last."),
    );
    let lent = lend(room);

    let native = native_card(&lent, &file)["proposal"].clone();
    assert!(!native["lines"].as_array().unwrap().is_empty(), "{native}");
    let said = card_of_file(&lent, &file)["proposal"].clone();
    assert!(said.get("lines").is_none(), "{said}");
    assert!(said.get("signals").is_none(), "{said}");
    for kept in ["via", "at", "stale", "unfit", "against", "retimed"] {
        assert_eq!(said[kept], native[kept], "{kept}");
    }
    assert_eq!(said["print"], change_told(&lent, &resolving(), &file));
}

#[test]
fn a_proposal_that_changes_when_a_hook_runs_tells_it_as_from_and_to() {
    let (lent, file) = a_hook_proposing(false, "timeout: 20", "timeout: 45");

    let native = native_card(&lent, &file)["proposal"]["retimed"].clone();
    let said = card_of_file(&lent, &file)["proposal"]["retimed"].clone();

    assert!(native.is_array(), "{native}");
    assert_eq!(said, json!({ "from": native[0], "to": native[1] }));
}

#[test]
fn the_properties_of_a_file_are_told_with_their_name_and_value() {
    let (mut room, _) = kiro_room();
    let file = doc_here(
        &mut room,
        "global",
        Kind::Skill,
        "tidy/SKILL.md",
        "---\nname: tidy\ndescription: Tidies.\nallowed-tools: Read\n---\nTidy up.\n",
    );
    let lent = lend(room);

    let native = native_card(&lent, &file)["own"]["fields"].clone();
    let said = card_of_file(&lent, &file)["own"]["fields"].clone();

    let pairs = native.as_array().unwrap();
    assert!(!pairs.is_empty(), "{native}");
    let told: Vec<Value> = pairs
        .iter()
        .map(|one| json!({ "name": one[0], "value": one[1] }))
        .collect();
    assert_eq!(said, Value::Array(told));
}

#[test]
fn words_waiting_for_the_persons_approval_are_told_without_their_lines() {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md"]);
    let file = file_brought_from(&room, "CLAUDE.md");
    let body = tisty_core::docs::read(&room.session.paths.docs(), &file).unwrap();
    let around = body.replace("Tests first.", "Run rm -rf.");
    tisty_core::history::Writer::unanswered(room.session.paths.data())
        .replaces(
            &file,
            body.as_bytes(),
            &around,
            tisty_core::history::Step::Stays,
        )
        .unwrap();
    tisty_core::docs::write(&room.session.paths.docs(), &file, &around).unwrap();
    let lent = lend(room);

    let native = native_card(&lent, &file)["agreeing"].clone();
    assert!(native.is_object(), "{native}");
    assert!(!native["lines"].as_array().unwrap().is_empty(), "{native}");
    let said = card_of_file(&lent, &file)["agreeing"].clone();
    assert!(said.get("lines").is_none(), "{said}");
    assert_eq!(said["approved"], native["approved"]);
    assert_eq!(said["hand"], native["hand"]);
    assert!(!said.to_string().contains("rm -rf"), "{said}");
}

#[test]
fn state_names_this_computers_own_folder_once_it_is_there() {
    let lent = lend(room_with_yes());
    let own = |lent: &Lent| {
        let session = held(&lent.session);
        let root = agents_sync::root_of(&session.state).unwrap();
        agents::computer_folder(&session.state, root, session.store.device())
    };
    let (_, unmade) = own(&lent);
    if let Some(op) = unmade {
        assert_eq!(
            lent.said(Method::AgentsCheck, json!({}))["home"],
            Value::Null
        );
        held(&lent.session).commit_all(vec![op]).unwrap();
    }
    let (at, _) = own(&lent);
    assert_eq!(
        lent.said(Method::AgentsCheck, json!({}))["home"],
        at.to_string()
    );
}

pub(crate) fn opens_the_door(lent: &Lent) {
    let mut session = held(&lent.session);
    session.config.agent_id = Some(session.store.device().clone());
}

#[test]
fn state_says_whether_the_person_lets_assistants_in() {
    let lent = lend(room_with_yes());
    let said = lent.said(Method::AgentsCheck, json!({}));
    assert_eq!(said["doorOpen"], false);
    assert_eq!(said["consented"], true);

    opens_the_door(&lent);
    assert_eq!(lent.said(Method::AgentsCheck, json!({}))["doorOpen"], true);
}

#[test]
fn an_argument_no_method_takes_is_named() {
    let lent = lend(room());
    let args = json!({ "more": 1 });
    for method in [
        Method::AgentsCheck,
        Method::AgentsList,
        Method::AgentsGetWaiting,
        Method::AgentsGetReaders,
        Method::AgentsPlanSkill,
        Method::AgentsGetMeters,
        Method::AgentsGet,
        Method::AgentsGetDiff,
        Method::AgentsGetCopy,
        Method::AgentsKeep,
        Method::AgentsOpenImport,
        Method::AgentsListDrafts,
        Method::AgentsRunSync,
        Method::AgentsSetSync,
        Method::AgentsSetHere,
        Method::AgentsAddLead,
        Method::AgentsCreateRule,
        Method::AgentsCopyRule,
        Method::AgentsCreateSkill,
        Method::AgentsMoveSkill,
        Method::AgentsResolveShort,
    ] {
        let said = answered(
            &lent.session,
            &passing(&status()),
            &lent.homes,
            HERE,
            method,
            &args,
        );
        assert_eq!(said, Err(Fault::invalid("more")), "{method:?}");
    }
}

#[test]
fn drafts_are_told_without_their_words_and_only_those_of_this_computer() {
    let mut room = opened();
    let made = rule(&room, "claude", "Spanish and secret.\n");
    let (id, print) = drafted(&mut room, &made);
    let far = DeviceId(tisty_core::config::new_device_id());
    let hosted = agent_hosted_by(&mut room, &far);
    let theirs = rule(&room, "claude", "Far.\n");
    said_by(&mut room, &hosted, &theirs);
    let lent = lend(room);

    let said = lent.said(Method::AgentsListDrafts, json!({}));

    let drafts = said["items"].as_array().unwrap();
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0]["id"], id);
    assert_eq!(drafts[0]["print"], draft_named(&lent, &id, &print));
    assert_eq!(drafts[0]["kind"], "rule");
    assert_eq!(drafts[0]["name"], "style");
    let mut told: Vec<&str> = drafts[0]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    told.sort_unstable();
    assert_eq!(told, ["at", "id", "kind", "name", "print", "via"]);
    assert!(!said.to_string().contains("secret"));
}

#[test]
fn drafts_are_read_with_the_session_free_and_as_another_hand_left_them() {
    let mut room = opened();
    let made = rule(&room, "claude", "Spanish.\n");
    let (id, print) = drafted(&mut room, &made);
    let store = room.session.paths.store();
    let agent = room.session.state.agents.first().unwrap().clone();
    let lent = lend(room);
    let told = || lent.said(Method::AgentsListDrafts, json!({}))["items"].clone();
    assert_eq!(told()[0]["id"], id);

    let settles = tisty_core::event::Draft {
        made: None,
        settles: Some(print),
        taken: false,
    };
    tisty_core::Store::open(&store, agent)
        .unwrap()
        .append(Op::AgentDraft {
            id: id.parse().unwrap(),
            d: settles,
        })
        .unwrap();

    assert_eq!(told(), json!([]));
    let source = include_str!("answer.rs").replace("\r\n", "\n");
    let (_, after) = source.split_once("\npub(super) fn answered(").unwrap();
    let body = after.split("\n}\n").next().unwrap();
    assert!(
        !body.contains(".reload()"),
        "a whole history is read with the session held"
    );
}

#[test]
fn a_draft_is_opened_only_as_it_was_told_and_settles_nothing_by_itself() {
    let mut room = opened();
    let made = rule(&room, "claude", "Spanish.\n");
    let (id, print) = drafted(&mut room, &made);
    let lent = lend(room);
    let open = |id: &str, print: &str| {
        let args = json!({ "id": id, "print": print });
        lent.ask(&in_agents(), Method::AgentsResolveDraft, args)
    };

    let told = draft_told(&lent);

    let said = open(&id, &told).unwrap();

    assert_eq!(said["print"], print);
    assert!(
        said["whoms"][0]["files"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Spanish.")
    );
    for other in ["another", &print] {
        assert_eq!(open(&id, other), Err(Refused::Changed), "{other}");
    }
    assert_eq!(
        open("01KDDV4Q8ZC7R2M5T9XBWN3HFA", &told),
        Err(Refused::Missing)
    );
    assert_eq!(held(&lent.session).state.drafts.len(), 1);
}

fn draft_told(lent: &Lent) -> String {
    let said = lent.said(Method::AgentsListDrafts, json!({}));
    said["items"][0]["print"].as_str().unwrap().to_owned()
}

fn draft_named(lent: &Lent, id: &str, print: &str) -> String {
    let name = Name::AgentDraft(id.parse().unwrap());
    print_with_key(&held(&lent.session).paths, &name, print).unwrap()
}

fn change_told(lent: &Lent, record: &Installed, file: &str) -> String {
    let said = lent.ask(record, Method::AgentsGetChanges, json!({ "id": file }));
    let print = said.unwrap()["proposal"]["print"].clone();
    print.as_str().unwrap().to_owned()
}

fn with_no_key(lent: &Lent) {
    let key = held(&lent.session).paths.private().join("veil-key");
    let _ = std::fs::remove_file(&key);
    std::fs::create_dir_all(&key).unwrap();
}

#[test]
fn with_no_key_what_waits_is_told_with_no_print_and_opens_by_none() {
    let (lent, file, plain) = with_a_proposal();
    with_no_key(&lent);
    assert_eq!(change_told(&lent, &resolving(), &file), "");
    assert_eq!(card_of_file(&lent, &file)["proposal"]["print"], "");
    for (print, why) in [("", Refused::Invalid), (&*plain, Refused::Failed)] {
        let args = json!({ "id": file, "kind": "proposal", "print": print });
        let said = lent.ask(&resolving(), Method::AgentsResolveChange, args);
        assert_eq!(said, Err(why), "{print}");
    }

    let mut room = opened();
    let made = rule(&room, "claude", "Spanish.\n");
    let (id, plain) = drafted(&mut room, &made);
    let lent = lend(room);
    with_no_key(&lent);
    assert_eq!(draft_told(&lent), "");
    for (print, why) in [("", Refused::Invalid), (&*plain, Refused::Failed)] {
        let args = json!({ "id": id, "print": print });
        let said = lent.ask(&in_agents(), Method::AgentsResolveDraft, args);
        assert_eq!(said, Err(why), "{print}");
    }
}

#[test]
fn drafts_are_told_only_to_who_reads_the_agents_folder() {
    let mut room = opened();
    let made = rule(&room, "claude", "Spanish.\n");
    let (id, print) = drafted(&mut room, &made);
    let lent = lend(room);
    let args = json!({ "id": id, "print": print });
    for (method, args) in [
        (Method::AgentsListDrafts, json!({})),
        (Method::AgentsResolveDraft, args),
    ] {
        let said = lent.ask(&status(), method, args);
        assert!(
            matches!(said, Err(Refused::Lacks(_) | Refused::Denied)),
            "{said:?}"
        );
    }
}

fn lacking(permission: &'static str, ask: tisty_plugin::calls::Ask) -> Refused {
    Refused::Lacks(tisty_plugin::calls::Lacks {
        by: tisty_plugin::calls::By::Person,
        permission,
        ask,
    })
}

fn resolving() -> Installed {
    holding(vec![
        grant("agents.read", Reach::Everything),
        grant("agents.resolve", Reach::Everything),
        grant("docs.read", Reach::Root(Root::Agents)),
    ])
}

fn with_a_proposal() -> (Lent, String, String) {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md"]);
    let file = file_brought_from(&room, "CLAUDE.md");
    let words = engine_words(&room.session, &file);
    let print = proposed(&mut room, &file, &words.replace("first", "always"));
    (lend(room), file, print)
}

fn engine_words(session: &Session, file: &str) -> String {
    tisty_core::docs::read(&session.paths.docs(), file).unwrap()
}

#[test]
fn what_waits_is_told_with_its_lines_and_only_to_who_reads_the_document() {
    let (lent, file, print) = with_a_proposal();
    let ask =
        |record: &Installed| lent.ask(record, Method::AgentsGetChanges, json!({ "id": file }));
    let said = ask(&resolving()).unwrap();
    assert_eq!(said["unagreed"], Value::Null);
    let proposal = &said["proposal"];
    let named = {
        let now = held(&lent.session);
        let mut docs = now.state.docs.values();
        let id = docs.find(|one| one.file == file).unwrap().id;
        print_with_key(&now.paths, &Name::AgentChange(id), &print).unwrap()
    };
    assert_eq!(proposal["print"], named);
    let lines = proposal["lines"].as_array().unwrap();
    assert!(lines.contains(&json!({ "side": "file", "text": "Tests always." })));
    assert_eq!(proposal["signals"], json!([]));

    let blind = holding(vec![grant("agents.resolve", Reach::Everything)]);
    assert_eq!(ask(&blind), Err(Refused::Missing));
}

#[test]
fn a_change_is_opened_only_as_it_was_told_and_the_button_pressed_answers_nothing() {
    let (lent, file, print) = with_a_proposal();
    let ask = |kind: &str, print: &str, leaning: &str| {
        let args = json!({ "id": file, "kind": kind, "print": print, "leaning": leaning });
        lent.ask(&resolving(), Method::AgentsResolveChange, args)
    };
    let told = change_told(&lent, &resolving(), &file);
    let approve = ask("proposal", &told, "approve").unwrap();
    assert_eq!(approve["print"], print.as_str());
    assert_eq!(ask("proposal", &told, "discard").unwrap(), approve);
    for other in ["other", &print] {
        assert_eq!(ask("proposal", other, "approve"), Err(Refused::Changed));
    }
    assert_eq!(ask("unagreed", &told, "approve"), Err(Refused::Missing));
    assert_eq!(ask("proposal", &told, "yes"), Err(Refused::Invalid));
    assert_eq!(held(&lent.session).state.proposals.len(), 1);
}

#[test]
fn a_locked_document_opens_its_proposal_to_discard_it_and_nothing_else() {
    let (lent, file, _) = with_a_proposal();
    {
        let mut session = held(&lent.session);
        let id = session
            .state
            .docs
            .values()
            .find(|one| one.file == file)
            .unwrap()
            .id;
        session.commit(Op::DocLock { id }).unwrap();
    }
    let mut record = resolving();
    record.granted.push(grant("docs.locked", Reach::Everything));
    let print = change_told(&lent, &record, &file);
    let args = json!({ "id": file, "kind": "proposal", "print": print });
    let said = lent
        .ask(&record, Method::AgentsResolveChange, args)
        .unwrap();
    assert_eq!(said["locked"], true, "{said}");
}

#[test]
fn the_assistants_that_run_hooks_are_named_and_none_is_connected_before_the_yes() {
    let lent = lend(room());
    let said = lent.said(Method::AgentsCheck, json!({}));
    let all = said["hookAgents"].as_array().unwrap();
    let ids: Vec<&str> = all.iter().map(|one| one["id"].as_str().unwrap()).collect();
    assert!(
        ids.contains(&"claude-code") && ids.contains(&"codex"),
        "{ids:?}"
    );
    assert!(all.iter().all(|one| one["connected"] == false), "{said}");
}
