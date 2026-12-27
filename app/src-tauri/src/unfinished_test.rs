use std::sync::mpsc::channel;

use super::*;

const A_MOMENT: Duration = Duration::from_millis(60);

fn taken<'a>(all: &Unfinished, session: &'a Mutex<u8>) -> MutexGuard<'a, u8> {
    let _asked = all.after();
    let now = session.lock().unwrap();
    all.taken();
    now
}

#[test]
fn nobody_waits_for_a_session_that_is_only_read() {
    let (all, session) = (Unfinished::default(), Mutex::new(0));
    let _read = only_reads(|| taken(&all, &session));
    assert!(all.over(&session));
}

#[test]
fn whoever_may_write_is_waited_for_while_it_has_the_session() {
    let (all, session) = (Unfinished::default(), Mutex::new(0));
    let writes = taken(&all, &session);
    assert!(!all.over(&session));
    drop(writes);
    assert!(all.over(&session));
}

#[test]
fn a_write_behind_a_long_reading_lands_before_anyone_leaves() {
    let (all, session) = (Unfinished::default(), Mutex::new(0));
    let (ready, read) = channel();
    let (asks, asked) = channel();
    std::thread::scope(|threads| {
        let (all, session) = (&all, &session);
        threads.spawn(move || {
            let _read = only_reads(|| taken(all, session));
            ready.send(()).unwrap();
            asked.recv().unwrap();
            std::thread::sleep(A_MOMENT);
        });
        read.recv().unwrap();
        let waits = all.asked();
        asks.send(()).unwrap();
        threads.spawn(move || {
            let _waits = waits;
            *taken(all, session) = 7;
        });
        all.ended(session);
        assert_eq!(*session.lock().unwrap(), 7);
    });
}

#[test]
fn what_a_window_was_to_write_is_not_waited_for_once_the_person_leaves_it() {
    let (all, session) = (Unfinished::default(), Mutex::new(0));
    let _read = only_reads(|| taken(&all, &session));
    all.of_window("block-1", || {
        let _waits = all.after();
        all.let_go("block-2");
        assert!(!left());
        assert!(!all.over(&session));
        all.let_go("block-1");
        assert!(left());
        assert!(all.over(&session));
        let _waits_again = all.after();
        assert!(all.over(&session));
    });
    all.of_window("block-1", || {
        let _waits = all.after();
        assert!(!all.over(&session), "opened again, its words are new");
    });
}

#[test]
fn what_already_reached_the_disk_is_waited_for_though_its_window_was_left() {
    let (all, session) = (Unfinished::default(), Mutex::new(0));
    all.of_window("main", || {
        let begun = all.asked();
        all.let_go("main");
        assert!(!all.over(&session));
        drop(begun);
        assert!(all.over(&session));
    });
}

#[test]
fn what_a_hand_says_ends_with_its_work() {
    let all = Unfinished::default();
    only_reads(|| {
        assert!(all.after().is_none());
        all.of_window("block-1", || assert!(all.after().is_some()));
        assert!(all.after().is_none());
    });
    assert!(all.after().is_some());
}

#[test]
fn a_session_held_for_long_is_given_up_on_in_time() {
    let session = Mutex::new(0);
    assert!(soon(&session, Duration::ZERO).is_some());
    let _held = session.lock().unwrap();
    let began = Instant::now();
    std::thread::scope(|threads| {
        assert!(
            threads
                .spawn(|| soon(&session, A_MOMENT).is_none())
                .join()
                .unwrap()
        );
    });
    assert!(began.elapsed() >= A_MOMENT);
}
