use serde_json::json;

use crate::plugins::kept::mirrors::here::tests::{RUNS, Room, approves, holding_as};
use tisty_plugin::record::Installed;

use super::*;

#[test]
fn a_script_says_whether_it_takes_a_yes_another_one_or_none_and_still_cannot_run() {
    let paths = Room::new().now().1;
    let home = paths.plugins();
    let record = holding_as(RUNS, &[KEEP]);
    let name = approves(&paths, "other-example");
    let whole: Called = serde_json::from_value(json!({ "instead": "a", "script": name })).unwrap();
    let again = Called {
        instead: "b".to_owned(),
        ..whole.clone()
    };
    let line = Called {
        line: Some("start".to_owned()),
        ..whole.clone()
    };
    let all = [whole, again, line];
    let yeses = |record: &Installed| {
        let told = shown(&home, record, &all);
        assert!(told.iter().all(|one| one.name == name));
        told.iter().map(|one| one.yes).collect::<Vec<_>>()
    };
    assert_eq!(yeses(&record), [Yes::Missing, Yes::Missing], "of another");
    approves(&paths, RUNS);
    assert_eq!(yeses(&record), [Yes::Holds, Yes::Missing], "not that line");
    assert_eq!(yeses(&holding_as(RUNS, &[]))[0], Yes::Stopped);
    scripts::set_rest(&home, RUNS, name, Some(scripts::Rest::PlaceTaken)).unwrap();
    assert_eq!(yeses(&record)[0], Yes::Lapsed);
}
