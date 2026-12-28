use tisty_core::event::TaskAdd;
use tisty_core::model::DateSpec;
use tisty_core::{Op, Paths};
use ulid::Ulid;

use super::*;
use crate::{Desk, Ledger};

const TODAY: jiff::civil::Date = jiff::civil::date(2026, 3, 2);

fn desk_in(room: &tempfile::TempDir) -> Ledger {
    Ledger::open(Paths::new(
        room.path().join("data"),
        room.path().join("config"),
    ))
    .unwrap()
}

fn add(desk: &mut Ledger, d: TaskAdd) -> TaskId {
    let id = Ulid::generate();
    desk.commit_all(vec![Op::TaskAdd { id, d }]).unwrap();
    id
}

fn photo_of(desk: &Ledger) -> Snapshot {
    taken(
        desk.state(),
        desk.paths(),
        desk.config(),
        Some("es".to_string()),
        None,
        TODAY,
    )
    .unwrap()
}

#[test]
fn the_photo_counts_every_open_task_and_the_ones_due_today() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let mut dated = TaskAdd::new("pay the rent", "a0");
    dated.date = Some(DateSpec::floating(TODAY.at(9, 0, 0, 0), "UTC"));
    add(&mut desk, dated);
    add(&mut desk, TaskAdd::new("someday maybe", "a1"));
    let mut later = TaskAdd::new("renew the passport", "a2");
    later.date = Some(DateSpec::floating(
        TODAY
            .checked_add(jiff::Span::new().days(9))
            .unwrap()
            .at(9, 0, 0, 0),
        "UTC",
    ));
    add(&mut desk, later);

    let photo = photo_of(&desk);

    assert_eq!(photo.total, 3);
    assert_eq!(photo.tasks.len(), 3);
    assert_eq!(photo.counts["tasks"], 2);
    assert_eq!(photo.counts["upcoming"], 1);
    assert_eq!(photo.counts["all"], 3);
    assert_eq!(photo.locale.as_deref(), Some("es"));
}

#[test]
fn the_photo_names_this_machine_by_its_device_id() {
    let room = tempfile::tempdir().unwrap();
    let desk = desk_in(&room);

    let photo = photo_of(&desk);

    assert_eq!(photo.machine_here, desk.config().device_id.0);
}

#[test]
fn wholes_count_their_open_and_closed_parts() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let whole = add(&mut desk, TaskAdd::new("move house", "a0"));
    let mut first = TaskAdd::new("book the van", "b0");
    first.part_of = Some(whole);
    let mut second = TaskAdd::new("pack the books", "b1");
    second.part_of = Some(whole);
    let done = add(&mut desk, first);
    add(&mut desk, second);
    desk.commit_all(vec![Op::TaskDone {
        id: done,
        filled: false,
    }])
    .unwrap();

    let photo = photo_of(&desk);

    let counted = &photo.wholes[&whole.to_string()];
    assert_eq!(counted.title, "move house");
    assert_eq!((counted.open, counted.closed, counted.away), (1, 1, 0));
    assert!(counted.working);
}

#[test]
fn a_task_without_parts_is_no_whole() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    add(&mut desk, TaskAdd::new("water the plants", "a0"));

    assert!(wholes(desk.state()).is_empty());
    assert!(photo_of(&desk).wholes.is_empty());
}

// A thousand tasks, each with a long description and forty notes, as an agent's tasks grow.
fn heavy(room: &tempfile::TempDir, count: usize) -> (Ledger, tisty_core::State) {
    let mut desk = desk_in(room);
    let first = add(&mut desk, TaskAdd::new("the first of many", "a0"));
    let mut ops = vec![Op::TaskDescribe {
        id: first,
        d: tisty_core::event::Body {
            body: Some("a line of what to do. ".repeat(380)),
        },
    }];
    for at in 0..40 {
        ops.push(Op::TaskLog {
            id: first,
            d: tisty_core::event::LogAdd::new(
                Ulid::generate(),
                format!(
                    "note {at}: {}",
                    "what was found and what was decided. ".repeat(5)
                ),
            ),
        });
    }
    desk.commit_all(ops).unwrap();
    let model = desk.state().tasks[&first].clone();
    let mut state = desk.state().clone();
    for at in 1..count {
        let id = Ulid::generate();
        let mut one = model.clone();
        one.id = id;
        one.title = format!("task number {at}");
        one.order = format!("a{at:05}");
        state.tasks.insert(id, one);
    }
    (desk, state)
}

#[test]
#[ignore = "a measurement: cargo test -p tisty-session weigh -- --ignored --nocapture"]
fn weigh_a_thousand_tasks_with_notes() {
    let room = tempfile::tempdir().unwrap();
    let (desk, state) = heavy(&room, 1000);
    for most in [None, Some(200)] {
        let view: View = serde_json::from_value(serde_json::json!({ "most": most })).unwrap();
        let mut took = Vec::new();
        let mut size = 0;
        for _ in 0..7 {
            let began = std::time::Instant::now();
            let photo = taken(
                &state,
                desk.paths(),
                desk.config(),
                None,
                Some(view.clone()),
                TODAY,
            )
            .unwrap();
            let said = serde_json::to_vec(&photo).unwrap();
            size = said.len();
            if let Ok(out) = std::env::var("TISTY_WEIGH_OUT") {
                let named = format!("{out}/photo-{}.json", most.unwrap_or(0));
                std::fs::write(named, &said).unwrap();
            }
            took.push(began.elapsed().as_secs_f64() * 1000.0);
        }
        took.sort_by(f64::total_cmp);
        println!(
            "most {most:?}: {size} bytes, taken and serialized in {:.1} ms (median of 7)",
            took[3]
        );
    }
}

#[test]
fn tags_in_use_keeps_the_order_and_the_counts_of_each_tag() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let tagged = |title: &str, tags: &[&str]| {
        let mut d = TaskAdd::new(title, "a0");
        d.tags = tags.iter().map(|one| one.parse().unwrap()).collect();
        d
    };
    add(&mut desk, tagged("one", &["zeta", "alfa", "alfa"]));
    let hidden = add(&mut desk, tagged("two", &["alfa", "mid"]));
    add(&mut desk, tagged("three", &["alfa"]));
    desk.commit_all(vec![Op::TaskHide { id: hidden }]).unwrap();

    let found: Vec<(String, usize, usize)> = summing::tags_in_use(desk.state())
        .into_iter()
        .map(|one| (one.tag, one.tasks, one.docs))
        .collect();

    assert_eq!(
        found,
        vec![
            ("alfa".to_string(), 2, 0),
            ("mid".to_string(), 0, 0),
            ("zeta".to_string(), 1, 0),
        ]
    );
}

#[test]
fn a_task_made_on_two_computers_is_counted_once() {
    let born = |id: Ulid, device: &str, d: TaskAdd| {
        let mut one = tisty_core::Event::new(
            tisty_core::event::DeviceId(device.into()),
            jiff::Timestamp::UNIX_EPOCH,
            Op::TaskAdd { id, d },
        );
        one.via = Some("plugin:feeds".into());
        one
    };
    let whole = Ulid::from_parts(1, 0);
    let mut part = TaskAdd::new("read it", "a1");
    part.part_of = Some(whole);
    part.source = Some("https://example.com/a".into());
    part.tags = vec!["feed".parse().unwrap()];
    let mut events = vec![
        born(whole, "dev_a", TaskAdd::new("the whole", "a0")),
        born(Ulid::from_parts(2, 0), "dev_a", part.clone()),
    ];
    let once = tisty_core::State::replay(&events);
    events.push(born(Ulid::from_parts(3, 0), "dev_b", part));
    let twice = tisty_core::State::replay(&events);

    assert_eq!(twice.tasks.len(), 3);
    assert_eq!(
        summing::tally(&twice, TODAY),
        summing::tally(&once, TODAY),
        "no count of the window moves for the copy"
    );
    let counted = wholes(&twice);
    assert_eq!(counted[&whole.to_string()].open, 1);
    assert_eq!(counted[&whole.to_string()].closed, 0);
}

#[test]
fn every_task_with_a_date_is_in_one_cell_and_each_cell_opens_what_it_counted() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let on = |days: i64| {
        let day = TODAY.checked_add(jiff::Span::new().days(days)).unwrap();
        Some(DateSpec::all_day(day, "UTC"))
    };
    let days = [None, on(-4), on(0), on(2), on(30)];
    let mut dated = std::collections::BTreeSet::new();
    for date in &days {
        for deadline in &days {
            let mut one = TaskAdd::new("a task", "a0");
            one.date = date.clone();
            one.deadline = deadline.clone();
            let id = add(&mut desk, one);
            if date.is_some() || deadline.is_some() {
                dated.insert(id);
            }
        }
    }

    let counts = photo_of(&desk).counts;
    let mut seen = Vec::new();
    for cell in ["overdue", "late", "dueToday", "ahead"] {
        let view: crate::View =
            serde_json::from_value(serde_json::json!({ "window": cell })).unwrap();
        let (shown, total) = summing::a_column(desk.state(), Some(view), TODAY).unwrap();
        assert_eq!(counts[cell], total, "{cell}");
        assert!(total > 0, "{cell}");
        seen.extend(shown.iter().map(|task| task.id));
    }

    assert_eq!(seen.len(), dated.len());
    assert_eq!(
        seen.into_iter().collect::<std::collections::BTreeSet<_>>(),
        dated
    );
    assert_eq!(counts["all"] - dated.len(), 1);
}
