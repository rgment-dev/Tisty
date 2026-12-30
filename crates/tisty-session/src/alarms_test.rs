use super::*;

fn zone(name: &str) -> TimeZone {
    TimeZone::get(name).unwrap()
}

fn santiago() -> TimeZone {
    zone("America/Santiago")
}

fn at(said: &str) -> DateTime {
    said.parse().unwrap()
}

fn when(said: &str, here: &TimeZone) -> Timestamp {
    here.to_timestamp(at(said)).unwrap()
}

fn every(count: u16, unit: Unit) -> Option<Every> {
    Some(Every { count, unit })
}

struct Room {
    kept: tempfile::TempDir,
    book: Book,
    here: TimeZone,
}

impl Room {
    fn new() -> Self {
        let kept = tempfile::tempdir().unwrap();
        let book = Book::open(kept.path().join("alarms"));
        let here = santiago();
        Self { kept, book, here }
    }

    fn set(&mut self, now: &str, name: &str, first: &str, every: Option<Every>) -> Set {
        self.asks(now, name, first, every).unwrap()
    }

    fn asks(
        &mut self,
        now: &str,
        name: &str,
        first: &str,
        every: Option<Every>,
    ) -> Result<Set, Refused> {
        let now = when(now, &self.here);
        self.book
            .set("one", name, (at(first), every), now, &self.here)
    }

    fn wakes(&mut self, now: &str) -> Vec<Wake> {
        let now = when(now, &self.here);
        self.book.wakes(now, &self.here, |_| true)
    }

    /// What rings, answered at once.
    fn rings(&mut self, now: &str) -> Vec<(String, bool)> {
        let wakes = self.wakes(now);
        for wake in &wakes {
            self.book.answered(wake).unwrap();
        }
        wakes
            .into_iter()
            .map(|wake| (wake.ring.at.to_string(), wake.ring.late))
            .collect()
    }

    fn restarts(&mut self) {
        self.book = Book::open(self.kept.path().join("alarms"));
    }

    fn next(&self, now: &str) -> Vec<Option<String>> {
        let now = when(now, &self.here);
        self.book
            .standing("one", now, &self.here)
            .into_iter()
            .map(|one| one.next.map(|at| at.to_string()))
            .collect()
    }
}

fn rung(said: &str, late: bool) -> Vec<(String, bool)> {
    vec![(said.to_owned(), late)]
}

#[test]
fn one_alarm_rings_at_its_time_and_once() {
    let mut room = Room::new();
    room.set("2026-12-29T10:00", "tea", "2026-12-29T10:25", None);
    assert!(room.rings("2026-12-29T10:24:59").is_empty());
    assert_eq!(
        room.rings("2026-12-29T10:25:01"),
        rung("2026-12-29T10:25:00", false)
    );
    assert!(room.rings("2026-12-29T10:26").is_empty());
    room.restarts();
    assert!(room.rings("2026-12-30T10:26").is_empty());
    assert!(room.next("2026-12-30T10:26").is_empty());
}

#[test]
fn what_passed_while_closed_comes_once_when_it_opens() {
    let mut room = Room::new();
    room.set(
        "2026-12-01T10:00",
        "daily",
        "2026-12-01T21:00",
        every(1, Unit::Day),
    );
    room.restarts();
    assert_eq!(
        room.rings("2026-12-29T10:00"),
        rung("2026-12-28T21:00:00", true)
    );
    assert!(room.rings("2026-12-29T10:01").is_empty());
    assert_eq!(
        room.rings("2026-12-29T21:00"),
        rung("2026-12-29T21:00:00", false)
    );
}

#[test]
fn a_clock_put_back_or_forward_rings_no_turn_twice() {
    let mut room = Room::new();
    room.set(
        "2026-12-29T08:00",
        "daily",
        "2026-12-29T09:00",
        every(1, Unit::Day),
    );
    assert_eq!(room.rings("2026-12-29T09:00").len(), 1);
    assert!(room.rings("2026-12-29T08:30").is_empty());
    assert!(room.rings("2026-12-29T09:00").is_empty());
    assert_eq!(room.rings("2026-12-30T09:00").len(), 1);
}

#[test]
fn a_clock_a_year_ahead_by_mistake_leaves_no_alarm_silent_once_put_right() {
    let mut room = Room::new();
    let daily = every(1, Unit::Day);
    room.set("2026-12-29T08:00", "daily", "2026-12-29T09:00", daily);
    assert_eq!(room.rings("2027-12-29T10:00").len(), 1);
    assert!(room.rings("2026-12-29T10:00").is_empty());
    assert_eq!(
        room.rings("2026-12-30T09:00"),
        rung("2026-12-30T09:00:00", false)
    );
}

#[test]
fn another_time_zone_rings_no_day_twice_and_moves_no_interval() {
    let mut room = Room::new();
    room.set(
        "2026-12-29T08:00",
        "daily",
        "2026-12-29T09:00",
        every(1, Unit::Day),
    );
    room.set(
        "2026-12-29T08:00",
        "often",
        "2026-12-29T08:30",
        every(90, Unit::Minute),
    );
    assert_eq!(room.rings("2026-12-29T09:00").len(), 2);
    let landed = when("2026-12-29T09:10", &room.here);
    for west in ["America/Los_Angeles", "Asia/Tokyo"] {
        let here = zone(west);
        assert!(room.book.wakes(landed, &here, |_| true).is_empty());
    }
    let here = zone("America/Los_Angeles");
    let turn = when("2026-12-29T10:00", &room.here);
    let wakes = room.book.wakes(turn, &here, |_| true);
    assert_eq!(wakes.len(), 1);
    assert_eq!(wakes[0].ring.alarm, "often");
    assert_eq!(wakes[0].ring.at, at("2026-12-29T05:00"));
}

#[test]
fn a_day_is_a_day_whatever_the_clocks_do_that_night() {
    let mut room = Room::new();
    // Chile puts its clocks forward on the first Sunday of September, and that midnight does not exist.
    room.set(
        "2026-09-04T12:00",
        "nine",
        "2026-09-04T21:00",
        every(1, Unit::Day),
    );
    room.set(
        "2026-09-04T12:00",
        "midnight",
        "2026-09-05T00:00",
        every(1, Unit::Day),
    );
    assert_eq!(room.rings("2026-09-05T21:00").len(), 2);
    assert_eq!(
        room.rings("2026-09-06T01:00"),
        rung("2026-09-06T01:00:00", false)
    );
    assert_eq!(
        room.rings("2026-09-06T21:00"),
        rung("2026-09-06T21:00:00", false)
    );
}

#[test]
fn asked_for_within_the_hour_that_comes_twice_it_rings_ahead() {
    let mut room = Room::new();
    let here = room.here.clone();
    let twice = here.to_ambiguous_timestamp(at("2026-04-04T23:30"));
    assert!(twice.is_ambiguous());
    let second = twice.later().unwrap();
    let now = second - SignedDuration::from_mins(25);
    let asked = (at("2026-04-04T23:30"), None);
    room.book.set("one", "tea", asked, now, &here).unwrap();
    assert!(room.book.wakes(now, &here, |_| true).is_empty());
    assert_eq!(room.book.wakes(second, &here, |_| true).len(), 1);
}

#[test]
fn a_month_with_no_such_day_takes_its_last_and_the_next_has_it_again() {
    let mut room = Room::new();
    room.set(
        "2026-12-31T08:00",
        "rent",
        "2026-12-31T09:00",
        every(1, Unit::Month),
    );
    assert_eq!(room.rings("2026-12-31T09:00").len(), 1);
    for turn in ["2027-01-31T09:00", "2027-02-28T09:00", "2027-03-31T09:00"] {
        assert_eq!(room.rings(turn), rung(&format!("{turn}:00"), false));
    }
    assert_eq!(
        room.next("2027-04-01T00:00"),
        [Some("2027-04-30T09:00:00".into())]
    );
}

#[test]
fn every_two_weeks_keeps_its_day() {
    let mut room = Room::new();
    let two = every(2, Unit::Week);
    room.set("2026-12-29T08:00", "bins", "2026-12-21T07:00", two);
    assert_eq!(
        room.next("2026-12-29T08:00"),
        [Some("2027-01-04T07:00:00".into())]
    );
    assert!(room.rings("2027-01-03T23:00").is_empty());
    assert_eq!(room.rings("2027-01-04T07:00").len(), 1);
}

#[test]
fn asked_for_again_the_same_it_goes_on_as_it_was() {
    let mut room = Room::new();
    let daily = every(1, Unit::Day);
    room.set("2026-12-28T08:00", "daily", "2026-12-28T09:00", daily);
    room.restarts();
    room.set("2026-12-29T10:00", "daily", "2026-12-28T09:00", daily);
    assert_eq!(
        room.rings("2026-12-29T10:00"),
        rung("2026-12-29T09:00:00", true)
    );
    room.set("2026-12-29T10:00", "daily", "2026-12-28T11:00", daily);
    assert_eq!(
        room.next("2026-12-29T10:00"),
        [Some("2026-12-29T11:00:00".into())]
    );
}

#[test]
fn one_that_starts_in_the_past_waits_for_its_next_turn_and_one_that_passed_is_refused() {
    let mut room = Room::new();
    room.set(
        "2026-12-29T10:00",
        "daily",
        "2026-01-01T09:00",
        every(1, Unit::Day),
    );
    assert!(room.rings("2026-12-29T10:00").is_empty());
    assert_eq!(room.rings("2026-12-30T09:00").len(), 1);
    assert_eq!(
        room.asks("2026-12-29T10:00", "gone", "2026-12-29T09:59", None),
        Err(Refused::Past)
    );
}

#[test]
fn what_the_person_turned_off_only_they_bring_back() {
    let mut room = Room::new();
    let daily = every(1, Unit::Day);
    room.set("2026-12-29T08:00", "daily", "2026-12-29T09:00", daily);
    let here = room.here.clone();
    let turn = |room: &mut Room, off, now| {
        let now = when(now, &here);
        room.book.turn("one", "daily", off, now, &here).unwrap();
    };
    turn(&mut room, true, "2026-12-29T08:30");
    room.book.stop("one", "daily").unwrap();
    room.restarts();
    assert_eq!(
        room.set("2026-12-29T08:31", "daily", "2026-12-29T10:00", daily),
        Set::Declined
    );
    assert!(room.rings("2026-12-29T12:00").is_empty());
    turn(&mut room, false, "2026-12-29T12:00");
    assert!(room.rings("2026-12-29T12:01").is_empty());
    assert_eq!(room.rings("2026-12-30T09:00").len(), 1);
    room.book.stop("one", "daily").unwrap();
    assert!(room.next("2026-12-30T09:00").is_empty());
}

#[test]
fn so_many_alarms_and_no_more() {
    let mut room = Room::new();
    for one in 0..MOST {
        room.set(
            "2026-12-29T08:00",
            &one.to_string(),
            "2026-12-30T09:00",
            None,
        );
    }
    let one_more = room.asks("2026-12-29T08:00", "more", "2026-12-30T09:00", None);
    assert_eq!(one_more, Err(Refused::Full));
    room.set("2026-12-29T08:00", "0", "2026-12-30T10:00", None);
}

#[test]
fn one_that_repeats_too_often_is_refused() {
    let mut room = Room::new();
    let first = "2026-12-29T10:30";
    let too_often = room.asks("2026-12-29T10:00", "often", first, every(14, Unit::Minute));
    assert_eq!(too_often, Err(Refused::TooOften));
    room.set("2026-12-29T10:00", "often", first, every(15, Unit::Minute));
}

#[test]
fn past_the_most_of_a_day_it_waits_for_the_next_and_comes_once() {
    let mut room = Room::new();
    let often = every(15, Unit::Minute);
    for (name, first) in [("a", "2026-12-29T00:01"), ("b", "2026-12-29T00:02")] {
        room.set("2026-12-29T00:00", name, first, often);
    }
    let mut rings = 0;
    for minute in 1..24 * 60 {
        let now = format!("2026-12-29T{:02}:{:02}", minute / 60, minute % 60);
        rings += room.rings(&now).len();
        if minute == 500 {
            room.restarts();
        }
    }
    assert_eq!(rings, usize::from(MOST_A_DAY));
    assert_eq!(room.rings("2026-12-30T00:00").len(), 2);
    assert!(room.rings("2026-12-29T23:59").is_empty());
    assert!(room.rings("2026-12-30T00:00").is_empty());
}

#[test]
fn a_clock_put_back_an_hour_repeats_no_short_one() {
    let mut room = Room::new();
    let often = every(15, Unit::Minute);
    room.set("2026-12-29T08:00", "often", "2026-12-29T08:15", often);
    assert_eq!(room.rings("2026-12-29T10:00").len(), 1);
    for now in ["2026-12-29T09:00", "2026-12-29T09:30", "2026-12-29T10:00"] {
        assert!(room.rings(now).is_empty(), "{now}");
    }
    assert_eq!(room.rings("2026-12-29T10:15").len(), 1);
}

#[test]
fn it_is_handed_over_once_however_long_the_answer_takes() {
    let mut room = Room::new();
    room.set("2026-12-29T10:00", "tea", "2026-12-29T10:25", None);
    let wake = room.wakes("2026-12-29T10:25").remove(0);
    assert!(room.wakes("2026-12-30T08:00").is_empty());
    room.book.answered(&wake).unwrap();
    room.restarts();
    assert!(room.wakes("2026-12-30T08:01").is_empty());
}

#[test]
fn one_nobody_heard_is_handed_over_again_in_a_while() {
    let mut room = Room::new();
    room.set("2026-12-29T10:00", "tea", "2026-12-29T10:25", None);
    let wake = room.wakes("2026-12-29T10:25").remove(0);
    let now = when("2026-12-29T10:25", &room.here);
    room.book.unheard(&wake, now);
    assert!(room.wakes("2026-12-29T10:25:30").is_empty());
    assert_eq!(room.wakes("2026-12-29T10:26").len(), 1);
    room.restarts();
    assert_eq!(
        room.rings("2026-12-29T10:30"),
        rung("2026-12-29T10:25:00", true)
    );
}

#[test]
fn an_answer_that_cannot_be_written_is_taken_all_the_same() {
    let mut room = Room::new();
    room.set("2026-12-29T10:00", "tea", "2026-12-29T10:25", None);
    let wake = room.wakes("2026-12-29T10:25").remove(0);
    let folder = room.kept.path().join("alarms");
    std::fs::remove_dir_all(&folder).unwrap();
    std::fs::write(&folder, "a file where the folder goes").unwrap();
    assert_eq!(room.book.answered(&wake), Err(Refused::Failed));
    assert!(room.wakes("2026-12-29T10:26").is_empty());
}

#[test]
fn an_answer_to_one_turn_does_not_take_the_next() {
    let mut room = Room::new();
    let often = every(15, Unit::Minute);
    room.set("2026-12-29T10:00", "often", "2026-12-29T10:15", often);
    let first = room.wakes("2026-12-29T10:15").remove(0);
    assert!(room.wakes("2026-12-29T10:30").is_empty());
    room.book.answered(&first).unwrap();
    assert_eq!(
        room.rings("2026-12-29T10:31"),
        rung("2026-12-29T10:30:00", false)
    );
}

#[test]
fn one_that_may_not_be_woken_hears_once_when_it_may() {
    let mut room = Room::new();
    let daily = every(1, Unit::Day);
    room.set("2026-12-20T08:00", "daily", "2026-12-20T09:00", daily);
    let here = room.here.clone();
    for day in 20..29 {
        let now = when(&format!("2026-12-{day}T09:00"), &here);
        assert!(room.book.wakes(now, &here, |_| false).is_empty());
    }
    assert_eq!(room.rings("2026-12-29T08:00").len(), 1);
}

#[test]
fn an_owner_forgotten_leaves_nothing_behind() {
    let mut room = Room::new();
    let daily = every(1, Unit::Day);
    room.set("2026-12-29T08:00", "daily", "2026-12-29T09:00", daily);
    room.book.forget("one").unwrap();
    room.book.forget("one").unwrap();
    assert!(room.rings("2026-12-30T10:00").is_empty());
    room.restarts();
    assert!(room.rings("2026-12-30T10:00").is_empty());
}

#[test]
fn what_cannot_be_kept_is_not_said_to_be_set_nor_rung() {
    let kept = tempfile::tempdir().unwrap();
    let blocked = kept.path().join("alarms");
    std::fs::write(&blocked, "a file where the folder goes").unwrap();
    let here = santiago();
    let mut book = Book::open(blocked);
    let now = when("2026-12-29T08:00", &here);
    let asked = (at("2026-12-29T09:00"), None);
    assert_eq!(
        book.set("one", "tea", asked, now, &here),
        Err(Refused::Failed)
    );
    assert!(book.standing("one", now, &here).is_empty());
}

#[test]
fn every_unit_finds_the_turn_whose_time_is_here() {
    let here = santiago();
    let start = "2024-01-31T00:30";
    for unit in [Unit::Minute, Unit::Hour, Unit::Day, Unit::Week, Unit::Month] {
        for count in [1, 2, 3, 7, 31] {
            let asked = (at(start), every(count, unit));
            let alarm = Alarm::asked(asked, when("2024-01-01T00:00", &here), &here).unwrap();
            let mut now = when(start, &here);
            for _ in 0..400 {
                let turn = alarm.latest(now, &here).unwrap();
                assert!(alarm.turn(turn, &here).unwrap() <= now, "{unit:?} {count}");
                assert!(
                    alarm.turn(turn + 1, &here).unwrap() > now,
                    "{unit:?} {count}"
                );
                now += SignedDuration::from_mins(3 * 24 * 60 + 47);
            }
        }
    }
}

#[test]
fn what_cannot_be_read_is_put_apart_whole_and_the_rest_goes_on() {
    let mut room = Room::new();
    let now = when("2026-12-29T08:01", &room.here);
    let here = room.here.clone();
    let daily = every(1, Unit::Day);
    room.set("2026-12-29T08:00", "tea", "2026-12-29T09:00", daily);
    room.set("2026-12-29T08:00", "bath", "2026-12-29T09:30", daily);
    room.book.turn("one", "bath", true, now, &here).unwrap();
    let weekly = every(1, Unit::Week);
    room.set("2026-12-29T08:00", "rent", "2026-12-29T09:45", weekly);
    let file = room.kept.path().join("alarms/one.json");
    let aside = file.with_extension("kept-unread");
    let later = std::fs::read_to_string(&file)
        .unwrap()
        .replace("\"week\"", "\"year\"");
    std::fs::write(&file, &later).unwrap();
    room.restarts();
    assert!(room.book.lost("one"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), later);

    let bath = room.set("2026-12-29T08:02", "bath", "2026-12-29T09:10", None);
    assert_eq!(bath, Set::Declined);
    assert_eq!(room.rings("2026-12-29T10:00").len(), 1);
    assert_eq!(std::fs::read_to_string(&aside).unwrap(), later);
    room.restarts();
    assert!(room.book.lost("one"));
    assert_eq!(room.next("2026-12-29T10:01").len(), 2);

    room.book.forget("one").unwrap();
    assert!(!room.book.lost("one") && !aside.exists());
}

#[test]
fn a_broken_file_is_put_apart_and_the_owner_may_ask_again() {
    let mut room = Room::new();
    let file = room.kept.path().join("alarms/one.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "\"all\":").unwrap();
    room.restarts();
    assert!(room.book.lost("one"));
    let set = room.set("2026-12-29T08:00", "tea", "2026-12-29T09:00", None);
    assert_eq!(set, Set::Done);
    let aside = file.with_extension("kept-unread");
    assert_eq!(std::fs::read_to_string(aside).unwrap(), "\"all\":");
    assert_eq!(room.rings("2026-12-29T09:00").len(), 1);
}

#[test]
fn a_clock_hours_behind_and_put_right_does_not_tell_again_what_it_told() {
    let mut room = Room::new();
    let often = every(15, Unit::Minute);
    room.set("2026-12-29T08:00", "often", "2026-12-29T08:15", often);
    assert_eq!(room.rings("2026-12-29T12:00").len(), 1);
    assert!(room.rings("2026-12-29T09:00").is_empty());
    room.restarts();
    assert!(room.rings("2026-12-29T12:05").is_empty());
    assert_eq!(room.rings("2026-12-29T12:15").len(), 1);
}

#[test]
fn a_late_answer_to_one_set_anew_since_does_not_end_the_new_one() {
    let mut room = Room::new();
    room.set("2026-12-29T10:00", "tea", "2026-12-29T10:25", None);
    let old = room.wakes("2026-12-29T10:25").remove(0);
    room.set("2026-12-29T10:25:01", "tea", "2026-12-29T10:25:05", None);
    let new = room.wakes("2026-12-29T10:25:05").remove(0);
    room.book.answered(&old).unwrap();
    assert!(room.wakes("2026-12-29T10:25:06").is_empty());
    let now = when("2026-12-29T10:25:07", &room.here);
    room.book.unheard(&new, now);
    assert_eq!(room.rings("2026-12-29T10:26:30").len(), 1);
    assert!(room.rings("2026-12-29T10:30").is_empty());
}

#[test]
fn a_turn_answered_once_the_clock_went_back_does_not_ring_when_it_is_put_right() {
    let mut room = Room::new();
    let often = every(15, Unit::Minute);
    room.set("2026-12-29T08:00", "often", "2026-12-29T08:15", often);
    let noon = room.wakes("2026-12-29T12:00").remove(0);
    assert!(room.wakes("2026-12-29T09:00").is_empty());
    room.book.answered(&noon).unwrap();
    assert!(room.rings("2026-12-29T12:05").is_empty());
    assert_eq!(room.rings("2026-12-29T12:15").len(), 1);
}

#[test]
fn a_file_it_cannot_put_apart_stays_whole_where_it_was() {
    let mut room = Room::new();
    let file = room.kept.path().join("alarms/one.json");
    // A folder in the way of each copy: nothing may be written after it.
    for one in apart(&file) {
        std::fs::create_dir_all(one).unwrap();
    }
    std::fs::write(&file, "{").unwrap();
    room.restarts();
    let set = room.asks("2026-12-29T08:00", "tea", "2026-12-29T09:00", None);
    assert_eq!(set, Err(Refused::Failed));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{");
    assert!(room.book.lost("one"));
}

#[test]
fn a_file_put_apart_is_never_written_over_while_there_is_room() {
    let mut room = Room::new();
    let file = room.kept.path().join("alarms/one.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mut spoils = |said: &str| {
        std::fs::write(&file, said).unwrap();
        room.restarts();
        room.set("2026-12-29T08:00", "tea", "2026-12-29T09:00", None);
        assert!(room.book.lost("one"));
    };
    let aside = || -> Vec<String> {
        let there = apart(&file).filter_map(|one| std::fs::read_to_string(one).ok());
        there.collect()
    };
    spoils("{ first");
    spoils("{ second");
    spoils("{ first");
    assert_eq!(aside(), ["{ first", "{ second"]);
    for one in ["{ 3", "{ 4", "{ 5", "{ 6"] {
        spoils(one);
    }
    assert_eq!(aside(), ["{ first", "{ second", "{ 3", "{ 4", "{ 6"]);

    room.book.forget("one").unwrap();
    assert!(aside().is_empty() && !file.exists());
}

// A file as this Tisty writes it, with one alarm of an every it does not know, and that one as the person left it.
fn with_one_unknown(room: &mut Room, off: bool) -> Vec<u8> {
    let daily = every(1, Unit::Day);
    room.set("2026-12-29T08:00", "daily", "2026-12-29T09:00", daily);
    room.set("2026-12-29T08:00", "yearly", "2026-12-29T09:30", daily);
    let at = room.kept.path().join("alarms/one.json");
    let mut said: serde_json::Value = serde_json::from_slice(&std::fs::read(&at).unwrap()).unwrap();
    said["all"]["yearly"]["every"]["unit"] = "year".into();
    said["all"]["yearly"]["off"] = off.into();
    let bytes = serde_json::to_vec(&said).unwrap();
    std::fs::write(&at, &bytes).unwrap();
    bytes
}

#[test]
fn a_cut_between_the_copy_and_the_write_loses_nothing() {
    for long in [usize::MAX, 10, 0] {
        let mut room = Room::new();
        let bytes = with_one_unknown(&mut room, false);
        let folder = room.kept.path().join("alarms");
        std::fs::write(
            folder.join("one.kept-unread"),
            &bytes[..long.min(bytes.len())],
        )
        .unwrap();
        room.restarts();
        assert!(room.book.lost("one"));
        assert_eq!(room.rings("2026-12-29T09:00").len(), 1);
        let kept = std::fs::read_dir(&folder).unwrap().flatten();
        let whole = kept.filter(|one| std::fs::read(one.path()).unwrap() == bytes);
        assert_eq!(whole.count(), 1, "{long}");
    }
}

#[test]
fn one_turned_off_that_cannot_be_read_is_not_brought_back_by_its_plugin() {
    let mut room = Room::new();
    with_one_unknown(&mut room, true);
    room.restarts();
    let daily = every(1, Unit::Day);
    let set = room.set("2026-12-29T08:30", "yearly", "2026-12-29T09:30", daily);
    assert_eq!(set, Set::Declined);

    room.restarts();
    let here = santiago();
    let now = when("2026-12-29T08:40", &here);
    let off = |room: &Room| {
        let all = room.book.standing("one", now, &here);
        let found = all.into_iter().find(|one| one.alarm == "yearly");
        found.map(|one| (one.off, one.next))
    };
    assert_eq!(off(&room), Some((true, None)));
    room.book.turn("one", "yearly", false, now, &here).unwrap();
    assert_eq!(off(&room), None);
    let set = room.set("2026-12-29T08:50", "yearly", "2026-12-29T09:30", daily);
    assert_eq!(set, Set::Done);
}

#[test]
fn a_file_that_cannot_be_opened_as_tisty_opens_rings_once_it_can() {
    let mut room = Room::new();
    room.set("2026-12-29T10:00", "tea", "2026-12-29T10:25", None);
    let at = room.kept.path().join("alarms/one.json");
    let aside = room.kept.path().join("aside");
    std::fs::rename(&at, &aside).unwrap();
    // Nobody can read a folder as a file, as with one that another program holds.
    std::fs::create_dir(&at).unwrap();
    room.restarts();
    assert!(room.book.lost("one"));
    assert!(room.wakes("2026-12-29T10:24").is_empty());
    std::fs::remove_dir(&at).unwrap();
    std::fs::rename(&aside, &at).unwrap();
    assert_eq!(room.wakes("2026-12-29T10:25").len(), 1);
    assert!(!room.book.lost("one"));
}

#[test]
fn one_that_cannot_be_written_rings_all_the_same() {
    let mut room = Room::new();
    room.set("2026-12-29T10:00", "tea", "2026-12-29T10:25", None);
    let folder = room.kept.path().join("alarms");
    std::fs::remove_dir_all(&folder).unwrap();
    std::fs::write(&folder, "a file where the folder goes").unwrap();
    assert_eq!(room.wakes("2026-12-29T10:25").len(), 1);
    assert!(room.wakes("2026-12-29T10:26").is_empty());
}

#[test]
fn a_call_refused_right_after_the_file_opens_again_silences_no_other() {
    let mut room = Room::new();
    room.set("2026-12-29T10:00", "tea", "2026-12-29T10:25", None);
    let at = room.kept.path().join("alarms/one.json");
    let aside = room.kept.path().join("aside");
    std::fs::rename(&at, &aside).unwrap();
    std::fs::create_dir(&at).unwrap();
    room.restarts();
    std::fs::remove_dir(&at).unwrap();
    std::fs::rename(&aside, &at).unwrap();
    let past = room.asks("2026-12-29T10:20", "late", "2026-12-29T10:10", None);
    assert_eq!(past, Err(Refused::Past));
    assert_eq!(room.wakes("2026-12-29T10:25").len(), 1);
}
