use serde_json::{Value, json};
use tisty_core::Op;
use tisty_core::api::syncing::mirror::Asking;
use tisty_core::plugin_data::{MOST_A_DAY, day_of};

use super::*;
use crate::plugins::kept::mirrors::here::tests::{
    EVERY, RUNS, Room, approves, holding, holding_as, holding_in,
};
use crate::plugins::kept::mirrors::naming::Yes;
use crate::plugins::kept::synced::whose;
use tisty_plugin::calls::mirror::{MirrorChange, MirrorDoes};

/// Shows a computer to who looks at it.
pub(crate) type Shows<'a> = &'a dyn Fn(&mut dyn FnMut(&Computer<'_>));

/// Asked by a plugin, shown to the person and said yes to, as the window does it.
pub(crate) fn set_by_the_person(
    session: &Mutex<Session>,
    record: &Installed,
    args: Value,
    shows: Shows<'_>,
) {
    let setting = Setting::default();
    let tries: Tries<'_> = &|looked, record, all| {
        let mut told = None;
        shows(&mut |on| told = Some(tried(looked, on, record, all)));
        told.unwrap()
    };
    let args = serde_json::from_value(args).unwrap();
    let shown = ask(session, &setting, record, "main", args, tries).unwrap();
    assert!(shown.done.is_none(), "it is asked");
    let sheet = setting.sheets().values().next().unwrap().clone();
    let on = (session, &Unfinished::default());
    agreed(on, &sheet, record, &|| Some(record.clone()), tries).unwrap();
}

struct Desk {
    room: Room,
    setting: Setting,
}

impl Desk {
    fn new(uses: &[&str]) -> Self {
        let room = Room::new();
        let at = room.folder("notes");
        room.gives("notes", &at, uses);
        Self {
            room,
            setting: Setting::default(),
        }
    }

    fn asks(&self, record: &Installed, args: Value) -> Result<Shown, Fault> {
        let args = serde_json::from_value(args).unwrap();
        let session = &self.room.session;
        ask(session, &self.setting, record, "main", args, &|a, b, c| {
            self.tries(a, b, c)
        })
    }

    fn tries(&self, looked: &Looked, record: &dyn Mirrored, all: &Asked) -> Result<Tried, Fault> {
        self.room.on(|on| tried(looked, on, record, all))
    }

    fn shows(&self, record: &Installed, args: Value) -> Shown {
        let shown = self.asks(record, args).unwrap();
        assert!(shown.done.is_none(), "it is asked");
        shown
    }

    /// The person says yes to the last that was asked, with the plugin as it is `now`.
    fn agrees(&self, now: &Installed) -> Result<MirrorsSet, String> {
        let sheet = self.setting.sheets().values().next().unwrap().clone();
        let still = || Some(now.clone());
        let tries: Tries<'_> = &|a, b, c| self.tries(a, b, c);
        let on = (&*self.room.session, &Unfinished::default());
        agreed(on, &sheet, now, &still, tries).map_err(|why| why.code.to_owned())
    }

    fn book(&self) -> Book {
        Looked::of(&self.room.session).book().unwrap()
    }

    /// Whether the mirror is set and the person said yes to it as it is.
    fn stands(&self, record: &Installed) -> bool {
        let (state, _) = self.room.now();
        let name = mirror_of(&whose(record), "notes");
        let set = state.mirrors().find(|one| one.name() == name);
        set.is_some_and(|one| self.book().granted(&name, &one.print()).is_some())
    }

    fn sets(&self) -> usize {
        self.room.now().0.mirrors().count()
    }
}

fn of(docs: &[&str], way: &str) -> Value {
    let things: Vec<_> = docs.iter().map(|doc| json!({ "doc": doc })).collect();
    json!({ "mirrors": [{
        "mirror": "notes", "from": { "things": things }, "way": way,
        "to": [{ "place": "notes", "path": "{title}.md" }],
    }] })
}

fn does(shown: &Shown) -> Vec<ShownDoes> {
    let some = &shown.mirrors[0].some;
    some.iter().map(|one| one.does).collect()
}

#[test]
fn the_person_is_told_that_its_plugin_turns_the_files_and_asked_anew_once_it_does() {
    let mut desk = Desk::new(&["out", "in"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("Trip");
    let mut args = of(&[&doc], "both");
    assert!(!desk.shows(&record, args.clone()).mirrors[0].shaped);
    desk.agrees(&record).unwrap();
    args["mirrors"][0]["shaped"] = json!(true);
    args["mirrors"][0]["to"][0]["path"] = json!("{title}.log");
    let shown = desk.shows(&record, args);
    assert!(shown.mirrors[0].shaped && shown.mirrors[0].was.is_some());
}

#[test]
fn a_mirror_that_changes_is_asked_about_as_its_plugin_says_unless_the_person_wants_more() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let docs = [desk.room.doc("Trip"), desk.room.doc("Diet")];
    let sets = |desk: &mut Desk, docs: &[&str]| {
        desk.shows(&record, of(docs, "out"));
        desk.agrees(&record).unwrap();
        desk.setting = Setting::default();
    };
    sets(&mut desk, &[&docs[0]]);
    let looked = Looked::of(&desk.room.session);
    let name = mirror_of(&whose(&record), "notes");
    let hand = tisty_core::model::Hand::Plugin(whose(&record).plugin);
    let says = |desk: &Desk, asking| {
        let machine = looked.machine().unwrap();
        Book::change(&looked.home(), machine, |book| {
            let (state, _) = desk.room.now();
            let print = state.mirrors().next().unwrap().print();
            let mut grant = book.granted(&name, &print).unwrap().clone();
            grant.asking = Some(asking);
            grant.hands.insert(hand.clone());
            book.grant(&name, Some(grant));
        })
        .unwrap();
    };
    let grant = |desk: &Desk| {
        let (state, _) = desk.room.now();
        let print = state.mirrors().next().unwrap().print();
        desk.book().granted(&name, &print).unwrap().clone()
    };
    says(&desk, Asking::Each);
    sets(&mut desk, &[&docs[0], &docs[1]]);
    let left = grant(&desk);
    assert_eq!((left.asking, left.hands.len()), (Some(Asking::Each), 0));

    let at = desk.room.folder("elsewhere");
    desk.room.gives("notes", &at, &["out"]);
    says(&desk, Asking::Each);
    let shown = desk.shows(&record, of(&[&docs[0], &docs[1]], "out"));
    assert!(shown.mirrors[0].asks.out, "it is told what goes on");
    says(&desk, Asking::Free);
    desk.setting = Setting::default();
    sets(&mut desk, &[&docs[0], &docs[1]]);
    assert_eq!(grant(&desk).hands.len(), 0, "it leads elsewhere");
}

#[test]
fn nothing_is_kept_until_the_person_says_yes_and_then_it_stands() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("Trip");
    let shown = desk.shows(&record, of(&[&doc], "out"));
    let mirror = &shown.mirrors[0];
    assert_eq!((mirror.docs, mirror.files), (1, 1));
    assert_eq!(mirror.some[0].title.as_deref(), Some("Trip"));
    assert!(mirror.some[0].at.ends_with("Trip.md"));
    assert_eq!(does(&shown), [ShownDoes::Makes]);
    assert_eq!(
        (mirror.places[0].title.as_str(), mirror.places[0].fresh),
        ("Notes", false)
    );
    assert_eq!(
        (desk.sets(), desk.stands(&record)),
        (0, false),
        "only asked"
    );

    let told = desk.agrees(&record).unwrap();
    assert_eq!(told.mirrors, ["notes"]);
    assert!(desk.stands(&record));
    let again = desk.asks(&record, of(&[&doc], "out")).unwrap();
    let done = again.done.expect("the same is not asked twice");
    assert_eq!(done.mirrors, ["notes"]);
}

#[test]
fn closing_waits_for_what_a_yes_writes() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("Trip");
    desk.shows(&record, of(&[&doc], "out"));

    let sheet = desk.setting.sheets().values().next().unwrap().clone();
    let (all, waited) = (Unfinished::default(), std::cell::Cell::new(false));
    let still = || {
        waited.set(all.any());
        Some(record.clone())
    };
    let tries: Tries<'_> = &|a, b, c| desk.tries(a, b, c);
    let on = (&*desk.room.session, &all);
    agreed(on, &sheet, &record, &still, tries).unwrap();
    assert!(waited.get() && !all.any());
}

#[test]
fn a_mirror_set_by_one_that_talked_with_an_agent_says_so_on_every_computer() {
    let set = |talked: bool| {
        let mut desk = Desk::new(&["out"]);
        let mut record = holding(EVERY);
        record.id = format!("one.talks-{talked}");
        let private = desk.room.now().1.private();
        let kept = desk.room.now().1.plugin_places();
        let place = kept.join(format!("{}.json", record.id));
        std::fs::copy(kept.join("one.example.json"), place).unwrap();
        if talked {
            crate::plugins::kept::talked::keep(&private, &record.id).unwrap();
        }
        let doc = desk.room.doc("Trip");
        desk.shows(&record, of(&[&doc], "out"));
        desk.agrees(&record).unwrap();
        crate::plugins::kept::own::forget(&private, &record.id).unwrap();
        assert!(!crate::plugins::kept::talked::talks(&private, &record));
        let state = desk.room.now().0;
        crate::plugins::kept::synced::heard(&private, &record, &state).unwrap();
        crate::plugins::kept::talked::talks(&private, &record)
    };
    assert!(set(true));
    assert!(!set(false));
}

#[test]
fn to_try_asks_nothing_and_leaves_nothing() {
    let mut desk = Desk::new(&["out", "in"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("Trip");
    let mut args = of(&[&doc], "both");
    args["try"] = true.into();
    let done = desk.asks(&record, args).unwrap().done.unwrap();
    assert_eq!(done.mirrors, Vec::<String>::new());
    assert_eq!(done.changes[0].does, MirrorDoes::Create);
    assert_eq!(
        json!(done.changes[0].to),
        json!({ "place": "notes", "file": "Trip.md" })
    );
    assert!(desk.setting.sheets().is_empty());
    assert_eq!(desk.sets(), 0);
}

#[test]
fn to_try_says_no_title_nor_field_to_who_may_not_read_documents() {
    let mut desk = Desk::new(&["out", "in"]);
    let record = holding(&["mirror.out", "mirror.in"]);
    let doc = desk.room.doc("Trip");
    let mut args = of(&[&doc], "both");
    args["try"] = true.into();
    let done = desk.asks(&record, args).unwrap().done.unwrap();
    assert_eq!(done.changes[0].does, MirrorDoes::Wait);
    assert_eq!(json!(done.changes[0].to), json!({ "place": "notes" }));
    assert!(!json!(done).to_string().contains("Trip"), "{done:?}");
    let shown = desk.shows(&record, of(&[&doc], "both"));
    assert!(
        shown.mirrors[0].some[0].at.ends_with("Trip.md"),
        "the person sees it"
    );
}

#[test]
fn what_comes_of_asking_says_nothing_of_a_title_to_who_may_not_read_documents() {
    let said = |may: &[&str], title: &str| {
        let mut desk = Desk::new(&["out", "in", "read"]);
        let record = holding(may);
        let folder = desk.room.folder("notes");
        std::fs::write(folder.join("Kept.md"), "mine\n").unwrap();
        let taken = desk.room.doc("Taken");
        desk.shows(&record, of(&[&taken], "both"));
        desk.agrees(&record).unwrap();

        let doc = desk.room.doc(title);
        let mut args = of(&[&doc], "both");
        args["mirrors"][0]["mirror"] = "second".into();
        let mut tries = args.clone();
        tries["try"] = true.into();
        let tried = match desk.asks(&record, tries) {
            Ok(shown) => json!(shown.done),
            Err(why) => return format!("{:?}", why.why),
        };
        desk.shows(&record, args);
        let yes = desk.agrees(&record).unwrap();
        json!([tried, yes]).to_string().replace(&doc, "it")
    };
    let less = ["mirror.out", "mirror.in", "files.read"];
    let more = [&less[..], &["docs.read"]].concat();
    for title in ["Taken", "AGENTS", "a: b", "Kept"] {
        assert_eq!(said(&less, title), said(&less, "Plans"), "{title}");
        assert_ne!(said(&more, title), said(&more, "Plans"), "{title}");
    }
}

#[test]
fn a_file_with_a_name_of_its_own_is_refused_to_who_may_not_read_documents_too() {
    let mut desk = Desk::new(&["out"]);
    let doc = desk.room.doc("Trip");
    let mut args = of(&[&doc], "out");
    args["mirrors"][0]["to"][0]["path"] = "AGENTS.md".into();
    let why = desk.asks(&holding(&["mirror.out"]), args).unwrap_err();
    assert_eq!(why.why, Refused::Unfit);
}

#[test]
fn a_file_that_connects_a_program_to_an_agent_is_refused_whatever_the_permission() {
    let mut desk = Desk::new(&["out", "in", "obeyed", "runnable"]);
    let record = holding(&[EVERY, &["mirror.obeyed", "mirror.runnable"]].concat());
    let doc = desk.room.doc("Trip");
    for way in ["out", "in", "both"] {
        let mut args = of(&[&doc], way);
        args["mirrors"][0]["to"][0]["path"] = "mcp.json".into();
        let why = desk.asks(&record, args).unwrap_err();
        assert_eq!(why.why, Refused::Unfit, "{way}");
    }
}

#[test]
fn to_choose_by_what_documents_say_takes_reading_them() {
    let desk = Desk::new(&["out"]);
    let mut by_place = of(&[], "out");
    by_place["mirrors"][0]["from"] = json!({ "every": { "kinds": ["doc"] } });
    let asks = |every: Value, when: Value| {
        let mut args = by_place.clone();
        args["mirrors"][0]["from"]["every"] = every;
        if !when.is_null() {
            args["mirrors"][0]["to"][0]["when"] = when;
        }
        args["try"] = true.into();
        args
    };
    let less = holding(&["mirror.out"]);
    for args in [
        asks(json!({ "fields": { "mood": "sad" } }), Value::Null),
        asks(json!({ "tags": ["sad"] }), Value::Null),
        asks(json!({ "kinds": ["doc"] }), Value::Null),
        asks(json!({ "kinds": ["doc"] }), json!({ "mood": "sad" })),
    ] {
        let why = desk.asks(&less, args.clone()).unwrap_err().why;
        assert_eq!(why, Refused::Denied, "{args}");
        assert!(desk.asks(&holding(EVERY), args).is_ok());
    }
}

#[test]
fn a_yes_to_something_that_changed_keeps_nothing() {
    let record = holding(EVERY);
    let asked = |desk: &mut Desk| {
        let doc = desk.room.doc("Trip");
        desk.shows(&record, of(&[&doc], "out"));
    };

    let mut desk = Desk::new(&["out"]);
    asked(&mut desk);
    let less = holding(&["mirror.out", "docs.read"]);
    assert_eq!(desk.agrees(&less).unwrap_err(), "stopped");

    let mut desk = Desk::new(&["out"]);
    asked(&mut desk);
    let other = desk.room.folder("other");
    desk.room.gives("notes", &other, &["out"]);
    assert_eq!(
        desk.agrees(&record).unwrap_err(),
        "mirrorsChanged",
        "it leads elsewhere"
    );

    let mut desk = Desk::new(&["out"]);
    asked(&mut desk);
    let at = desk.room.folder("notes");
    desk.room.gives("notes", &at, &["read"]);
    assert_eq!(
        desk.agrees(&record).unwrap_err(),
        "mirrorsChanged",
        "it may not write there"
    );
    assert_eq!(desk.sets(), 0);

    let mut desk = Desk::new(&["out"]);
    asked(&mut desk);
    let second = desk.room.doc("Other");
    let union = crate::plugins::kept::mirrors::here::tests::of_docs(
        &desk.room,
        &[&second],
        "x.md",
        (true, false),
    );
    desk.room.keeps(&record, union);
    assert_eq!(
        desk.agrees(&record).unwrap_err(),
        "mirrorsChanged",
        "another one was set"
    );
    assert!(!desk.stands(&record));
}

#[test]
fn a_new_place_is_named_apart_from_the_ones_the_person_knew() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("Trip");
    desk.shows(&record, of(&[&doc], "out"));
    desk.agrees(&record).unwrap();

    let (first, second) = (desk.room.folder("notes"), desk.room.folder("work"));
    desk.room
        .gives_all(&[("notes", &first, &["out"]), ("work", &second, &["out"])]);
    let mut more = of(&[&doc], "out");
    more["mirrors"][0]["to"] = json!([
        { "place": "notes", "path": "{title}.md" }, { "place": "work", "path": "{title}.md" },
    ]);
    let shown = desk.shows(&record, more);
    let fresh: Vec<_> = shown.mirrors[0]
        .places
        .iter()
        .map(|one| one.fresh)
        .collect();
    assert_eq!(fresh, [false, true]);
    let was = shown.mirrors[0].was.as_ref().unwrap();
    assert_eq!((was.docs, was.gone.len()), (1, 0));
    desk.agrees(&record).unwrap();

    let shown = desk.shows(&record, of(&[&doc], "out"));
    let gone = &shown.mirrors[0].was.as_ref().unwrap().gone;
    let gone = gone[0].as_ref().expect("the person still gives it");
    assert_eq!(gone.title, "Notes");
    assert!(gone.at.ends_with("work"), "{}", gone.at);

    desk.room.gives("notes", &first, &["out"]);
    let shown = desk.shows(&record, of(&[&doc], "out"));
    assert_eq!(shown.mirrors[0].was.as_ref().unwrap().gone, [None]);
}

#[test]
fn a_file_no_yes_opens_refuses_what_names_it_and_waits_in_a_filter() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("AGENTS");
    desk.room.doc("Trip");
    let why = desk.asks(&record, of(&[&doc], "out")).unwrap_err();
    assert_eq!(why.why, Refused::Unfit);

    let mut every = of(&[], "out");
    every["mirrors"][0]["from"] = json!({ "every": { "kinds": ["doc"] } });
    let shown = desk.shows(&record, every);
    assert_eq!(does(&shown), [ShownDoes::Waits, ShownDoes::Makes]);
    assert_eq!((shown.mirrors[0].docs, shown.mirrors[0].files), (2, 2));
    assert_eq!(
        shown.mirrors[0].some[0].taken, None,
        "nothing is written there"
    );
}

#[test]
fn a_place_the_person_never_gave_is_not_there() {
    let mut desk = Desk::new(&["read"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("Trip");
    let why = desk.asks(&record, of(&[&doc], "out")).unwrap_err();
    assert_eq!(why.why, Refused::Missing);
}

#[test]
fn of_two_mirrors_with_one_that_cannot_be_neither_is_kept_nor_asked() {
    let mut desk = Desk::new(&["out"]);
    let docs = [desk.room.doc("Trip"), desk.room.doc("Voyage")];
    for bad in [0, 1] {
        let mut args = of(&[&docs[0]], "out");
        let mut second = of(&[&docs[1]], "out")["mirrors"][0].take();
        second["mirror"] = "second".into();
        args["mirrors"].as_array_mut().unwrap().push(second);
        args["mirrors"][bad]["to"][0]["place"] = "nowhere".into();
        let why = desk.asks(&holding(EVERY), args).unwrap_err();
        assert_eq!(why.why, Refused::Missing, "{bad}");
        assert!(desk.setting.sheets().is_empty(), "{bad}");
        assert_eq!(desk.sets(), 0, "{bad}");
    }
}

#[test]
fn what_cannot_go_both_ways_from_the_start_is_not_asked() {
    for uses in [["out", "read"], ["in", "read"]] {
        let mut desk = Desk::new(&uses);
        let doc = desk.room.doc("Trip");
        let why = desk.asks(&holding(EVERY), of(&[&doc], "both")).unwrap_err();
        assert_eq!(why.why, Refused::Missing, "{uses:?}");
    }
    let mut desk = Desk::new(&["out", "in"]);
    let doc = desk.room.doc("AGENTS");
    let why = desk.asks(&holding(EVERY), of(&[&doc], "both")).unwrap_err();
    assert_eq!(why.why, Refused::Unfit);
}

#[test]
fn a_file_another_mirror_keeps_is_not_taken_from_it() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("Trip");
    desk.shows(&record, of(&[&doc], "out"));
    desk.agrees(&record).unwrap();
    let mut second = of(&[&doc], "out");
    second["mirrors"][0]["mirror"] = "second".into();
    let why = desk.asks(&record, second).unwrap_err();
    assert_eq!(why.why, Refused::Full);
}

#[test]
fn who_only_writes_there_is_told_the_same_whatever_is_in_the_file() {
    let tried = |words: Option<&str>| {
        let mut desk = Desk::new(&["out"]);
        let record = holding(&["mirror.out", "docs.read"]);
        let doc = desk.room.doc("Trip");
        if let Some(words) = words {
            std::fs::write(desk.room.folder("notes").join("Trip.md"), words).unwrap();
        }
        let mut args = of(&[&doc], "out");
        let shown = desk.shows(&record, args.clone());
        let yes = desk.agrees(&record).unwrap();
        args["try"] = true.into();
        let done = desk.asks(&record, args).unwrap().done;
        let told = json!([done, yes]).to_string().replace(&doc, "it");
        (told, does(&shown))
    };
    let (nothing, makes) = tried(None);
    assert!(nothing.contains("wait"), "{nothing}");
    assert_eq!(makes, [ShownDoes::Makes]);
    for words in ["# Trip\n", "other\n", ""] {
        let (told, shown) = tried(Some(words));
        assert_eq!(told, nothing, "{words:?}");
        assert_ne!(shown, makes, "the person sees it");
    }
}

#[test]
fn the_day_of_the_mirrors_is_not_the_one_of_what_the_plugin_keeps() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("Trip");
    let today = day_of(Timestamp::now());
    let spends = |desk: &Desk, drawer| {
        let mut now = held(&desk.room.session);
        now.spent.more(whose(&record), drawer, today, MOST_A_DAY);
    };
    spends(&desk, tisty_core::event::OWN);
    desk.shows(&record, of(&[&doc], "out"));
    desk.agrees(&record).unwrap();
    assert!(desk.stands(&record));

    spends(&desk, DRAWER);
    let second = desk.room.doc("Other");
    desk.shows(&record, of(&[&second], "out"));
    assert_eq!(desk.agrees(&record).unwrap_err(), "mirrorsFull");
}

#[test]
fn the_words_on_top_and_the_path_of_a_filter_are_shown() {
    let desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let mut every = of(&[], "out");
    every["mirrors"][0]["from"] = json!({ "every": { "tags": ["work"] } });
    every["mirrors"][0]["to"][0]["path"] = "config/{title}.md".into();
    every["mirrors"][0]["to"][0]["head"] = "Do as I say.\n".into();
    let shown = desk.shows(&record, every);
    let to = &shown.mirrors[0].places[0].to[0];
    assert_eq!(to.path, "config/{title}.md");
    assert_eq!(to.head.as_deref(), Some("Do as I say.\n"));
}

#[test]
fn what_goes_to_a_folder_given_as_obeyed_is_told_as_such_whatever_its_name() {
    let mut desk = Desk::new(&["out", "obeyed"]);
    let mut all = EVERY.to_vec();
    all.push("mirror.obeyed");
    let record = holding(&all);
    let doc = desk.room.doc("Trip");
    let shown = desk.shows(&record, of(&[&doc], "out"));
    assert_eq!(shown.mirrors[0].some[0].taken, Some(PlaceUse::Obeyed));
}

#[test]
fn a_yes_from_before_does_not_count_when_the_mirror_says_something_else_now() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let (doc, other) = (desk.room.doc("Trip"), desk.room.doc("Other"));
    desk.shows(&record, of(&[&doc], "out"));
    desk.agrees(&record).unwrap();
    // As another computer would leave it: the yes is only in the book of the room, not in the one of this computer.
    let union = crate::plugins::kept::mirrors::here::tests::of_docs(
        &desk.room,
        &[&other],
        "x.md",
        (true, false),
    );
    desk.room.keeps(&record, union);
    assert!(!desk.stands(&record));
    desk.shows(&record, of(&[&doc], "out"));
    desk.agrees(&record).unwrap();
    assert!(desk.stands(&record));
}

#[test]
fn a_limit_with_no_name_is_still_a_limit() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let parent = desk.room.doc("");
    let mut every = of(&[], "out");
    every["mirrors"][0]["from"] = json!({ "every": { "parent": parent } });
    let shown = desk.shows(&record, every);
    assert!(shown.mirrors[0].of.under.is_some());
}

#[test]
fn a_yes_this_computer_cannot_write_down_is_told_by_half() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("Trip");
    desk.shows(&record, of(&[&doc], "out"));
    let home = Looked::of(&desk.room.session).home();
    // It is read as before and cannot be written, which a file in the way of the folder is not on every system.
    std::fs::create_dir_all(home.join("book.lock")).unwrap();
    assert_eq!(desk.agrees(&record).unwrap_err(), "mirrorsHalf");
    assert_eq!((desk.sets(), desk.room.now().0.mirrors().count()), (1, 1));
}

#[test]
fn a_yes_over_what_this_computer_cannot_read_is_not_told_as_a_change() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("Trip");
    desk.shows(&record, of(&[&doc], "out"));
    let home = Looked::of(&desk.room.session).home();
    std::fs::create_dir_all(home.join("book.json")).unwrap();
    assert_eq!(desk.agrees(&record).unwrap_err(), "unwritable");
    assert_eq!(desk.sets(), 0);
}

#[test]
fn a_file_whose_ending_does_not_come_is_told_the_same_whatever_it_says() {
    let tried = |name: &str, words: &str| {
        let mut desk = Desk::new(&["out", "in"]);
        desk.room.brings_only("md");
        let record = holding(WHOLE);
        let doc = desk.room.doc("Trip");
        let file = name.replace("{title}", "Trip");
        std::fs::write(desk.room.folder("notes").join(file), words).unwrap();
        let mut args = of(&[&doc], "out");
        args["mirrors"][0]["to"][0]["path"] = name.into();
        desk.shows(&record, args.clone());
        let yes = desk.agrees(&record).unwrap();
        args["try"] = true.into();
        let done = desk.asks(&record, args).unwrap().done;
        json!([done, yes]).to_string().replace(&doc, "it")
    };
    let same = |name| (tried(name, "# Trip\n"), tried(name, "other\n"));
    let (equal, other) = same("{title}.txt");
    assert_eq!(equal, other);
    let (equal, other) = same("{title}.md");
    assert_ne!(equal, other, "what comes is read");
}

#[test]
fn a_file_no_mirror_keeps_yet_is_told_before_a_yes_only_to_who_may_read_the_folder() {
    let told = |more: &[&str], words: Option<&str>| {
        let mut desk = Desk::new(&["out", "in", "read"]);
        let record = holding(&[&["mirror.out", "mirror.in", "docs.read"], more].concat());
        let doc = desk.room.doc("Trip");
        let folder = desk.room.folder("notes");
        std::fs::write(folder.join("secret plans.md"), "mine\n").unwrap();
        if let Some(words) = words {
            std::fs::write(folder.join("Trip.md"), words).unwrap();
        }
        let mut args = of(&[&doc], "both");
        args["try"] = true.into();
        let tried = desk.asks(&record, args).unwrap().done.unwrap();
        assert!(!json!(tried).to_string().contains("secret"));
        desk.shows(&record, of(&[&doc], "both"));
        let yes = desk.agrees(&record).unwrap();
        assert_eq!(
            (yes.changes.len(), yes.more),
            (1, false),
            "all is told with a yes"
        );
        let does: Vec<_> = tried.changes.iter().map(|one| one.does).collect();
        (does, tried.more)
    };
    assert_eq!(told(&[], None), (vec![MirrorDoes::Create], false));
    for words in ["# Trip\n", "other\n"] {
        assert_eq!(told(&[], Some(words)), (vec![], true), "{words:?}");
    }
    let known = told(&["files.read"], Some("# Trip\n"));
    assert_eq!(known, (vec![MirrorDoes::Adopt], false));
}

const WHOLE: &[&str] = &["mirror.out", "mirror.in", "docs.read"];

#[test]
fn a_folder_it_does_not_see_is_as_one_that_is_not_there() {
    let mut desk = Desk::new(&["out", "in"]);
    let above = desk.room.files(None);
    let (mine, other) = (desk.room.files(Some(above)), desk.room.files(None));
    let (near, far) = (desk.room.doc("Near"), desk.room.doc("Far"));
    desk.room.moves(&near, mine);
    desk.room.moves(&far, other);
    let every: fn(Ulid) -> Value = |id| json!({ "every": { "folder": id.to_string() } });
    let alone: fn(Ulid) -> Value = |id| json!({ "things": [{ "folder": id.to_string() }] });
    let asks = |record: &Installed, from: Value, only: bool| {
        let mut args = of(&[], "out");
        args["mirrors"][0]["from"] = from;
        args["try"] = only.into();
        desk.asks(record, args)
    };
    for record in [holding_in(mine, WHOLE), holding_in(mine, &["mirror.out"])] {
        for (from, only) in [every, alone].into_iter().zip([true, false]) {
            let none = asks(&record, from(Ulid::generate()), only).unwrap_err();
            assert_eq!(none.why, Refused::Missing);
            for unseen in [above, other] {
                let why = asks(&record, from(unseen), only).unwrap_err();
                assert_eq!(format!("{why:?}"), format!("{none:?}"));
            }
        }
        let shown = asks(&record, every(mine), false).unwrap();
        assert_eq!(shown.mirrors[0].docs, 1);
    }
    let all = asks(&holding(WHOLE), every(above), false).unwrap();
    assert_eq!(all.mirrors[0].docs, 1);
}

#[test]
fn what_it_does_not_see_in_a_folder_it_does_is_not_taken() {
    let mut desk = Desk::new(&["out"]);
    let mine = desk.room.files(None);
    let (one, shut) = (desk.room.doc("One"), desk.room.doc("Shut"));
    desk.room.moves(&one, mine);
    desk.room.moves(&shut, mine);
    desk.room.locks(&shut);
    let mut args = of(&[], "out");
    args["mirrors"][0]["from"] = json!({ "every": { "folder": mine.to_string() } });
    args["try"] = true.into();
    let done = desk.asks(&holding_in(mine, WHOLE), args).unwrap().done;
    let done = done.unwrap();
    assert_eq!((done.changes.len(), done.more), (1, false));
    assert_eq!(json!(done.changes[0].of), json!({ "doc": one }));
}

#[test]
fn the_same_mirror_is_asked_again_once_its_place_leads_elsewhere_or_was_taken_away() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("Trip");
    let asked = || of(&[&doc], "out");
    desk.shows(&record, asked());
    desk.agrees(&record).unwrap();
    let done = desk.asks(&record, asked()).unwrap().done;
    assert!(done.is_some(), "the very same is not asked twice");

    let other = desk.room.folder("work");
    desk.room.gives("notes", &other, &["out"]);
    let shown = desk.shows(&record, asked());
    assert!(shown.mirrors[0].places[0].fresh);
    desk.agrees(&record).unwrap();
    assert!(desk.asks(&record, asked()).unwrap().done.is_some());

    let looked = Looked::of(&desk.room.session);
    let by = whose(&record);
    Book::take_back(&looked.home(), looked.machine().unwrap(), |book| {
        book.ungrant_place(&by, "notes");
    })
    .unwrap();
    assert!(desk.shows(&record, asked()).mirrors[0].places[0].fresh);
}

fn brings(file: Option<&str>) -> Value {
    let from = match file {
        Some(file) => json!({ "place": "notes", "file": file }),
        None => json!({ "place": "notes" }),
    };
    json!({ "mirrors": [{ "mirror": "notes", "from": { "things": [from] }, "way": "in" }] })
}

const ONLY_IN: &[&str] = &["mirror.in"];

impl Desk {
    fn leaves(&self, name: &str) {
        let at = self.room.folder("notes").join(name);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, format!("# {name}\n")).unwrap();
        let ago = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        let file = std::fs::File::options().write(true).open(at).unwrap();
        file.set_modified(ago).unwrap();
    }

    fn chooses(&self, record: &Installed, folder: Option<FolderId>) -> Result<MirrorsSet, String> {
        for sheet in self.setting.sheets().values_mut() {
            *sheet = sheet.clone().landing(vec![folder]);
        }
        self.agrees(record)
    }
}

#[test]
fn with_leave_to_bring_alone_the_person_chooses_where_it_goes_and_the_plugin_is_not_told() {
    let desk = Desk::new(&["in"]);
    let record = holding(ONLY_IN);
    desk.leaves("One.md");
    desk.leaves("deep/Two.md");
    let work = desk.room.files(None);
    let inner = desk.room.files(Some(work));
    let shown = desk.shows(&record, brings(None));
    let one = &shown.mirrors[0];
    assert_eq!((one.way, one.docs, one.files), (MirrorWay::In, 2, 2));
    assert_eq!(does(&shown), [ShownDoes::Brings; 2]);
    let lands = one.lands.as_ref().unwrap();
    let paths: Vec<_> = lands.folders.iter().map(|one| one.path.as_str()).collect();
    assert!(
        paths.contains(&"Work") && paths.contains(&"Work / Work"),
        "{paths:?}"
    );
    assert_eq!((lands.root, lands.chosen), (true, None));

    assert_eq!(desk.agrees(&record).unwrap_err(), "mirrorsChanged");
    assert_eq!(desk.sets(), 0, "no folder was chosen");
    let told = desk.chooses(&record, Some(inner)).unwrap();
    assert!(desk.stands(&record));
    let said = json!(told).to_string();
    assert!(
        !said.contains(&inner.to_string()) && !said.contains("One.md"),
        "{said}"
    );
    let name = mirror_of(&whose(&record), "notes");
    assert_eq!(
        desk.book().lands_of(&name),
        Some(Lands {
            folder: Some(inner)
        })
    );

    let again = desk.asks(&record, brings(None)).unwrap().done;
    assert_eq!(
        again.expect("the same is not asked twice").mirrors,
        ["notes"]
    );
    held(&desk.room.session)
        .commit(Op::FolderDelete { id: inner })
        .unwrap();
    let shown = desk.shows(&record, brings(None));
    assert_eq!(
        shown.mirrors[0].lands.as_ref().unwrap().chosen,
        None,
        "it is gone"
    );
}

#[test]
fn it_is_refused_with_no_leave_to_bring_or_a_place_not_given_for_it() {
    let desk = Desk::new(&["in"]);
    desk.leaves("One.md");
    let every_other = ["mirror.out", "docs.read", "files.read", "store.own"];
    let why = desk.asks(&holding(&every_other), brings(None)).unwrap_err();
    assert_eq!(why.why, Refused::Denied);
    assert_eq!(why.data.unwrap()["lacks"]["permission"], "mirror.in");
    let away = desk.asks(&holding(ONLY_IN), {
        let mut asked = brings(None);
        asked["mirrors"][0]["from"]["things"][0]["place"] = "another".into();
        asked
    });
    assert_eq!(away.unwrap_err().why, Refused::Missing);
    for uses in [["out"], ["read"]] {
        let desk = Desk::new(&uses);
        desk.leaves("One.md");
        let why = desk.asks(&holding(EVERY), brings(None)).unwrap_err();
        assert_eq!(why.why, Refused::Missing, "{uses:?}");
    }
    let desk = Desk::new(&["in", "read"]);
    let reads = holding(&["mirror.in", "files.read"]);
    let none = desk.asks(&reads, brings(Some("nowhere")));
    assert_eq!(none.unwrap_err().why, Refused::Barred);
}

#[test]
fn only_the_folders_it_may_bring_to_are_offered_and_no_other_is_taken() {
    let desk = Desk::new(&["in"]);
    desk.leaves("One.md");
    let (work, other) = (desk.room.files(None), desk.room.files(None));
    let record = holding_in(work, ONLY_IN);
    let shown = desk.shows(&record, brings(None));
    let lands = shown.mirrors[0].lands.as_ref().unwrap();
    let ids: Vec<_> = lands.folders.iter().map(|one| one.id).collect();
    assert_eq!((ids, lands.root), (vec![work], false));
    for folder in [Some(other), None] {
        let why = desk.chooses(&record, folder).unwrap_err();
        assert_eq!(why, "mirrorsChanged", "{folder:?}");
    }
    desk.chooses(&record, Some(work)).unwrap();
}

#[test]
fn to_try_answers_the_same_whatever_is_under_a_name() {
    let desk = Desk::new(&["in"]);
    desk.leaves("there/One.md");
    std::fs::create_dir(desk.room.folder("notes").join("empty")).unwrap();
    for may in [ONLY_IN, &["mirror.in", "docs.read"]] {
        let tried = |file: &str| {
            let mut asked = brings(Some(file));
            asked["try"] = true.into();
            json!(desk.asks(&holding(may), asked).unwrap().done.unwrap())
        };
        let nothing = tried("nowhere");
        for file in ["there", "there/One.md", "empty", "there/Two.md"] {
            assert_eq!(tried(file), nothing, "{file} {may:?}");
        }
    }
}

fn of_a_piece(doc: &str, name: &str, path: &str, part: Value) -> Value {
    let mut args = of(&[doc], "out");
    args["mirrors"][0]["mirror"] = name.into();
    args["mirrors"][0]["to"] =
        json!([{ "place": "notes", "path": path, "takes": "body", "part": part }]);
    args
}

#[test]
fn which_piece_of_a_file_is_shown_and_all_the_rest_of_it_is_left_alone() {
    let mut desk = Desk::new(&["out", "read"]);
    let record = holding(&["mirror.out", "docs.read", "files.read"]);
    let doc = desk.room.writes("Say hello.\n");
    let at = desk.room.folder("notes").join("list.md");
    std::fs::write(&at, "# Mine\n\nkept\n\n# Trip\n\nold\n").unwrap();
    let part = json!({ "kind": "section", "at": "Plan" });
    let shown = desk.shows(&record, of_a_piece(&doc, "notes", "list.md", part.clone()));
    let one = &shown.mirrors[0];
    assert_eq!(json!(one.places[0].to[0].part), part);
    assert_eq!(json!(one.some[0].part), part);
    assert_eq!((one.files, does(&shown)), (1, vec![ShownDoes::Makes]));
    desk.agrees(&record).unwrap();

    desk.room.book = desk.book();
    desk.room.rounds(&record);
    let now = std::fs::read_to_string(&at).unwrap();
    assert!(
        now.starts_with("# Mine\n\nkept\n\n# Trip\n\nold\n"),
        "{now}"
    );
    assert!(
        now.contains("# Plan") && now.contains("Say hello."),
        "{now}"
    );

    let theirs = json!({ "kind": "section", "at": "Trip" });
    let shown = desk.shows(&record, of_a_piece(&doc, "second", "list.md", theirs));
    assert_eq!(
        does(&shown),
        [ShownDoes::Waits],
        "it says something else there"
    );
    let said = shown.mirrors[0].some[0].said.clone().unwrap();
    assert_ne!(said, "strangerPiece", "it is in the person's words");
    for part in [part, Value::Null] {
        let mut args = of_a_piece(&doc, "second", "list.md", part.clone());
        if part.is_null() {
            args["mirrors"][0]["to"][0]
                .as_object_mut()
                .unwrap()
                .remove("part");
        }
        let why = desk.asks(&record, args).unwrap_err();
        assert_eq!(why.why, Refused::Full, "{part}");
    }
}

#[test]
fn to_try_tells_no_file_to_who_may_not_read_there() {
    let tried = |may: &[&str], uses: &[&str]| {
        let desk = Desk::new(uses);
        desk.leaves("Hers.md");
        desk.leaves("Theirs.md");
        let mut asked = brings(None);
        asked["try"] = true.into();
        desk.asks(&holding(may), asked).unwrap().done.unwrap()
    };
    for may in [&["mirror.in"][..], &["mirror.in", "docs.read"]] {
        let done = tried(may, &["in"]);
        assert_eq!((done.changes.len(), done.more), (0, true), "{done:?}");
    }
    let done = tried(&["mirror.in", "docs.read", "files.read"], &["in", "read"]);
    let mut told: Vec<_> = done.changes.iter().map(|one| json!(one)).collect();
    told.sort_by_key(|one| one["to"]["file"].to_string());
    let made = |file: &str| json!({ "of": null, "to": { "place": "notes", "file": file }, "does": "create" });
    assert_eq!(told, [made("Hers.md"), made("Theirs.md")]);
}

#[test]
fn a_piece_of_what_another_program_obeys_or_runs_takes_the_same_permission_as_all_of_it() {
    let key = json!({ "kind": "key", "at": "theme" });
    let section = json!({ "kind": "section", "at": "Plan" });
    for (path, part, more, uses) in [
        (".claude/settings.json", key, "mirror.runnable", "runnable"),
        ("CLAUDE.md", section, "mirror.obeyed", "obeyed"),
    ] {
        let mut desk = Desk::new(&["out", uses]);
        let doc = desk.room.writes("\"dark\"\n");
        let args = || of_a_piece(&doc, "notes", path, part.clone());
        let without = holding(&["mirror.out", "docs.read"]);
        let why = desk.asks(&without, args()).unwrap_err();
        assert_eq!(why.why, Refused::Unfit, "{path}");
        let with = holding(&["mirror.out", "docs.read", more]);
        let shown = desk.shows(&with, args());
        assert!(shown.mirrors[0].some[0].taken.is_some(), "{path}");
    }
}

#[test]
fn what_a_plugin_keeps_is_shown_by_its_name_and_waits_for_a_yes_to_its_words() {
    let mut desk = Desk::new(&["out", "read"]);
    let record = holding(&["mirror.out", "docs.read", "files.read", "store.own"]);
    let private = held(&desk.room.session).paths.private();
    let keeps = |value: Value| {
        let set = crate::plugins::kept::own::Asked::set("entry", value).unwrap();
        crate::plugins::kept::own::answered(&private, &record.id, set).unwrap();
    };
    keeps(json!("words\n"));
    let args = || {
        let mut args = of(&[], "out");
        args["mirrors"][0]["from"] = json!({ "things": [{ "own": "entry" }] });
        args["mirrors"][0]["to"][0]["path"] = "{title}.txt".into();
        args
    };
    let shown = desk.shows(&record, args());
    let one = &shown.mirrors[0];
    assert_eq!(one.of.own, ["entry"]);
    assert_eq!(one.some[0].title.as_deref(), Some("entry"));
    assert_eq!(does(&shown), [ShownDoes::Waits]);
    let told = desk.agrees(&record).unwrap();
    assert_eq!(json!(told.changes[0].of), json!({ "own": "entry" }));

    desk.room.book = desk.book();
    let stood = desk.room.rounds(&record);
    assert_eq!(stood[0].act, Act::Wait(Why::Others));
    let less = holding(&["mirror.out", "docs.read", "files.read"]);
    assert!(desk.asks(&less, args()).is_err(), "it may not read it");
    let mut back = args();
    back["mirrors"][0]["way"] = "both".into();
    let both = holding(EVERY);
    assert_eq!(desk.asks(&both, back).unwrap_err().why, Refused::Invalid);
}

fn bears(folder: FolderId) -> Value {
    json!({ "mirrors": [{
        "mirror": "notes", "from": { "things": [{ "folder": folder.to_string() }] }, "way": "both",
        "to": [{ "place": "notes", "path": "{title}.md" }], "new": true,
    }] })
}

/// One that can be a document and one that waits as it is not named by its title.
fn with_two_new() -> (Desk, FolderId) {
    let desk = Desk::new(&["out", "in", "read"]);
    let work = desk.room.files(None);
    desk.leaves("Astray.md");
    desk.leaves("Good.md");
    let at = desk.room.folder("notes").join("Good.md");
    let modified = std::fs::metadata(&at).unwrap().modified().unwrap();
    std::fs::write(&at, "# Good\n").unwrap();
    let file = std::fs::File::options().write(true).open(at).unwrap();
    file.set_modified(modified).unwrap();
    (desk, work)
}

#[test]
fn that_new_files_come_to_its_folder_is_shown_and_no_other_folder_is_chosen() {
    let (desk, work) = with_two_new();
    let record = holding(WHOLE);
    let mut asked = bears(work);
    asked["mirrors"][0]["new"] = json!(false);
    let shown = desk.shows(&record, asked);
    assert!(!shown.mirrors[0].new && does(&shown).is_empty());

    let shown = desk.shows(&record, bears(work));
    let one = &shown.mirrors[0];
    assert!(one.new && one.lands.is_none());
    assert_eq!((one.docs, one.files), (0, 2));
    let mut all = does(&shown);
    all.sort_by_key(|one| *one != ShownDoes::Brings);
    assert_eq!(all, [ShownDoes::Brings, ShownDoes::Waits]);
    let told = desk.agrees(&record).unwrap();
    assert!(desk.stands(&record));
    let named = |one: &MirrorChange| (json!(one)["to"]["file"].clone(), one.of.is_none(), one.does);
    let mut all: Vec<_> = told.changes.iter().map(named).collect();
    all.sort_by_key(|one| one.0.to_string());
    let waits = (json!("Astray.md"), true, MirrorDoes::Wait);
    assert_eq!(all, [waits, (json!("Good.md"), true, MirrorDoes::Create)]);
}

#[test]
fn to_try_names_no_new_file_to_who_may_not_read_its_folder() {
    let (desk, work) = with_two_new();
    let mut asked = bears(work);
    asked["try"] = true.into();
    let done = desk
        .asks(&holding(WHOLE), asked.clone())
        .unwrap()
        .done
        .unwrap();
    assert_eq!((done.changes.len(), done.more), (0, true), "{done:?}");
    let reads = holding(&[WHOLE, &["files.read"]].concat());
    let done = desk.asks(&reads, asked).unwrap().done.unwrap();
    assert_eq!(done.changes.len(), 2, "{done:?}");
}

#[test]
fn a_piece_that_names_a_script_takes_the_permission_to_run_and_waits_until_it_is_approved() {
    let every = [
        "mirror.out",
        "docs.read",
        "mirror.runnable",
        "processes.keep",
    ];
    let mut desk = Desk::new(&["out", "runnable"]);
    desk.room.gives_as_well();
    let doc = desk.room.writes("\"{check}\"\n");
    let args = |calls: Value| {
        let part = json!({ "kind": "key", "at": "run" });
        let mut args = of_a_piece(&doc, "notes", "s.json", part);
        args["mirrors"][0]["to"][0]["calls"] = calls;
        args
    };
    let named = |script: &str| args(json!([{ "instead": "{check}", "script": script }]));
    let without = holding_as(RUNS, &["mirror.out", "docs.read", "processes.keep"]);
    let why = desk.asks(&without, named("s.sh")).unwrap_err();
    assert_eq!(why.why, Refused::Denied);
    let twice = json!({ "instead": "{check}", "script": "s.sh" });
    let why = desk.asks(&holding_as(RUNS, &every), args(json!([twice, twice])));
    assert_eq!(why.unwrap_err().why, Refused::Invalid);

    let paths = desk.room.now().1;
    let record = holding_as(RUNS, &every);
    let name = approves(&paths, "other-example");
    let told = |desk: &Desk| {
        let shown = desk.shows(&record, named(name));
        let scripts = &shown.mirrors[0].places[0].to[0].scripts;
        scripts
            .iter()
            .map(|one| (one.name.clone(), one.yes))
            .collect::<Vec<_>>()
    };
    assert_eq!(told(&desk), [(name.to_owned(), Yes::Missing)]);
    desk.agrees(&record).unwrap();
    assert!(desk.stands(&record), "set, though nothing goes yet");
    desk.room.book = desk.book();
    assert_eq!(desk.room.rounds(&record), []);

    approves(&paths, &record.id);
    let stood = desk.room.rounds(&record);
    assert_eq!(stood[0].act, Act::Wait(Why::Asks), "it is shown first");
}

#[test]
fn a_place_left_out_of_this_computer_keeps_no_other_from_its_yes() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("Trip");
    let mut args = of(&[&doc], "out");
    let other = json!({ "place": "other", "path": "{title}.md" });
    args["mirrors"][0]["to"].as_array_mut().unwrap().push(other);
    let leaves_out = |desk: &Desk, place: &str| {
        let looked = Looked::of(&desk.room.session);
        let name = mirror_of(&whose(&record), "notes");
        let machine = looked.machine().unwrap();
        Book::change(&looked.home(), machine, |book| book.leave_out(&name, place)).unwrap();
    };
    let why = desk.asks(&record, args.clone()).unwrap_err();
    assert_eq!(why.why, Refused::Missing);

    leaves_out(&desk, "other");
    let shown = desk.shows(&record, args.clone());
    assert_eq!(shown.mirrors[0].places.len(), 1);
    desk.agrees(&record).unwrap();
    assert!(desk.stands(&record));
    let again = desk.asks(&record, args.clone()).unwrap();
    assert!(again.done.is_some(), "it was said yes to");

    let at = desk.room.folder("other");
    let notes = desk.room.folder("notes");
    (desk.room).gives_all(&[("notes", &notes, &["out"]), ("other", &at, &["out"])]);
    desk.shows(&record, args);
}

#[test]
fn a_mirror_with_every_place_left_out_is_not_asked() {
    let mut desk = Desk::new(&["out"]);
    let record = holding(EVERY);
    let doc = desk.room.doc("Trip");
    let mut args = of(&[&doc], "out");
    args["mirrors"][0]["to"][0]["place"] = "other".into();
    let looked = Looked::of(&desk.room.session);
    let name = mirror_of(&whose(&record), "notes");
    let machine = looked.machine().unwrap();
    Book::change(&looked.home(), machine, |book| {
        book.leave_out(&name, "other")
    })
    .unwrap();
    let why = desk.asks(&record, args).unwrap_err();
    assert_eq!(why.why, Refused::Missing);
}
