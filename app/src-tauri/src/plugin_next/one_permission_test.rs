use serde_json::json;

use super::*;

const GENERAL: &str = "everything";

fn asked(id: &str, reach: Value) -> Value {
    json!({ "id": id, "required": false, "reach": reach })
}

/// As the plugin of the ideas asks: to write in every document, and apart in the diary.
fn writer(api: &str, granted: &[Value], unasked: &[Value]) -> Installed {
    let declared = [
        asked("docs.write", json!(GENERAL)),
        asked("docs.write", json!("diary")),
        asked("ui.sheets-others", json!({ "type": "diary" })),
    ];
    let record = json!({
        "id": "notebook", "name": "Notebook", "version": "1.0.0", "api": api,
        "print": "abc", "provenance": "reviewed", "declared": declared, "granted": granted,
    });
    let mut record = Installed::read(record.to_string().as_bytes()).unwrap();
    let grants = unasked
        .iter()
        .map(|one| serde_json::from_value(one.clone()));
    record.stated.unasked = grants.collect::<Result<_, _>>().unwrap();
    record
}

fn next(granted: &[Value], unasked: &[Value]) -> Installed {
    writer("1.1.0", granted, unasked)
}

fn ask_of(record: &Installed, reach: Value) -> Option<(tisty_plugin::calls::Ask, Option<String>)> {
    lacking(record, "docs.update", None, reach)
        .unwrap_or_else(|_| panic!("it was refused"))
        .map(|one| (one.lacks.ask, one.which.map(|which| which.key)))
}

#[test]
fn two_permissions_with_one_name_are_told_apart() {
    use tisty_plugin::calls::Ask;
    let (all, diary) = (json!({}), json!({ "kind": "diary" }));
    let key = |reach| Some(key_of("docs.write", &reach));

    let general = next(&[asked("docs.write", json!(GENERAL))], &[]);
    assert_eq!(ask_of(&general, all.clone()), None);
    assert_eq!(
        ask_of(&general, diary.clone()),
        Some((Ask::Settings, key(Reach::Diary)))
    );

    let unasked = [asked("docs.write", json!("diary"))];
    let later = next(&[asked("docs.write", json!(GENERAL))], &unasked);
    assert_eq!(
        ask_of(&later, diary.clone()),
        Some((Ask::Now, key(Reach::Diary)))
    );

    let only_diary = next(&[asked("docs.write", json!("diary"))], &[]);
    assert_eq!(ask_of(&only_diary, diary), None);
    assert_eq!(
        ask_of(&only_diary, all),
        Some((Ask::Settings, key(Reach::Everything)))
    );
}

#[test]
fn one_the_manifest_does_not_ask_for_can_never_be_given() {
    use tisty_plugin::calls::Ask;
    let record = next(&[asked("docs.write", json!(GENERAL))], &[]);

    assert_eq!(
        ask_of(&record, json!({ "folder": "x" })),
        Some((Ask::Never, None))
    );
}

#[test]
fn a_method_only_the_window_knows_is_judged_by_its_permission() {
    let record = next(
        &[asked("ui.sheets-others", json!({ "type": "diary" }))],
        &[],
    );
    let of = |permission, reach| lacking(&record, "ui.window-only", permission, reach);
    let sheets = Some("ui.sheets-others");

    assert_eq!(of(sheets, json!({ "kind": "diary" })), Ok(None));
    assert!(of(sheets, json!({ "kind": "ideas" })).unwrap().is_some());
    assert!(of(None, json!({})).is_err_and(|fault| fault.why == Refused::Unknown));
}

#[test]
fn a_plugin_of_the_api_before_or_two_ways_at_once_are_invalid() {
    let before = writer("1.0.0", &[], &[]);
    let now = next(&[], &[]);
    for (record, reach) in [
        (&before, json!({})),
        (&now, json!({ "kind": "diary", "list": "a" })),
        (&now, json!({ "where": "a" })),
        (&now, Value::Null),
    ] {
        let said = lacking(record, "docs.update", None, reach.clone());
        assert!(
            said.is_err_and(|fault| fault.why == Refused::Invalid),
            "{reach}"
        );
    }
}

#[test]
fn a_no_to_what_was_asked_is_kept_for_that_one_alone() {
    use tisty_plugin::calls::Ask;
    let cache = tempfile::tempdir().unwrap();
    let cache = cache.path();
    std::fs::create_dir_all(tisty_plugin::approved::records_at(cache)).unwrap();
    let both = [
        asked("docs.write", json!(GENERAL)),
        asked("docs.write", json!("diary")),
    ];
    recorded(cache, next(&[], &both)).unwrap();
    let ask = |reach| {
        ask_of(&record_of(cache, "notebook").unwrap(), reach)
            .unwrap()
            .0
    };
    let diary = key_of("docs.write", &Reach::Diary);

    assert!(refused(cache, "notebook", &diary).unwrap().is_some());
    assert_eq!(ask(json!({ "kind": "diary" })), Ask::Settings);
    assert_eq!(ask(json!({})), Ask::Now);
    assert!(refused(cache, "notebook", &diary).unwrap().is_none());

    assert!(refused(cache, "notebook", "docs.write").unwrap().is_some());
    assert_eq!(ask(json!({})), Ask::Settings);
}
