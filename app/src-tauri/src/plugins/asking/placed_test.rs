use serde_json::{Value, json};

use super::*;
use crate::plugins::asking::placed::testing::*;
use crate::plugins::kept::placed::kept;
use crate::plugins::kept::placed::led::MOST_FOUND;

#[test]
fn a_use_the_plugin_may_not_do_is_refused_before_anybody_is_asked() {
    let lab = Lab::new();
    let lacks = |granted: &[&str], args: Value| match lab.ask(&holding(granted), args) {
        Err(Refused::Lacks(lacks)) => Some(lacks.permission),
        _ => None,
    };
    let one = |granted: &[&str], args: Value| lab.ask(&holding(granted), args).is_ok();
    assert!(one(&["files.read"], notes(&["read"])));
    assert_eq!(lacks(&["files.pick"], notes(&["read"])), Some("files.read"));
    let once = json!({ "kind": "files", "uses": ["read"], "once": true });
    assert!(one(&["files.pick"], once));
    let whole = json!({ "kind": "folder", "uses": ["read"], "once": true });
    assert_eq!(lacks(&["files.pick"], whole), Some("files.read"));
    assert_eq!(
        lacks(&["files.read"], notes(&["read", "out"])),
        Some("mirror.out")
    );
    let wsl = json!({ "kind": "folder", "uses": ["read"], "distros": true });
    assert_eq!(lacks(&["files.read"], wsl), Some("platform.wsl"));
    assert_eq!(
        lab.ask(&holding(&["files.read"]), notes(&[])).unwrap_err(),
        Refused::Invalid
    );
}

#[test]
fn what_is_not_there_yet_is_offered_apart_and_what_is_shut_is_not_offered() {
    let lab = Lab::new();
    lab.folder("notes");
    lab.folder(".ssh");
    lab.folder("tisty");
    let args = json!({ "kind": "folder", "uses": ["read"], "suggest": [
        { "place": "notes", "at": "{home}/notes" },
        { "place": "later", "at": "{home}/later" },
        { "place": "keys", "at": "{home}/.ssh" },
        { "place": "own", "at": "{home}/tisty" },
        { "place": "unset", "at": "{env:NOWHERE}/x" },
    ]});
    let (sheet, shown) = lab.ask(&holding(&["files.read"]), args).unwrap();
    let told: Vec<(bool, String)> = shown
        .offers
        .iter()
        .map(|one| (one.there, sheet.offers[&one.ticket].id.clone()))
        .collect();
    assert_eq!(
        told,
        [(true, "notes".to_owned()), (false, "later".to_owned())]
    );
    assert!(shown.had.is_empty());
}

#[test]
fn a_yes_is_not_asked_again_until_more_is_wanted_there() {
    let mut lab = Lab::new();
    lab.folder("notes");
    let record = holding(&["files.read"]);
    let (sheet, _) = lab.ask(&record, notes(&["read"])).unwrap();
    let mut new = lab.say_yes(sheet).remove(0);
    assert_eq!(new.id, "notes");

    let (_, shown) = lab.ask(&record, notes(&["read"])).unwrap();
    assert!(shown.offers.is_empty());
    assert_eq!(shown.had[0].place, "notes");
    assert_eq!(shown.had[0].state, PlaceState::Ready);

    lab.kept = Places::default();
    new.uses = vec![PlaceUse::Out];
    lab.kept.keep(new);
    let (sheet, shown) = lab.ask(&record, notes(&["read"])).unwrap();
    assert_eq!((shown.offers.len(), shown.had.len()), (1, 0));
    let new = lab.say_yes(sheet);
    assert_eq!(new[0].uses, [PlaceUse::Read, PlaceUse::Out]);
}

#[test]
fn a_folder_to_bring_from_keeps_the_endings_the_person_was_told_and_asks_again_for_more() {
    let mut lab = Lab::new();
    lab.folder("notes");
    let who = holding(&["files.read", "mirror.in"]);
    let ask = |uses: &[&str], endings: &[&str]| {
        let mut args = notes(uses);
        args["endings"] = json!(endings);
        args
    };

    let (sheet, shown) = lab.ask(&who, ask(&["in"], &[".MD", "txt"])).unwrap();
    assert_eq!(shown.endings, ["md", "txt"]);
    assert_eq!(lab.say_yes(sheet)[0].endings, ["md", "txt"]);
    for (endings, given) in [
        (&["md"] as &[&str], true),
        (&["md", "txt"], true),
        (&["md", "json"], false),
        (&[], false),
    ] {
        let (_, shown) = lab.ask(&who, ask(&["in"], endings)).unwrap();
        assert_eq!(shown.whole, given, "{endings:?}");
    }

    let (sheet, shown) = lab.ask(&who, ask(&["read"], &["json"])).unwrap();
    assert_eq!(
        shown.endings, [""; 0],
        "of what it reads nothing is promised"
    );
    assert_eq!(lab.say_yes(sheet)[0].endings, ["md", "txt"]);
    let odd = lab.ask(&who, ask(&["in"], &["."]));
    assert_eq!(odd.unwrap_err(), Refused::Invalid);
}

#[test]
fn the_endings_of_files_to_pick_stay_as_the_plugin_wrote_them() {
    let lab = Lab::new();
    let who = holding(&["files.read"]);
    let args = json!({ "kind": "files", "uses": ["read"], "endings": [".JPG", "jpg", "*"] });
    let (sheet, shown) = lab.ask(&who, args).unwrap();
    assert_eq!(sheet.endings, ["JPG", "jpg", "*"]);
    assert_eq!(shown.endings, [""; 0]);
}

#[test]
fn the_same_name_with_another_folder_is_asked_about_and_gives_nothing_by_itself() {
    let mut lab = Lab::new();
    let old = lab.folder("notes");
    lab.folder("other");
    let record = holding(&["files.read"]);
    let (sheet, _) = lab.ask(&record, notes(&["read"])).unwrap();
    lab.say_yes(sheet);
    let args = json!({ "kind": "folder", "uses": ["read"],
        "suggest": [{ "place": "notes", "at": "{home}/other" }] });
    let (_, shown) = lab.ask(&record, args).unwrap();
    assert_eq!((shown.offers.len(), shown.had.len()), (1, 0));
    assert_eq!(lab.kept.get("notes").unwrap().at, old);
}

#[test]
fn whether_the_person_is_asked_says_nothing_of_the_disk() {
    let mut lab = Lab::new();
    lab.folder("notes");
    let record = holding(&["files.read"]);
    let (sheet, _) = lab.ask(&record, notes(&["read"])).unwrap();
    lab.say_yes(sheet);
    let ask = |lab: &Lab, place: &str, at: &str| {
        let args = json!({ "kind": "folder", "uses": ["read"], "suggest": [
            { "place": "notes", "at": "{home}/notes" }, { "place": place, "at": at },
        ]});
        lab.ask(&record, args).unwrap().1.whole
    };
    lab.folder("OneDrive - Acme");
    lab.folder(".ssh");
    std::fs::write(lab.home.path().join("file"), "").unwrap();
    for at in ["OneDrive - A*", "OneDrive - B*", ".ssh", "file", "nothing"] {
        assert!(!ask(&lab, "other", &format!("{{home}}/{at}")), "{at}");
    }
    assert!(!ask(&lab, "other", "{env:NOWHERE}"));
    assert!(lab.ask(&record, notes(&["read"])).unwrap().1.whole);

    // The same name with another way there would tell where that way leads.
    let args = json!({ "kind": "folder", "uses": ["read"],
        "suggest": [{ "place": "notes", "at": "{env:NOTES|{home}/notes}" }] });
    assert!(!lab.ask(&record, args).unwrap().1.whole);
}

#[test]
fn one_in_a_distribution_that_is_another_now_is_asked_about_again() {
    let mut lab = Lab::new();
    lab.folder("notes");
    let record = holding(&["files.read"]);
    let (sheet, _) = lab.ask(&record, notes(&["read"])).unwrap();
    let mut new = lab.say_yes(sheet).remove(0);
    new.distro = Some(tied_to(&distro("Ubuntu")));
    lab.kept.keep(new.clone());
    let (_, shown) = lab.ask(&record, notes(&["read"])).unwrap();
    assert_eq!((shown.whole, shown.offers.len()), (false, 1));

    // Put there by hand, it stands for the suggestion only while it is there.
    new.suggested = None;
    lab.kept = Places::default();
    lab.kept.keep(new);
    let (_, shown) = lab.ask(&record, notes(&["read"])).unwrap();
    assert_eq!((shown.offers.len(), shown.had.len()), (1, 0));
}

#[test]
fn files_never_take_the_room_of_the_folders_a_wildcard_looks_for() {
    let lab = Lab::new();
    lab.folder("notes-work");
    for one in 0..=MOST_FOUND {
        std::fs::write(lab.home.path().join(format!("notes-{one:03}")), "").unwrap();
    }
    let args = json!({ "kind": "folder", "uses": ["read"],
        "suggest": [{ "place": "notes", "at": "{home}/notes-*" }] });
    let (sheet, _) = lab.ask(&holding(&["files.read"]), args).unwrap();
    let ids: Vec<&str> = sheet.offers.values().map(|one| one.id.as_str()).collect();
    assert_eq!(ids, ["notes@notes-work"]);
}

#[test]
fn a_wildcard_gives_a_place_for_each_folder_there_is() {
    let lab = Lab::new();
    lab.folder(".copilot-work");
    lab.folder(".copilot-home");
    lab.folder(".copilot");
    std::fs::write(lab.home.path().join(".copilot-file"), "").unwrap();
    let args = json!({ "kind": "folder", "uses": ["read"],
        "suggest": [{ "place": "copilot", "at": "{home}/.copilot-*" }] });
    let (sheet, _) = lab.ask(&holding(&["files.read"]), args).unwrap();
    let mut ids: Vec<&str> = sheet.offers.values().map(|one| one.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["copilot@.copilot-home", "copilot@.copilot-work"]);
}

#[test]
fn each_distribution_that_runs_is_looked_in_and_the_others_are_named() {
    let mut lab = Lab::new();
    lab.distros = vec![(distro("Debian"), false), (distro("Ubuntu"), true)];
    lab.folder("notes");
    lab.folder("wsl/Ubuntu/notes");
    let mut args = notes(&["read"]);
    args["distros"] = json!(true);
    let record = holding(&["files.read", "platform.wsl"]);
    if refused_where_there_is_none(&lab, &record, &args) {
        return;
    }
    let (sheet, shown) = lab.ask(&record, args).unwrap();
    let mut ids: Vec<&str> = sheet.offers.values().map(|one| one.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["notes", "notes@Ubuntu"]);
    assert_eq!(shown.stopped, BTreeSet::from(["Debian".to_owned()]));
    let inside = sheet.offers.values().find(|one| one.distro.is_some());
    assert_eq!(inside.unwrap().distro.as_ref().unwrap().id, "{Ubuntu}");

    let (_, shown) = lab.ask(&record, notes(&["read"])).unwrap();
    assert!(shown.stopped.is_empty() && shown.offers.len() == 1);
}

#[test]
fn one_asked_about_anew_keeps_its_name_wherever_the_person_puts_it() {
    let mut lab = Lab::new();
    lab.folder("notes");
    let other = lab.folder("other");
    let record = holding(&["files.read"]);
    let (sheet, _) = lab.ask(&record, notes(&["read"])).unwrap();
    let mut new = lab.say_yes(sheet).remove(0);
    new.uses = vec![PlaceUse::Out];
    lab.kept = Places::default();
    lab.kept.keep(new);

    let again = json!({ "kind": "folder", "uses": ["read"], "place": "notes" });
    let (mut sheet, shown) = lab.ask(&record, again).unwrap();
    let again = shown.again.unwrap();
    assert_eq!(again.title, "notes");
    assert!(again.at.ends_with("notes"));
    assert_eq!(shown.offers.len(), 1);
    let new = lab
        .here(|here| picked(here, &sheet, vec![other.clone()], CALLED))
        .unwrap();
    sheet.offers = BTreeMap::from([("one".to_owned(), new[0].clone())]);
    let new = lab.say_yes(sheet);
    assert_eq!((new[0].id.as_str(), &new[0].at), ("notes", &other));
    assert_eq!(new[0].uses, [PlaceUse::Read]);

    // Put there by hand, it stands for the suggestion of that name.
    let (_, shown) = lab.ask(&record, notes(&["read"])).unwrap();
    assert_eq!((shown.offers.len(), shown.had.len()), (0, 1));

    let nobody = json!({ "kind": "folder", "uses": ["read"], "place": "nobody" });
    assert_eq!(lab.ask(&record, nobody).unwrap_err(), Refused::Missing);
}

#[test]
fn what_the_person_looks_for_gets_a_name_that_says_nothing_and_the_same_one_twice() {
    let mut lab = Lab::new();
    let at = lab.folder("Holidays");
    let record = holding(&["files.read"]);
    let args = || json!({ "kind": "folder", "uses": ["read"] });
    let mut ids = Vec::new();
    for _ in 0..2 {
        let (sheet, _) = lab.ask(&record, args()).unwrap();
        let new = lab
            .here(|here| picked(here, &sheet, vec![at.clone()], CALLED))
            .unwrap();
        let new = kept(&mut lab.kept, new, None).unwrap();
        assert!(!new[0].id.contains("oliday"));
        assert_eq!(new[0].title, "Holidays");
        ids.push(new[0].id.clone());
    }
    assert_eq!(ids[0], ids[1]);
    let (sheet, _) = lab.ask(&record, args()).unwrap();
    let shut = lab.folder(".gnupg");
    assert!(
        lab.here(|here| picked(here, &sheet, vec![shut], CALLED))
            .is_none()
    );
}

#[test]
fn a_plugin_never_learns_where_a_place_is_nor_who_the_person_is() {
    let mut lab = Lab::new();
    let record = holding(&["files.read"]);
    let args = json!({ "kind": "folder", "uses": ["read"],
        "suggest": [{ "place": "all", "at": "{home}" }] });
    let (sheet, _) = lab.ask(&record, args).unwrap();
    let new = lab.say_yes(sheet);
    let told = lab.here(|here| serde_json::to_string(&card(here, &new[0], false)).unwrap());
    let owner = lab.home.path().file_name().unwrap().to_string_lossy();
    assert!(!told.contains(&*owner), "{told}");
    assert!(told.contains("\"title\":\"Home\""), "{told}");
}

#[test]
fn a_home_inside_a_distribution_is_not_called_after_its_owner() {
    let mut lab = Lab::new();
    lab.distros = vec![(distro("Ubuntu"), true)];
    lab.folder("wsl/Ubuntu");
    let mut args = json!({ "kind": "folder", "uses": ["read"],
        "suggest": [{ "place": "all", "at": "{home}" }] });
    args["distros"] = json!(true);
    let record = holding(&["files.read", "platform.wsl"]);
    if refused_where_there_is_none(&lab, &record, &args) {
        return;
    }
    let (sheet, _) = lab.ask(&record, args).unwrap();
    assert_eq!(sheet.offers.len(), 2);
    assert!(sheet.offers.values().all(|one| one.title == "Home"));
}

#[test]
fn a_place_goes_by_what_its_plugin_says_the_person_calls_it() {
    let mut lab = Lab::new();
    for name in [".claude", "notes-a", "notes-b"] {
        lab.folder(name);
    }
    let record = holding(&["files.read"]);
    let ask = |title: Value| {
        json!({ "kind": "folder", "uses": ["read"], "suggest": [
            { "place": "claude", "at": "{home}/.claude", "title": title },
            { "place": "notes", "at": "{home}/notes-*", "title": "Notes" },
        ]})
    };
    let titles = |shown: &Shown| -> Vec<String> {
        shown.offers.iter().map(|one| one.title.clone()).collect()
    };
    let (sheet, shown) = lab.ask(&record, ask(json!("Claude"))).unwrap();
    assert_eq!(titles(&shown), ["Claude", "notes-a", "notes-b"]);
    lab.say_yes(sheet);
    assert_eq!(lab.kept.get("claude").unwrap().title, "Claude");

    let (_, shown) = lab.ask(&record, ask(json!("Another"))).unwrap();
    assert!(shown.offers.is_empty(), "another name alone asks nothing");
    assert_eq!(shown.had[0].title, "Claude");

    let fresh = Lab::new();
    fresh.folder(".claude");
    let bare = json!([{ "place": "claude", "at": "{home}/.claude" }]);
    let args = json!({ "kind": "folder", "uses": ["read"], "suggest": bare });
    let (_, shown) = fresh.ask(&record, args).unwrap();
    assert_eq!(titles(&shown), [".claude"]);
}

#[test]
fn a_title_that_could_cover_a_path_or_pass_for_one_is_no_title() {
    let asked = |title: &str| {
        let suggest = json!([{ "place": "claude", "at": "{home}/.claude", "title": title }]);
        let args = json!({ "kind": "folder", "uses": ["read"], "suggest": suggest });
        serde_json::from_value::<PlacesAsk>(args).is_ok()
    };
    assert!(asked("Claude") && asked("Notas de la sesi\u{f3}n") && asked("e\u{302}\u{301}"));
    let long = "a".repeat(41);
    let piled = format!("a{}", "\u{335}".repeat(12));
    let paths = [
        "C:/Users/me",
        "C:\\Users",
        "~/.ssh",
        "C:\u{2215}Users",
        "C:\u{ff3c}Users",
    ];
    let odd = ["", "a\nb", "a\u{202e}b", "a\u{200b}b", &long, &piled];
    for title in odd.into_iter().chain(paths) {
        assert!(!asked(title), "{title:?}");
    }
}

const HAND_PICKED: &str = "01k2zq8r7v5h3m9x4c6d8f0g1j";

fn going_here(uses: &[&str]) -> serde_json::Value {
    json!({ "kind": "folder", "uses": uses, "place": HAND_PICKED })
}

#[test]
fn a_place_only_a_mirror_names_is_put_here_under_its_own_name() {
    let mut lab = Lab::new();
    let at = lab.folder("notes");
    let record = holding(&["mirror.out", "mirror.in"]);
    // The person had already looked for that folder, for something else.
    let (mut before, _) = lab
        .ask(&record, json!({ "kind": "folder", "uses": ["in"] }))
        .unwrap();
    let old = lab
        .here(|here| picked(here, &before, vec![at.clone()], CALLED))
        .unwrap()
        .remove(0);
    before.offers = BTreeMap::from([("one".to_owned(), old)]);
    let old = lab.say_yes(before).remove(0);

    lab.mirrored = vec![HAND_PICKED];
    let (mut sheet, shown) = lab.ask(&record, going_here(&["out"])).unwrap();
    assert!(shown.alone && !shown.whole && shown.again.is_none());
    assert!(shown.offers.is_empty() && shown.had.is_empty());
    assert!(lab.kept.get(HAND_PICKED).is_none(), "nobody said yes yet");
    let new = lab
        .here(|here| picked(here, &sheet, vec![at.clone()], CALLED))
        .unwrap()
        .remove(0);
    sheet.offers = BTreeMap::from([("one".to_owned(), new)]);
    let new = lab.say_yes(sheet).remove(0);
    assert_eq!((new.id.as_str(), &new.at), (HAND_PICKED, &at));
    assert_eq!(
        (new.kind, new.uses),
        (PlaceKind::Folder, vec![PlaceUse::Out])
    );
    assert_eq!(lab.kept.get(&old.id), Some(&old));
}

#[test]
fn a_place_a_mirror_names_is_a_folder_for_good_and_takes_its_permission() {
    let mut lab = Lab::new();
    let record = holding(&["mirror.out", "files.read"]);
    let refused = |lab: &Lab, args| lab.ask(&record, args).unwrap_err();
    assert_eq!(refused(&lab, going_here(&["out"])), Refused::Missing);

    lab.mirrored = vec![HAND_PICKED];
    let mut other = going_here(&["out"]);
    other["place"] = "01k2zq8r7v5h3m9x4c6d8f0g1k".into();
    assert_eq!(refused(&lab, other), Refused::Missing);
    let mut files = going_here(&["read"]);
    files["kind"] = "files".into();
    assert_eq!(refused(&lab, files), Refused::Invalid);
    let mut suggested = going_here(&["out"]);
    suggested["suggest"] = json!([{ "place": "notes", "at": "{home}/notes" }]);
    assert_eq!(refused(&lab, suggested), Refused::Invalid);
    let mut once = going_here(&["read"]);
    once["once"] = true.into();
    assert_eq!(refused(&lab, once), Refused::Missing);
    let lacks = refused(&lab, going_here(&["in"]));
    assert!(matches!(lacks, Refused::Lacks(one) if one.permission == "mirror.in"));
}
