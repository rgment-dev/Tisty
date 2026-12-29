use tisty_core::event::{DeviceKind, Event, TaskAdd};
use tisty_core::model::Reference;

use super::*;

const ONE: &str = "0f8e2c1a-1111-4222-8333-944455556666";

struct Home {
    _tmp: tempfile::TempDir,
    paths: Paths,
    log: Vec<Event>,
    task: TaskId,
}

fn at(minute: u32) -> jiff::Timestamp {
    format!("2026-11-11T08:{minute:02}:00Z").parse().unwrap()
}

impl Home {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
        std::fs::create_dir_all(paths.config_file().parent().unwrap()).unwrap();
        let task = ulid::Ulid(1);
        let mut home = Self {
            _tmp: tmp,
            paths,
            log: Vec::new(),
            task,
        };
        for agent in ["agent_one", "agent_two"] {
            let d = DeviceId(agent.into());
            let join = Op::DeviceJoin {
                d: d.clone(),
                k: Some(DeviceKind::Agent),
                p: None,
            };
            home.put(Event::new(d, at(0), join));
        }
        let add = Op::TaskAdd {
            id: task,
            d: TaskAdd::new("Ship it", "a0"),
        };
        home.put(Event::new(DeviceId("laptop".into()), at(1), add));
        home.sits_on("agent_one", "laptop");
        home
    }

    fn put(&mut self, event: Event) {
        Store::open(self.paths.store(), event.device.clone())
            .unwrap()
            .append_event(&event)
            .unwrap();
        self.log.push(event);
    }

    fn sits_on(&self, agent: &str, computer: &str) {
        std::fs::write(
            self.paths.config_file(),
            format!("agent_id = \"{agent}\"\ndevice_id = \"{computer}\"\n"),
        )
        .unwrap();
    }

    fn plan(&self, working: &Working) -> Vec<Op> {
        plan(&self.paths, self.task, working).unwrap()
    }

    fn kept_after(&self, events: &[Event]) -> Vec<Reference> {
        let mut log = self.log.clone();
        log.extend_from_slice(events);
        State::replay(&log).tasks[&self.task].referred.clone()
    }

    fn kept(&self, ops: Vec<Op>) -> Vec<Reference> {
        let events: Vec<Event> = (2..)
            .zip(ops)
            .map(|(minute, op)| Event::new(DeviceId("agent_one".into()), at(minute), op))
            .collect();
        self.kept_after(&events)
    }
}

fn working() -> Working {
    Working {
        client: "claude-code".into(),
        session: Some(ONE.into()),
        title: Some("Export work".into()),
        repo: Some("github.com/owner/repo".into()),
        branch: Some("feat/x".into()),
        worktree: false,
    }
}

#[test]
fn the_same_session_noted_from_two_computers_is_one_reference_in_either_order() {
    let home = Home::new();
    let first = home.plan(&working());
    home.sits_on("agent_two", "tower");
    let second = home.plan(&working());

    for (early, late) in [(2, 3), (3, 2)] {
        let mut events: Vec<Event> = Vec::new();
        for (agent, minute, ops) in [("agent_one", early, &first), ("agent_two", late, &second)] {
            events.extend(
                ops.iter()
                    .map(|op| Event::new(DeviceId(agent.into()), at(minute), op.clone())),
            );
            assert_eq!(ops.len(), 1);
        }
        events.sort_by_key(|one| one.timestamp);

        let kept = home.kept_after(&events);

        assert_eq!(kept.len(), 1, "{early} {late}: {kept:?}");
        assert_eq!(kept[0].session.as_deref(), Some(ONE));
    }
}

#[test]
fn what_is_said_besides_never_costs_the_session() {
    let home = Home::new();
    for working in [
        Working {
            branch: Some("a..b".into()),
            ..working()
        },
        Working {
            title: Some("two\nlines".into()),
            ..working()
        },
        Working {
            repo: Some("not a repo".into()),
            ..working()
        },
    ] {
        let kept = home.kept(home.plan(&working));

        assert_eq!(kept.len(), 1, "{working:?}");
        assert_eq!(kept[0].agent.as_deref(), Some("claude-code"));
        assert_eq!(kept[0].session.as_deref(), Some(ONE));
        assert_eq!(kept[0].computer, Some(DeviceId("laptop".into())));
    }
}

#[test]
fn a_worktree_with_no_branch_plans_the_session_alone() {
    let home = Home::new();
    let working = Working {
        branch: None,
        worktree: true,
        ..working()
    };

    let kept = home.kept(home.plan(&working));

    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0].kind(), RefKind::Session);
}

#[test]
fn a_title_of_spaces_is_no_title() {
    let home = Home::new();
    let working = Working {
        title: Some("   ".into()),
        ..working()
    };

    let kept = home.kept(home.plan(&working));

    assert_eq!(kept[0].title, None);
    assert_eq!(kept[0].branch.as_deref(), Some("feat/x"));
}

#[test]
fn what_the_task_already_keeps_is_not_planned_again() {
    let mut home = Home::new();
    let working = Working {
        worktree: true,
        ..working()
    };
    let ops = home.plan(&working);
    assert_eq!(ops.len(), 2);
    for (minute, op) in (2..).zip(ops) {
        home.put(Event::new(DeviceId("agent_one".into()), at(minute), op));
    }

    assert!(home.plan(&working).is_empty());
}
