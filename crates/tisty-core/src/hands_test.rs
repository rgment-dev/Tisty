use super::*;
use crate::agent::through_plugin;
use crate::event::{
    Body, DeviceId, DeviceKind, DocAdd, LogAdd, LogEdit, Said, StepAdd, StepRef, StepText, TaskAdd,
    TaskMove, Telling, Whence,
};
use ulid::Ulid;

const ME: &str = "dev_me";
const OTHER: &str = "dev_other";
const AGENT: &str = "dev_agent";

struct Log(Vec<Event>);

impl Log {
    fn new() -> Self {
        let mut log = Self(Vec::new());
        log.by(
            AGENT,
            None,
            Op::DeviceJoin {
                d: DeviceId(AGENT.into()),
                k: Some(DeviceKind::Agent),
                p: None,
            },
        );
        log
    }

    fn by(&mut self, device: &str, from: Option<Whence>, op: Op) -> &mut Event {
        let at = jiff::Timestamp::from_millisecond(self.0.len() as i64 + 1).unwrap();
        let mut event = Event::new(DeviceId(device.into()), at, op);
        event.whence = from;
        self.0.push(event);
        self.0.last_mut().unwrap()
    }

    fn doc(&mut self, from: Option<Whence>, body: &str) -> Ulid {
        let id = Ulid::generate();
        let d = DocAdd {
            file: "dev_me-0001".into(),
            order: "a0".into(),
            made: None,
            wrote: None,
            by: None,
            guest: false,
            sown: false,
            said: Some(Said::of(body).agreed()),
            folder: None,
            page_of: None,
            task_of: None,
            step_of: None,
            edited: None,
            born_open: false,
        };
        self.by(ME, from, Op::DocAdd { id, d });
        id
    }

    fn says(&mut self, device: &str, from: Option<Whence>, id: Ulid, d: Said) -> &mut Event {
        self.by(device, from, Op::DocSaid { id, d })
    }

    fn state(&self) -> State {
        State::replay(&self.0)
    }

    fn hands(&self, id: Ulid) -> Vec<Hand> {
        self.state().docs[&id].hands.iter().cloned().collect()
    }
}

fn typed() -> Option<Whence> {
    Some(Whence::by(Way::Typed))
}

fn approved() -> Option<Whence> {
    Some(Whence::by(Way::Approved))
}

fn sheet(plugin: &str) -> Option<Whence> {
    Some(Whence::by(Way::Sheet(plugin.into())))
}

fn talking() -> Option<Whence> {
    Some(Whence::default().talking(true))
}

#[test]
fn what_the_person_makes_and_types_is_nobody_elses() {
    let mut log = Log::new();
    let id = log.doc(approved(), "one");
    log.says(ME, typed(), id, Said::of("one two").agreed());
    log.says(OTHER, typed(), id, Said::of("one two three"));

    assert_eq!(log.hands(id), []);
}

#[test]
fn everyone_else_who_writes_stays_until_the_person_approves_the_whole() {
    let mut log = Log::new();
    let id = log.doc(approved(), "one");
    log.says(ME, None, id, Said::of("by a plugin")).via = Some(through_plugin("kanban"));
    log.says(AGENT, None, id, Said::of("by an assistant"));
    log.says(ME, sheet("diary"), id, Said::of("in a sheet"));
    let mirror = Some(Whence::by(Way::Mirror("m1".into())));
    log.says(ME, mirror, id, Said::of("from outside"));
    log.says(ME, None, id, Said::of("read back from the disk"));
    log.says(ME, typed(), id, Said::of("typed on top").agreed());

    let everyone = [
        Hand::Assistant,
        Hand::Mirror("m1".into()),
        Hand::Plugin("kanban".into()),
        Hand::Sheet("diary".into()),
        Hand::Unknown,
    ];
    assert_eq!(log.hands(id), everyone);

    log.says(ME, approved(), id, Said::of("typed on top").agreed());
    assert_eq!(log.hands(id), []);
}

#[test]
fn an_assistant_and_a_plugin_that_claim_to_be_the_person_are_not_believed() {
    let mut log = Log::new();
    let id = log.doc(approved(), "one");
    log.says(AGENT, approved(), id, Said::of("two").agreed());
    assert_eq!(log.hands(id), [Hand::Assistant]);

    log.says(AGENT, typed(), id, Said::of("three")).via = Some(through_plugin("kanban"));
    assert_eq!(
        log.hands(id),
        [Hand::Assistant, Hand::Plugin("kanban".into())]
    );
}

#[test]
fn a_plugin_that_says_the_person_approved_never_clears_what_others_wrote() {
    let mut log = Log::new();
    let id = log.doc(approved(), "one");
    log.says(AGENT, None, id, Said::of("two"));
    log.says(ME, approved(), id, Said::of("three").agreed()).via = Some(through_plugin("kanban"));

    assert_eq!(
        log.hands(id),
        [Hand::Assistant, Hand::Plugin("kanban".into())]
    );
}

#[test]
fn a_sheet_the_person_wrote_in_is_still_told_after_they_type_over_it() {
    let mut log = Log::new();
    let id = log.doc(approved(), "one");
    log.says(ME, sheet("diary"), id, Said::of("two").agreed());
    log.says(ME, typed(), id, Said::of("three").agreed());
    assert_eq!(log.hands(id), [Hand::Sheet("diary".into())]);

    log.says(OTHER, None, id, Said::of("four").agreed());
    assert_eq!(
        log.hands(id),
        [Hand::Earlier, Hand::Sheet("diary".into())],
        "an earlier Tisty approves what is typed over a sheet"
    );
}

#[test]
fn an_earlier_tisty_is_told_apart_whether_the_person_approved_there_or_not() {
    let mut log = Log::new();
    let id = log.doc(None, "one");
    assert_eq!(log.hands(id), [Hand::Earlier]);

    log.says(ME, None, id, Said::of("two"));
    assert_eq!(log.hands(id), [Hand::Earlier, Hand::Unknown]);
}

#[test]
fn a_body_read_again_adds_nobody() {
    let mut log = Log::new();
    let id = log.doc(approved(), "one");
    log.says(OTHER, None, id, Said::of("one"));
    log.says(AGENT, None, id, Said::of("one"));

    assert_eq!(log.hands(id), []);
}

#[test]
fn a_document_an_agent_may_have_told_keeps_the_mark_after_the_person_approves_it() {
    let mut log = Log::new();
    let id = log.doc(approved(), "one");
    log.says(ME, talking(), id, Said::of("two")).via = Some(through_plugin("chat"));
    log.says(ME, approved(), id, Said::of("two").agreed());

    let state = log.state();
    assert!(state.docs[&id].hands.is_empty());
    assert!(state.docs[&id].talked);
}

fn step(log: &mut Log, from: Option<Whence>, id: Ulid, text: &str) -> Ulid {
    let step = Ulid::generate();
    let d = StepAdd {
        step,
        text: text.into(),
        order: "a0".into(),
    };
    log.by(ME, from, Op::StepAdd { id, d });
    step
}

fn task(log: &mut Log, from: Option<Whence>, after: Option<Ulid>) -> Ulid {
    let id = Ulid::generate();
    let mut d = TaskAdd::new("water the plants", "a0");
    d.after = after;
    log.by(ME, from, Op::TaskAdd { id, d });
    id
}

#[test]
fn each_part_of_a_task_says_whether_an_agent_may_have_told_it() {
    let mut log = Log::new();
    let id = task(&mut log, None, None);
    let mine = step(&mut log, None, id, "mine");
    let theirs = step(&mut log, talking(), id, "theirs");
    let reworded = step(&mut log, None, id, "mine too");
    let d = StepText {
        step: reworded,
        text: "not any more".into(),
    };
    log.by(ME, talking(), Op::StepText { id, d });
    let note = Ulid::generate();
    let d = LogAdd::new(note, "a note");
    log.by(ME, talking(), Op::TaskLog { id, d });
    let d = LogEdit {
        entry: note,
        body: "mended by hand".into(),
    };
    log.by(ME, None, Op::TaskLogEdit { id, d });

    let state = log.state();
    let talked = &state.tasks[&id].talked;
    assert!(!talked.contains(&id) && !talked.contains(&mine));
    assert_eq!(*talked, [theirs, reworded, note].into());
}

#[test]
fn the_words_of_the_task_itself_are_told_by_its_own_id() {
    let mut log = Log::new();
    let made = task(&mut log, talking(), None);
    let described = task(&mut log, None, None);
    let d = Body {
        body: Some("told by an agent".into()),
    };
    log.by(ME, talking(), Op::TaskDescribe { id: described, d });

    let state = log.state();
    assert_eq!(state.tasks[&made].talked, [made].into());
    assert_eq!(state.tasks[&described].talked, [described].into());
}

#[test]
fn a_step_taken_out_and_put_back_by_any_tisty_keeps_the_mark() {
    let mut log = Log::new();
    let id = task(&mut log, None, None);
    let theirs = step(&mut log, talking(), id, "theirs");
    log.by(
        ME,
        None,
        Op::StepRemove {
            id,
            d: StepRef { step: theirs },
        },
    );
    let d = StepAdd {
        step: theirs,
        text: "theirs".into(),
        order: "a0".into(),
    };
    log.by(ME, None, Op::StepAdd { id, d });

    assert!(log.state().tasks[&id].talked.contains(&theirs));
}

#[test]
fn the_next_turn_of_a_routine_carries_the_marks_of_what_it_repeats_and_no_other() {
    let mut log = Log::new();
    let first = task(&mut log, talking(), None);
    step(&mut log, talking(), first, "theirs");
    step(&mut log, None, first, "mine");
    let next = task(&mut log, None, Some(first));
    let theirs = step(&mut log, None, next, "theirs");
    step(&mut log, None, next, "mine");

    assert_eq!(log.state().tasks[&next].talked, [next, theirs].into());
}

#[test]
fn the_store_says_where_words_come_from_and_the_cache_lands_where_the_log_does() {
    use crate::Pen;
    let room = tempfile::tempdir().unwrap();
    let (at, kept) = (room.path().join("store"), room.path().join("cache"));
    let mut store = crate::Store::open(&at, DeviceId(ME.into())).unwrap();
    let mut log = Log::new();
    let id = log.doc(None, "one");
    let added = store.write_one(log.0.pop().unwrap().op).unwrap();
    assert_eq!(added.whence, approved(), "the person made it here");
    crate::cache::project(&at, &kept).unwrap();

    assert_eq!(store.words_from(sheet("diary")), None);
    let d = Said::of("two").agreed();
    store.write_one(Op::DocSaid { id, d }).unwrap();
    assert_eq!(store.words_from(talking()), sheet("diary"));
    let whole = Ulid::generate();
    let d = TaskAdd::new("told", "a0");
    store.write_one(Op::TaskAdd { id: whole, d }).unwrap();

    let grown = crate::cache::project(&at, &kept).unwrap();
    let read = State::replay(&crate::store::read_all(&at).unwrap());
    assert_eq!((&grown.docs, &grown.tasks), (&read.docs, &read.tasks));
    assert_eq!(read.docs[&id].hands, [Hand::Sheet("diary".into())].into());
    assert_eq!(read.tasks[&whole].talked, [whole].into());
}

#[test]
fn a_document_thrown_away_before_an_agents_words_reach_it_comes_back_marked() {
    let mut log = Log::new();
    let id = log.doc(approved(), "one");
    log.by(OTHER, None, Op::DocTrash { id, with: None });
    log.says(ME, talking(), id, Said::of("two")).via = Some(through_plugin("chat"));
    log.by(ME, None, Op::DocRestore { id });

    assert!(log.state().docs[&id].talked);
}

#[test]
fn a_document_added_again_under_the_same_id_keeps_the_mark() {
    let mut log = Log::new();
    let id = log.doc(approved(), "one");
    let again = log.0.last().unwrap().op.clone();
    log.says(ME, talking(), id, Said::of("two"));
    log.by(OTHER, None, again);

    assert!(log.state().docs[&id].talked);
}

#[test]
fn moving_a_document_through_a_plugin_that_talks_marks_no_word_of_it() {
    let mut log = Log::new();
    let id = log.doc(approved(), "one");
    log.by(ME, talking(), Op::DocArchive { id });

    assert!(!log.state().docs[&id].talked);
}

fn born_in(source: &str) -> (Ulid, Op) {
    let id = Ulid::generate();
    let mut d = TaskAdd::new("call the plumber", "a0");
    d.source = Some(source.into());
    (id, Op::TaskAdd { id, d })
}

fn page(task_of: Option<Ulid>, step_of: Option<Ulid>) -> (Ulid, Op) {
    let id = Ulid::generate();
    let d = DocAdd {
        file: format!("page-{id}"),
        order: "a1".into(),
        task_of,
        step_of,
        ..DocAdd::default()
    };
    (id, Op::DocAdd { id, d })
}

fn these(id: Ulid) -> Telling {
    Telling::These([id].into())
}

#[test]
fn a_task_born_in_a_document_an_agent_told_is_told_and_one_born_anywhere_else_is_not() {
    let (mut told, mut mine) = (Log::new(), Log::new());
    told.doc(talking(), "theirs");
    mine.doc(approved(), "mine");

    for source in ["dev_me-0001#heading", "dev_me-0001#", "dev_me-0001"] {
        let (id, op) = born_in(source);
        let ops = std::slice::from_ref(&op);
        assert_eq!(told.state().telling(ops), these(id), "{source}");
        assert_eq!(mine.state().telling(ops), Telling::None, "{source}");
    }
    for source in ["https://example.com/page#heading", "dev_me-0002#heading"] {
        let (_, op) = born_in(source);
        assert_eq!(told.state().telling(&[op]), Telling::None, "{source}");
    }
}

#[test]
fn the_page_of_a_task_is_told_when_its_own_words_or_one_of_its_steps_are() {
    let mut log = Log::new();
    let worded = task(&mut log, talking(), None);
    let stepped = task(&mut log, None, None);
    step(&mut log, talking(), stepped, "theirs");
    let clean = task(&mut log, None, None);
    step(&mut log, None, clean, "mine");
    let state = log.state();

    for (of, told) in [(worded, true), (stepped, true), (clean, false)] {
        let (id, op) = page(Some(of), None);
        let expected = if told { these(id) } else { Telling::None };
        assert_eq!(state.telling(&[op]), expected);
    }
}

#[test]
fn the_page_of_a_routine_is_told_when_only_a_later_turn_of_it_is() {
    let mut log = Log::new();
    let first = task(&mut log, None, None);
    let next = task(&mut log, None, Some(first));
    let (id, op) = page(Some(first), None);
    let ops = std::slice::from_ref(&op);
    assert_eq!(log.state().telling(ops), Telling::None);

    step(&mut log, talking(), next, "theirs");

    let state = log.state();
    assert!(state.tasks[&first].talked.is_empty());
    assert_eq!(state.telling(ops), these(id));
}

#[test]
fn the_page_of_a_step_is_told_only_when_that_very_step_is() {
    let mut log = Log::new();
    let id = task(&mut log, talking(), None);
    let theirs = step(&mut log, talking(), id, "theirs");
    let mine = step(&mut log, None, id, "mine");
    let state = log.state();

    let (told, of_theirs) = page(None, Some(theirs));
    let (_, of_mine) = page(None, Some(mine));
    assert_eq!(state.telling(std::slice::from_ref(&of_theirs)), these(told));
    assert_eq!(state.telling(std::slice::from_ref(&of_mine)), Telling::None);
    assert_eq!(state.telling(&[of_mine, of_theirs]), these(told));
}

#[test]
fn what_is_told_adds_up_and_never_shrinks() {
    let (one, other) = (Ulid::generate(), Ulid::generate());

    assert_eq!(Telling::None.and(Telling::None), Telling::None);
    assert_eq!(Telling::None.and(these(one)), these(one));
    assert_eq!(these(one).and(Telling::None), these(one));
    assert_eq!(
        these(one).and(these(other)),
        Telling::These([one, other].into())
    );
    assert_eq!(these(one).and(Telling::All), Telling::All);
    assert_eq!(Telling::All.and(Telling::None), Telling::All);
}

#[test]
fn a_tick_or_a_move_writes_no_words_and_a_step_added_does() {
    let (id, step) = (Ulid::generate(), Ulid::generate());
    let ticked = Op::StepDone {
        id,
        d: StepRef { step },
    };
    let moved = Op::TaskMove {
        id,
        d: TaskMove::default(),
    };
    let added = Op::StepAdd {
        id,
        d: StepAdd {
            step,
            text: "water them".into(),
            order: "a0".into(),
        },
    };

    assert_eq!(ticked.words(), None);
    assert_eq!(moved.words(), None);
    assert_eq!(added.words(), Some(step));
}

#[test]
fn a_store_told_whose_words_it_writes_marks_the_words_and_nothing_else() {
    use crate::Pen;
    let room = tempfile::tempdir().unwrap();
    let mut store = crate::Store::open(room.path().join("store"), DeviceId(ME.into())).unwrap();
    let (id, step) = (Ulid::generate(), Ulid::generate());
    let ticked = Op::StepDone {
        id,
        d: StepRef { step },
    };
    let moved = Op::TaskMove {
        id,
        d: TaskMove::default(),
    };
    let added = Op::StepAdd {
        id,
        d: StepAdd {
            step,
            text: "water them".into(),
            order: "a0".into(),
        },
    };
    let talks = |event: Event| event.whence.is_some_and(|said| said.talks);

    assert!(!talks(store.write_one(added.clone()).unwrap()));
    assert_eq!(store.telling(Telling::All), Telling::None);
    assert!(!talks(store.write_one(ticked).unwrap()));
    assert!(!talks(store.write_one(moved).unwrap()));
    assert!(talks(store.write_one(added.clone()).unwrap()));

    store.words_from(typed());
    let written = store.write_one(added).unwrap();
    assert_eq!(written.whence, Some(Whence::by(Way::Typed).talking(true)));
}

#[test]
fn what_is_told_while_writing_is_gone_once_it_is_written() {
    let room = tempfile::tempdir().unwrap();
    let mut store = crate::Store::open(room.path().join("store"), DeviceId(ME.into())).unwrap();
    let (one, other) = (Ulid::generate(), Ulid::generate());
    store.telling(these(one));

    let inside = store.telling_while(these(other), |store| {
        let inside = store.telling(Telling::None);
        store.telling(inside.clone());
        inside
    });

    assert_eq!(inside, Telling::These([one, other].into()));
    assert_eq!(store.telling(Telling::None), these(one));
}

#[test]
fn a_write_that_breaks_off_leaves_nothing_told_for_the_next_one() {
    let tmp = tempfile::tempdir().unwrap();
    let mut store = crate::Store::open(tmp.path(), DeviceId("dev_a".into())).unwrap();

    let broke = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        store.telling_while(Telling::All, |_| panic!("half way"))
    }));

    assert!(broke.is_err());
    assert_eq!(store.telling(Telling::None), Telling::None);
}
