use super::*;

fn long() -> Kind {
    Kind::Said("a".repeat(TEXT_AT_MOST))
}

fn told_gone(log: &Log) -> usize {
    log.pieces()
        .filter(|one| one.kind == Kind::Notice(Notice::OldestGone))
        .count()
}

fn texts(log: &Log) -> Vec<&str> {
    log.pieces()
        .filter_map(|one| match &one.kind {
            Kind::Said(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_oldest_go_past_what_is_held_and_it_is_told_once() {
    let mut log = Log::default();
    let fits = HELD_AT_MOST / TEXT_AT_MOST - 1;
    for _ in 0..fits {
        log.add(long());
    }
    assert_eq!(told_gone(&log), 0);
    log.add(long());
    assert_eq!(told_gone(&log), 1);
    assert!(log.pieces().all(|one| one.id != 1));
    for _ in 0..fits / 2 {
        log.add(long());
    }
    assert_eq!(told_gone(&log), 1);
    let held: usize = log.pieces().map(|one| one.kind.weight()).sum();
    assert!(held <= HELD_AT_MOST);
}

#[test]
fn that_the_oldest_are_gone_is_told_again_once_nobody_can_read_it() {
    let mut log = Log::default();
    for _ in 0..3 * HELD_AT_MOST / TEXT_AT_MOST {
        log.add(long());
        assert!(log.pieces().next().unwrap().id == 1 || told_gone(&log) == 1);
    }
}

#[test]
fn since_gives_only_what_is_new_or_changed() {
    let mut log = Log::default();
    let first = log.add(Kind::Said("one".into()));
    let second = log.add(Kind::Said("two".into()));
    let then = log.clock();
    assert_eq!(log.since(then).count(), 0);
    log.change(first, |kind| *kind = Kind::Said("changed".into()));
    let third = log.add(Kind::Unknown);
    let since: Vec<u64> = log.since(then).map(|one| one.id).collect();
    assert_eq!(since, [first, third]);
    assert!(!since.contains(&second));
}

#[test]
fn an_id_stays_with_its_piece_and_is_never_given_again() {
    let mut log = Log::default();
    let named = log.named("tool", long);
    let kept = log.add(Kind::Said("kept".into()));
    log.change(kept, |kind| *kind = Kind::Said("changed".into()));
    assert_eq!(log.pieces().last().unwrap().id, kept);
    for _ in 0..HELD_AT_MOST / TEXT_AT_MOST {
        log.add(long());
    }
    assert!(log.called("tool").is_none());
    let again = log.named("tool", || Kind::Unknown);
    assert!(again > named);
    let ids: Vec<u64> = log.pieces().map(|one| one.id).collect();
    assert!(ids.windows(2).all(|two| two[0] < two[1]));
}

#[test]
fn a_long_text_goes_on_in_another_piece_and_loses_nothing() {
    let mut log = Log::default();
    let chunk = "€".repeat(TEXT_AT_MOST / 8);
    for _ in 0..5 {
        log.go_on(&chunk, false, Kind::Said);
    }
    let held = texts(&log);
    assert!(held.len() > 1);
    assert!(held.iter().all(|one| one.len() <= TEXT_AT_MOST));
    assert_eq!(held.concat(), chunk.repeat(5));

    let mut at_once = Log::default();
    at_once.go_on(&chunk.repeat(5), false, Kind::Said);
    assert_eq!(texts(&at_once).concat(), chunk.repeat(5));
    assert!(texts(&at_once).iter().all(|one| one.len() <= TEXT_AT_MOST));
}

#[test]
fn another_voice_or_a_new_message_starts_another_piece() {
    let mut log = Log::default();
    log.go_on("a", false, Kind::Said);
    log.go_on("b", false, Kind::Said);
    log.go_on("c", true, Kind::Said);
    log.go_on("d", false, Kind::Thought);
    log.go_on("e", false, Kind::Said);
    assert_eq!(texts(&log), ["ab", "c", "e"]);
}

#[test]
fn the_piece_that_makes_the_oldest_go_is_still_the_one_handed_back() {
    let mut log = Log::default();
    for _ in 0..HELD_AT_MOST / TEXT_AT_MOST - 1 {
        log.add(long());
    }
    let id = log.named("plan", long);
    assert_eq!(told_gone(&log), 1);
    assert_eq!(log.called("plan").map(|one| &one.kind), Some(&long()));
    assert_eq!(log.pieces().find(|one| one.id == id).unwrap().kind, long());
}
