use std::collections::BTreeMap;

use super::*;
use crate::api::{NEXT, SERVED};
use crate::record::Standing;

fn contents(version: &str, code: &str) -> BTreeMap<String, Vec<u8>> {
    let manifest = format!(
        r#"{{"id":"brainsty","name":"Brain","version":"{version}","api":"1.0.0","description":"A board.","author":{{"name":"Ana","url":"https://example.com"}},"repository":"https://example.com/kanban","license":"MIT","tisty":">=1.0.0","platforms":["windows","macos","linux"],"permissions":[{{"id":"links.read","why":"It needs it.","required":true}},{{"id":"docs.locked","why":"It needs it.","required":false}}],"contributes":{{}}}}"#
    );
    let mut all = BTreeMap::new();
    all.insert("manifest.json".to_owned(), manifest.into_bytes());
    all.insert("view.js".to_owned(), code.as_bytes().to_vec());
    all
}

fn package(version: &str, code: &str) -> Package {
    Package::from_contents(contents(version, code)).unwrap()
}

fn settled(package: &Package, current: Option<&Installed>, removed: bool) -> Settled {
    let print = package.print();
    settle(package, &[("brainsty", &print)], before(current, removed))
}

fn before(current: Option<&Installed>, removed: bool) -> Before<'_> {
    match (removed, current) {
        (true, _) => Before::Removed,
        (false, Some(was)) => Before::Installed(was),
        (false, None) => Before::Never,
    }
}

fn installed(version: &str, code: &str) -> Installed {
    match settled(&package(version, code), None, false) {
        Settled::Installed(record) => record,
        other => panic!("{other:?}"),
    }
}

fn granted(record: &Installed) -> Vec<&str> {
    record.granted.iter().map(|one| one.id.as_str()).collect()
}

#[test]
fn a_first_copy_installs_with_all_it_asks_for_approved() {
    let record = installed("1.0.0", "a");

    assert_eq!(record.id, "brainsty");
    assert!(record.is_official());
    assert_eq!(record.sealed_by, None);
    assert_eq!(granted(&record), vec!["links.read", "docs.locked"]);
}

#[test]
fn a_copy_laid_down_again_with_its_record_lost_takes_only_what_it_requires() {
    let copy = package("1.0.0", "a");
    let print = copy.print();

    let Settled::Installed(record) = settle(&copy, &[("brainsty", &print)], Before::Lost) else {
        panic!("not installed");
    };
    assert_eq!(granted(&record), vec!["links.read"]);
}

#[test]
fn every_optional_is_approved_the_first_time() {
    let mut all = contents("1.0.0", "a");
    let manifest = String::from_utf8(all["manifest.json"].clone()).unwrap();
    let wider = manifest.replace(
        r#"{"id":"docs.locked""#,
        r#"{"id":"agents.hooks","why":"It needs it.","required":false},{"id":"docs.locked""#,
    );
    assert_ne!(manifest, wider);
    all.insert("manifest.json".to_owned(), wider.into_bytes());

    let Settled::Installed(record) = settled(&Package::from_contents(all).unwrap(), None, false)
    else {
        panic!("not installed");
    };
    assert_eq!(
        granted(&record),
        vec!["links.read", "agents.hooks", "docs.locked"]
    );
}

/// Not given: the version waits for the answer, or in the next minor goes on with it off and says that nobody asked.
fn is_left_to_the_person(settled: &Settled, id: &str) -> bool {
    let unasked = |record: &Installed| {
        let mut all = record.declared.iter();
        all.any(|one| one.id == id && record.is_unasked(one))
    };
    match settled {
        Settled::Paused(paused) => !NEXT && paused.asks.iter().any(|one| one.id == id),
        Settled::Updated(record) => NEXT && unasked(record),
        _ => false,
    }
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
#[test]
fn a_new_optional_pauses_the_update_until_the_person_answers() {
    let was = installed("1.0.0", "a");
    let mut all = contents("1.1.0", "b");
    let manifest = String::from_utf8(all["manifest.json"].clone()).unwrap();
    let wider = manifest.replace(
        r#"{"id":"docs.locked""#,
        r#"{"id":"agents.hooks","why":"It needs it.","required":false},{"id":"docs.locked""#,
    );
    assert_ne!(manifest, wider);
    all.insert("manifest.json".to_owned(), wider.into_bytes());

    let Settled::Paused(paused) = settled(&Package::from_contents(all).unwrap(), Some(&was), false)
    else {
        panic!("not paused");
    };
    assert_eq!(paused.asks.len(), 1);
    assert_eq!(paused.asks[0].id, "agents.hooks");
    assert_eq!(granted(&paused.record), vec!["links.read", "docs.locked"]);
}

#[test]
fn a_copy_the_person_removed_never_comes_back() {
    let was = installed("1.0.0", "a");

    assert_eq!(
        settled(&package("1.0.0", "a"), None, true),
        Settled::Declined
    );
    assert_eq!(
        settled(&package("2.0.0", "b"), Some(&was), true),
        Settled::Declined
    );
}

#[test]
fn the_same_copy_again_is_current() {
    let was = installed("1.0.0", "a");

    assert_eq!(
        settled(&package("1.0.0", "a"), Some(&was), false),
        Settled::Current
    );
}

#[test]
fn a_newer_copy_updates_and_keeps_on_and_off_what_the_person_left_so() {
    let on = installed("1.0.0", "a");
    let mut off = on.clone();
    off.granted.retain(|one| one.id != "docs.locked");

    for (was, kept) in [
        (on, vec!["links.read", "docs.locked"]),
        (off, vec!["links.read"]),
    ] {
        let Settled::Updated(record) = settled(&package("1.1.0", "b"), Some(&was), false) else {
            panic!("not updated");
        };
        assert_eq!(record.version, "1.1.0");
        assert_eq!(granted(&record), kept);
    }
}

#[test]
fn a_newer_copy_takes_the_place_of_one_that_asks_for_an_api_tisty_does_not_serve() {
    let mut was = installed("1.0.0", "a");
    was.api = "1.9.0".to_owned();
    assert!(matches!(was.standing(SERVED), Standing::Disabled(_)));

    let Settled::Updated(record) = settled(&package("1.1.0", "b"), Some(&was), false) else {
        panic!("not updated");
    };

    assert_eq!(record.standing(SERVED), Standing::Ready);
    assert_eq!(granted(&record), granted(&was));
}

#[test]
fn a_tisty_from_before_puts_its_own_copy_back_with_what_the_person_left_on_and_off() {
    let on = installed("2.0.0", "b");
    let mut off = on.clone();
    off.granted.retain(|one| one.id != "docs.locked");

    for (was, kept) in [
        (on, vec!["links.read", "docs.locked"]),
        (off, vec!["links.read"]),
    ] {
        let copy = package("1.0.0", "a");
        let Settled::Updated(record) = settled(&copy, Some(&was), false) else {
            panic!("not put back");
        };
        assert_eq!(record.version, "1.0.0");
        assert_eq!(record.print, copy.print());
        assert_eq!(granted(&record), kept);
    }
}

#[test]
fn other_bytes_under_the_same_version_are_refused_not_kept_quiet() {
    let was = installed("1.0.0", "a");

    assert_eq!(
        settled(&package("1.0.0", "b"), Some(&was), false),
        Settled::Refused(Refusal::NotNewer("1.0.0".to_owned()))
    );
}

#[test]
fn a_newer_copy_that_requires_a_new_permission_pauses_instead_of_updating() {
    let was = installed("1.0.0", "a");
    let mut all = contents("1.1.0", "b");
    all.insert(
        "manifest.json".to_owned(),
        br#"{"id":"brainsty","name":"Brain","version":"1.1.0","api":"1.0.0","description":"A board.","author":{"name":"Ana","url":"https://example.com"},"repository":"https://example.com/kanban","license":"MIT","tisty":">=1.0.0","platforms":["windows","macos","linux"],"permissions":[{"id":"links.read","why":"It needs it.","required":true},{"id":"docs.read","why":"It needs it.","required":true}],"contributes":{}}"#.to_vec(),
    );
    let package = Package::from_contents(all).unwrap();

    let Settled::Paused(paused) = settled(&package, Some(&was), false) else {
        panic!("not paused");
    };
    assert_eq!(paused.record.version, "1.1.0");
    assert!(paused.asks.iter().any(|one| one.id == "docs.read"));
}

#[test]
fn only_the_very_copy_tisty_was_built_with_is_its_own() {
    let (copy, was) = (package("1.0.0", "a"), installed("1.0.0", "a"));
    let print = copy.print();
    let refused = Settled::Refused(Refusal::ReservedId("brainsty".to_owned()));
    let mut one_more = contents("1.0.0", "a");
    one_more.insert("more.js".to_owned(), b"b".to_vec());
    let others = [
        package("1.0.0", "b"),
        package("1.1.0", "a"),
        Package::from_contents(one_more).unwrap(),
    ];

    for other in &others {
        for current in [None, Some(&was)] {
            assert_eq!(
                settle(other, &[("brainsty", &print)], before(current, false)),
                refused
            );
        }
    }
    for prints in [&[][..], &[("mermaid", print.as_str())], &[("brainsty", "")]] {
        assert_eq!(settle(&copy, prints, Before::Never), refused);
    }
    assert_eq!(settle(&copy, &[], Before::Removed), Settled::Declined);
}

#[test]
fn a_print_answers_for_nothing_outside_the_reserved_ids() {
    let copy = crate::samples::package("kanban-board", "1.0.0", b"x");
    let print = copy.print();

    assert_eq!(
        settle(&copy, &[("kanban-board", &print)], Before::Never),
        Settled::Refused(Refusal::ReservedId("kanban-board".to_owned()))
    );
}

#[test]
fn the_same_files_installed_before_change_who_answers_for_them_and_nothing_else() {
    let own = installed("1.0.0", "a");
    let was = Installed {
        provenance: Provenance::Reviewed,
        granted: Vec::new(),
        ..own.clone()
    };

    let again = settled(&package("1.0.0", "a"), Some(&was), false);

    let expected = Installed {
        provenance: own.provenance,
        ..was
    };
    assert_eq!(again, Settled::Updated(expected));
}

fn diary(version: &str, open_required: bool) -> Package {
    let manifest = format!(
        r#"{{"id":"diary","name":"Diary","version":"{version}","api":"1.0.0","description":"A diary.","author":{{"name":"Ana","url":"https://example.com"}},"repository":"https://example.com/diary","license":"MIT","tisty":">=1.0.0","platforms":["windows","macos","linux"],"permissions":[{{"id":"links.read","why":"It needs it.","required":true}},{{"id":"ui.open","why":"It needs it.","required":{open_required}}}],"contributes":{{}}}}"#
    );
    let mut all = contents(version, version);
    all.insert("manifest.json".to_owned(), manifest.into_bytes());
    Package::from_contents(all).unwrap()
}

fn diary_settled(package: &Package, current: Option<&Installed>) -> Installed {
    let print = package.print();
    match settle(package, &[("diary", &print)], before(current, false)) {
        Settled::Installed(record) | Settled::Updated(record) => record,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_first_diary_may_open_todays_page_without_asking() {
    let record = diary_settled(&diary("1.0.0", false), None);

    assert_eq!(granted(&record), vec!["links.read", "ui.open"]);
}

#[test]
fn who_had_the_diary_open_pages_when_it_had_to_keeps_it_once_it_is_optional() {
    let was = diary_settled(&diary("1.0.0", true), None);

    let record = diary_settled(&diary("1.1.0", false), Some(&was));

    assert_eq!(record.version, "1.1.0");
    assert_eq!(granted(&record), vec!["links.read", "ui.open"]);
}

#[test]
fn who_turned_off_the_diary_opening_pages_finds_it_off_after_an_update() {
    let mut was = diary_settled(&diary("1.0.0", false), None);
    was.granted.retain(|one| one.id != "ui.open");

    let record = diary_settled(&diary("1.1.0", false), Some(&was));

    assert_eq!(record.version, "1.1.0");
    assert_eq!(granted(&record), vec!["links.read"]);
}

#[test]
fn the_officials_missing_from_a_build_are_named_in_order() {
    assert_eq!(
        lacking(["ideas", "brainsty"], Some("1")),
        ["agents", "diagrams", "diary"]
    );
    assert_eq!(lacking([], Some("1")), OFFICIALS);
}

#[test]
fn no_official_is_missing_when_all_are_there_in_any_order() {
    let all = ["ideas", "diary", "diagrams", "brainsty", "agents"];

    assert!(lacking(all, Some("1")).is_empty());
}

#[test]
fn a_strange_id_does_not_count_for_any_official() {
    assert_eq!(
        lacking(
            ["agents", "brainsty", "diagrams", "diary", "kanban"],
            Some("1")
        ),
        ["ideas"]
    );
}

#[test]
fn a_build_not_asked_for_all_of_them_goes_on_without_any() {
    for asked in [None, Some("")] {
        assert!(lacking([], asked).is_empty(), "{asked:?}");
    }
}

#[test]
fn the_officials_are_the_ids_kept_for_tisty_without_its_own() {
    let mut kept: Vec<&str> = crate::RESERVED_IDS
        .iter()
        .copied()
        .filter(|id| *id != "tisty")
        .collect();
    kept.sort_unstable();
    let mut officials = OFFICIALS;
    officials.sort_unstable();

    assert_eq!(kept, officials);
}

fn from_the_index(version: &str, code: &str) -> Installed {
    Installed {
        sealed_by: Some("a".repeat(64)),
        ..installed(version, code)
    }
}

fn settled_over(package: &Package, was: &Installed, opens: bool) -> Settled {
    let print = package.print();
    settle_over(package, &[("brainsty", &print)], was, || opens)
}

#[test]
fn a_start_never_puts_an_older_copy_over_one_the_index_brought() {
    let was = from_the_index("2.0.0", "b");

    for copy in [package("1.0.0", "a"), package("2.0.0", "a")] {
        assert_eq!(settled(&copy, Some(&was), false), Settled::Current);
        assert_eq!(settled_over(&copy, &was, true), Settled::Current);
    }
    let same = package("2.0.0", "b");
    assert_eq!(settled_over(&same, &was, true), Settled::Current);
}

#[test]
fn a_newer_copy_of_the_installer_takes_the_place_of_one_the_index_brought_and_asks_as_ever() {
    let mut was = from_the_index("1.0.0", "a");
    was.granted.retain(|one| one.id != "docs.locked");

    let Settled::Updated(record) = settled_over(&package("1.1.0", "b"), &was, true) else {
        panic!("not updated");
    };

    assert_eq!(record.version, "1.1.0");
    assert_eq!(record.sealed_by, None);
    assert_eq!(granted(&record), ["links.read"]);
    was.declared.retain(|one| one.id != "docs.locked");
    let asks = settled_over(&package("1.1.0", "b"), &was, true);
    assert!(is_left_to_the_person(&asks, "docs.locked"), "{asks:?}");
}

#[test]
fn one_the_index_brought_that_no_longer_opens_here_gives_way_to_the_copy_of_the_installer() {
    let mut was = from_the_index("2.0.0", "b");
    was.granted.retain(|one| one.id != "docs.locked");

    for version in ["1.0.0", "2.0.0"] {
        let copy = package(version, "a");
        let Settled::Updated(record) = settled_over(&copy, &was, false) else {
            panic!("{version} not put back");
        };

        assert_eq!(record.version, version);
        assert_eq!(record.print, copy.print());
        assert_eq!(record.sealed_by, None);
        assert_eq!(granted(&record), ["links.read"]);
    }
}

#[test]
fn the_copy_that_comes_back_waits_too_for_what_was_never_approved() {
    let mut was = from_the_index("2.0.0", "b");
    was.granted.retain(|one| one.id != "docs.locked");
    was.declared.retain(|one| one.id != "docs.locked");

    let asks = settled_over(&package("1.0.0", "a"), &was, false);

    assert!(is_left_to_the_person(&asks, "docs.locked"), "{asks:?}");
}

#[test]
fn whether_it_opens_is_asked_only_when_an_older_copy_would_take_its_place() {
    let print = |copy: &Package| copy.print();
    for (was, copy) in [
        (from_the_index("1.0.0", "a"), package("1.1.0", "b")),
        (from_the_index("1.0.0", "a"), package("1.0.0", "a")),
        (installed("1.0.0", "a"), package("1.0.0", "a")),
    ] {
        settle_over(&copy, &[("brainsty", &print(&copy))], &was, || {
            panic!("asked for {}", was.version)
        });
    }
}

fn asking_more(version: &str) -> Package {
    let mut all = contents(version, "b");
    let manifest = String::from_utf8(all["manifest.json"].clone()).unwrap();
    let wider = manifest.replace(
        r#"{"id":"docs.locked""#,
        r#"{"id":"docs.read","why":"It needs it.","required":true},{"id":"agents.hooks","why":"It needs it.","required":false},{"id":"docs.locked""#,
    );
    assert_ne!(manifest, wider);
    all.insert("manifest.json".to_owned(), wider.into_bytes());
    Package::from_contents(all).unwrap()
}

fn settled_first_over(package: &Package, was: &Installed) -> Settled {
    let print = package.print();
    settle_first_over(package, &[(&was.id, &print)], was, || true)
}

#[test]
fn the_first_time_what_is_newly_asked_for_comes_given_needed_or_not() {
    let was = installed("1.0.0", "a");

    let Settled::Updated(record) = settled_first_over(&asking_more("1.1.0"), &was) else {
        panic!("not updated");
    };

    assert_eq!(record.version, "1.1.0");
    assert_eq!(
        granted(&record),
        ["links.read", "docs.locked", "docs.read", "agents.hooks"]
    );
}

#[test]
fn the_first_time_an_optional_the_person_had_not_given_stays_off() {
    let mut was = installed("1.0.0", "a");
    was.granted.retain(|one| one.id != "docs.locked");

    let Settled::Updated(record) = settled_first_over(&asking_more("1.1.0"), &was) else {
        panic!("not updated");
    };

    assert_eq!(
        granted(&record),
        ["links.read", "docs.read", "agents.hooks"]
    );
}

#[test]
fn even_the_first_time_one_that_now_needs_what_the_person_had_not_given_waits() {
    let mut was = diary_settled(&diary("1.0.0", false), None);
    was.granted.retain(|one| one.id != "ui.open");

    let Settled::Paused(paused) = settled_first_over(&diary("1.1.0", true), &was) else {
        panic!("let in unasked");
    };

    assert_eq!(paused.asks.len(), 1);
    assert_eq!(paused.asks[0].id, "ui.open");
    assert_eq!(granted(&paused.record), ["links.read"]);
}

#[test]
fn even_the_first_time_a_copy_tisty_was_not_built_with_is_refused() {
    let was = installed("1.0.0", "a");

    assert_eq!(
        settle_first_over(&asking_more("1.1.0"), &[], &was, || true),
        Settled::Refused(Refusal::ReservedId("brainsty".to_owned()))
    );
}

#[cfg(tisty_flag = "plugin_api_next")]
fn asking(version: &str, api: &str, asked: &[&str]) -> Package {
    let mut all = contents(version, "a");
    let mut manifest: serde_json::Value = serde_json::from_slice(&all["manifest.json"]).unwrap();
    manifest["api"] = api.into();
    let asks = |id: &&str| serde_json::json!({"id": id, "why": "It needs it.", "required": false});
    manifest["permissions"] = asked.iter().map(asks).collect();
    all.insert(
        "manifest.json".to_owned(),
        manifest.to_string().into_bytes(),
    );
    Package::from_contents(all).unwrap()
}

#[cfg(tisty_flag = "plugin_api_next")]
fn updated(package: &Package, was: &Installed) -> Installed {
    match settled(package, Some(was), false) {
        Settled::Updated(record) => record,
        other => panic!("{other:?}"),
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_copy_that_comes_back_after_an_older_tisty_finds_what_was_answered_to_it() {
    let old = asking("1.0.0", "1.0.0", &["docs.read"]);
    let all = ["docs.read", "docs.locked", "tasks.read"];
    let next = asking("2.0.0", "1.1.0", &all);
    let Settled::Installed(was) = settled(&old, None, false) else {
        panic!("not installed");
    };
    // The person gives both of what is new, and takes one back.
    let mut now = updated(&next, &was);
    for one in now.declared.clone().iter().skip(1) {
        now = update::allow(now, one, true).unwrap();
    }
    now.granted.retain(|one| one.id != "tasks.read");

    let older = updated(&old, &now);
    assert_eq!(granted(&older), ["docs.read"]);
    let again = updated(&next, &older);
    assert_eq!(granted(&again), ["docs.read", "docs.locked"]);
    assert!(!again.declared.iter().any(|one| again.is_unasked(one)));

    let another = asking("2.0.1", "1.1.0", &["docs.read", "tasks.read"]);
    let asks_again = settled(&another, Some(&older), false);
    assert!(
        is_left_to_the_person(&asks_again, "tasks.read"),
        "{asks_again:?}"
    );
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn what_was_taken_away_in_an_older_tisty_is_not_given_again_under_its_new_name() {
    let old = asking("1.0.0", "1.0.0", &["agents.read"]);
    let next = asking("2.0.0", "1.1.0", &["store.own"]);
    let Settled::Installed(was) = settled(&old, None, false) else {
        panic!("not installed");
    };
    let now = updated(&next, &was);
    assert_eq!(granted(&now), ["store.own"]);

    // Asked in the older Tisty for the old name, the person gives it, and it comes back with the new one.
    let mut older = updated(&old, &now);
    let off = older.clone();
    older.granted.push(older.declared[0].clone());
    assert_eq!(granted(&updated(&next, &older)), ["store.own"]);
    assert!(granted(&updated(&next, &off)).is_empty());
}

#[cfg(tisty_flag = "plugin_api_next")]
fn unasked(record: &Installed) -> Vec<&str> {
    let all = record.declared.iter().filter(|one| record.is_unasked(one));
    all.map(|one| one.id.as_str()).collect()
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_new_optional_comes_off_and_unasked_and_stops_nothing() {
    let was = installed("1.0.0", "a");
    let next = asking("1.1.0", "1.0.0", &["docs.locked", "processes.run"]);

    let now = updated(&next, &was);
    assert_eq!(now.version, "1.1.0");
    assert_eq!(granted(&now), ["docs.locked"]);
    assert_eq!(unasked(&now), ["processes.run"]);

    // Still nobody asked, and one more version comes.
    let later = asking("1.2.0", "1.0.0", &["docs.locked", "processes.run"]);
    let later = updated(&later, &now);
    assert_eq!(granted(&later), ["docs.locked"]);
    assert_eq!(unasked(&later), ["processes.run"]);

    let run = later.declared[1].clone();
    let mut given = update::allow(later, &run, true).unwrap();
    assert_eq!(granted(&given), ["docs.locked", "processes.run"]);
    assert!(unasked(&given).is_empty());
    given.granted.retain(|one| one.id != "processes.run");
    let last = asking("1.3.0", "1.0.0", &["docs.locked", "processes.run"]);
    let last = updated(&last, &given);
    assert!(unasked(&last).is_empty(), "taken back is a no");
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_no_of_the_person_stays_a_no_beside_what_is_new() {
    let mut was = installed("1.0.0", "a");
    was.granted.retain(|one| one.id != "docs.locked");

    let next = asking("1.1.0", "1.0.0", &["docs.locked", "processes.run"]);
    let now = updated(&next, &was);

    assert!(granted(&now).is_empty());
    assert_eq!(unasked(&now), ["processes.run"]);
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_new_optional_beside_one_it_needs_waits_with_it() {
    let was = installed("1.0.0", "a");

    let Settled::Paused(paused) = settled(&asking_more("1.1.0"), Some(&was), false) else {
        panic!("let in unasked");
    };

    let asks: Vec<&str> = paused.asks.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(asks, ["docs.read", "agents.hooks"]);
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn the_first_time_a_new_optional_alone_comes_given() {
    let next = asking("1.1.0", "1.0.0", &["docs.locked", "processes.run"]);
    let was = installed("1.0.0", "a");
    let Settled::Updated(record) = settled_first_over(&next, &was) else {
        panic!("not updated");
    };
    assert_eq!(granted(&record), ["docs.locked", "processes.run"]);
    assert!(unasked(&record).is_empty());
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn what_tisty_brings_comes_with_all_it_asks_for_given_the_delicate_too() {
    let _early = crate::family::testing::early();
    let all = [
        "docs.locked",
        "tasks.write",
        "mirror.obeyed",
        "secrets.pass",
    ];
    let next = asking("1.1.0", "1.1.0", &all);
    let Settled::Installed(new) = settled(&next, None, false) else {
        panic!("not installed");
    };
    let Settled::Updated(first) = settled_first_over(&next, &installed("1.0.0", "a")) else {
        panic!("not updated");
    };

    for record in [new, first] {
        assert_eq!(granted(&record), all);
        assert!(unasked(&record).is_empty());
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn what_the_person_takes_from_it_never_comes_back_with_an_update() {
    let _early = crate::family::testing::early();
    let all = ["docs.locked", "mirror.obeyed", "secrets.pass"];
    let Settled::Installed(mut was) = settled(&asking("1.1.0", "1.1.0", &all), None, false) else {
        panic!("not installed");
    };
    was.granted.retain(|one| one.id == "secrets.pass");

    let more = [
        "docs.locked",
        "mirror.obeyed",
        "secrets.pass",
        "network.local",
    ];
    let now = updated(&asking("1.2.0", "1.1.0", &more), &was);

    assert_eq!(granted(&now), ["secrets.pass"]);
    assert_eq!(
        unasked(&now),
        ["network.local"],
        "the rest is a no of theirs"
    );
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn one_of_tisty_s_own_put_back_by_the_person_is_given_only_what_they_marked() {
    let _early = crate::family::testing::early();
    let next = asking(
        "1.1.0",
        "1.1.0",
        &["docs.locked", "tasks.write", "mirror.obeyed"],
    );
    assert_eq!(settled(&next, None, true), Settled::Declined);

    let print = next.print();
    let admission = carried(&next, &[("brainsty", &print)]).unwrap();
    let marked: Vec<Grant> = admission.optional().take(1).map(Grant::of).collect();
    let record = install::choose_each(&admission, &marked, &[], &[]).unwrap();

    assert_eq!(granted(&record), ["docs.locked"]);
    assert_eq!(unasked(&record), ["mirror.obeyed"]);
}
