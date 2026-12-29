use super::*;
use crate::agent::through_plugin;
use crate::event::{
    Body, DeviceId, DeviceKind, DocAdd, LogAdd, LogEdit, Provenance, Said, StepAdd, StepRef,
    StepText, TaskAdd,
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

    fn by(&mut self, device: &str, from: Option<Provenance>, op: Op) -> &mut Event {
        let at = jiff::Timestamp::from_millisecond(self.0.len() as i64 + 1).unwrap();
        let mut event = Event::new(DeviceId(device.into()), at, op);
        event.provenance = from;
        self.0.push(event);
        self.0.last_mut().unwrap()
    }

    fn doc(&mut self, from: Option<Provenance>, body: &str) -> Ulid {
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

    fn says(&mut self, device: &str, from: Option<Provenance>, id: Ulid, d: Said) -> &mut Event {
        self.by(device, from, Op::DocSaid { id, d })
    }

    fn state(&self) -> State {
        State::replay(&self.0)
    }

    fn hands(&self, id: Ulid) -> Vec<Hand> {
        self.state().docs[&id].hands.iter().cloned().collect()
    }
}

fn typed() -> Option<Provenance> {
    Some(Provenance::by(Way::Typed))
}

fn approved() -> Option<Provenance> {
    Some(Provenance::by(Way::Approved))
}

fn sheet(plugin: &str) -> Option<Provenance> {
    Some(Provenance::by(Way::Sheet(plugin.into())))
}

fn talking() -> Option<Provenance> {
    Some(Provenance::default().talking(true))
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
    let mirror = Some(Provenance::by(Way::Mirror("m1".into())));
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

fn step(log: &mut Log, from: Option<Provenance>, id: Ulid, text: &str) -> Ulid {
    let step = Ulid::generate();
    let d = StepAdd {
        step,
        text: text.into(),
        order: "a0".into(),
    };
    log.by(ME, from, Op::StepAdd { id, d });
    step
}

fn task(log: &mut Log, from: Option<Provenance>, after: Option<Ulid>) -> Ulid {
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
    assert_eq!(added.provenance, approved(), "the person made it here");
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
