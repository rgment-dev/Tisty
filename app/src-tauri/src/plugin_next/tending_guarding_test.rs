use tisty_core::event::{LogAdd, PageChange, Paged, RecordAdd, Resolve, StepDrop};
use tisty_core::model::{RecordKind, RecordStage};

use super::*;

#[test]
fn a_permission_over_one_list_does_not_see_a_task_of_another_nor_one_with_none() {
    let room = room();
    let home = room.list("Home");
    let work = room.list("Work");
    let outside = room.task("File the report", Some(work));
    let loose = room.task("Loose end", None);
    let never = Ulid::generate();

    for task in [outside, loose, never] {
        let change = room.refused_change(&changer_of(home), task, json!({"title": "Mine"}));
        assert_eq!(change, missing(), "{task}");
        for reopen in [false, true] {
            let args = json!({"id": task.to_string(), "reopen": reopen});
            let before = room.written();
            let close = room.close(&closer_of(home), args).err();
            assert_eq!(close, Some(missing()), "{task}");
            assert_eq!(room.written(), before);
        }
    }
}

#[test]
fn a_permission_over_one_list_changes_and_closes_what_is_in_it() {
    let room = room();
    let home = room.list("Home");
    let task = room.task("Water the plants", Some(home));
    let id = task.to_string();

    let changed = room.change(&changer_of(home), json!({"id": id, "title": "Water them"}));
    assert!(changed.is_ok());
    assert!(room.close(&closer_of(home), json!({"id": id})).is_ok());
    assert!(!room.on_disk(task).is_open());
}

#[test]
fn a_permission_over_one_list_cannot_take_a_task_out_of_it() {
    let room = room();
    let home = room.list("Home");
    let work = room.list("Work");
    let task = room.task("Water the plants", Some(home));
    let record = changer_of(home);

    let other = json!({"title": "Moved", "list": work.to_string()});
    assert_eq!(room.refused_change(&record, task, other), missing());
    let none = json!({"title": "Moved", "list": null});
    assert_eq!(
        room.refused_change(&record, task, none),
        Fault::invalid("list")
    );
    assert_eq!(room.now(task).title, "Water the plants");

    room.changed(task, json!({"list": work.to_string()}));
    assert_eq!(room.now(task).list, Some(work));
    room.changed(task, json!({"list": null}));
    assert_eq!(room.now(task).list, None);
}

#[test]
fn an_archived_list_and_one_that_is_not_there_take_no_task() {
    let room = room();
    let old = room.list("Old");
    room.commit(Op::ListArchive { id: old });
    let task = room.task("Water the plants", None);

    for list in [old, Ulid::generate()] {
        let asked = json!({"list": list.to_string()});
        assert_eq!(room.refused_change(&changer(), task, asked), missing());
    }
}

#[test]
fn a_closed_task_is_locked_and_a_hidden_or_dropped_one_is_missing() {
    let room = room();
    let done = room.task("Done already", None);
    room.commit(Op::TaskDone {
        id: done,
        filled: false,
    });
    let hidden = room.task("Hidden", None);
    room.commit(Op::TaskHide { id: hidden });
    let dropped = room.task("Dropped", None);
    room.commit(Op::TaskDrop { id: dropped });
    let asked = || json!({"title": "New"});

    let locked = room.refused_change(&changer(), done, asked());
    assert_eq!(locked, Fault::from(Refused::Locked));
    for task in [hidden, dropped] {
        assert_eq!(room.refused_change(&changer(), task, asked()), missing());
        for reopen in [false, true] {
            let args = json!({"id": task.to_string(), "reopen": reopen});
            let before = room.written();
            assert_eq!(room.close(&closer(), args).err(), Some(missing()));
            assert_eq!(room.written(), before);
        }
    }
}

#[test]
fn a_call_with_one_step_that_will_not_do_changes_nothing_at_all() {
    let room = room();
    let task = room.task("Paint the hall", None);
    let steps = room.steps(task, &["Buy paint"]);
    let asked = json!({
        "title": "Paint the stairs",
        "day": "2031-03-01",
        "steps": [
            {"id": steps[0].to_string(), "done": true},
            {"text": "Sand"},
            {"id": Ulid::generate().to_string(), "done": true},
        ],
    });

    let fault = room.refused_change(&changer(), task, asked);

    assert_eq!(fault, missing());
    assert_eq!(room.now(task).title, "Paint the hall");
    assert_eq!(texts(&room.now(task)), [("Buy paint", false)]);
}

#[test]
fn a_step_named_twice_a_new_one_with_no_text_and_a_removal_with_words_are_invalid() {
    let room = room();
    let task = room.task("Paint the hall", None);
    let step = room.steps(task, &["Buy paint"])[0].to_string();
    for steps in [
        json!([{"id": step, "done": true}, {"id": step, "text": "Buy it"}]),
        json!([{}]),
        json!([{"done": true}]),
        json!([{"remove": true}]),
        json!([{"text": "Sand", "remove": true}]),
        json!([{"id": step, "text": "Buy it", "remove": true}]),
        json!([{"id": step, "done": true, "remove": true}]),
    ] {
        let fault = room.refused_change(&changer(), task, json!({"steps": steps}));
        assert_eq!(fault, Fault::invalid("steps"), "{steps}");
    }
}

#[test]
fn a_step_that_is_not_there_is_missing() {
    let room = room();
    let task = room.task("Paint the hall", None);
    for id in [Ulid::generate().to_string(), "nope".to_owned()] {
        let steps = json!({"steps": [{"id": id, "done": true}]});
        assert_eq!(room.refused_change(&changer(), task, steps), missing());
    }
}

#[test]
fn a_step_an_agent_said_done_waits_for_the_person() {
    let room = room();
    let task = room.task("Paint the hall", None);
    let steps = room.steps(task, &["Buy paint", "Sand"]);
    room.by_agent(Op::StepSaid {
        id: task,
        d: StepRef { step: steps[0] },
    });
    assert!(room.now(task).steps[0].said);
    let id = steps[0].to_string();

    for change in [
        json!({"id": id, "done": true}),
        json!({"id": id, "done": false}),
        json!({"id": id, "text": "Buy it"}),
        json!({"id": id, "remove": true}),
    ] {
        let asked = json!({"title": "New", "steps": [change]});
        let fault = room.refused_change(&changer(), task, asked);
        assert_eq!(fault, waits_for_the_person(), "{change}");
    }

    room.changed(
        task,
        json!({"steps": [{"id": steps[1].to_string(), "done": true}]}),
    );
    assert!(room.now(task).steps[0].said);
}

#[test]
fn the_steps_of_a_task_said_done_wait_for_the_person() {
    let room = room();
    let task = room.task("Paint the hall", None);
    let step = room.steps(task, &["Buy paint"])[0].to_string();
    room.open_to_agents(task);
    room.by_agent(Op::TaskResolve {
        id: task,
        d: Resolve::new(Ulid::generate()),
    });
    assert!(room.now(task).resolved.is_some());

    for change in [
        json!({"text": "Sand"}),
        json!({"id": step, "done": true}),
        json!({"id": step, "text": "Buy it"}),
        json!({"id": step, "remove": true}),
    ] {
        let fault = room.refused_change(&changer(), task, json!({"steps": [change]}));
        assert_eq!(fault, waits_for_the_person(), "{change}");
    }
}

#[test]
fn a_step_with_a_note_a_record_a_page_or_why_it_was_set_aside_is_not_taken_out() {
    let room = room();
    let task = room.task("Paint the hall", None);
    let steps = room.steps(task, &["Noted", "Recorded", "Paged", "Set aside"]);
    let note = LogAdd::new(Ulid::generate(), "why").on_step(Some(steps[0]));
    room.commit(Op::TaskLog { id: task, d: note });
    let mut record = RecordAdd::new(
        Ulid::generate(),
        RecordKind::Pending,
        "Ask",
        RecordStage::Open,
    );
    record.step = Some(steps[1]);
    room.commit(Op::TaskRecord {
        id: task,
        d: record,
    });
    room.commit(Op::TaskPaged {
        id: task,
        d: Paged {
            section: tisty_core::paged::step_section(steps[2]),
            change: PageChange::Written,
        },
    });
    room.commit(Op::StepDrop {
        id: task,
        d: StepDrop::new(steps[3], "not needed"),
    });

    for step in steps {
        assert!(room.now(task).step_kept(step), "{step}");
        let asked = json!({"steps": [{"id": step.to_string(), "remove": true}]});
        let fault = room.refused_change(&changer(), task, asked);
        assert_eq!(fault, waits_for_the_person(), "{step}");
    }
}

#[test]
fn opening_one_that_repeats_leaves_a_next_one_moved_out_of_reach() {
    let room = room();
    let home = room.list("Home");
    let work = room.list("Work");
    let task = room.repeating("Water the plants");
    let list = Some(Some(home));
    let d = TaskMove {
        list,
        ..TaskMove::default()
    };
    room.commit(Op::TaskMove { id: task, d });
    let record = closer_of(home);
    let said = room.close(&record, json!({"id": task.to_string()}));
    let next = said.ok().unwrap().things[1];
    let list = Some(Some(work));
    let d = TaskMove {
        list,
        ..TaskMove::default()
    };
    room.commit(Op::TaskMove { id: next, d });

    let args = json!({"id": task.to_string(), "reopen": true});
    assert!(room.close(&record, args).is_ok());

    assert!(room.on_disk(task).is_open());
    assert_eq!(room.on_disk(next).list, Some(work));
}
