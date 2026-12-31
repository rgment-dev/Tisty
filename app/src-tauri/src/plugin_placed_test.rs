use serde_json::{Value, json};

use super::*;

fn holding(granted: &[&str]) -> Installed {
    let held: Vec<Value> = granted
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = json!({
        "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "loose", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn asking(args: Value) -> PlacesAsk {
    serde_json::from_value(args).unwrap()
}

fn none(_: &str) -> Option<PathBuf> {
    None
}

const CALLED: Called<'static> = ("Home", "Drive");

struct Lab {
    home: tempfile::TempDir,
    kept: Places,
    distros: Vec<(Registered, bool)>,
}

impl Lab {
    fn new() -> Self {
        Self {
            home: tempfile::tempdir().unwrap(),
            kept: Places::default(),
            distros: Vec::new(),
        }
    }

    fn folder(&self, name: &str) -> PathBuf {
        let at = self.home.path().join(name);
        std::fs::create_dir_all(&at).unwrap();
        at
    }

    fn here<T>(&self, look: impl FnOnce(&Here<'_>) -> T) -> T {
        let registered = || self.distros.iter().map(|(one, _)| one.clone()).collect();
        let running = || {
            let up = self.distros.iter().filter(|(_, up)| *up);
            up.map(|(one, _)| one.name.clone()).collect()
        };
        let inside = |one: &Registered| Some(self.home.path().join("wsl").join(&one.name));
        look(&Here::with(
            self.home.path().to_owned(),
            &none,
            &|at| at.ends_with("tisty"),
            standing::Linux {
                registered: &registered,
                running: &running,
                inside: &inside,
            },
        ))
    }

    fn ask(&self, record: &Installed, args: Value) -> Result<(Sheet, Shown), Refused> {
        self.here(|here| sheet(here, record, "main", asking(args), (&self.kept, CALLED)))
    }

    fn say_yes(&mut self, sheet: Sheet) -> Vec<Placed> {
        kept(&mut self.kept, sheet.offers.into_values().collect()).unwrap()
    }
}

fn notes(uses: &[&str]) -> Value {
    json!({ "kind": "folder", "uses": uses, "suggest": [{ "place": "notes", "at": "{home}/notes" }] })
}

/// Only Windows has distributions, so elsewhere asking for them is refused, whatever the plugin holds.
fn refused_where_there_is_none(lab: &Lab, record: &Installed, args: &Value) -> bool {
    let none = !holds(record, WSL);
    if none {
        let said = lab.ask(record, args.clone()).map(|_| ());
        assert!(matches!(said, Err(Refused::Lacks(one)) if one.permission == WSL));
    }
    none
}

fn distro(name: &str) -> Registered {
    Registered {
        name: name.to_owned(),
        uid: 1000,
        id: format!("{{{name}}}"),
    }
}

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
fn a_whole_drive_is_not_called_by_its_share() {
    let temp = std::env::temp_dir();
    let root = temp.ancestors().last().unwrap();
    assert_eq!(title_of(root, Path::new("/home/me"), CALLED), "Drive");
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
        let new = kept(&mut lab.kept, new).unwrap();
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
fn what_is_kept_is_read_back_and_a_file_that_does_not_read_is_never_written_over() {
    let private = tempfile::tempdir().unwrap();
    let mut lab = Lab::new();
    lab.folder("notes");
    let (sheet, _) = lab
        .ask(&holding(&["files.read"]), notes(&["read"]))
        .unwrap();
    let chosen: Vec<Placed> = sheet.offers.values().cloned().collect();
    changed(private.path(), "board", |all| kept(all, chosen.clone())).unwrap();
    lab.kept = read(private.path(), "board").unwrap();
    assert_eq!(lab.kept.get("notes"), chosen.first());
    assert_eq!(read(private.path(), "other").unwrap(), Places::default());

    std::fs::write(file(private.path(), "board"), "{ torn").unwrap();
    let again = changed(private.path(), "board", |all| kept(all, chosen));
    assert_eq!(again.unwrap_err(), Refused::Failed);
    let left = std::fs::read_to_string(file(private.path(), "board")).unwrap();
    assert_eq!(left, "{ torn");

    forget(private.path(), "board").unwrap();
    forget(private.path(), "board").unwrap();
    assert_eq!(read(private.path(), "board").unwrap(), Places::default());
}

#[test]
fn what_is_kept_goes_when_the_person_leaves_tisty() {
    let root = tempfile::tempdir().unwrap();
    let paths = tisty_core::Paths::new(root.path().join("data"), root.path().join("config"));
    let kept = file(&paths.private(), "board");
    assert_eq!(kept.parent(), Some(paths.plugin_places().as_path()));
    assert!(paths.swept_on_leaving().contains(&paths.plugin_places()));
}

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
        locked(&placing.sheets).insert("a".to_owned(), sheet.clone());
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
fn the_folders_of_before_are_kept_as_if_the_person_had_said_yes_to_them() {
    let mut lab = Lab::new();
    let private = tempfile::tempdir().unwrap();
    let record = holding(&["files.read"]);
    let notes = lab.folder("notes");
    let other = lab.folder("other");
    lab.folder(".ssh");
    let helper = lab.folder(".helper-two");
    lab.folder(".helper-one");
    let gone = lab.home.path().join("gone");
    let shut = lab.home.path().join(".ssh");
    let used = |name, at, real| Used {
        name,
        at,
        real,
        uses: &[PlaceUse::Read],
    };
    let keep = |lab: &Lab, all: &[Used<'_>]| {
        lab.here(|here| used_here(here, &record, (private.path(), CALLED), all))
    };
    let all = [
        used("notes", "{home}/notes", notes.as_path()),
        used("elsewhere", "{home}/notes", other.as_path()),
        used("gone", "{home}/gone", gone.as_path()),
        used("helper", "{home}/.helper-*", helper.as_path()),
        used("shut", "{home}/.ssh", shut.as_path()),
    ];
    let kept = keep(&lab, &all).unwrap();
    assert_eq!((kept.len(), kept[0].as_str()), (2, "notes"));
    lab.kept = read(private.path(), &record.id).unwrap();
    assert!(standing::same(&lab.kept.get(&kept[1]).unwrap().at, &helper));
    let args = json!({
        "kind": "folder", "uses": ["read"], "suggest": [{ "place": "notes", "at": "{home}/notes" }],
    });
    assert!(lab.ask(&record, args).unwrap().1.whole);

    // What stands under a name is never written over, and nothing goes past what the plugin was granted.
    assert!(keep(&lab, &all).unwrap().is_empty());
    let less = holding(&["files.pick"]);
    let refused = lab.here(|here| used_here(here, &less, (private.path(), CALLED), &all));
    assert!(matches!(refused, Err(Refused::Lacks(_))));

    let torn = file(private.path(), &record.id);
    std::fs::write(&torn, "{").unwrap();
    assert_eq!(keep(&lab, &all), Err(Refused::Failed));
    assert_eq!(std::fs::read_to_string(&torn).unwrap(), "{");
}

/// Why `files.read` is given with no question to who had `agents.import`: it reaches nothing by itself.
#[test]
fn a_permission_to_read_files_reads_none_until_a_place_is_chosen() {
    let record = holding(&["files.read", "files.pick"]);
    let none = Places::default();
    for place in ["notes", "a", "/", "C:", "~"] {
        assert_eq!(
            readable(&record, &none, &none, place),
            Err(Refused::Missing)
        );
    }
}

/// Who may keep a place without asking the person. A call of a plugin or of the window is never one of them.
const KEEP_USED: &[&str] = &["plugin_placed.rs"];

#[test]
fn no_call_of_a_plugin_nor_of_the_window_keeps_a_place_without_asking() {
    fn callers(under: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(under).unwrap() {
            let at = entry.unwrap().path();
            let name = at.file_name().unwrap().to_string_lossy().into_owned();
            if at.is_dir() {
                callers(&at, found);
            } else if name.ends_with(".rs") && !name.ends_with("_test.rs") {
                let said = std::fs::read_to_string(&at).unwrap().replace("\r\n", "\n");
                let commands = said.split("#[tauri::command").skip(1);
                for one in commands.map(|one| one.split("\n}\n").next().unwrap()) {
                    assert!(
                        !one.contains("keep_used") && !one.contains("used_here"),
                        "{name}"
                    );
                }
                if said.contains("keep_used") {
                    found.push(name);
                }
            }
        }
    }
    let mut found = Vec::new();
    callers(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    found.sort();
    assert_eq!(found, KEEP_USED);
}

#[test]
fn only_what_was_given_to_be_read_is_read_and_with_the_permission_for_it() {
    let mut lab = Lab::new();
    let at = lab.folder("notes");
    let one = |id: &str, kind, uses: &[PlaceUse]| Placed {
        id: id.to_owned(),
        title: String::new(),
        kind,
        uses: uses.to_vec(),
        at: at.clone(),
        real: at.clone(),
        suggested: None,
        distro: None,
        endings: Vec::new(),
    };
    lab.kept
        .keep(one("folder", PlaceKind::Folder, &[PlaceUse::Read]));
    lab.kept
        .keep(one("out", PlaceKind::Folder, &[PlaceUse::Out]));
    let mut once = Places::default();
    once.keep(one("file", PlaceKind::Files, &[PlaceUse::Read]));
    let read = |granted: &[&str], place: &str| {
        readable(&holding(granted), &lab.kept, &once, place).map(|one| one.id)
    };
    assert_eq!(read(&["files.read"], "folder").unwrap(), "folder");
    assert_eq!(read(&["files.pick"], "file").unwrap(), "file");
    assert!(matches!(
        read(&["files.pick"], "folder"),
        Err(Refused::Lacks(_))
    ));
    assert_eq!(read(&["files.read"], "out"), Err(Refused::Unapproved));
    assert_eq!(read(&["files.read"], "other"), Err(Refused::Missing));
}

#[test]
fn the_whole_path_is_of_what_is_in_a_place_the_plugin_may_look_in() {
    let mut lab = Lab::new();
    let folder = lab.folder("notes");
    lab.folder("notes/review");
    lab.folder("notes/.ssh");
    lab.folder("other");
    std::fs::write(folder.join("review/one.md"), "x").unwrap();
    std::fs::write(folder.join(".ssh/id_rsa"), "x").unwrap();
    std::fs::write(lab.home.path().join("other/two.md"), "x").unwrap();
    let every = holding(&["files.read", "mirror.in", "mirror.out"]);
    let (sheet, _) = lab.ask(&every, notes(&["read"])).unwrap();
    let given = lab.say_yes(sheet).remove(0);
    let at = |record: &Installed, one: &Placed, file: Option<&str>| {
        let file = file.map(|one| serde_json::from_value::<Inside>(json!(one)).unwrap());
        lab.here(|here| whereabouts(here, record, (one, false), file.as_ref()))
    };
    let whole = |at: &Path| Some(standing::shown(at));

    assert_eq!(at(&every, &given, None), whole(&folder));
    assert_eq!(
        at(&every, &given, Some("review")),
        whole(&folder.join("review"))
    );
    let file = at(&every, &given, Some("review/one.md"));
    assert_eq!(file, whole(&folder.join("review").join("one.md")));

    assert_eq!(at(&every, &given, Some("review/none.md")), None);
    assert_eq!(at(&every, &given, Some(".ssh/id_rsa")), None);
    assert_eq!(at(&holding(&["mirror.out"]), &given, None), None);
    let written = Placed {
        uses: vec![PlaceUse::Out],
        ..given.clone()
    };
    assert_eq!(at(&every, &written, None), None);
    let brought = Placed {
        uses: vec![PlaceUse::In],
        ..given.clone()
    };
    let may = holds(&every, "mirror.in");
    assert_eq!(at(&every, &brought, None), whole(&folder).filter(|_| may));

    let both = |lasting: &Placed, once: &Placed| {
        let one = |placed: &Placed| {
            let mut all = Places::default();
            all.keep(placed.clone());
            all
        };
        lab.here(|here| led_to(here, &every, (&one(lasting), &one(once)), &given.id, None))
    };
    assert_eq!(both(&written, &given), whole(&folder));
    assert_eq!(both(&given, &written), whole(&folder));
    assert_eq!(both(&written, &written), None);

    if crate::making_links::link(&lab.home.path().join("other"), &folder.join("out")) {
        assert_eq!(at(&every, &given, Some("out/two.md")), None);
    }
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(at(&every, &given, None), None);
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

#[test]
fn what_goes_takes_the_yes_to_its_mirrors_first() {
    use tisty_core::api::syncing::mirror::Grant;
    let private = tempfile::tempdir().unwrap();
    let home = private.path().join(MIRRORS);
    let here = tisty_core::machine::here().unwrap();
    let names = ["board/m", "loose:board/m", "other/m"];
    let agrees = || {
        let grant = Grant {
            said: "print".into(),
            roots: [("a".into(), "a".into()), ("b".into(), "b".into())].into(),
            ..Grant::default()
        };
        let mut book = Book::fresh(&here);
        for name in names {
            book.grant(name, Some(grant.clone()));
        }
        book.keep(&home).unwrap();
    };
    let reaches = |name: &str, place: &str| {
        let book = Book::open(&home, &here).unwrap();
        let grant = book.granted(name, "print");
        grant.is_some_and(|one| one.reaches(place, Path::new(place)))
    };

    agrees();
    taken_away(private.path(), "board", "a").unwrap();
    assert_eq!(names.map(|one| reaches(one, "a")), [false, false, true]);
    assert_eq!(names.map(|one| reaches(one, "b")), [true, true, true]);

    agrees();
    forget(private.path(), "board").unwrap();
    assert_eq!(names.map(|one| reaches(one, "b")), [false, false, true]);
    let paths = tisty_core::Paths::new("data", "config");
    assert_eq!(paths.mirrors(), paths.private().join(MIRRORS));
}

#[test]
fn what_was_said_yes_to_before_there_were_mirrors_goes_with_its_plugin_or_its_place() {
    use tisty_core::api::syncing::mirror::Grant;
    let here = tisty_core::machine::here().unwrap();
    let began = |private: &Path, name: &str| {
        let mut book = Book::open(&private.join(MIRRORS), &here).unwrap();
        let first = book.began(name, Grant::default());
        book.grant(name, Some(Grant::default()));
        book.began_at(name, "claude", "one".into());
        let reaches = (book.granted(name, "")).is_some_and(|one| one.roots.contains_key("claude"));
        (first, reaches)
    };
    let private = || tempfile::tempdir().unwrap();
    let (removed, taken, other) = (private(), private(), private());
    forget(removed.path(), "agents").unwrap();
    assert_eq!(began(removed.path(), "agents/claude-main"), (false, false));
    taken_away(taken.path(), "agents", "claude").unwrap();
    assert_eq!(began(taken.path(), "agents/claude-main"), (true, false));
    forget(other.path(), "board").unwrap();
    assert_eq!(began(other.path(), "agents/claude-main"), (true, true));
}
