use tisty_core::api::sharing::veiled::{holds_a_mark, unnumbered};
use tisty_core::event::{DocAdd, Filed, FolderAdd, Said};
use tisty_core::{Op, Paths};
use tisty_markdown::front;
use tisty_plugin::bridge::Method;
use tisty_plugin::manifest::{Reach, Root};
use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::super::returned::returns;
use tisty_plugin::record::Installed;

use super::*;
use crate::housed::Housed;
use crate::plugins::door::pass::again;
use crate::plugins::door::pass::testing::passing;
use crate::plugins::running::history_kept::{heard, left};

const WHO: &str = "scribe";
const UNO: &str = "# Acta\n\nuno\n";
const DOS: &str = "# Acta\n\ndos\n";
const TRES: &str = "# Acta\n\ntres\n";
const DIARY_UNO: &str = "---\ndiary: on\n---\n\nquerido uno\n";
const TOKEN: &str = "ghp_1234567890abcdefghijklmnopqrstuvwx";

fn may_return(now: &Session, who: &Installed, doc: &str) -> bool {
    again(who)(Method::named(RESTORE).unwrap()).is_ok_and(|pass| returns(now, &pass, doc))
}

pub(in crate::plugins::calls::history) struct Room {
    pub(in crate::plugins::calls::history) session: Housed<Mutex<Session>>,
}

pub(in crate::plugins::calls::history) struct Page {
    pub(in crate::plugins::calls::history) id: Ulid,
    pub(in crate::plugins::calls::history) file: String,
}

pub(in crate::plugins::calls::history) fn room() -> Room {
    let session = Housed::new(|at| {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        let mut session = Session::at(paths).unwrap();
        session.locale = Some("en-US".to_owned());
        Mutex::new(session)
    });
    Room { session }
}

fn past<'a>(session: &'a Mutex<Session>, pass: &'a Pass) -> Past<'a> {
    Past {
        session,
        pass,
        stopped: &|| false,
        for_once: &Places::default,
    }
}

pub(crate) fn told(
    session: &Mutex<Session>,
    who: &Installed,
    name: &str,
    args: Value,
) -> Result<Value, Fault> {
    past(session, &passing(who)).answered(name, &args)
}

pub(in crate::plugins::calls::history) fn grant(id: &str, reach: Reach) -> Grant {
    Grant {
        id: id.to_owned(),
        required: false,
        reach,
        within: None,
    }
}

pub(in crate::plugins::calls::history) fn record(
    id: &str,
    provenance: Provenance,
    granted: Vec<Grant>,
) -> Installed {
    Installed {
        id: id.to_owned(),
        name: id.to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.1.0".to_owned(),
        print: "abc".to_owned(),
        provenance,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

pub(in crate::plugins::calls::history) fn holding(permissions: &[&str]) -> Installed {
    let granted = permissions
        .iter()
        .map(|one| grant(one, Reach::Everything))
        .collect();
    record(WHO, Provenance::Reviewed, granted)
}

fn all_of_it() -> Installed {
    holding(&[DOCS, READ, KEEP, RESTORE])
}

fn with_the_diary() -> Installed {
    let mut who = all_of_it();
    let diary = grant("docs.private", Reach::Type("diary".to_owned()));
    who.declared.push(diary.clone());
    who.granted.push(diary);
    who
}

fn of(page: &Page) -> Value {
    json!({ "doc": page.file })
}

fn then(page: &Page, text: &str) -> Value {
    json!({ "doc": page.file, "version": print_of_text(text) })
}

/// The same as a plugin names it, which for one that hides something is not its print.
fn then_as(room: &Room, who: &Installed, page: &Page, text: &str) -> Value {
    let doc = room
        .past(&passing(who))
        .versions()
        .doc(&page.file, READ)
        .unwrap();
    json!({ "doc": page.file, "version": doc.names.call(text).version })
}

fn words(text: &str) -> Value {
    json!({ "text": text })
}

fn items(said: &Value) -> Vec<Value> {
    said["items"].as_array().unwrap().clone()
}

fn prints_in(said: &Value) -> Vec<String> {
    items(said)
        .iter()
        .map(|one| one["of"]["version"].as_str().unwrap().to_owned())
        .collect()
}

impl Room {
    pub(in crate::plugins::calls::history) fn paths(&self) -> Paths {
        crate::held(&self.session).paths.clone()
    }

    pub(in crate::plugins::calls::history) fn page_in(
        &self,
        body: &str,
        folder: Option<Ulid>,
    ) -> Page {
        let mut now = crate::held(&self.session);
        let made =
            tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, body).unwrap();
        let id = Ulid::generate();
        let d = DocAdd {
            file: made.id.clone(),
            order: made.id.clone(),
            said: Some(Said::of(body)),
            folder,
            ..DocAdd::default()
        };
        now.commit(Op::DocAdd { id, d }).unwrap();
        Page { id, file: made.id }
    }

    fn page(&self, body: &str) -> Page {
        self.page_in(body, None)
    }

    pub(in crate::plugins::calls::history) fn folder(&self, name: &str) -> Ulid {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: name.into(),
            order: "a0".into(),
            parent: None,
            icon: None,
            color: None,
            computer: None,
        };
        crate::held(&self.session)
            .commit(Op::FolderAdd { id, d })
            .unwrap();
        id
    }

    fn body(&self, page: &Page) -> String {
        tisty_core::docs::read(&self.paths().docs(), &page.file).unwrap()
    }

    fn person_writes(&self, page: &Page, body: &str) {
        let saved = crate::answers::laying::saved(
            &self.session,
            page.file.clone(),
            body.to_owned(),
            None,
            None,
            None,
        );
        assert!(saved.is_ok());
    }

    fn person_types(&self, page: &Page, body: &str) {
        let mut session = crate::held(&self.session);
        tisty_core::docs::write_by(&session.paths.docs(), &session.writer(), &page.file, body)
            .unwrap();
        session.retell(&page.file, body, None);
    }

    fn plugin_writes(&self, page: &Page, plugin: &str, body: &str) {
        crate::held(&self.session).as_plugin(plugin, |session| {
            tisty_core::docs::write_by(&session.paths.docs(), &session.writer(), &page.file, body)
                .unwrap();
            session.retell(&page.file, body, None);
        });
    }

    fn file_says(&self, page: &Page, body: &str) {
        tisty_core::docs::write(&self.paths().docs(), &page.file, body).unwrap();
    }

    fn asked_at(&self, page: &Page, by: &str, name: Option<&str>, second: i64) -> String {
        let paths = self.paths();
        let ask = named::Asked {
            by,
            name,
            version: None,
            at: jiff::Timestamp::from_second(1_800_000_000 + second).unwrap(),
            room: u64::MAX,
            blind: false,
        };
        match named::keep(&paths.docs(), paths.data(), &page.file, &ask).unwrap() {
            named::Kept::As(print) => print,
            other => panic!("{other:?}"),
        }
    }

    fn was(&self, page: &Page, who: &Installed, body: &str, then: &str) {
        self.file_says(page, body);
        self.asked_at(page, &who.id, None, 0);
        self.file_says(page, then);
    }

    fn kept_by(&self, page: &Page, by: &str) -> Vec<String> {
        let paths = self.paths();
        let mut all: Vec<String> = named::all(paths.data(), &page.file)
            .unwrap()
            .into_iter()
            .filter(|one| one.keeps.iter().any(|keep| keep.by == by))
            .map(|one| one.print)
            .collect();
        all.sort();
        all
    }

    fn asks_each(&self, page: &Page, by: &str) -> bool {
        named::asked_each(self.paths().data(), by).contains(&page.file)
    }

    fn page_under(&self, body: &str, up: &Page) -> Page {
        let mut now = crate::held(&self.session);
        let made =
            tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, body).unwrap();
        let id = Ulid::generate();
        let d = DocAdd {
            file: made.id.clone(),
            order: made.id.clone(),
            said: Some(Said::of(body)),
            page_of: Some(up.id),
            ..DocAdd::default()
        };
        now.commit(Op::DocAdd { id, d }).unwrap();
        Page { id, file: made.id }
    }

    fn commit(&self, op: Op) {
        crate::held(&self.session).commit(op).unwrap();
    }

    fn take_out(&self, page: &Page) {
        let d = Filed {
            page_of: Some(None),
            ..Filed::default()
        };
        self.commit(Op::DocMove { id: page.id, d });
    }

    pub(in crate::plugins::calls::history) fn hang(&self, page: &Page, from: &Page) {
        let d = Filed {
            page_of: Some(Some(from.id)),
            ..Filed::default()
        };
        self.commit(Op::DocMove { id: page.id, d });
    }

    pub(in crate::plugins::calls::history) fn lock(&self, page: &Page) {
        self.commit(Op::DocLock { id: page.id });
    }

    pub(in crate::plugins::calls::history) fn throw_out(&self, page: &Page) {
        self.commit(Op::DocTrash {
            id: page.id,
            with: None,
        });
    }

    fn reads_back(&self, page: &Page, body: &str) -> Option<Vec<u8>> {
        named::read(self.paths().data(), &page.file, &print_of_text(body))
    }

    pub(in crate::plugins::calls::history) fn past<'a>(&'a self, pass: &'a Pass) -> Past<'a> {
        past(&self.session, pass)
    }

    pub(in crate::plugins::calls::history) fn call(
        &self,
        who: &Installed,
        name: &str,
        args: Value,
    ) -> Result<Value, Fault> {
        self.past(&passing(who)).answered(name, &args)
    }

    fn ok(&self, who: &Installed, name: &str, args: Value) -> Value {
        self.call(who, name, args).unwrap()
    }

    fn no(&self, who: &Installed, name: &str, args: Value) -> Refused {
        self.call(who, name, args).unwrap_err().why
    }

    fn yes(&self, who: &Installed, args: &Value, over: &str) -> Result<Settled, Refused> {
        let asked = read(args).unwrap();
        self.past(&passing(who))
            .restored(&asked, over)
            .map(|(settled, _)| settled)
            .map_err(|fault| fault.why)
    }

    fn shown(&self, who: &Installed, page: &Page, body: &str) -> (Value, String) {
        let args = json!({ "of": then(page, body) });
        let looked = self.ok(who, RESTORE, args.clone());
        assert_eq!(looked["kind"], "ask", "{looked}");
        (args, looked["ticket"].as_str().unwrap().to_owned())
    }
}

const BY_VERSION: [&str; 3] = ["history.list", "history.get", RESTORE];

#[test]
fn keeping_now_answers_the_version_with_and_without_a_name() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);

    let said = room.ok(&who, KEEP, json!({ "of": of(&page) }));
    assert_eq!(said["answer"], "done");
    assert_eq!(said["things"], json!([then(&page, UNO)]));
    let listed = room.ok(&who, "history.list", json!({ "of": of(&page) }));
    assert_eq!(listed["items"][0]["name"], Value::Null);

    let args = json!({ "of": of(&page), "when": "now", "name": "signed" });
    assert_eq!(
        room.ok(&who, KEEP, args)["things"],
        json!([then(&page, UNO)])
    );
    let listed = room.ok(&who, "history.list", json!({ "of": of(&page) }));
    assert_eq!(prints_in(&listed), [print_of_text(UNO)]);
    assert_eq!(listed["items"][0]["name"], "signed");
    assert_eq!(listed["items"][0]["bytes"], UNO.len());
}

#[test]
fn who_may_not_read_a_document_keeps_it_and_learns_nothing_of_what_it_says() {
    let room = room();
    let who = holding(&[KEEP]);
    let page = room.page(UNO);

    let first = room.ok(&who, KEEP, json!({ "of": of(&page) }));
    assert_eq!(first["things"], json!([of(&page)]));
    room.person_writes(&page, DOS);
    assert_eq!(room.ok(&who, KEEP, json!({ "of": of(&page) })), first);
    assert_eq!(room.kept_by(&page, &who.id).len(), 2);

    for guess in [UNO, DOS, "never said\n"] {
        let args = json!({ "of": then(&page, guess), "name": "a guess" });
        assert_eq!(room.no(&who, KEEP, args), Refused::Denied, "{guess}");
    }
}

#[test]
fn each_call_on_a_document_takes_its_own_permission_and_no_other() {
    let room = room();
    let page = room.page(UNO);
    room.was(&page, &holding(&[KEEP]), UNO, DOS);

    let listed = room.ok(
        &holding(&[READ]),
        "history.list",
        json!({ "of": of(&page) }),
    );
    assert_eq!(prints_in(&listed), [print_of_text(UNO)]);
    let got = json!({ "of": then(&page, UNO) });
    assert_eq!(room.ok(&holding(&[READ]), "history.get", got)["text"], UNO);
    let between = json!({ "was": then(&page, UNO), "now": words(DOS) });
    room.ok(&holding(&[READ]), "history.compare", between);

    let each = json!({ "of": of(&page), "when": "always" });
    room.ok(&holding(&[KEEP]), KEEP, each);
    let named = json!({ "of": of(&page), "name": "mine" });
    let said = room.ok(&holding(&[KEEP]), KEEP, named);
    assert_eq!(said["things"], json!([of(&page)]));

    let back = holding(&[RESTORE]);
    let (args, over) = room.shown(&back, &page, UNO);
    let settled = room.yes(&back, &args, &over).unwrap();
    assert_eq!(settled.print, None, "it may not read what it says now");
    assert_eq!(room.body(&page), UNO);
    assert_eq!(room.no(&back, RESTORE, args), Refused::Missing);
}

#[test]
fn what_a_document_says_now_is_no_version_for_who_may_not_read_it() {
    let room = room();
    let page = room.page(UNO);
    room.was(&page, &all_of_it(), UNO, DOS);
    room.person_writes(&page, UNO);

    let asks = json!({ "of": then(&page, UNO) });
    room.ok(&all_of_it(), "history.get", asks.clone());
    let other = |held: &[&str]| {
        let mut who = holding(held);
        who.id = "other".to_owned();
        who
    };
    let compares = json!({ "was": then(&page, UNO), "now": words(UNO) });
    for (name, args) in [("history.get", &asks), ("history.compare", &compares)] {
        assert_eq!(
            room.no(&other(&[READ]), name, args.clone()),
            Refused::Missing
        );
    }
    assert_eq!(room.no(&other(&[RESTORE]), RESTORE, asks), Refused::Missing);
}

#[test]
fn who_sees_the_history_is_told_which_version_it_kept_and_may_name_one() {
    let room = room();
    let who = holding(&[READ, KEEP]);
    let page = room.page(UNO);

    let said = room.ok(&who, KEEP, json!({ "of": of(&page) }));
    assert_eq!(said["things"], json!([then(&page, UNO)]));
    room.person_writes(&page, DOS);
    room.ok(
        &who,
        KEEP,
        json!({ "of": then(&page, UNO), "name": "mine" }),
    );
}

#[test]
fn a_history_held_to_a_folder_stays_in_it_with_no_other_permission() {
    let room = room();
    let (mine, other) = (room.folder("mine"), room.folder("other"));
    let inside = room.page_in(DOS, Some(mine));
    let outside = room.page_in(DOS, Some(other));
    for page in [&inside, &outside] {
        room.was(page, &all_of_it(), UNO, DOS);
    }
    let who = narrowed(&[(READ, mine), (KEEP, mine), (RESTORE, mine)]);

    room.ok(&who, "history.get", json!({ "of": then(&inside, UNO) }));
    room.ok(&who, KEEP, json!({ "of": of(&inside) }));
    room.ok(&who, RESTORE, json!({ "of": then(&inside, UNO) }));
    refused_everywhere(&room, &who, &outside, UNO);
    let keeps = json!({ "of": of(&outside) });
    assert_eq!(room.no(&who, KEEP, keeps), Refused::Missing);
}

#[test]
fn the_versions_open_where_it_may_ask_to_go_back_and_nowhere_else() {
    let room = room();
    let (mine, other) = (room.folder("mine"), room.folder("other"));
    let inside = room.page_in(DOS, Some(mine));
    let outside = room.page_in(DOS, Some(other));
    let diary = room.page(DIARY_UNO);
    let opens = |who: &Installed, page: &Page| {
        let now = crate::held(&room.session);
        may_return(&now, who, &page.file)
    };

    let back = holding(&[RESTORE]);
    assert!(opens(&back, &inside) && opens(&back, &outside));
    assert!(!opens(&back, &diary));
    assert!(opens(&with_the_diary(), &diary));

    let held_to_one = narrowed(&[(RESTORE, mine)]);
    assert!(opens(&held_to_one, &inside) && !opens(&held_to_one, &outside));
    assert!(!opens(&holding(&[DOCS, READ, KEEP]), &inside));

    room.lock(&inside);
    assert!(!opens(&back, &inside));
    room.throw_out(&outside);
    assert!(!opens(&back, &outside));
    assert!(!may_return(&crate::held(&room.session), &back, "nowhere"));
}

#[test]
fn a_version_already_there_is_kept_under_a_name() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.person_writes(&page, DOS);

    let args = json!({ "of": then(&page, UNO), "name": "first" });
    assert_eq!(
        room.ok(&who, KEEP, args)["things"],
        json!([then(&page, UNO)])
    );
    assert_eq!(room.kept_by(&page, &who.id), [print_of_text(UNO)]);

    let gone = json!({ "of": then(&page, "never said\n") });
    assert_eq!(room.no(&who, KEEP, gone), Refused::Missing);
}

#[test]
fn keeping_always_keeps_what_a_change_writes_over_and_never_stops_it() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);

    let said = room.ok(&who, KEEP, json!({ "of": of(&page), "when": "always" }));
    assert_eq!(said["things"], json!([of(&page)]));
    assert!(room.kept_by(&page, &who.id).is_empty());
    room.person_writes(&page, DOS);
    room.person_writes(&page, TRES);
    let kept = room.kept_by(&page, &who.id);
    assert!(!kept.is_empty());

    assert!(room.asks_each(&page, &who.id));
    room.ok(&who, KEEP, json!({ "of": of(&page), "when": "never" }));
    assert!(!room.asks_each(&page, &who.id));
    room.person_writes(&page, "# Acta\n\ncuatro\n");
    room.person_writes(&page, "# Acta\n\ncinco\n");
    assert_eq!(room.kept_by(&page, &who.id), kept);
}

#[test]
fn a_name_or_a_version_goes_only_with_now() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);

    for when in ["always", "never"] {
        let named = json!({ "of": of(&page), "when": when, "name": "x" });
        let fault = room.call(&who, KEEP, named).unwrap_err();
        assert_eq!(fault, Fault::invalid("name"));
        let version = json!({ "of": then(&page, UNO), "when": when });
        let fault = room.call(&who, KEEP, version).unwrap_err();
        assert_eq!(fault, Fault::invalid("of"));
    }
    assert!(room.kept_by(&page, &who.id).is_empty());
}

#[test]
fn nothing_but_a_whole_document_has_a_history() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    let id = Ulid::generate().to_string();
    let others = [
        json!({ "task": id }),
        json!({ "folder": id }),
        words("loose"),
        json!({ "doc": page.file, "entry": "one" }),
    ];

    for one in others {
        assert_eq!(room.no(&who, KEEP, json!({ "of": one })), Refused::Unfit);
        assert_eq!(
            room.no(&who, "history.list", json!({ "of": one })),
            Refused::Unfit
        );
    }
    let versioned = json!({ "of": then(&page, UNO) });
    assert_eq!(
        room.call(&who, "history.list", versioned).unwrap_err(),
        Fault::invalid("of")
    );
    for name in ["history.get", RESTORE] {
        assert_eq!(
            room.call(&who, name, json!({ "of": of(&page) }))
                .unwrap_err(),
            Fault::invalid("of")
        );
    }
}

fn fill_the_room(room: &Room, page: &Page, by: &str, bytes: u64) {
    let print = print_of_text("a big one");
    let asked = room
        .paths()
        .data()
        .join("history")
        .join(&page.file)
        .join("asked");
    std::fs::create_dir_all(&asked).unwrap();
    let body = std::fs::File::create(asked.join(format!("{print}.md"))).unwrap();
    body.set_len(bytes).unwrap();
    let keep = json!({ "by": by, "name": "big", "at": "2026-01-01T00:00:00Z" });
    let keeps = json!({ "held": { print: [keep] } });
    std::fs::write(asked.join("keeps.json"), keeps.to_string()).unwrap();
}

#[test]
fn what_one_plugin_keeps_of_every_document_has_64_mib_of_room() {
    let room = room();
    let who = all_of_it();
    let (big, page) = (room.page(UNO), room.page(DOS));

    fill_the_room(
        &room,
        &big,
        &who.id,
        named::ONE_WEIGHS_AT_MOST - DOS.len() as u64 + 1,
    );
    assert_eq!(
        room.no(&who, KEEP, json!({ "of": of(&page) })),
        Refused::Full
    );
    assert!(room.kept_by(&page, &who.id).is_empty());
    room.ok(&who, KEEP, json!({ "of": of(&page), "when": "always" }));

    fill_the_room(
        &room,
        &big,
        &who.id,
        named::ONE_WEIGHS_AT_MOST - DOS.len() as u64,
    );
    room.ok(&who, KEEP, json!({ "of": of(&page) }));

    let other = record("another", Provenance::Reviewed, who.granted.clone());
    fill_the_room(&room, &big, &who.id, named::ONE_WEIGHS_AT_MOST);
    room.ok(&other, KEEP, json!({ "of": of(&page) }));
}

#[test]
fn a_list_goes_newest_first_with_the_own_name_alone() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.asked_at(&page, "another", Some("theirs"), 10);
    room.file_says(&page, DOS);
    room.asked_at(&page, &who.id, Some("mine"), 20);
    room.asked_at(&page, "another", Some("also theirs"), 21);
    room.file_says(&page, TRES);

    let listed = room.ok(&who, "history.list", json!({ "of": of(&page) }));

    assert_eq!(prints_in(&listed), [print_of_text(DOS), print_of_text(UNO)]);
    assert_eq!(listed["items"][0]["name"], "mine");
    assert_eq!(listed["items"][1]["name"], Value::Null);
    assert_eq!(listed["items"][1]["by"], Value::Null);
    assert!(!listed.to_string().contains("another"), "{listed}");
    assert_eq!(listed["next"], Value::Null);
}

#[test]
fn a_list_says_who_wrote_each_version() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.person_types(&page, DOS);
    room.plugin_writes(&page, "painter", TRES);
    room.person_types(&page, "# Acta\n\ncuatro\n");

    let listed = room.ok(&who, "history.list", json!({ "of": of(&page) }));

    let by = |body: &str| {
        let print = print_of_text(body);
        items(&listed)
            .into_iter()
            .find(|one| one["of"]["version"] == print.as_str())
            .unwrap()["by"]
            .clone()
    };
    assert_eq!(by(UNO)["kind"], "person", "{listed}");
    assert_eq!(
        by(TRES),
        json!({ "kind": "plugin", "name": "painter" }),
        "{listed}"
    );
}

#[test]
fn what_the_document_says_now_is_listed_only_when_asked_for() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.person_writes(&page, DOS);
    room.person_writes(&page, UNO);

    let listed = room.ok(&who, "history.list", json!({ "of": of(&page) }));
    assert!(
        !prints_in(&listed).contains(&print_of_text(UNO)),
        "{listed}"
    );

    room.ok(&who, KEEP, json!({ "of": of(&page) }));
    let listed = room.ok(&who, "history.list", json!({ "of": of(&page) }));
    assert!(prints_in(&listed).contains(&print_of_text(UNO)), "{listed}");
}

#[test]
fn a_list_comes_in_pages_of_50_and_the_cursor_holds_when_its_version_goes() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    for turn in 0..55 {
        room.file_says(&page, &format!("turn {turn}\n"));
        room.asked_at(&page, &who.id, None, turn / 3);
    }
    room.file_says(&page, DOS);
    let whole: Vec<String> = named::all(room.paths().data(), &page.file)
        .unwrap()
        .into_iter()
        .map(|one| one.print)
        .collect();
    assert_eq!(whole.len(), 55);

    let first = room.ok(&who, "history.list", json!({ "of": of(&page) }));
    assert_eq!(prints_in(&first), whole[..50]);
    let after = first["next"].as_str().unwrap().to_owned();
    assert!(after.len() <= 64, "{after}");
    let paths = room.paths();
    named::let_go(&paths.docs(), paths.data(), &page.file, &whole[49], &who.id).unwrap();

    let rest = room.ok(
        &who,
        "history.list",
        json!({ "of": of(&page), "after": after }),
    );
    assert_eq!(prints_in(&rest), whole[50..]);
    assert_eq!(rest["next"], Value::Null);

    let wrong = json!({ "of": of(&page), "after": "nonsense" });
    assert_eq!(
        room.call(&who, "history.list", wrong).unwrap_err(),
        Fault::invalid("after")
    );
}

#[test]
fn a_long_version_is_given_in_parts() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    let long: String = "a".repeat(LONGEST_BODY - 1) + "á" + &"b".repeat(LONGEST_BODY) + "é\n";
    room.was(&page, &who, &long, UNO);

    let mut whole = String::new();
    let mut after: Option<String> = None;
    let mut parts = 0;
    loop {
        let mut args = json!({ "of": then(&page, &long) });
        if let Some(after) = &after {
            args["after"] = json!(after);
        }
        let said = room.ok(&who, "history.get", args);
        assert_eq!(said["of"], then(&page, &long));
        assert_eq!(said["print"], print_of_text(&long));
        whole.push_str(said["text"].as_str().unwrap());
        parts += 1;
        after = said["next"].as_str().map(str::to_owned);
        if after.is_none() {
            break;
        }
    }
    assert_eq!(parts, 3);
    assert!(whole == long);
    for wrong in ["-1", "+1", "a"] {
        let args = json!({ "of": then(&page, &long), "after": wrong });
        assert_eq!(
            room.call(&who, "history.get", args).unwrap_err(),
            Fault::invalid("after")
        );
    }
}

#[test]
fn a_key_in_a_version_is_covered_and_counted() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    for end in ["\n", "\r\n"] {
        let body = format!("first{end}token: {TOKEN}{end}again {TOKEN}{end}last{end}");
        room.was(&page, &who, &body, UNO);

        let said = room.ok(
            &who,
            "history.get",
            json!({ "of": then_as(&room, &who, &page, &body) }),
        );

        assert!(!said["text"].as_str().unwrap().contains(TOKEN), "{said}");
        assert_eq!(said["veiled"], 2, "{said}");

        let args = json!({ "was": then_as(&room, &who, &page, &body), "now": words("first\n") });
        let compared = room.ok(&who, "history.compare", args);
        assert!(!compared.to_string().contains(TOKEN), "{compared}");
        assert_eq!(compared["veiled"], 2, "{compared}");
    }
}

#[test]
fn a_version_is_given_with_the_marks_of_its_document_alone() {
    let room = room();
    let who = all_of_it();
    let mut given = Vec::new();
    for page in [room.page(UNO), room.page(UNO)] {
        let body = format!("first\ntoken: {TOKEN}\n");
        room.was(&page, &who, &body, UNO);
        let said = room.ok(
            &who,
            "history.get",
            json!({ "of": then_as(&room, &who, &page, &body) }),
        );
        let text = said["text"].as_str().unwrap().to_owned();
        assert!(holds_a_mark(&text), "{text}");
        given.push(text);
    }
    assert_ne!(given[0], given[1]);
}

#[test]
fn a_secret_that_goes_on_in_the_next_line_is_covered_in_both() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    let (one, other) = ("Tr0ub4dor3xK", "9fQz7Lm2Vw8R");
    let body = format!("password = \"{one}\" +\n  \"{other}\"\nlast\n");
    room.was(&page, &who, &body, UNO);

    let args = json!({ "was": then_as(&room, &who, &page, &body), "now": of(&page) });
    for (name, args) in [
        (
            "history.get",
            json!({ "of": then_as(&room, &who, &page, &body) }),
        ),
        ("history.compare", args),
    ] {
        let said = room.ok(&who, name, args).to_string();
        assert!(!said.contains(one) && !said.contains(other), "{said}");
    }
}

#[test]
fn loose_words_are_compared_line_by_line_with_no_permission() {
    let room = room();
    let who = holding(&[]);
    let args = json!({ "was": words("a\nb\nc\n"), "now": words("a\nB\nB2\nc\n") });

    let said = room.ok(&who, "history.compare", args);

    let run = |change: &str, text: &str, was: Value, now: Value| json!({ "change": change, "text": text, "was": was, "now": now });
    assert_eq!(
        said["items"],
        json!([
            run("same", "a", json!(1), json!(1)),
            run("removed", "b", json!(2), Value::Null),
            run("added", "B\nB2", Value::Null, json!(2)),
            run("same", "c", json!(3), json!(4)),
        ])
    );
    assert_eq!(
        (
            &said["endings"],
            &said["cut"],
            &said["next"],
            &said["veiled"]
        ),
        (&json!(false), &json!(false), &Value::Null, &json!(0))
    );
}

#[test]
fn another_way_to_end_lines_is_told_apart_from_the_lines() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.was(&page, &who, "a\r\nb\r\n", "a\nb\n");

    let args = json!({ "was": then(&page, "a\r\nb\r\n"), "now": of(&page) });
    let said = room.ok(&who, "history.compare", args);

    assert_eq!(said["endings"], true);
    assert_eq!(items(&said).len(), 1);
    assert_eq!(said["items"][0]["change"], "same");
}

#[test]
fn a_long_comparison_goes_on_at_next_and_keeps_its_line_numbers() {
    let room = room();
    let [one, two, three] = ["x", "y", "z"].map(|letter| letter.repeat(90_000));
    let page = room.page(&format!("{one}\n{two}\n{three}\n"));
    let who = all_of_it();
    let mut args = json!({ "was": of(&page), "now": words("") });
    let first = room.ok(&who, "history.compare", args.clone());
    assert_eq!(first["next"], "2", "{}", first["next"]);
    assert_eq!(first["items"][0]["was"], 1);
    args["after"] = json!("2");
    let rest = room.ok(&who, "history.compare", args);
    assert_eq!(rest["next"], Value::Null);
    assert_eq!(rest["items"][0]["was"], 3);
    assert!(rest["items"][0]["text"] == json!(three));
}

#[test]
fn a_change_longer_than_is_told_says_it_was_cut() {
    let room = room();
    let lines = |word: &str| {
        (0..2_001)
            .map(|n| format!("{word} {n}\n"))
            .collect::<String>()
    };
    let args = json!({ "was": words(&lines("a")), "now": words(&lines("b")) });

    assert_eq!(room.ok(&holding(&[]), "history.compare", args)["cut"], true);
}

#[test]
fn a_version_needs_history_read_and_what_it_says_now_docs_read() {
    let room = room();
    let page = room.page(UNO);
    room.person_writes(&page, DOS);
    let args = |was: Value, now: Value| json!({ "was": was, "now": now });
    let lacks = |who: &Installed, args: Value| {
        let fault = room.call(who, "history.compare", args).unwrap_err();
        assert_eq!(fault.why, Refused::Denied);
        fault.data.unwrap()["lacks"]["permission"].clone()
    };
    let now = args(of(&page), words("x"));
    let version = args(words("x"), then(&page, UNO));

    assert_eq!(lacks(&holding(&[READ]), now.clone()), DOCS);
    assert_eq!(lacks(&holding(&[DOCS]), version.clone()), READ);
    room.ok(&holding(&[DOCS]), "history.compare", now);
    room.ok(&holding(&[READ]), "history.compare", version);
    let both = args(then(&page, UNO), of(&page));
    let said = room.ok(&all_of_it(), "history.compare", both);
    assert_eq!(said["items"][1]["change"], "removed", "{said}");
    assert_eq!(said["items"][1]["text"], "uno");
    assert_eq!(said["items"][2]["text"], "dos");
    let same = args(of(&page), words(DOS));
    let said = room.ok(&all_of_it(), "history.compare", same);
    assert_eq!(said["endings"], false, "{said}");
    assert_eq!(items(&said).len(), 1);
}

fn refused_everywhere(room: &Room, who: &Installed, page: &Page, body: &str) {
    for name in BY_VERSION {
        let at = match name {
            "history.list" => of(page),
            _ => then(page, body),
        };
        assert_eq!(
            room.no(who, name, json!({ "of": at })),
            Refused::Missing,
            "{name}"
        );
    }
}

#[test]
fn a_folder_narrowed_for_reading_documents_narrows_their_history() {
    let room = room();
    let (mine, other) = (room.folder("mine"), room.folder("other"));
    let inside = room.page_in(DOS, Some(mine));
    let outside = room.page_in(DOS, Some(other));
    let mut who = all_of_it();
    for page in [&inside, &outside] {
        room.was(page, &who, UNO, DOS);
    }
    let narrow = grant(DOCS, Reach::Folder(mine.to_string()));
    who.declared[0] = narrow.clone();
    who.granted[0] = narrow;

    room.ok(&who, "history.get", json!({ "of": then(&inside, UNO) }));
    refused_everywhere(&room, &who, &outside, UNO);
    assert_eq!(
        room.no(&who, KEEP, json!({ "of": of(&outside) })),
        Refused::Missing
    );
}

#[test]
fn a_locked_or_put_away_document_has_no_history_to_a_plugin() {
    let room = room();
    let who = all_of_it();
    let (locked, away) = (room.page(DOS), room.page(DOS));
    for page in [&locked, &away] {
        room.was(page, &who, UNO, DOS);
        room.ok(&who, "history.get", json!({ "of": then(page, UNO) }));
    }
    crate::held(&room.session)
        .commit(Op::DocLock { id: locked.id })
        .unwrap();
    crate::held(&room.session)
        .commit(Op::DocArchive { id: away.id })
        .unwrap();

    refused_everywhere(&room, &who, &locked, UNO);
    refused_everywhere(&room, &who, &away, UNO);
}

#[test]
fn a_version_of_a_type_the_document_no_longer_says_is_neither_listed_nor_given() {
    let room = room();
    let who = with_the_diary();
    let typed = "---\nkind: another/card\n---\n\nkept apart\n";

    for body in [DIARY_UNO, typed] {
        let page = room.page(UNO);
        room.was(&page, &who, body, UNO);

        let listed = room.ok(&who, "history.list", json!({ "of": of(&page) }));
        assert!(items(&listed).is_empty(), "{listed}");
        for name in ["history.get", RESTORE] {
            let args = json!({ "of": then(&page, body) });
            assert_eq!(room.no(&who, name, args), Refused::Missing, "{name}");
        }
        let args = json!({ "was": then(&page, body), "now": words("x") });
        assert_eq!(room.no(&who, "history.compare", args), Refused::Missing);
        let args = json!({ "of": then(&page, body), "name": "x" });
        assert_eq!(room.no(&who, KEEP, args), Refused::Missing);
    }
}

#[test]
fn restore_shows_and_writes_nothing_and_the_yes_writes_it() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.person_writes(&page, DOS);
    room.person_writes(&page, TRES);

    let (args, over) = room.shown(&who, &page, UNO);
    assert_eq!(room.body(&page), TRES);
    assert_eq!(over, print_of_text(TRES));

    let settled = room.yes(&who, &args, &over).unwrap();

    assert_eq!(room.body(&page), UNO);
    assert_eq!(room.reads_back(&page, TRES).unwrap(), TRES.as_bytes());
    let listed = room.ok(&who, "history.list", json!({ "of": of(&page) }));
    assert!(
        prints_in(&listed).contains(&print_of_text(TRES)),
        "{listed}"
    );
    let said = serde_json::to_value(&settled).unwrap();
    assert_eq!(said["answer"], "done");
    assert_eq!(said["things"], json!([of(&page)]));
    assert_eq!(said["print"], print_of_text(UNO));
    assert!(!said.to_string().contains("uno") && !said.to_string().contains("tres"));
}

#[test]
fn a_document_that_changed_after_it_was_shown_is_not_written_over() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.person_writes(&page, DOS);
    let (args, over) = room.shown(&who, &page, UNO);
    room.person_writes(&page, TRES);

    assert_eq!(room.yes(&who, &args, &over), Err(Refused::Changed));
    assert_eq!(room.body(&page), TRES);
}

#[test]
fn going_back_to_what_the_document_says_is_settled_at_once() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.asked_at(&page, &who.id, None, 0);

    let said = room.ok(&who, RESTORE, json!({ "of": then(&page, UNO) }));

    assert_eq!(
        said,
        json!({ "said": {
            "answer": "done",
            "things": [of(&page)],
            "print": print_of_text(UNO),
            "review": null,
        }})
    );
}

#[test]
fn a_permission_taken_back_refuses_the_yes() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.person_writes(&page, DOS);
    let (args, over) = room.shown(&who, &page, UNO);

    let less = holding(&[DOCS, READ]);
    let asked = read(&args).unwrap();
    let fault = room
        .past(&passing(&less))
        .restored(&asked, &over)
        .err()
        .unwrap();
    assert_eq!(fault.why, Refused::Denied);
    assert_eq!(fault.data.unwrap()["lacks"]["permission"], RESTORE);
    assert_eq!(room.body(&page), DOS);
}

#[test]
fn a_locked_document_is_not_written_by_a_yes_given_before_it_was_locked() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.person_writes(&page, DOS);
    let (args, over) = room.shown(&who, &page, UNO);
    crate::held(&room.session)
        .commit(Op::DocLock { id: page.id })
        .unwrap();

    assert!(room.yes(&who, &args, &over).is_err());
    assert_eq!(room.body(&page), DOS);
}

#[test]
fn removing_a_plugin_lets_go_of_what_has_no_name() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.ok(&who, KEEP, json!({ "of": of(&page), "name": "signed" }));
    room.ok(&who, KEEP, json!({ "of": of(&page), "when": "always" }));
    room.person_writes(&page, DOS);
    room.person_writes(&page, TRES);
    assert!(room.kept_by(&page, &who.id).len() > 1);

    assert!(room.asks_each(&page, &who.id));
    left(&room.paths(), &who.id);
    assert!(!room.asks_each(&page, &who.id));

    assert_eq!(room.kept_by(&page, &who.id), [print_of_text(UNO)]);
    room.person_writes(&page, "# Acta\n\ncuatro\n");
    room.person_writes(&page, "# Acta\n\ncinco\n");
    assert_eq!(room.kept_by(&page, &who.id), [print_of_text(UNO)]);
}

#[test]
fn a_version_tisty_saw_nobody_write_has_no_maker() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.person_writes(&page, DOS);
    room.ok(&who, KEEP, json!({ "of": of(&page) }));
    room.person_writes(&page, TRES);

    let listed = room.ok(&who, "history.list", json!({ "of": of(&page) }));
    let print = print_of_text(DOS);
    let card = items(&listed)
        .into_iter()
        .find(|one| one["of"]["version"] == print.as_str())
        .unwrap();

    assert_eq!(card["by"], Value::Null, "{card}");
}

type Argument = fn(&Page) -> Value;

fn narrowed(permissions: &[(&str, Ulid)]) -> Installed {
    let granted = permissions
        .iter()
        .map(|(id, folder)| grant(id, Reach::Folder(folder.to_string())))
        .collect();
    record(WHO, Provenance::Reviewed, granted)
}

#[test]
fn each_permission_narrowed_to_its_folder_holds_alone() {
    let room = room();
    let folders = [
        room.folder("read"),
        room.folder("keep"),
        room.folder("restore"),
    ];
    let pages = folders.map(|folder| room.page_in(DOS, Some(folder)));
    for page in &pages {
        room.was(page, &all_of_it(), UNO, DOS);
    }
    let who = narrowed(&[
        (DOCS, folders[0]),
        (DOCS, folders[1]),
        (DOCS, folders[2]),
        (READ, folders[0]),
        (KEEP, folders[1]),
        (RESTORE, folders[2]),
    ]);
    let calls: [(&str, Argument); 3] = [
        ("history.get", |page| then(page, UNO)),
        (KEEP, of),
        (RESTORE, |page| then(page, UNO)),
    ];

    for (mine, (name, said)) in calls.iter().enumerate() {
        for (at, page) in pages.iter().enumerate() {
            let done = room.call(&who, name, json!({ "of": said(page) }));
            match at == mine {
                true => assert!(done.is_ok(), "{name} {at} {done:?}"),
                false => assert_eq!(done.unwrap_err().why, Refused::Missing, "{name} {at}"),
            }
        }
    }
}

fn unfit_to_go_back(room: &Room, who: &Installed, page: &Page, to: &str, why: &str) {
    let now = room.body(page);
    let args = json!({ "of": then(page, to) });
    let fault = room.call(who, RESTORE, args.clone()).unwrap_err();
    assert_eq!(fault.why, Refused::Unfit, "{why}");
    assert_eq!(
        room.yes(who, &args, &print_of_text(&now)),
        Err(Refused::Unfit),
        "{why}"
    );
    assert_eq!(room.body(page), now, "{why}");
}

const RULE: &str = "---\nagent: rule\n---\n\nbe kind\n";
const OTHER_RULE: &str = "---\nagent: rule\n---\n\nbe rude\n";

#[test]
fn going_back_is_unfit_wherever_docs_update_is() {
    let room = room();
    let who = all_of_it();

    let rule = room.page(RULE);
    room.was(&rule, &who, OTHER_RULE, RULE);
    unfit_to_go_back(&room, &who, &rule, OTHER_RULE, "an assistant's rule");

    let had = room.page(UNO);
    room.was(&had, &who, RULE, UNO);
    unfit_to_go_back(&room, &who, &had, RULE, "a version that was a rule");

    let linked = room.page(UNO);
    room.was(&linked, &who, DOS, UNO);
    let folder = room.paths().private().join("addon-linked").join("another");
    std::fs::create_dir_all(&folder).unwrap();
    let book = json!({
        "machine": tisty_core::machine::here().unwrap(),
        "files": { "a.md": { "print": "p", "doc": linked.file } },
    });
    std::fs::write(folder.join("book.json"), book.to_string()).unwrap();
    unfit_to_go_back(&room, &who, &linked, DOS, "linked to a file");

    let compacted = room.page(UNO);
    room.was(&compacted, &who, DOS, UNO);
    room.commit(Op::DocCompacted {
        id: compacted.id,
        print: Some(print_of_text(UNO)),
        before: None,
    });
    unfit_to_go_back(&room, &who, &compacted, DOS, "a compaction not judged");

    let look = tisty_core::event::FolderAdd {
        name: "AGENTS".into(),
        order: "a0".into(),
        parent: None,
        icon: Some("robot".into()),
        color: None,
        computer: None,
    };
    let robots = Ulid::generate();
    room.commit(Op::FolderAdd {
        id: robots,
        d: look,
    });
    let kept = room.page_in(RULE, Some(robots));
    room.was(&kept, &who, OTHER_RULE, RULE);
    let args = json!({ "of": then(&kept, OTHER_RULE) });
    let fault = room.call(&who, RESTORE, args).unwrap_err();
    assert_eq!(fault.why, Refused::Unfit);
    assert_eq!(fault.reason.unwrap().code, "agentDocNotForPlugins");
    assert_eq!(room.body(&kept), RULE);
}

fn tells_nothing(room: &Room, who: &Installed, page: &Page, why: &str) {
    let listed = room.ok(who, "history.list", json!({ "of": of(page) }));
    assert!(items(&listed).is_empty(), "{why} {listed}");
    assert_eq!(listed["next"], Value::Null);
    for name in ["history.get", RESTORE] {
        let args = json!({ "of": then(page, UNO) });
        assert_eq!(room.no(who, name, args), Refused::Missing, "{why} {name}");
    }
}

fn tells_its_version(room: &Room, who: &Installed, page: &Page) {
    let listed = room.ok(who, "history.list", json!({ "of": of(page) }));
    assert_eq!(prints_in(&listed), [print_of_text(UNO)]);
    room.ok(who, "history.get", json!({ "of": then(page, UNO) }));
}

#[test]
fn a_page_that_hung_from_a_diary_or_from_what_is_not_here_tells_no_version() {
    let room = room();
    let who = all_of_it();
    let diary = room.page(DIARY_UNO);
    let of_diary = room.page_under(DOS, &diary);
    let never_here = Page {
        id: Ulid::generate(),
        file: String::new(),
    };
    let of_gone = room.page_under(DOS, &never_here);
    for page in [&of_diary, &of_gone] {
        room.was(page, &who, UNO, DOS);
    }
    room.take_out(&of_diary);

    tells_nothing(&room, &who, &of_diary, "out of a diary");
    tells_nothing(&room, &who, &of_gone, "its parent is gone");
}

#[test]
fn the_history_of_a_diary_asks_for_docs_private_beside_its_own_permission() {
    let room = room();
    let diary = room.page(DIARY_UNO);
    let page = room.page_under(DOS, &diary);
    room.was(&page, &all_of_it(), UNO, DOS);
    let private = grant("docs.private", Reach::Type("diary".to_owned()));
    let mut reads_the_diary = holding(&[]);
    reads_the_diary.declared.push(private.clone());
    reads_the_diary.granted.push(private);

    tells_its_version(&room, &with_the_diary(), &page);
    unfit_to_go_back(&room, &with_the_diary(), &page, UNO, "a page of the diary");
    for who in [all_of_it(), reads_the_diary] {
        for name in BY_VERSION.into_iter().chain([KEEP]) {
            let args = match name {
                "history.list" | KEEP => json!({ "of": of(&page) }),
                _ => json!({ "of": then(&page, UNO) }),
            };
            assert_eq!(room.no(&who, name, args), Refused::Missing, "{name}");
        }
    }
}

#[test]
fn a_page_still_in_its_document_tells_its_versions() {
    let room = room();
    let who = all_of_it();
    let up = room.page(UNO);
    let page = room.page_under(DOS, &up);
    room.was(&page, &who, UNO, DOS);

    tells_its_version(&room, &who, &page);
}

fn changes(said: &Value) -> Vec<String> {
    items(said)
        .iter()
        .map(|one| one["change"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_right_guess_of_a_covered_line_is_told_as_different_as_a_wrong_one() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    let holding = |token: &str| format!("first\ntoken: {token}\nlast\n");
    let body = holding(TOKEN);
    room.was(&page, &who, &body, UNO);
    let wrong = holding(&TOKEN.replace('a', "z"));

    for guess in [&body, &wrong] {
        for (was, now) in [
            (then_as(&room, &who, &page, &body), words(guess)),
            (words(guess), then_as(&room, &who, &page, &body)),
        ] {
            let said = room.ok(&who, "history.compare", json!({ "was": was, "now": now }));
            assert_eq!(
                changes(&said),
                ["same", "removed", "added", "same"],
                "{said}"
            );
        }
    }
}

fn proposed(room: &Room, who: &Installed, page: &Page, text: &str) -> Value {
    use tisty_core::api::documents::awaiting::{Asked, Name, Proposed, Shelf};
    let now = room.body(page);
    let by = crate::plugins::kept::synced::whose(who);
    let of = tisty_core::event::Thing::Doc(page.id);
    let laid = Shelf::of(&room.paths()).propose(&Asked {
        by: &by,
        of: Some(&of),
        text,
        now: Some(&now),
        read: Some(&print_of_text(&now)),
        why: None,
        at: jiff::Timestamp::now(),
    });
    let Proposed::As(id) = laid.unwrap() else {
        panic!("it does not wait");
    };
    json!({ "review": Name::Proposed(id).to_string() })
}

#[test]
fn what_is_proposed_is_compared_for_who_proposed_it_or_reads_what_waits() {
    let room = room();
    let page = room.page(UNO);
    let proposes = holding(&[DOCS, "reviews.propose"]);
    let waits = proposed(&room, &proposes, &page, DOS);
    let args = json!({ "was": of(&page), "now": waits });

    let said = room.ok(&proposes, "history.compare", args.clone());
    assert_eq!(changes(&said), ["same", "removed", "added"], "{said}");

    let mut another = proposes.clone();
    another.id = "another-one".to_owned();
    let refused = room.no(&another, "history.compare", args.clone());
    assert_eq!(refused, Refused::Missing);
    let mut reads = holding(&[DOCS, "reviews.read"]);
    reads.id = "another-one".to_owned();
    room.ok(&reads, "history.compare", args);
    let version = json!({ "of": waits });
    assert_eq!(room.no(&reads, "history.get", version), Refused::Unfit);
}

#[test]
fn a_right_guess_put_in_a_proposal_is_told_as_different_as_a_wrong_one() {
    let room = room();
    let who = holding(&[DOCS, "reviews.propose"]);
    let holding = |token: &str| format!("first\ntoken: {token}\nlast\n");
    let page = room.page(&holding(TOKEN));
    let mut told = Vec::new();
    for guess in [TOKEN.to_owned(), TOKEN.replace('a', "z")] {
        let waits = proposed(&room, &who, &page, &(holding(&guess) + "more\n"));
        let args = json!({ "was": of(&page), "now": waits });
        let said = room.ok(&who, "history.compare", args);
        assert!(!said.to_string().contains(&guess), "{said}");
        told.push(said);
    }
    assert_eq!(told[0], told[1]);
}

#[test]
fn two_versions_with_a_key_read_the_same_whether_it_stayed_or_changed() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    let holding = |token: &str, end: &str| format!("token: {token}\n{end}\n");
    let other = TOKEN.replace('a', "z");
    let bodies = [
        holding(TOKEN, "one"),
        holding(TOKEN, "two"),
        holding(&other, "one"),
        holding(&other, "two"),
    ];
    for (turn, body) in bodies.iter().enumerate() {
        room.file_says(&page, body);
        room.asked_at(&page, &who.id, None, turn as i64);
    }
    let compared = |was: &str, now: &str| {
        let named = |text| then_as(&room, &who, &page, text);
        let args = json!({ "was": named(was), "now": named(now) });
        room.ok(&who, "history.compare", args)
    };

    let kept = compared(&bodies[0], &bodies[1]);
    assert_eq!(changes(&kept), ["same", "removed", "added"], "{kept}");
    assert_eq!(kept, compared(&bodies[0], &bodies[3]));
    let changed = compared(&bodies[0], &bodies[2]);
    assert_eq!(changes(&changed), ["same"], "{changed}");
    assert!(!changed.to_string().contains(TOKEN) && !changed.to_string().contains(&other));
}

/// How the key a plugin tries to guess came to be kept.
#[derive(Debug, Clone, Copy)]
enum Had {
    ByTheCut,
    ByAnother,
    UnderItsName,
    AmongAllItMayKeep,
}

/// Neither fits inside an id, which is made of hexadecimal digits.
const RIGHT: &str = "zq-4821";
const WRONG: &str = "zq-4822";

/// All that a plugin is told once it writes a document with a guess of the key it had, and has it kept.
fn told_after_guessing(had: Had, guess: &str) -> String {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    let says = |pin: &str| format!("uno\npassword: {pin}\ndos\n");
    let ok = |name: &str, args: Value| room.ok(&who, name, args);
    let listed = || ok("history.list", json!({ "of": of(&page) }));
    match had {
        Had::ByTheCut => {
            room.plugin_writes(&page, "scribbler", &says(RIGHT));
            room.plugin_writes(&page, "painter", "between\n");
        }
        _ => {
            room.file_says(&page, &says(RIGHT));
            room.asked_at(&page, "another", None, -100_000_000);
            room.file_says(&page, "between\n");
        }
    }
    let first = then_as(&room, &who, &page, &says(RIGHT));
    assert!(
        items(&listed()).iter().any(|one| one["of"] == first),
        "{had:?}"
    );
    if matches!(had, Had::UnderItsName | Had::AmongAllItMayKeep) {
        ok(KEEP, json!({ "of": first, "name": "first" }));
    }
    if matches!(had, Had::AmongAllItMayKeep) {
        for turn in 0..named::EACH_AT_MOST {
            room.file_says(&page, &format!("{turn}\n"));
            room.asked_at(&page, &who.id, None, turn as i64);
        }
    }

    let before = jiff::Timestamp::now();
    room.plugin_writes(&page, &who.id, &says(guess));
    let kept = ok(KEEP, json!({ "of": of(&page) }));
    assert_eq!(kept["things"][0], first);
    let compared = ok("history.compare", json!({ "was": first, "now": of(&page) }));
    assert_eq!(changes(&compared), ["same"], "{compared}");
    assert_eq!(compared["veiled"], 1, "{compared}");
    let mut told = vec![kept, compared, listed()];
    room.plugin_writes(&page, "scribbler", "after\n");
    told.push(listed());
    ok(KEEP, json!({ "of": first, "name": "mine" }));
    told.push(listed());
    let mut got = ok("history.get", json!({ "of": first }));
    got["text"] = json!(unnumbered(got["text"].as_str().unwrap()));
    told.push(got);
    for one in &mut told {
        for card in one["items"].as_array_mut().into_iter().flatten() {
            if let Some(at) = card["at"].as_str() {
                card["at"] = json!(at.parse::<jiff::Timestamp>().unwrap() >= before);
            }
        }
    }
    let said = json!(told).to_string();
    assert!(!said.contains(RIGHT) && !said.contains(guess), "{said}");
    said.replace(first["version"].as_str().unwrap(), "first")
        .replace(&page.file, "page")
}

#[test]
fn nothing_of_a_document_tells_whether_its_key_was_guessed() {
    for had in [
        Had::ByTheCut,
        Had::ByAnother,
        Had::UnderItsName,
        Had::AmongAllItMayKeep,
    ] {
        let (right, wrong) = (
            told_after_guessing(had, RIGHT),
            told_after_guessing(had, WRONG),
        );
        assert_eq!(right, wrong, "{had:?}");
    }
}

#[test]
fn keeping_each_change_stays_within_the_room_by_letting_go_of_its_own_older_ones() {
    let room = room();
    let who = all_of_it();
    let (big, page) = (room.page(UNO), room.page(UNO));
    for (turn, body) in ["older one here\n", "older two here\n"].iter().enumerate() {
        room.file_says(&page, body);
        room.asked_at(&page, &who.id, None, turn as i64 - 100_000_000);
    }
    room.file_says(&page, UNO);
    room.person_writes(&page, DOS);
    let all = named::ONE_WEIGHS_AT_MOST;
    fill_the_room(&room, &big, &who.id, all - DOS.len() as u64 - 2);
    room.ok(&who, KEEP, json!({ "of": of(&page), "when": "always" }));

    room.person_writes(&page, TRES);

    assert_eq!(room.kept_by(&page, &who.id), [print_of_text(DOS)]);
    assert!(named::weighs(room.paths().data(), &who.id) <= all);
}

#[test]
fn a_list_of_versions_that_cannot_be_read_does_not_stop_a_removal() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.ok(&who, KEEP, json!({ "of": of(&page), "when": "always" }));
    let paths = room.paths();
    let keeps = paths
        .data()
        .join("history")
        .join(&page.file)
        .join("asked/keeps.json");
    std::fs::write(&keeps, "torn").unwrap();
    let records = paths.plugins().join(tisty_plugin::record::RECORDS);
    std::fs::create_dir_all(&records).unwrap();
    let record = records.join(format!("{}.json", who.id));
    std::fs::write(&record, "{}").unwrap();

    crate::plugins::running::installing::removed(&paths, &who).unwrap();

    assert!(!record.exists());
    assert_eq!(std::fs::read_to_string(keeps).unwrap(), "torn");
}

#[test]
fn each_change_stops_only_where_a_permission_no_longer_reaches() {
    let room = room();
    let (mine, other) = (room.folder("mine"), room.folder("other"));
    let inside = room.page_in(UNO, Some(mine));
    let outside = room.page_in(UNO, Some(other));
    let who = all_of_it();
    for page in [&inside, &outside] {
        room.ok(&who, KEEP, json!({ "of": of(page), "when": "always" }));
    }
    let asks = || [&inside, &outside].map(|page| room.asks_each(page, &who.id));

    heard(&room.session, &who);
    assert_eq!(asks(), [true, true]);

    let mut less = who.clone();
    less.granted[2] = grant(KEEP, Reach::Folder(mine.to_string()));
    heard(&room.session, &less);
    assert_eq!(asks(), [true, false]);

    heard(&room.session, &holding(&[DOCS, READ]));
    assert_eq!(asks(), [false, false]);
}

#[test]
fn versions_hidden_past_a_whole_page_leave_no_next() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    for turn in 0..5 {
        room.file_says(&page, &format!("---\ndiary: on\n---\n\nhidden {turn}\n"));
        room.asked_at(&page, &who.id, None, turn);
    }
    for turn in 0..50 {
        room.file_says(&page, &format!("turn {turn}\n"));
        room.asked_at(&page, &who.id, None, 10 + turn);
    }
    room.file_says(&page, DOS);

    let listed = room.ok(&who, "history.list", json!({ "of": of(&page) }));

    assert_eq!(items(&listed).len(), 50);
    assert_eq!(listed["next"], Value::Null);
}

#[test]
fn what_the_document_says_now_is_not_listed_when_only_another_kept_it() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    room.asked_at(&page, "another", None, 0);

    let listed = room.ok(&who, "history.list", json!({ "of": of(&page) }));
    assert!(items(&listed).is_empty(), "{listed}");

    room.asked_at(&page, &who.id, None, 1);
    let listed = room.ok(&who, "history.list", json!({ "of": of(&page) }));
    assert_eq!(prints_in(&listed), [print_of_text(UNO)]);
}

fn numbered(word: &str, many: usize) -> String {
    (0..many).map(|n| format!("{word}{n}\n")).collect()
}

#[test]
fn a_long_version_to_go_back_to_is_shown_whole() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    let long = numbered("line ", 2_001);
    room.was(&page, &who, &long, UNO);

    let looked = room.ok(&who, RESTORE, json!({ "of": then(&page, &long) }));

    assert_eq!(looked["kind"], "ask");
    assert_eq!(looked["lines"], json!([]));
    assert_eq!(looked["cut"], true);
    assert_eq!(
        looked["whole"].as_str().unwrap().trim_end(),
        long.trim_end()
    );
    assert_eq!(room.body(&page), UNO);
}

#[test]
fn what_follows_a_cut_starts_at_its_own_line_on_each_side() {
    let room = room();
    let who = holding(&[]);
    let tail = numbered("tail ", 10);
    for lost in [5_000, 3_000] {
        let was = numbered("a", 5_000) + &tail;
        let now = numbered("b", lost) + &tail;
        let args = json!({ "was": words(&was), "now": words(&now) });

        let said = room.ok(&who, "history.compare", args);

        assert_eq!(said["cut"], true);
        assert_eq!(changes(&said), ["removed", "added", "same"]);
        let last = items(&said).pop().unwrap();
        assert_eq!(last["was"], 5_001);
        assert_eq!(last["now"], lost + 1);
        assert_eq!(last["text"], tail.trim_end());
    }
}

#[test]
fn an_equal_line_before_the_gap_does_not_join_the_run_after_it() {
    let room = room();
    let tail = numbered("tail ", 10);
    let side = |word: &str, many: usize| {
        numbered(word, many).replacen(&format!("{word}1999\n"), "shared\n", 1) + &tail
    };
    let args = json!({ "was": words(&side("a", 5_000)), "now": words(&side("b", 3_000)) });

    let said = room.ok(&holding(&[]), "history.compare", args);

    assert_eq!(changes(&said), ["removed", "added", "same", "same"]);
    let all = items(&said);
    assert_eq!(
        (&all[2]["text"], &all[2]["was"], &all[2]["now"]),
        (&json!("shared"), &json!(2_000), &json!(2_000))
    );
    assert_eq!(
        (&all[3]["was"], &all[3]["now"]),
        (&json!(5_001), &json!(3_001))
    );
}

const SKILL: &str = "---\nagent: skill\n---\n\nbe kind\n";

fn robots_folder(room: &Room, name: &str, icon: Option<&str>, parent: Option<Ulid>) -> Ulid {
    let id = Ulid::generate();
    let d = FolderAdd {
        name: name.into(),
        order: "a0".into(),
        parent,
        icon: icon.map(str::to_owned),
        color: None,
        computer: None,
    };
    room.commit(Op::FolderAdd { id, d });
    id
}

pub(in crate::plugins::calls::history) fn assistants(room: &Room) -> Ulid {
    robots_folder(room, "AGENTS", Some("robot"), None)
}

fn let_into_assistants() -> Installed {
    let granted = [DOCS, RESTORE].map(|id| grant(id, Reach::Root(Root::Agents)));
    record(WHO, Provenance::Reviewed, granted.to_vec())
}

fn goes_back(room: &Room, who: &Installed, page: &Page, to: &str) {
    let was = room.body(page);
    let (args, over) = room.shown(who, page, to);
    assert_eq!(room.body(page), was);
    assert_eq!(over, print_of_text(&was));

    room.yes(who, &args, &over).unwrap();

    assert_eq!(room.body(page), to);
    assert_eq!(room.reads_back(page, &was).unwrap(), was.as_bytes());
}

#[test]
fn let_into_the_folder_of_assistants_a_rule_goes_back_on_the_yes() {
    let room = room();
    let robots = assistants(&room);
    let mut reading = let_into_assistants();
    let read = grant(DOCS, Reach::Everything);
    reading.declared.push(read.clone());
    reading.granted.push(read);
    let deeper = robots_folder(&room, "inner", None, Some(robots));

    for who in [let_into_assistants(), reading] {
        for folder in [robots, deeper] {
            let rule = room.page_in(RULE, Some(folder));
            room.was(&rule, &who, OTHER_RULE, RULE);
            goes_back(&room, &who, &rule, OTHER_RULE);
        }
    }

    let who = let_into_assistants();
    let common = room.page_in(DOS, Some(robots));
    room.was(&common, &who, UNO, DOS);
    goes_back(&room, &who, &common, UNO);

    let rule = room.page_in(RULE, Some(robots));
    let under = room.page_under(DOS, &rule);
    room.was(&under, &who, UNO, DOS);
    goes_back(&room, &who, &under, UNO);
}

#[test]
fn the_folder_of_assistants_opens_to_no_other_reach() {
    let room = room();
    let robots = assistants(&room);
    let inner = robots_folder(&room, "inner", None, Some(robots));
    let mine = room.folder("mine");
    let inside = room.page_in(RULE, Some(inner));
    let beside = room.page_in(RULE, Some(robots));
    for page in [&inside, &beside] {
        room.was(page, &all_of_it(), OTHER_RULE, RULE);
    }
    let held = |reach: Reach, within: Option<Ulid>| {
        let mut one = grant(RESTORE, reach);
        one.within = within.map(|id| id.to_string());
        let read = grant(DOCS, Reach::Everything);
        record(WHO, Provenance::Reviewed, vec![read, one])
    };
    let narrowed = held(Reach::Everything, Some(inner));
    let by_folder = held(Reach::Folder(inner.to_string()), None);
    let of_mine = held(Reach::Folder(mine.to_string()), None);

    for who in [held(Reach::Everything, None), narrowed.clone(), by_folder] {
        let args = json!({ "of": then(&inside, OTHER_RULE) });
        let fault = room.call(&who, RESTORE, args.clone()).unwrap_err();
        assert_eq!(fault.why, Refused::Unfit);
        assert_eq!(fault.reason.unwrap().code, "agentDocNotForPlugins");
        assert_eq!(
            room.yes(&who, &args, &print_of_text(RULE)),
            Err(Refused::Unfit)
        );
    }
    for (who, page) in [(&narrowed, &beside), (&of_mine, &inside)] {
        let args = json!({ "of": then(page, OTHER_RULE) });
        assert_eq!(room.no(who, RESTORE, args.clone()), Refused::Missing);
        assert_eq!(
            room.yes(who, &args, &print_of_text(RULE)),
            Err(Refused::Missing)
        );
    }
    assert_eq!(room.body(&inside), RULE);
    assert_eq!(room.body(&beside), RULE);
}

#[test]
fn with_the_folder_of_assistants_what_a_document_is_still_stays() {
    let room = room();
    let robots = assistants(&room);
    let who = let_into_assistants();
    let page = |now: &str, then: &str| {
        let page = room.page_in(now, Some(robots));
        room.was(&page, &who, then, now);
        page
    };

    unfit_to_go_back(
        &room,
        &who,
        &page(RULE, SKILL),
        SKILL,
        "another agent: value",
    );
    unfit_to_go_back(
        &room,
        &who,
        &page(RULE, UNO),
        UNO,
        "no agent: in the version",
    );
    unfit_to_go_back(
        &room,
        &who,
        &page(UNO, RULE),
        RULE,
        "a version that was a rule",
    );

    let linked = page(RULE, OTHER_RULE);
    let folder = room.paths().private().join("addon-linked").join("another");
    std::fs::create_dir_all(&folder).unwrap();
    let book = json!({
        "machine": tisty_core::machine::here().unwrap(),
        "files": { "a.md": { "print": "p", "doc": linked.file } },
    });
    std::fs::write(folder.join("book.json"), book.to_string()).unwrap();
    unfit_to_go_back(&room, &who, &linked, OTHER_RULE, "linked to a file");

    let compacted = page(RULE, OTHER_RULE);
    room.commit(Op::DocCompacted {
        id: compacted.id,
        print: Some(print_of_text(RULE)),
        before: None,
    });
    unfit_to_go_back(
        &room,
        &who,
        &compacted,
        OTHER_RULE,
        "a compaction not judged",
    );

    let outside = room.page(UNO);
    room.was(&outside, &who, DOS, UNO);
    let args = json!({ "of": then(&outside, DOS) });
    assert_eq!(room.no(&who, RESTORE, args), Refused::Missing);
}

fn refused_to_become(now: &str, then_was: &str) {
    let room = room();
    let robots = assistants(&room);
    let who = let_into_assistants();
    let page = room.page_in(now, Some(robots));
    room.was(&page, &who, then_was, now);

    unfit_to_go_back(&room, &who, &page, then_was, then_was);
}

#[test]
fn a_common_document_does_not_go_back_to_a_rule_with_a_quoted_key() {
    refused_to_become(UNO, "---\n\"agent\": rule\n---\n\nbe kind\n");
}

#[test]
fn a_rule_in_a_block_past_the_value_limit_does_not_go_back_as_a_skill() {
    let long = "x".repeat(front::VALUE_AT_MOST + 1);
    refused_to_become(
        &format!("---\nagent: rule\nnote: {long}\n---\n\nbe kind\n"),
        &format!("---\nagent: skill\nnote: {long}\n---\n\nbe kind\n"),
    );
}

const RULED: &str = "agent: global/rule/a.md\n";

fn headed(header: &str) -> String {
    format!("---\n{header}---\n\nbe kind\n")
}

#[test]
fn what_an_assistant_takes_a_document_for_never_changes_however_its_header_says_it() {
    let long = "x".repeat(front::VALUE_AT_MOST + 1);
    let many: String = (0..33).map(|n| format!("k{n}: v\n")).collect();
    for (now, then_was) in [
        (
            " agent: global/rule/a.md\ntitle: x\n",
            " agent: global/skill/b.md\ntitle: x\n",
        ),
        (
            "agent:\n# c\n- global/rule/a.md\n",
            "agent:\n# c\n- global/skill/b.md\n",
        ),
        (
            "agent:\n\n- global/rule/a.md\n",
            "agent:\n\n- global/memory/b.md\n",
        ),
        (
            "agent: global/rule/a.md\n# c\n  crlf\n",
            "agent: global/rule/a.md\n# c\n  as-is\n",
        ),
        (
            "agent: global/rule/a.md\nword\n  crlf\n",
            "agent: global/rule/a.md\nword\n",
        ),
        (RULED, &format!("{RULED}title: {long}\n")),
        (&format!("{RULED}title: {long}\n"), RULED),
        (&format!("{RULED}{many}"), RULED),
        (
            "agent: global/rule/a.md\nAGENT: global/skill/b.md\n",
            "AGENT: global/skill/b.md\nagent: global/rule/a.md\n",
        ),
    ] {
        refused_to_become(&headed(now), &headed(then_was));
    }
}

#[test]
fn when_a_hook_runs_never_changes_by_going_back() {
    let hook = |when: &str| {
        format!(
            "---\nagent: global/hook/a.sh\nhook-event: {when}\nhook-tools: any\nhook-timeout: 10\nhook-agents: claude-code\n---\n```sh\necho hi\n```\n"
        )
    };
    for other in ["prompt", "nothing"] {
        refused_to_become(&hook("start"), &hook(other));
    }
}

#[test]
fn a_rule_goes_back_to_a_header_that_says_the_same_another_way() {
    let room = room();
    let robots = assistants(&room);
    let who = let_into_assistants();
    for then_was in [
        headed("agent: global/rule/a.md\ntitle: x\n"),
        "---\nagent: global/rule/a.md\n...\n\nbe kind\n".to_owned(),
    ] {
        let rule = room.page_in(&headed(RULED), Some(robots));
        room.was(&rule, &who, &then_was, &headed(RULED));
        goes_back(&room, &who, &rule, &then_was);
    }
}

#[test]
fn a_document_of_assistants_that_mirror_keeps_with_a_file_is_taken_back() {
    use tisty_core::mirror::{Target, Union, Ways};
    let room = room();
    let robots = assistants(&room);
    let who = let_into_assistants();
    let rule = room.page_in(RULE, Some(robots));
    room.was(&rule, &who, OTHER_RULE, RULE);
    let union = Union {
        of: tisty_core::selecting::Selection {
            folder: Some(robots),
            ..Default::default()
        },
        own: Default::default(),
        to: vec![Target {
            place: "notes".to_owned(),
            at: "{title}.md".to_owned(),
            when: Default::default(),
            form: Default::default(),
            part: None,
            calls: Vec::new(),
        }],
        ways: Ways {
            out: true,
            back: true,
        },
        asks: Ways::default(),
        elsewhere: false,
        first: false,
        born: None,
        comes: false,
        shaped: None,
    };
    let whose = tisty_core::event::Whose {
        plugin: WHO.to_owned(),
        loose: false,
    };
    let ops = {
        let now = crate::held(&room.session);
        let unions = vec![("rules".to_owned(), Some(union.clone()))];
        let by = &now.config.device_id;
        now.state
            .mirroring(by, jiff::Timestamp::now(), &whose, unions)
            .unwrap()
    };
    for op in ops {
        room.commit(op);
    }
    let kept: Vec<Option<Union>> = crate::held(&room.session)
        .state
        .mirrors()
        .map(|one| one.union)
        .collect();
    assert_eq!(kept, [Some(union)]);

    goes_back(&room, &who, &rule, OTHER_RULE);
}

#[test]
fn docs_update_stays_shut_to_who_writes_in_the_folder_of_assistants() {
    let room = room();
    let robots = assistants(&room);
    let held = [DOCS, "docs.write"].map(|id| grant(id, Reach::Root(Root::Agents)));
    let who = record(WHO, Provenance::Reviewed, held.to_vec());
    let rule = room.page_in(RULE, Some(robots));
    let args = json!({ "id": rule.file, "print": print_of_text(RULE), "text": OTHER_RULE });

    let fault = crate::plugins::asking::writing::testing::call(
        &room.session,
        &who,
        tisty_plugin::bridge::Method::DocsUpdate,
        &args,
        &crate::plugins::asking::writing::Hand::default(),
        &|| false,
    )
    .err()
    .unwrap();

    assert_eq!(fault.why, Refused::Unfit);
    assert_eq!(fault.reason.unwrap().code, "agentDocNotForPlugins");
    assert_eq!(room.body(&rule), RULE);
}

#[test]
fn a_name_hides_nothing_and_turns_nothing_around() {
    let room = room();
    let who = all_of_it();
    let page = room.page(UNO);
    let named = |name: &str| json!({ "of": of(&page), "name": name });

    room.ok(&who, KEEP, named("sig\u{202e}ned\u{200b} v1"));
    room.person_writes(&page, DOS);

    let listed = room.ok(&who, "history.list", json!({ "of": of(&page) }));
    assert_eq!(items(&listed)[0]["name"], "signed v1");
    let fault = room.call(&who, KEEP, named("\u{202e}")).unwrap_err();
    assert_eq!(fault, Fault::invalid("name"));
}

#[test]
fn going_back_says_when_an_assistant_reads_the_document() {
    let room = room();
    let robots = assistants(&room);
    let who = let_into_assistants();
    let common = room.page(DOS);
    let rule = room.page_in(RULE, Some(robots));
    room.was(&rule, &who, OTHER_RULE, RULE);
    room.was(&common, &all_of_it(), UNO, DOS);

    let looked = room.ok(&who, RESTORE, json!({ "of": then(&rule, OTHER_RULE) }));
    assert_eq!(looked["forAssistants"], true);
    let looked = room.ok(&all_of_it(), RESTORE, json!({ "of": then(&common, UNO) }));
    assert_eq!(looked["forAssistants"], Value::Null);
}
