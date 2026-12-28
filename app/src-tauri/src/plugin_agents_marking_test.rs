use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::json;
use tisty_core::Op;
use tisty_core::api::mcp::hook_runs::{self, Outcome, Run};
use tisty_core::api::syncing::agents::Kind;
use tisty_plugin::bridge::Method;
use tisty_plugin::manifest::Reach;

use super::*;
use crate::answers::agents_sync::tests::{HERE, doc_here};
use crate::answers::hooks_original::tests::{SCRIPT, body, set, written};
use crate::plugin_agents::hooks::tests::{CLAUDE, GUARD, Lab, lab, lab_of, plugin};
use crate::plugin_agents::tests::{grant, hide_from_plugins};
use crate::plugin_bridge::admitted;

fn cache(lab: &Lab) -> PathBuf {
    held(&lab.lent.session).paths.cache().to_path_buf()
}

fn called(lab: &Lab, times: usize) {
    let hour = jiff::SignedDuration::from_hours(1);
    for _ in 0..times {
        let at = jiff::Timestamp::now().checked_sub(hour).unwrap();
        let mut run = Run::asked(at, GUARD, CLAUDE, "before-tool");
        run.outcome = Outcome::Ran;
        run.took_ms = Some(20);
        assert!(hook_runs::kept(&cache(lab), &run));
    }
}

fn marking(lab: &Lab, by: &Installed, args: Value) -> Result<Value, Fault> {
    call(&lab.lent.session, by, &args)
}

fn marked(lab: &Lab, on: bool) {
    let args = json!({ "id": lab.file, "on": on });
    marking(lab, &lab.record, args).unwrap();
}

fn meters(lab: &Lab, args: Value) -> Result<Value, Fault> {
    let lent = &lab.lent;
    let method = Method::AgentsGetMeters;
    crate::plugin_agents::answered(&lent.session, &lab.record, &lent.homes, HERE, method, &args)
}

fn meter(lab: &Lab) -> Value {
    meters(lab, json!({})).unwrap()["hooks"][0].clone()
}

fn kept(lab: &Lab) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut all = BTreeMap::new();
    let mut left = vec![cache(lab).join("hook-runs")];
    while let Some(folder) = left.pop() {
        for one in std::fs::read_dir(folder).unwrap() {
            match one.unwrap().path() {
                at if at.is_dir() => left.push(at),
                at if at.ends_with("marks.json") => {}
                at => {
                    all.insert(at.clone(), std::fs::read(at).unwrap());
                }
            }
        }
    }
    all
}

fn no_mark(lab: &Lab) -> bool {
    !cache(lab).join("hook-runs/marks.json").exists()
}

#[test]
fn a_mark_counts_from_now_on_and_taking_it_off_brings_every_call_back() {
    let lab = lab("marking-counts");
    called(&lab, 3);
    let calls = kept(&lab);
    assert_eq!(meter(&lab)["calls"], 3);
    assert_eq!(meter(&lab)["markedAt"], Value::Null);

    marked(&lab, true);
    assert_eq!(meter(&lab)["doc"], lab.file.as_str());
    assert_eq!(meter(&lab)["calls"], 0);
    assert!(meter(&lab)["markedAt"].is_string());
    assert_eq!(kept(&lab), calls);

    marked(&lab, false);
    assert_eq!(meter(&lab)["calls"], 3);
    assert_eq!(meter(&lab)["markedAt"], Value::Null);
    assert_eq!(kept(&lab), calls);
}

#[test]
fn a_document_that_is_unreached_unknown_or_no_hook_is_missing_and_gets_no_mark() {
    let mut set = set();
    written(&mut set, &body(GUARD, &[CLAUDE], SCRIPT));
    let rule = doc_here(&mut set.room, "claude", Kind::Rule, "rules/a.md", "# A\n");
    let lab = lab_of("marking-missing", set);
    called(&lab, 1);
    let mut blind = lab.record.clone();
    blind.granted.retain(|one| one.id != "docs.read");

    for (by, id) in [
        (&blind, lab.file.as_str()),
        (&lab.record, rule.as_str()),
        (&lab.record, "nothing-here"),
    ] {
        let said = marking(&lab, by, json!({ "id": id, "on": true }));
        assert_eq!(said, Err(Refused::Missing.into()), "{id}");
    }
    assert!(no_mark(&lab));
}

#[test]
fn a_hook_hidden_from_plugins_is_missing_and_gets_no_mark() {
    let mut set = set();
    written(&mut set, &body(GUARD, &[CLAUDE], SCRIPT));
    let file = set.file.clone();
    hide_from_plugins(&mut set.room, &file);
    let lab = lab_of("marking-hidden", set);
    called(&lab, 1);

    let said = marking(&lab, &lab.record, json!({ "id": lab.file, "on": true }));

    assert_eq!(said, Err(Refused::Missing.into()));
    assert!(no_mark(&lab));
}

#[test]
fn what_marking_cannot_say_is_invalid_and_gets_no_mark() {
    let lab = lab("marking-invalid");
    called(&lab, 1);

    for (args, field) in [
        (json!({ "id": lab.file }), "on"),
        (json!({ "id": lab.file, "on": true, "more": 1 }), "more"),
    ] {
        let said = marking(&lab, &lab.record, args);
        assert_eq!(said, Err(Fault::invalid(field)));
    }
    assert!(no_mark(&lab));
}

#[test]
fn marking_asks_the_permission_the_other_hook_methods_ask() {
    let mut without = plugin("marking-without");
    without.granted.retain(|one| one.id != "agents.hooks");

    let refused = admitted(&without, Method::AgentsSetMeterMark);

    assert!(matches!(&refused, Err(Refused::Lacks(one)) if one.permission == "agents.hooks"));
    assert_eq!(refused, admitted(&without, Method::AgentsSetHook));
}

#[test]
fn a_locked_hook_is_marked_by_a_plugin_that_reads_locked_documents() {
    let mut lab = lab("marking-locked");
    called(&lab, 2);
    {
        let mut session = held(&lab.lent.session);
        let mut all = session.state.docs.values();
        let id = all.find(|one| one.file == lab.file).unwrap().id;
        session.commit(Op::DocLock { id }).unwrap();
    }
    let args = json!({ "id": lab.file, "on": true });
    let said = marking(&lab, &lab.record, args);
    assert_eq!(said, Err(Refused::Missing.into()));

    let unlocked = grant("docs.locked", Reach::Everything);
    lab.record.granted.push(unlocked);
    marked(&lab, true);

    assert_eq!(meter(&lab)["calls"], 0);
}

#[test]
fn a_period_that_is_none_of_the_three_is_invalid_and_none_is_the_month() {
    let lab = lab("marking-period");
    called(&lab, 2);

    let refused = meters(&lab, json!({ "period": "year" }));

    assert_eq!(refused, Err(Fault::invalid("period")));
    assert_eq!(
        meters(&lab, json!({})).unwrap(),
        meters(&lab, json!({ "period": "month" })).unwrap()
    );
}

#[test]
fn of_two_hooks_with_one_name_only_the_one_its_meter_names_is_marked() {
    let mut set = set();
    written(&mut set, &body(GUARD, &[CLAUDE], SCRIPT));
    let first = set.file.clone();
    let twin = body(GUARD, &[CLAUDE], "#!/bin/sh\nexit 0\n");
    let second = doc_here(&mut set.room, "claude", Kind::Rule, "rules/t.md", "# T\n");
    let at = set.room.session.paths.docs().join(format!("{second}.md"));
    std::fs::write(at, twin).unwrap();
    let lab = lab_of("marking-twins", set);
    called(&lab, 1);
    let told = meter(&lab)["doc"].as_str().unwrap().to_owned();
    let other = if told == first { second } else { first };

    let said = marking(&lab, &lab.record, json!({ "id": other, "on": true }));
    assert_eq!(said, Err(Refused::Missing.into()));
    assert!(no_mark(&lab));

    marking(&lab, &lab.record, json!({ "id": told, "on": true })).unwrap();
    assert_eq!(meter(&lab)["calls"], 0);
}
