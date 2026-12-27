use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;
use tisty_core::event::{ListAdd, TaskAdd, TaskMove};
use tisty_core::{DeviceId, Op, Paths, State, Store, TaskId};
use ulid::Ulid;

use crate::person;

struct Desk {
    home: TempDir,
    shown: TaskId,
    inside: TaskId,
    list: Ulid,
}

impl Desk {
    // One plugin made the task from one page on two computers; the person then moved the shown one out.
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        person::Person::at(home.path()).lets_the_agent_in();
        let desk = Self {
            home,
            shown: Ulid::from_parts(1, 0),
            inside: Ulid::from_parts(2, 0),
            list: Ulid::from_parts(3, 0),
        };
        desk.store("dev_first001")
            .append(Op::ListAdd {
                id: desk.list,
                d: ListAdd {
                    name: "Work".into(),
                    order: "a0".into(),
                    color: None,
                },
            })
            .unwrap();
        let mut d = TaskAdd::new("read the quokka report", "a0");
        d.list = Some(desk.list);
        d.tags = vec!["feed".parse().unwrap()];
        d.source = Some("https://example.com/a".into());
        for (device, id) in [("dev_first001", desk.shown), ("dev_second01", desk.inside)] {
            desk.store(device)
                .speaking_through(Some("plugin:feeds".into()))
                .append(Op::TaskAdd { id, d: d.clone() })
                .unwrap();
        }
        desk.store("dev_first001")
            .append(Op::TaskMove {
                id: desk.shown,
                d: TaskMove {
                    list: Some(None),
                    order: None,
                    part_of: None,
                },
            })
            .unwrap();
        desk
    }

    fn paths(&self) -> Paths {
        let root = self.home.path();
        Paths::new(root.join("data"), root.join("config"))
    }

    fn store(&self, device: &str) -> Store {
        Store::open(self.paths().store(), DeviceId(device.into())).unwrap()
    }

    fn state(&self) -> State {
        State::replay(&tisty_core::store::read_all(self.paths().store()).unwrap())
    }

    fn call(&self, name: &str, args: Value) -> Value {
        let root = self.home.path();
        let asked = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": name, "arguments": args },
        });
        let mut child = Command::new(env!("CARGO_BIN_EXE_tisty"))
            .env("TISTY_DATA", root.join("data"))
            .env("TISTY_CONFIG", root.join("config"))
            .env("TISTY_CACHE", root.join("cache"))
            .env("TZ", "America/Santiago")
            .env("NO_COLOR", "1")
            .env("LANG", "en_US.UTF-8")
            .env_remove("LC_ALL")
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        writeln!(child.stdin.take().unwrap(), "{asked}").unwrap();
        let out = child.wait_with_output().unwrap();
        let said: Value =
            serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).unwrap();
        said["result"].clone()
    }
}

#[test]
fn search_and_the_lists_leave_out_the_copy_shown_inside() {
    let desk = Desk::new();
    let (shown, inside) = (desk.shown.to_string(), desk.inside.to_string());

    for args in [
        json!({ "query": "quokka" }),
        json!({ "tag": "feed" }),
        json!({ "list": "Work" }),
    ] {
        let said = desk.call("workspace_search", args.clone());
        assert_ne!(said["isError"], true, "{args}: {said}");
        let said = said.to_string();
        assert!(!said.contains(&inside), "{args}: {said}");
        if args.get("list").is_none() {
            assert!(said.contains(&shown), "{args}: {said}");
        }
    }

    let said = desk.call("workspace_search", json!({}));
    let work = said["structuredContent"]["lists"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["list"] == "Work")
        .unwrap()
        .clone();
    assert_eq!(work["open"], 0, "{said}");
}

#[test]
fn the_copy_shown_inside_still_opens_by_its_id_and_a_note_brings_it_out() {
    let desk = Desk::new();
    let inside = desk.inside.to_string();
    assert_eq!(desk.state().tasks[&desk.inside].twin_of, Some(desk.shown));

    let read = desk.call("workspace_read", json!({ "task": inside }));
    assert_ne!(read["isError"], true, "{read}");
    assert!(
        read.to_string().contains("read the quokka report"),
        "{read}"
    );
    assert_eq!(desk.state().tasks[&desk.inside].twin_of, Some(desk.shown));

    let linked = desk.call(
        "workspace_read",
        json!({ "task": inside, "view": "links", "links": "all" }),
    );
    assert_ne!(linked["isError"], true, "{linked}");
    let in_lowercase = desk.call(
        "workspace_read",
        json!({ "task": inside.to_lowercase(), "view": "links", "links": "all" }),
    );
    assert_ne!(in_lowercase["isError"], true, "{in_lowercase}");

    let noted = desk.call(
        "task_note",
        json!({ "action": "add", "task": inside, "body": "looked at it" }),
    );
    assert_ne!(noted["isError"], true, "{noted}");

    let state = desk.state();
    assert_eq!(state.tasks[&desk.inside].twin_of, None);
    assert_eq!(state.tasks[&desk.inside].log.len(), 1);
    let found = desk.call("workspace_search", json!({ "query": "quokka" }));
    assert!(found.to_string().contains(&inside), "{found}");
}
