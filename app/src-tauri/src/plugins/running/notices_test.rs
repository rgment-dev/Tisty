use std::collections::BTreeMap;

use serde_json::json;
use tisty_plugin::trust::Provenance;

use super::*;

fn holding_nothing() -> Installed {
    Installed {
        id: "pomodoro".to_owned(),
        name: "Pomodoro".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Loose,
        declared: Vec::new(),
        granted: Vec::new(),
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
        sealed_by: None,
    }
}

#[test]
fn the_window_reads_what_a_press_opens_by_its_kind() {
    let pressed = Pressed {
        plugin: "pomodoro".to_owned(),
        open: Some(Opens::Task("t".to_owned())),
    };
    let said = serde_json::to_value(pressed).unwrap();
    assert_eq!(
        said,
        json!({ "plugin": "pomodoro", "open": { "kind": "task", "id": "t" } })
    );
}

#[test]
fn a_mirror_tells_once_at_a_time_and_a_press_leads_to_it() {
    let record = holding_nothing();
    let now = Instant::now();
    let shown = std::cell::RefCell::new(Vec::new());
    let tells = |mirror: &str, now, shows: bool| {
        told_of(
            &record,
            mirror,
            now,
            ("en", |_: &str| "did".into()),
            |one| {
                shown.borrow_mut().push(one.plugin.clone());
                shows
            },
        )
    };
    assert_eq!(tells("told-once", now, true), Heard::Done);
    assert_eq!(tells("told-once", now, true), Heard::Later(Some(APART)));
    assert_eq!(tells("told-another", now, true), Heard::Done);
    assert_eq!(tells("told-once", now + APART, false), Heard::Later(None));
    assert_eq!(tells("told-once", now + APART, true), Heard::Done);
    let keys = shown.into_inner();
    assert_eq!(keys.len(), 4);
    assert!(keys.iter().all(|one| one.len() <= 64 && *one != record.id));
    let mirror = Leads::Mirror {
        plugin: record.id.clone(),
        mirror: "told-once".into(),
    };
    assert_eq!(leads(&keys[0]), Some(mirror));
}
