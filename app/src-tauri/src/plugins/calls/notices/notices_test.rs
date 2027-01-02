use std::collections::BTreeMap;

use serde_json::json;
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::trust::Provenance;

use super::*;

fn holding(granted: &[&str]) -> Installed {
    let granted: Vec<Grant> = granted
        .iter()
        .map(|id| Grant {
            id: (*id).to_owned(),
            required: false,
            reach: Reach::Everything,
            within: None,
        })
        .collect();
    Installed {
        id: "pomodoro".to_owned(),
        name: "Pomodoro".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Loose,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
        sealed_by: None,
    }
}

fn all() -> Installed {
    holding(&["notices.show", "ui.open", "ui.views"])
}

fn let_in(record: &Installed) -> Result<Pass, Refused> {
    crate::plugins::door::pass::let_in(record.clone(), Method::NoticesShow)
}

fn asked(record: &Installed, args: &Value) -> Result<Asked, Fault> {
    super::asked(&let_in(record)?, args)
}

fn text_of(said: &str) -> Result<String, Fault> {
    asked(&all(), &json!({ "text": said })).map(|asked| asked.text)
}

#[test]
fn without_its_permission_no_notice_is_shown() {
    let said = asked(&holding(&["ui.open"]), &json!({ "text": "Break" }));
    assert_eq!(
        said,
        Err(unpermitted("notices.show", tisty_plugin::calls::Ask::Never).into())
    );
}

#[test]
fn the_text_is_one_plain_line_with_nothing_that_turns_it_around() {
    assert_eq!(
        text_of("  Time\n\tfor a   break ").unwrap(),
        "Time for a break"
    );
    assert_eq!(text_of("Tis\u{202e}ty\u{7}").unwrap(), "Tisty");
}

#[test]
fn a_text_that_says_nothing_or_too_much_is_invalid() {
    for said in ["", "  \n ", "\u{200b}\u{3164}"] {
        assert_eq!(text_of(said), Err(Fault::invalid("text")), "{said:?}");
    }
    assert!(text_of(&"ñ".repeat(LONGEST_NOTICE)).is_ok());
    assert_eq!(
        text_of(&"ñ".repeat(LONGEST_NOTICE + 1)),
        Err(Fault::invalid("text"))
    );
    assert_eq!(asked(&all(), &json!({})), Err(Fault::invalid("text")));
    assert_eq!(
        asked(&all(), &json!({ "text": 3 })),
        Err(Fault::invalid("text"))
    );
    let extra = json!({ "text": "x", "sound": true });
    assert_eq!(asked(&all(), &extra), Err(Fault::invalid("sound")));
}

#[test]
fn a_press_opens_one_task_document_or_view_and_never_a_file_or_an_address() {
    let open =
        |said: Value| asked(&all(), &json!({ "text": "x", "open": said })).map(|one| one.open);

    let kind = |kind: &str| open(json!({ "kind": kind, "id": "x1" }));

    let nothing = asked(&all(), &json!({ "text": "x" })).map(|one| one.open);
    assert_eq!(nothing, Ok(None));
    assert_eq!(kind("task"), Ok(Some(Opens::Task("x1".into()))));
    assert_eq!(kind("doc"), Ok(Some(Opens::Doc("x1".into()))));
    assert_eq!(kind("view"), Ok(Some(Opens::View("x1".into()))));
    for said in [
        json!({ "kind": "file", "id": "a/b.png" }),
        json!({ "kind": "url", "id": "https://example.com" }),
        json!({ "kind": "task", "id": "" }),
        json!({ "kind": "task", "id": 1 }),
        json!({ "kind": "task", "id": "t".repeat(tisty_plugin::calls::asks::LONGEST_OPENED + 1) }),
        json!({ "kind": "task", "id": "t", "view": "v" }),
        json!({ "kind": "task" }),
        json!({ "id": "t" }),
        json!({ "task": "t" }),
        json!({}),
        json!(null),
        json!("https://example.com"),
    ] {
        assert_eq!(open(said.clone()), Err(Fault::invalid("open")), "{said}");
    }
}

#[test]
fn a_press_opens_only_what_the_plugin_could_open_itself() {
    let bare = holding(&["notices.show"]);
    for kind in ["task", "doc", "view"] {
        let said = asked(
            &bare,
            &json!({ "text": "x", "open": { "kind": kind, "id": "x1" } }),
        );
        let fault = said.unwrap_err();
        assert_eq!(fault.why, Refused::Denied, "{kind}");
        assert!(fault.data.is_some(), "{kind} does not say what it lacks");
    }
}

#[test]
fn a_permission_taken_back_while_the_system_answered_shows_nothing() {
    let record = Installed {
        id: "taken-back".to_owned(),
        ..all()
    };
    let pass = let_in(&record).unwrap();
    let asked = || asked(&record, &json!({ "text": "Break" })).unwrap();
    let last = || crate::plugins::kept::notices::leads("taken-back").is_some();

    let said = given(&pass, "en", asked(), &|| true, |_| {
        unreachable!("the notice is not shown")
    });
    assert_eq!(said, Err(Refused::Cancelled));
    assert!(!last());

    assert_eq!(
        given(&pass, "en", asked(), &|| false, |one| one.text == "Break"),
        Ok(())
    );
    assert!(last());
}

fn unpermitted(permission: &'static str, ask: tisty_plugin::calls::Ask) -> Refused {
    Refused::Lacks(tisty_plugin::calls::Lacks {
        by: tisty_plugin::calls::By::Person,
        permission,
        ask,
    })
}
