use serde_json::json;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::clock::{LEAST_MINUTES_APART, MOST_ALARMS, MOST_RINGS_A_DAY};
use tisty_plugin::family::door;
use tisty_plugin::record::Installed;

use super::*;
use crate::plugin_bridge::lacks;

const PLUGIN: &str = "plants";

struct Room {
    kept: Kept,
    here: TimeZone,
    since: Instant,
    _folder: tempfile::TempDir,
}

impl Room {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        Self {
            kept: Kept {
                book: Book::open(folder.path().join("alarms")),
                waiting: HashMap::new(),
            },
            here: TimeZone::UTC,
            since: Instant::now(),
            _folder: folder,
        }
    }

    fn at(&self, now: &str) -> Timestamp {
        let now: DateTime = now.parse().unwrap();
        self.here.to_timestamp(now).unwrap()
    }

    fn set(&mut self, now: &str, args: Value) -> Result<Outcome, Refused> {
        let now = self.at(now);
        let asked = read::<ClockSet>(&args).map_err(|fault| fault.why)?;
        set(&mut self.kept.book, PLUGIN, &asked, (now, &self.here))
    }

    fn comes(&mut self, now: &str, after: u64) -> Vec<Rang> {
        let now = self.at(now);
        let since = self.since + Duration::from_secs(after);
        self.kept.comes((now, &self.here), since, |id| id == PLUGIN)
    }
}

fn water(at: &str) -> Value {
    json!({ "alarm": "water", "when": { "at": at, "every": { "count": 3, "unit": "day" } } })
}

#[test]
fn a_time_that_comes_is_told_once_in_the_persons_own_time() {
    let mut room = Room::new();
    let set = room.set("2026-12-20T08:00", water("2026-12-21T09:30"));
    assert_eq!(set, Ok(Outcome::Done));
    assert!(room.comes("2026-12-21T09:29", 0).is_empty());
    let rang = room.comes("2026-12-21T09:30", 1).remove(0);
    assert_eq!(
        (
            rang.plugin.as_str(),
            rang.alarm.as_str(),
            rang.at.as_str(),
            rang.late
        ),
        (PLUGIN, "water", "2026-12-21T09:30", false)
    );
    assert!(room.comes("2026-12-21T09:30", 2).is_empty());
    let now = room.at("2026-12-21T09:30");
    room.kept.ended(&rang.ticket, true, now);
    assert!(room.comes("2026-12-24T09:29", 3).is_empty());
    assert_eq!(room.comes("2026-12-24T09:30", 4).len(), 1);
}

#[test]
fn what_nobody_answers_or_no_page_could_hear_is_told_again() {
    let mut room = Room::new();
    room.set("2026-12-20T08:00", water("2026-12-21")).unwrap();
    let first = room.comes("2026-12-21T00:00", 0).remove(0);
    let now = room.at("2026-12-21T00:00");
    room.kept.ended(&first.ticket, false, now);
    assert!(room.comes("2026-12-21T00:00:30", 1).is_empty());
    let second = room.comes("2026-12-21T00:01", 2).remove(0);
    assert_ne!(first.ticket, second.ticket);

    assert!(room.comes("2026-12-21T00:06", 302).is_empty());
    assert!(room.comes("2026-12-21T00:06:30", 303).is_empty());
    let third = room.comes("2026-12-21T00:07:30", 390).remove(0);
    assert!(third.late);
    // An answer that comes after its turn was handed over again ends nothing.
    let now = room.at("2026-12-21T00:07:30");
    room.kept.ended(&second.ticket, true, now);
    assert_eq!(room.kept.waiting.len(), 1);
}

#[test]
fn what_cannot_be_kept_says_why() {
    let mut room = Room::new();
    let now = "2026-12-20T08:00";
    let past = json!({ "alarm": "once", "when": { "at": "2026-12-19" } });
    assert_eq!(room.set(now, past), Err(Refused::Invalid));
    let missing = json!({ "alarm": "once" });
    assert_eq!(room.set(now, missing), Err(Refused::Invalid));
    let often = json!({ "alarm": "often", "when": { "at": "2026-12-21", "every": { "count": 14, "unit": "minute" } } });
    assert_eq!(room.set(now, often), Err(Refused::Unfit));
    for one in 0..MOST_ALARMS {
        let one = json!({ "alarm": format!("a{one}"), "when": { "at": "2026-12-21" } });
        assert_eq!(room.set(now, one), Ok(Outcome::Done));
    }
    assert_eq!(room.set(now, water("2026-12-21")), Err(Refused::Full));
    let stop = json!({ "alarm": "a0", "when": null });
    assert_eq!(room.set(now, stop), Ok(Outcome::Done));
    assert_eq!(room.set(now, water("2026-12-21")), Ok(Outcome::Done));
}

#[test]
fn one_the_person_turned_off_is_declined_and_silent_until_they_turn_it_on() {
    let mut room = Room::new();
    let before = "2026-12-20T08:00";
    room.set(before, water("2026-12-21")).unwrap();
    let now = room.at(before);
    let here = room.here.clone();
    room.kept
        .book
        .turn(PLUGIN, "water", true, now, &here)
        .unwrap();
    assert_eq!(room.set(before, water("2026-12-22")), Ok(Outcome::Declined));
    assert!(room.comes("2026-12-22T00:00", 0).is_empty());
    let shown: Vec<Shown> = room
        .kept
        .book
        .standing(PLUGIN, now, &here)
        .into_iter()
        .map(Shown::from)
        .collect();
    assert_eq!(shown.len(), 1);
    assert!(shown[0].off);
}

#[test]
fn a_name_is_shown_with_nothing_hidden_in_it() {
    let shown = Shown::from(Standing {
        alarm: "wa\u{202e}ter\nnow".to_owned(),
        every: None,
        next: None,
        off: false,
    });
    assert_eq!(shown.alarm, "wa\u{202e}ter\nnow");
    assert!(!shown.said.contains(['\u{202e}', '\n']), "{:?}", shown.said);
}

#[test]
fn what_the_contract_says_is_what_the_book_does() {
    assert_eq!(MOST_ALARMS, alarms::MOST);
    assert_eq!(MOST_RINGS_A_DAY, alarms::MOST_A_DAY);
    assert_eq!(LEAST_MINUTES_APART, alarms::LEAST_APART.as_mins());
}

#[test]
fn a_plugin_reads_its_own_alarms_as_it_set_them_and_no_others() {
    let mut room = Room::new();
    let before = "2026-12-20T08:00";
    room.set(before, water("2026-12-21T09:30")).unwrap();
    let once = json!({ "alarm": "prune", "when": { "at": "2026-12-22" } });
    room.set(before, once).unwrap();
    let now = room.at(before);
    room.kept
        .book
        .turn(PLUGIN, "prune", true, now, &room.here)
        .unwrap();

    let read = |plugin: &str, now| {
        serde_json::to_value(listed(&room.kept.book, plugin, (now, &room.here))).unwrap()
    };
    assert_eq!(
        read(PLUGIN, now),
        json!({
            "items": [
                { "alarm": "prune", "every": null, "next": null, "off": true },
                { "alarm": "water", "every": { "count": 3, "unit": "day" }, "next": "2026-12-21T09:30", "off": false },
            ],
            "next": null,
        })
    );
    assert_eq!(read("another", now), json!({ "items": [], "next": null }));
}

#[test]
fn a_plugin_holding_only_the_clock_sets_an_alarm_reads_it_and_is_woken_by_it() {
    let held = json!([{ "id": OWN, "required": false, "reach": "everything" }]);
    let record = json!({
        "id": PLUGIN, "name": "Plants", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
    });
    let who = Installed::read(record.to_string().as_bytes()).unwrap();
    for name in ["clock.set", "clock.list"] {
        let method = Method::Next(door(name).unwrap());
        assert!(lacks::person(&who, method).is_none(), "{name}");
    }

    let mut room = Room::new();
    let before = "2026-12-20T08:00";
    assert_eq!(
        room.set(before, water("2026-12-21T09:30")),
        Ok(Outcome::Done)
    );
    let now = room.at(before);
    let read = listed(&room.kept.book, &who.id, (now, &room.here));
    let read = serde_json::to_value(read).unwrap();
    assert_eq!(read["items"][0]["next"], "2026-12-21T09:30");

    let due = room.at("2026-12-21T09:30");
    let may = |id: &str| id == who.id && holds(&who, OWN);
    let rang = room.kept.comes((due, &room.here), room.since, may);
    assert_eq!(rang.len(), 1);
    assert_eq!(rang[0].alarm, "water");
}
