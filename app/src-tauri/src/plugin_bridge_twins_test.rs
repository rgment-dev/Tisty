use super::*;
use tisty_core::agent::through_plugin;
use tisty_core::model::DateSpec;

const PAGE: &str = "https://github.com/ana/calendar/pull/7";

fn made_on(state: &mut State, device: &str, id: TaskId) {
    let mut d = TaskAdd::new("zephyr review", "a0");
    d.source = Some(PAGE.to_owned());
    d.deadline = Some(DateSpec::all_day(jiff::civil::date(2027, 1, 4), "UTC"));
    let mut event = Event::new(
        DeviceId(device.into()),
        jiff::Timestamp::from_millisecond(1).unwrap(),
        Op::TaskAdd { id, d },
    );
    event.via = Some(through_plugin("kanban-board"));
    state.apply(&event);
}

fn made_twice() -> (State, TaskId, TaskId) {
    let mut state = State::default();
    let (kept, copy) = (Ulid::from_parts(1, 1), Ulid::from_parts(2, 2));
    made_on(&mut state, "dev_desk", kept);
    made_on(&mut state, "dev_laptop", copy);
    assert_eq!(state.tasks[&copy].twin_of, Some(kept));
    (state, kept, copy)
}

fn noting() -> Installed {
    holding(vec![
        grant("tasks.read", Reach::Everything),
        grant("tasks.journal", Reach::Everything),
    ])
}

#[test]
fn a_task_made_on_two_computers_is_listed_and_found_once() {
    let tmp = room();
    let (state, kept, _) = made_twice();

    for (method, args) in [
        (Method::TasksList, json!({})),
        (Method::TasksSearch, json!({"query": "zephyr"})),
    ] {
        let said = ask(&state, tmp.path(), &noting(), method, args).unwrap();
        assert_eq!(ids(&said), [kept.to_string()], "{method:?}");
    }
}

#[test]
fn the_copy_shown_inside_its_twin_still_opens_by_its_id_with_its_journal() {
    let tmp = room();
    let (state, _, copy) = made_twice();
    let id = copy.to_string();

    let got = ask(
        &state,
        tmp.path(),
        &noting(),
        Method::TasksGet,
        json!({"id": id}),
    )
    .unwrap();
    assert_eq!(got["id"], id.as_str());
    for method in [Method::TasksListNotes, Method::TasksListRecords] {
        let args = json!({"task": id});
        let said = ask(&state, tmp.path(), &noting(), method, args);
        assert!(said.is_ok(), "{method:?}: {said:?}");
    }
}

#[test]
fn the_links_of_the_copy_answer_to_its_own_id_and_it_is_nobodys_neighbour() {
    let (state, kept, copy) = made_twice();
    let (record, args) = (noting(), json!({ "id": copy.to_string() }));

    let tmp = room();
    let asked = planned(
        &state,
        tmp.path(),
        &passing(&record),
        Method::LinksGetCard,
        &args,
        &|| false,
    );

    assert!(matches!(asked, Ok(Planned::Card(..))), "{asked:?}");
    let seen = sight(&state, &record);
    assert!(seen.shows(&kept.to_string()));
    assert!(!seen.shows(&copy.to_string()));
}
