use super::*;
use serde_json::{Value, json};
use std::path::Path;
use tisty_plugin::calls::changes::Became;

fn payload(word: &ToWindow) -> Value {
    serde_json::to_value(word).unwrap()
}

fn unit_words() -> Vec<(ToWindow, &'static str)> {
    vec![
        (ToWindow::AgentsDoor, "agentsDoor"),
        (ToWindow::DiaryDoor, "diaryDoor"),
        (ToWindow::AgentsTurned, "agentsTurned"),
        (ToWindow::Calendar, "calendar"),
        (ToWindow::Closing, "closing"),
        (ToWindow::Help, "help"),
        (ToWindow::Keeping, "keeping"),
        (ToWindow::PastePlainly, "paste-plainly"),
        (ToWindow::Whole, "whole"),
        (ToWindow::Jotted, "jotted"),
        (ToWindow::LinkQuestion, "linkquestion"),
        (ToWindow::Parting, "parting"),
        (ToWindow::Reviews, "reviews"),
        (ToWindow::Rung, "rung"),
        (ToWindow::Brain, "brain"),
        (ToWindow::ShowTask, "showtask"),
        (ToWindow::Told, "told"),
        (ToWindow::Unstuck, "unstuck"),
        (ToWindow::ViewEdit, "view-edit"),
        (ToWindow::Withdrawn, "withdrawn"),
    ]
}

#[test]
fn a_word_with_no_payload_is_sent_as_null_under_its_old_name() {
    for (word, name) in unit_words() {
        assert_eq!(word.name(), name);
        assert_eq!(payload(&word), Value::Null, "{name}");
    }
}

#[test]
fn a_word_with_an_empty_option_is_sent_as_null() {
    for (word, name) in [
        (ToWindow::Brought(None), "brought"),
        (ToWindow::Sealing(None), "sealing"),
        (ToWindow::Sow(None), "sow"),
        (ToWindow::Stirred(None), "stirred"),
    ] {
        assert_eq!(word.name(), name);
        assert_eq!(payload(&word), Value::Null, "{name}");
    }
}

#[test]
fn a_word_with_a_text_is_sent_as_that_text() {
    for (word, name, text) in [
        (ToWindow::Carried("log"), "carried", "log"),
        (ToWindow::Chime("tick"), "chime", "tick"),
        (ToWindow::GuideReady("a".into()), "guideReady", "a"),
        (ToWindow::Relayed("on"), "relayed", "on"),
        (ToWindow::ShowDoc("a.md".into()), "showdoc", "a.md"),
        (ToWindow::Sow(Some("do".into())), "sow", "do"),
    ] {
        assert_eq!(word.name(), name);
        assert_eq!(payload(&word), json!(text), "{name}");
    }
}

#[test]
fn a_save_is_sent_as_the_kinds_it_wrote_the_tasks_each_plugin_may_read_and_who_reaches_its_documents()
 {
    let changes = Partly {
        items: vec![TaskChange {
            id: "01JH2Z8Q4W3N7RV5KX0M9TCDEF".to_owned(),
            change: Became::Closed,
        }],
        more: false,
    };
    let some = Partly {
        items: Vec::new(),
        more: true,
    };
    let word = ToWindow::Saved(Saved {
        kinds: vec!["tasks", "docs"],
        tasks: BTreeMap::from([("kanban-board".to_owned(), changes)]),
        docs: BTreeMap::from([("kanban-board".to_owned(), some)]),
    });
    assert_eq!(word.name(), "saved");
    assert_eq!(
        payload(&word),
        json!({
            "kinds": ["tasks", "docs"],
            "tasks": {
                "kanban-board": {
                    "items": [{ "id": "01JH2Z8Q4W3N7RV5KX0M9TCDEF", "change": "closed" }],
                    "more": false,
                },
            },
            "docs": { "kanban-board": { "items": [], "more": true } },
        })
    );
}

#[test]
fn the_door_is_sent_as_an_object_of_door_and_again() {
    let word = ToWindow::Door {
        door: "main".into(),
        again: true,
    };
    assert_eq!(word.name(), "door");
    assert_eq!(payload(&word), json!({"door": "main", "again": true}));
}

#[test]
fn the_ending_is_sent_as_its_number() {
    let word = ToWindow::Ending(7);
    assert_eq!(word.name(), "ending");
    assert_eq!(payload(&word), json!(7));
}

#[test]
fn a_stuck_round_is_sent_as_its_code_and_name() {
    let stuck = tisty_session::round::Stuck {
        code: "busy",
        name: Some("x".into()),
    };
    let word = ToWindow::Brought(Some(stuck));
    assert_eq!(word.name(), "brought");
    assert_eq!(payload(&word), json!({"code": "busy", "name": "x"}));
}

#[test]
fn a_sealing_is_sent_as_the_told_it_holds() {
    let told = Told {
        turn: "rekey",
        step: "scan",
        done: 1,
        left: 2,
        refused: 3,
        damaged: 0,
        stopped: false,
        why: None,
        about: None,
        missing: Vec::new(),
        unread: None,
        waiting: None,
    };
    let inner = serde_json::to_value(&told).unwrap();
    let word = ToWindow::Sealing(Some(told));
    assert_eq!(word.name(), "sealing");
    assert_eq!(payload(&word), inner);
    assert_eq!(inner["turn"], json!("rekey"));
}

#[test]
fn a_stirred_is_sent_as_the_stirred_it_holds() {
    let stirred = Stirred::of("a.md", "was", "body");
    let inner = serde_json::to_value(&stirred).unwrap();
    let word = ToWindow::Stirred(Some(stirred));
    assert_eq!(word.name(), "stirred");
    assert_eq!(payload(&word), inner);
    assert!(inner.get("file").is_some());
}

#[test]
fn what_can_be_undone_is_sent_with_its_ticket_and_what_was_done() {
    use crate::plugins::kept::undo::{Did, Done, Offered};
    let word = ToWindow::PluginUndoable(Offered {
        plugin: "album".into(),
        ticket: "T1".into(),
        done: vec![Done::new(Did::FileKept, "photo.jpg")],
    });
    assert_eq!(word.name(), "pluginUndoable");
    assert_eq!(
        payload(&word),
        json!({
            "plugin": "album",
            "ticket": "T1",
            "done": [{ "did": "file-kept", "title": "photo.jpg" }],
        })
    );
}

fn told_keys_in_the_window() -> Vec<String> {
    let ts = include_str!("../../src/api/events.ts");
    let body = ts
        .split("export interface Told {")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("interface Told in api/events.ts");
    body.lines()
        .filter_map(|line| line.trim().split(':').next().map(str::trim))
        .filter(|key| !key.is_empty())
        .map(|key| key.trim_matches('"').to_string())
        .collect()
}

#[test]
fn the_names_here_are_the_keys_of_told_in_the_window() {
    let mut here: Vec<String> = unit_words()
        .iter()
        .map(|(word, _)| word.name().to_string())
        .collect();
    let others = [
        ToWindow::Brought(None),
        ToWindow::Carried(""),
        ToWindow::Chime(""),
        ToWindow::Door {
            door: String::new(),
            again: false,
        },
        ToWindow::CaptureFiled(String::new()),
        ToWindow::Ending(0),
        ToWindow::GuideReady(String::new()),
        ToWindow::Relayed(""),
        ToWindow::Saved(Saved::default()),
        ToWindow::Sealing(None),
        ToWindow::ShowDoc(String::new()),
        ToWindow::Sow(None),
        ToWindow::Stirred(None),
    ];
    here.extend(others.iter().map(|word| word.name().to_string()));
    here.push(
        ToWindow::BlockWritten(crate::plugins::kept::blocks::BlockWritten {
            via: String::new(),
            title: String::new(),
        })
        .name()
        .to_string(),
    );
    // The window names it in every build; only one with plugins ever sends it.
    here.push(ToWindow::BlockLeaving(0).name().to_string());
    here.push(ToWindow::PluginSend.name().to_string());
    here.push(ToWindow::PluginPassing.name().to_string());
    here.push(ToWindow::PluginSettings(String::new()).name().to_string());
    here.push(ToWindow::PluginItems.name().to_string());
    here.push(ToWindow::PluginMirrors.name().to_string());
    let moved = crate::to_window::Moved {
        area: "",
        plugin: None,
    };
    here.push(ToWindow::PluginMoved(moved).name().to_string());
    here.push(ToWindow::PluginPermission(None).name().to_string());
    here.push(ToWindow::PluginAtMirror(None).name().to_string());
    here.push(ToWindow::PluginTrees.name().to_string());
    here.push(
        ToWindow::PluginUndoable(crate::plugins::kept::undo::Offered {
            plugin: String::new(),
            ticket: String::new(),
            done: Vec::new(),
        })
        .name()
        .to_string(),
    );
    here.push(
        ToWindow::PluginsChanged(crate::plugins::running::setup::Changed::default())
            .name()
            .to_string(),
    );
    here.push(
        ToWindow::PluginCapture(crate::plugins::running::capture::Handed {
            ticket: String::new(),
            plugin: String::new(),
            mode: String::new(),
            text: String::new(),
        })
        .name()
        .to_string(),
    );
    here.push(
        ToWindow::PluginPlaces(PlacesTold {
            ticket: String::new(),
            plugin: String::new(),
            places: Vec::new(),
        })
        .name()
        .to_string(),
    );
    here.push(
        ToWindow::PluginRang(Rang {
            ticket: String::new(),
            plugin: String::new(),
            alarm: String::new(),
            at: String::new(),
            late: false,
        })
        .name()
        .to_string(),
    );
    here.push(
        ToWindow::PluginShape(ToShape {
            ticket: String::new(),
            plugin: String::new(),
            within: 0,
            piece: serde_json::Value::Null,
        })
        .name()
        .to_string(),
    );
    here.push(
        ToWindow::PluginDoc(crate::plugins::asking::writing::Told {
            plugin: String::new(),
            doc: String::new(),
        })
        .name()
        .to_string(),
    );
    here.push(ToWindow::PluginRuns(Vec::new()).name().to_string());
    here.push(ToWindow::PluginFell(Vec::new()).name().to_string());
    here.push(
        ToWindow::PluginTask(crate::plugins::asking::tasks::Told {
            plugin: String::new(),
            task: String::new(),
        })
        .name()
        .to_string(),
    );
    here.push(
        ToWindow::PluginNotice(crate::plugins::running::notices::Pressed {
            plugin: String::new(),
            open: None,
        })
        .name()
        .to_string(),
    );
    here.extend(
        [
            "bringing", "carrying", "freeing", "material", "moving", "updating", "wiping",
        ]
        .map(String::from),
    );
    here.sort();
    let mut there = told_keys_in_the_window();
    there.sort();
    assert_eq!(here, there);
}

fn sources(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_file_but_to_window_emits_to_the_window_itself() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let breaking: Vec<_> = files
        .iter()
        .filter(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            name != "to_window.rs" && !name.ends_with("_test.rs")
        })
        .filter(|path| {
            let code = std::fs::read_to_string(path).unwrap();
            [".emit(", ".emit_to(", ".emit_str", ".emit_filter"]
                .iter()
                .any(|call| code.contains(call))
        })
        .collect();
    assert!(breaking.is_empty(), "{breaking:?}");
}

#[test]
fn the_words_for_a_plugin_are_sent_as_plugin_capture_with_their_ticket_mode_and_text() {
    let word = ToWindow::PluginCapture(crate::plugins::running::capture::Handed {
        ticket: "t".into(),
        plugin: "alpha".into(),
        mode: "note".into(),
        text: "hi".into(),
    });
    assert_eq!(word.name(), "pluginCapture");
    assert_eq!(
        payload(&word),
        json!({"ticket": "t", "plugin": "alpha", "mode": "note", "text": "hi"})
    );
}

#[test]
fn the_scripts_running_are_sent_as_plugin_runs_with_their_run_plugin_and_script() {
    let word = ToWindow::PluginRuns(vec![crate::plugins::kept::runs::Going {
        run: "r".into(),
        plugin: "alpha".into(),
        name: "Alpha".into(),
        script: "tidy.sh".into(),
    }]);
    assert_eq!(word.name(), "pluginRuns");
    assert_eq!(
        payload(&word),
        json!([{"run": "r", "plugin": "alpha", "name": "Alpha", "script": "tidy.sh"}])
    );
    assert_eq!(payload(&ToWindow::PluginRuns(Vec::new())), json!([]));
}

#[test]
fn what_a_plugin_or_a_window_of_its_own_writes_is_always_carried_too() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let told_alone: Vec<_> = files
        .iter()
        .filter(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            let moved = path.components().any(|part| part.as_os_str() == "plugins");
            let writes = moved || name.starts_with("plugin_") || name == "pieces.rs";
            writes && !name.ends_with("_test.rs")
        })
        .filter(|path| {
            std::fs::read_to_string(path)
                .unwrap()
                .contains("ToWindow::Stirred(")
        })
        .collect();
    assert!(told_alone.is_empty(), "{told_alone:?}");
}
