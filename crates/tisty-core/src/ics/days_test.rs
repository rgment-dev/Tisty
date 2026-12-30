use jiff::civil::date;

use super::super::read;
use super::*;

fn now() -> ZonedDateTime {
    let noon = date(2026, 12, 30).at(12, 0, 0, 0);
    noon.in_tz("America/Santiago").unwrap()
}

fn all(events: &[&str]) -> Vec<Day> {
    let body: String = events
        .iter()
        .map(|one| {
            format!(
                "BEGIN:VEVENT\r\n{}\r\nEND:VEVENT\r\n",
                one.replace('\n', "\r\n")
            )
        })
        .collect();
    let text = format!("BEGIN:VCALENDAR\r\n{body}END:VCALENDAR\r\n");
    days(&read(&text).unwrap(), &now()).unwrap()
}

fn starts(event: &str) -> Vec<String> {
    all(&[event]).into_iter().map(|one| one.starts).collect()
}

#[test]
fn one_that_does_not_repeat_is_told_once_whenever_it_was() {
    let said = all(&[
        "UID:b\nSUMMARY:Flight\nLOCATION:Gate 3\nDTSTART:20190103T120000Z\nDTEND:20190103T140000Z",
        "UID:a\nSUMMARY:Holiday\nDTSTART;VALUE=DATE:20270102\nDTEND;VALUE=DATE:20270104",
    ]);
    assert_eq!(
        (said[0].id.as_str(), said[0].starts.as_str()),
        ("b", "2019-01-03T09:00")
    );
    assert_eq!(said[0].ends.as_deref(), Some("2019-01-03T11:00"));
    assert_eq!(
        (said[0].title.as_str(), said[0].place.as_str()),
        ("Flight", "Gate 3")
    );
    assert_eq!(
        (said[1].starts.as_str(), said[1].ends.as_deref()),
        ("2027-01-02", Some("2027-01-03"))
    );
}

#[test]
fn a_class_of_two_days_a_week_falls_on_both_until_it_ends() {
    let said = starts(
        "UID:c\nDTSTART;TZID=America/Santiago:20261207T100000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=20261221T130000Z\nEXDATE;TZID=America/Santiago:20261214T100000",
    );
    let days = [
        "2026-12-07T10:00",
        "2026-12-09T10:00",
        "2026-12-16T10:00",
        "2026-12-21T10:00",
    ];
    assert_eq!(said, days);
}

#[test]
fn the_days_of_a_month_are_counted_from_either_end() {
    let of = |rule: &str| {
        starts(&format!(
            "UID:m\nDTSTART;VALUE=DATE:20261127\nRRULE:{rule};COUNT=3"
        ))
    };
    assert_eq!(
        of("FREQ=MONTHLY;BYDAY=-1FR"),
        ["2026-11-27", "2026-12-25", "2027-01-29"]
    );
    assert_eq!(
        of("FREQ=MONTHLY;BYMONTHDAY=-1"),
        ["2026-11-27", "2026-11-30", "2026-12-31"]
    );
    assert_eq!(
        of("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1"),
        ["2026-11-27", "2026-11-30", "2026-12-31"]
    );
}

#[test]
fn the_thirty_first_skips_the_months_without_one() {
    let said = starts("UID:m\nDTSTART;VALUE=DATE:20261031\nRRULE:FREQ=MONTHLY;COUNT=3");
    assert_eq!(said, ["2026-10-31", "2026-12-31", "2027-01-31"]);
}

#[test]
fn one_without_an_end_is_told_a_year_on_each_side() {
    let said = starts("UID:y\nDTSTART;VALUE=DATE:20000105\nRRULE:FREQ=YEARLY");
    assert_eq!(said, ["2026-01-05", "2027-01-05"]);
    let daily = starts("UID:d\nDTSTART;VALUE=DATE:20000105\nRRULE:FREQ=DAILY");
    assert_eq!((daily.len(), daily[0].as_str()), (731, "2025-12-30"));
}

#[test]
fn a_turn_moved_or_called_off_takes_the_place_of_its_own() {
    let said = all(&[
        "UID:t\nSUMMARY:Call\nDTSTART:20261228T150000Z\nRRULE:FREQ=DAILY;COUNT=3",
        "UID:t\nSUMMARY:Call later\nRECURRENCE-ID:20261229T150000Z\nDTSTART:20261229T200000Z",
        "UID:t\nSTATUS:CANCELLED\nRECURRENCE-ID:20261230T150000Z\nDTSTART:20261230T150000Z",
        "UID:off\nSTATUS:CANCELLED\nDTSTART:20261230T150000Z",
    ]);
    let told: Vec<_> = said
        .iter()
        .map(|one| (one.id.as_str(), one.starts.as_str()))
        .collect();
    assert_eq!(
        told,
        [
            ("t@2026-12-28T12:00", "2026-12-28T12:00"),
            ("t@2026-12-29T12:00", "2026-12-29T17:00")
        ]
    );
    assert_eq!(said[1].title, "Call later");
}

#[test]
fn the_last_day_is_read_on_the_clock_of_who_wrote_it() {
    let of = |zone: &str, start: &str, until: &str| {
        starts(&format!(
            "UID:u\nDTSTART;TZID={zone}:{start}\nRRULE:FREQ=DAILY;UNTIL={until}"
        ))
        .len()
    };
    assert_eq!(of("Asia/Tokyo", "20261220T080000", "20261222"), 3);
    assert_eq!(of("America/Los_Angeles", "20261220T200000", "20261222"), 3);
    let whole = "UID:w\nDTSTART;VALUE=DATE:20261220\nRRULE:FREQ=DAILY;UNTIL=20261222T000000Z";
    assert_eq!(starts(whole), ["2026-12-20", "2026-12-21", "2026-12-22"]);
}

#[test]
fn an_hour_is_an_hour_though_the_clocks_change_in_it() {
    // In Santiago the clocks go back an hour as 4 April 2026 ends.
    let said = all(&[
        "UID:h\nDTSTART;TZID=America/Santiago:20260404T233000\nDTEND;TZID=America/Santiago:20260405T003000\nRRULE:FREQ=WEEKLY;COUNT=2",
    ]);
    let ends: Vec<_> = said.iter().map(|one| one.ends.clone().unwrap()).collect();
    assert_eq!(said[1].starts, "2026-04-11T23:30");
    assert!(
        ends[1] == "2026-04-12T00:30" || ends[1] == "2026-04-12T01:30",
        "{ends:?}"
    );
    let fixed =
        all(&["UID:h\nDTSTART:20260404T233000Z\nDURATION:PT1H\nRRULE:FREQ=MONTHLY;COUNT=2"]);
    let long = |one: &Day| {
        (
            one.starts[11..].to_owned(),
            one.ends.clone().unwrap()[11..].to_owned(),
        )
    };
    assert_eq!(long(&fixed[1]), ("19:30".to_owned(), "20:30".to_owned()));
}

#[test]
fn a_day_of_each_month_and_a_day_taken_out_follow_what_was_written() {
    let yearly =
        starts("UID:y\nDTSTART;VALUE=DATE:20260103\nRRULE:FREQ=YEARLY;BYMONTHDAY=3;COUNT=3");
    assert_eq!(yearly, ["2026-01-03", "2026-02-03", "2026-03-03"]);
    let tokyo = "UID:t\nDTSTART;TZID=Asia/Tokyo:20261220T080000\nRRULE:FREQ=DAILY;COUNT=3\nEXDATE;VALUE=DATE:20261221";
    assert_eq!(starts(tokyo), ["2026-12-19T20:00", "2026-12-21T20:00"]);
    let whole =
        "UID:w\nDTSTART;VALUE=DATE:20261220\nRRULE:FREQ=DAILY;COUNT=3\nEXDATE:20261221T000000Z";
    assert_eq!(starts(whole), ["2026-12-20", "2026-12-22"]);
}

#[test]
fn a_repeat_told_to_take_for_ever_is_given_up_soon() {
    let one = "UID:x\nDTSTART;VALUE=DATE:17600105\nRRULE:FREQ=DAILY;COUNT=99999999\n";
    let body = format!("BEGIN:VEVENT\n{one}END:VEVENT\n").repeat(2_000);
    let read = read(&format!("BEGIN:VCALENDAR\n{body}END:VCALENDAR\n")).unwrap();
    assert!(days(&read, &now()).is_none());
    let long = vec!["MO"; 10_000].join(",");
    assert_eq!(
        starts(&format!(
            "UID:o\nDTSTART:00010101T090000\nRRULE:FREQ=WEEKLY;BYDAY={long}"
        ))
        .len(),
        104
    );
}

#[test]
fn a_repeat_that_is_not_followed_is_told_on_its_first_day() {
    for rule in [
        "FREQ=HOURLY",
        "FREQ=YEARLY;BYWEEKNO=3",
        "FREQ=DAILY;BYHOUR=1,2",
        "FREQ=DAILY;INTERVAL=0",
        "FREQ=MONTHLY;BYDAY=1FR;BYMONTHDAY=13",
        "FREQ=DAILY\nRRULE:FREQ=WEEKLY",
        "FREQ=DAILY\nEXRULE:FREQ=WEEKLY",
    ] {
        let said = starts(&format!("UID:h\nDTSTART:20200101T120000Z\nRRULE:{rule}"));
        assert_eq!(said, ["2020-01-01T09:00"], "{rule}");
    }
}

#[test]
fn a_calendar_of_more_days_than_anybody_looks_at_is_told_as_such() {
    let one = "UID:x\nDTSTART;VALUE=DATE:20000105\nRRULE:FREQ=DAILY".replace('\n', "\r\n");
    let body = format!("BEGIN:VEVENT\r\n{one}\r\nEND:VEVENT\r\n").repeat(40);
    let read = read(&format!("BEGIN:VCALENDAR\r\n{body}END:VCALENDAR\r\n")).unwrap();
    assert!(days(&read, &now()).is_none());
}

#[test]
fn a_line_of_many_dates_is_no_heavier_than_the_file() {
    let zone = "Z".repeat(100_000);
    let calendar = |dates: usize| {
        let commas = ",".repeat(dates - 1);
        let event = format!(
            "UID:a\r\nDTSTART:20261228T100000\r\nRRULE:FREQ=DAILY;COUNT=3\r\nEXDATE;TZID={zone}:{commas}20261229T100000\r\n"
        );
        read(&format!(
            "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\n{event}END:VEVENT\r\nEND:VCALENDAR\r\n"
        ))
        .unwrap()
    };

    let few = calendar(400);
    let held = few.items[0].without.iter();
    let zones: usize = held.filter_map(|one| Some(one.tz.as_ref()?.len())).sum();
    assert!(few.items[0].without.len() == 400 && zones <= 400 * 255);
    assert_eq!(days(&few, &now()).unwrap().len(), 2);

    // Past what anybody takes out of a repeat it is told on its first day alone, never on a day it is not.
    let many = calendar(60_000);
    assert!(many.items[0].without.is_empty());
    assert_eq!(days(&many, &now()).unwrap().len(), 1);
}

#[test]
fn a_repeat_of_long_ago_with_a_long_name_is_gone_past_at_once() {
    let long = "u".repeat(1_000_000);
    let began = std::time::Instant::now();
    let said = all(&[&format!(
        "UID:{long}\nDTSTART:00010101T100000\nRRULE:FREQ=DAILY;COUNT=20000"
    )]);
    assert!(said.is_empty());
    assert!(began.elapsed().as_secs() < 5, "{:?}", began.elapsed());
}
