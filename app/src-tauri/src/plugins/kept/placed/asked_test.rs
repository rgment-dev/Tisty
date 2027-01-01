use serde_json::json;

use super::*;
use crate::plugins::asking::placed::testing::*;

#[test]
fn what_was_for_once_goes_with_its_page_or_its_window() {
    let placing = Placing::default();
    let put = |plugin: &str, window: &str| {
        let key = (plugin.to_owned(), window.to_owned());
        locked(&placing.once).insert(key, Places::default());
    };
    let left = || locked(&placing.once).len();
    for (plugin, window) in [("a", "main"), ("a", "side"), ("b", "main"), ("b", "side")] {
        put(plugin, window);
    }
    placing.page_closed("a", "main");
    assert_eq!(left(), 3);
    placing.closed("side");
    assert_eq!(left(), 1);
}

#[test]
fn a_yes_that_comes_after_its_page_went_is_kept_for_no_other_page() {
    let lab = Lab::new();
    lab.folder("notes");
    let placing = Placing::default();
    let asked = || {
        let args = json!({ "kind": "files", "uses": ["read"], "once": true });
        let (sheet, _) = lab.ask(&holding(&["files.pick"]), args).unwrap();
        placing.ask("a", sheet.clone());
        sheet
    };
    let at = lab.home.path().join("notes");
    let chosen = || {
        vec![Placed {
            id: "file".to_owned(),
            title: String::new(),
            kind: PlaceKind::Files,
            uses: vec![PlaceUse::Read],
            at: at.clone(),
            real: at.clone(),
            suggested: None,
            distro: None,
            endings: Vec::new(),
        }]
    };
    let had = || placing.for_once("a", "main").iter().count();

    let first = asked();
    placing.page_closed("a", "main");
    let late = placing.keep_once("a", &first, chosen());
    assert_eq!((late.err(), had()), (Some(Refused::Cancelled), 0));

    // The next page of the same plugin in that window asks for its own.
    let second = asked();
    assert!(placing.keep_once("a", &first, chosen()).is_err() && had() == 0);
    assert!(placing.keep_once("a", &second, chosen()).is_ok() && had() == 1);

    placing.closed("main");
    assert!(placing.keep_once("a", &second, chosen()).is_err() && had() == 0);
}

#[test]
fn what_is_asked_in_one_window_leaves_what_is_asked_in_another() {
    let lab = Lab::new();
    let placing = Placing::default();
    let args = json!({ "kind": "files", "uses": ["read"], "once": true });
    let (page, _) = lab.ask(&holding(&["files.pick"]), args).unwrap();
    let mut settings = page.clone();
    settings.window = "settings".to_owned();
    settings.ticket = "other".to_owned();
    placing.ask("a", page.clone());
    placing.ask("a", settings.clone());
    let stands = |one: &Sheet| placing.offer(("a", &one.window), &one.ticket, []).is_ok();
    assert!(stands(&page) && stands(&settings));

    placing.answered("a", "settings");
    assert!(stands(&page) && !stands(&settings));
}
