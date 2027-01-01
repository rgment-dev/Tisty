use jiff::ToSpan;
use serde_json::json;
use tisty_core::Op;
use tisty_core::api::documents::docs::{self, print_of_text};
use tisty_core::api::documents::history::named;
use tisty_core::api::mcp::hook_meter::{Declared, Score, Signal, SignalKind, Wait};
use tisty_core::api::mcp::hook_runs::Outcome;
use tisty_core::api::mcp::skill_runs::{By, SkillRun};
use tisty_core::api::programs::scripts;
use tisty_core::api::tasks::seats;
use tisty_core::event::{
    self, DocAdd, Filed, FolderAdd, ListAdd, LogAdd, Said, StepAdd, TaskAdd, TaskMove,
};
use tisty_core::model::{FolderId, ListId};
use tisty_plugin::calls::activity::{
    Activity, ActivityDay, ActivityShare, DeedKind, NoteTone, RunEnd,
};
use tisty_plugin::manifest::{Reach, Root};
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::super::docs::doc_since;
use super::super::facts::outside;
use super::super::strangers::strangers;
use super::super::{DOCS, HISTORY, JOURNAL, READ, TASKS, weighed};
use super::*;
use crate::answers::agents_sync::tests::HERE;
use crate::housed::Housed;
use crate::plugins::door::pass::testing::{pass, passing};
use crate::plugins::kept::approved::Approved;

const WHO: &str = "scribe";
const DAY: i64 = 24 * 60 * 60;
const TOKEN: &str = "ghp_1234567890abcdefghijklmnopqrstuvwx";
const OTHER_TOKEN: &str = concat!("ghp_", "zyxwvutsrqponmlkjihgfedcba0987654321");

struct Room {
    session: Housed<Mutex<Session>>,
    homes: Option<Homes>,
    now: Timestamp,
}

struct Page {
    id: Ulid,
    file: String,
}

fn room() -> Room {
    let session = Housed::new(|at| {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        let mut session = Session::at(paths).unwrap();
        session.locale = Some("en-US".to_owned());
        Mutex::new(session)
    });
    Room {
        session,
        homes: None,
        now: Timestamp::now(),
    }
}

fn grant(id: &str, reach: Reach) -> Grant {
    Grant {
        id: id.to_owned(),
        required: false,
        reach,
        within: None,
    }
}

fn holding(granted: Vec<Grant>) -> Installed {
    Installed {
        id: WHO.to_owned(),
        name: WHO.to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.1.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Reviewed,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

fn everywhere(permissions: &[&str]) -> Installed {
    let all = permissions.iter();
    holding(all.map(|one| grant(one, Reach::Everything)).collect())
}

fn within(folder: FolderId, permissions: &[&str]) -> Installed {
    let mut who = everywhere(permissions);
    for one in who.granted.iter_mut().filter(|one| one.id == READ) {
        one.within = Some(folder.to_string());
    }
    who
}

fn folder(name: &str, parent: Option<FolderId>) -> FolderAdd {
    FolderAdd {
        name: name.to_owned(),
        order: "a".to_owned(),
        parent,
        icon: None,
        color: None,
        computer: None,
    }
}

impl Room {
    fn commit(&self, op: Op) {
        held(&self.session).commit(op).unwrap();
    }

    fn folder(&self, name: &str) -> FolderId {
        let id = Ulid::generate();
        self.commit(Op::FolderAdd {
            id,
            d: folder(name, None),
        });
        id
    }

    fn page(&self, body: &str, folder: Option<FolderId>) -> Page {
        let made = {
            let now = held(&self.session);
            docs::create(&now.paths.docs(), &now.config.device_id, body).unwrap()
        };
        let id = Ulid::generate();
        let d = DocAdd {
            file: made.id.clone(),
            order: made.id.clone(),
            said: Some(Said::of(body)),
            folder,
            ..DocAdd::default()
        };
        self.commit(Op::DocAdd { id, d });
        Page { id, file: made.id }
    }

    fn at(&self, page: &Page) -> std::path::PathBuf {
        let docs = held(&self.session).paths.docs();
        docs.join(format!("{}.md", page.file))
    }

    fn body(&self, page: &Page) -> String {
        std::fs::read_to_string(self.at(page)).unwrap()
    }

    fn keeps(&self, page: &Page) {
        let paths = held(&self.session).paths.clone();
        let ask = named::Asked {
            by: WHO,
            name: None,
            version: None,
            at: self.now,
            room: u64::MAX,
            blind: false,
        };
        named::keep(&paths.docs(), paths.data(), &page.file, &ask).unwrap();
    }

    fn says(&self, page: &Page, body: &str) {
        std::fs::write(self.at(page), body).unwrap();
        self.commit(Op::DocSaid {
            id: page.id,
            d: Said::of(body),
        });
    }

    fn list(&self) -> ListId {
        let id = Ulid::generate();
        let d = ListAdd {
            name: "Errands".to_owned(),
            order: "a".to_owned(),
            color: None,
        };
        self.commit(Op::ListAdd { id, d });
        id
    }

    fn task(&self, list: Option<ListId>) -> Ulid {
        let id = Ulid::generate();
        let d = TaskAdd {
            list,
            ..TaskAdd::new("Buy bread", "a")
        };
        self.commit(Op::TaskAdd { id, d });
        id
    }

    fn looked<'a>(&'a self, pass: &'a Pass) -> Looked<'a> {
        Looked {
            session: &self.session,
            pass,
            stopped: &|| false,
            here: HERE,
            homes: self.homes.as_ref(),
            now: self.now,
            zone: TimeZone::UTC,
            seen: Seen::default(),
        }
    }

    fn all(&self, who: &Installed, args: Value) -> Result<Vec<ActivityItem>, Refused> {
        let args = read(&args).map_err(|fault: Fault| fault.why)?;
        let said = self
            .looked(&passing(who))
            .told(args)
            .map_err(|fault| fault.why)?;
        Ok(said.items)
    }

    /// Of one thing alone, and one that is not there as refused, to say it in a line.
    fn asked(&self, who: &Installed, mut args: Value) -> Result<Activity, Refused> {
        args["of"] = json!([args["of"].take()]);
        let [one] = <[_; 1]>::try_from(self.all(who, args)?).unwrap();
        one.activity.ok_or(Refused::Missing)
    }

    fn of(&self, who: &Installed, page: &Page) -> Result<Activity, Refused> {
        self.asked(who, json!({ "of": { "doc": page.file } }))
    }

    fn of_task(&self, who: &Installed, id: Ulid) -> Result<Activity, Refused> {
        self.asked(who, json!({ "of": { "task": id.to_string() } }))
    }

    fn changes(&self, who: &Installed, page: &Page) -> u32 {
        changes(&self.of(who, page).unwrap())
    }

    fn ago(&self, days: i64) -> Timestamp {
        Timestamp::from_second(self.now.as_second() - days * DAY).unwrap()
    }

    fn script(&self, name: &str) {
        self.script_with(name, &[]);
    }

    fn script_of(&self, name: &str, of: event::Thing) {
        self.approved(name, &[], Some(of));
    }

    /// How each of its lines is called, which is by its own name when it has none.
    fn script_with(&self, name: &str, lines: &[&str]) -> Vec<String> {
        self.approved(name, lines, None)
    }

    fn approved(&self, name: &str, lines: &[&str], of: Option<event::Thing>) -> Vec<String> {
        let line = |one: &&str| scripts::Line {
            name: (*one).to_owned(),
            vars: BTreeMap::new(),
            answers: Vec::new(),
            about: None,
        };
        let wanted = scripts::Wanted {
            owner: WHO.to_owned(),
            name: name.to_owned(),
            script: "git commit".to_owned(),
            place: None,
            distro: None,
            seconds: 30,
            manner: scripts::Manner {
                lines: lines.iter().map(line).collect(),
                of,
                ..scripts::Manner::default()
            },
        };
        let home = held(&self.session).paths.plugins();
        scripts::approve(&home, &wanted, self.ago(20)).unwrap();
        match scripts::kept(&home, WHO, name) {
            scripts::Kept::Here(approval) => approval.keys(),
            _ => panic!("{name} was approved"),
        }
    }

    fn ran(&self, days: i64, key: &str, outcome: Outcome, code: Option<i32>, ms: u64) {
        self.ran_foreseen(days, key, (outcome, code, ms), code.map(|_| false));
    }

    /// A run of a script of its own, hung from that when it was called.
    fn ran_of(&self, days: i64, name: &str, of: Option<event::Thing>) {
        let mut run = hook_runs::Run::asked(self.ago(days), &scripts::key(WHO, name), "", "");
        run.outcome = Outcome::Ran;
        run.of = of;
        let cache = held(&self.session).paths.cache().join(scripts::CALLS);
        assert!(hook_runs::kept(&cache, &run));
    }

    fn runs(&self, who: &Installed, name: &str) -> Result<u32, Refused> {
        let said = self.asked(who, json!({ "of": { "script": name } }))?;
        Ok(said.days.iter().filter_map(|day| day.runs).sum())
    }

    fn ran_foreseen(
        &self,
        days: i64,
        key: &str,
        (outcome, code, ms): (Outcome, Option<i32>, u64),
        foreseen: Option<bool>,
    ) {
        let mut run = hook_runs::Run::asked(self.ago(days), key, "program", "");
        run.outcome = outcome;
        run.code = code;
        run.took_ms = Some(ms);
        run.timeout_s = 30;
        run.foreseen = foreseen;
        let cache = held(&self.session).paths.cache().join(scripts::CALLS);
        assert!(hook_runs::kept(&cache, &run));
    }
}

fn changes(said: &Activity) -> u32 {
    said.days.iter().filter_map(|day| day.changes).sum()
}

#[test]
fn each_day_is_told_and_one_with_nothing_is_zero() {
    let room = room();
    let page = room.page("# Trip\n\none two\n", None);
    let said = room.of(&everywhere(&[DOCS, READ]), &page).unwrap();
    assert_eq!(said.days.len(), 31);
    let (today, before) = said.days.split_last().unwrap();
    assert_eq!((today.changes, today.words), (Some(1), Some(4)));
    assert_eq!((today.reads, today.runs, today.failed), (None, None, None));
    assert!(
        before
            .iter()
            .all(|day| (day.changes, day.words) == (None, None))
    );
    assert_eq!(said.since, None);
    let whole = room.now.to_zoned_datetime(TimeZone::UTC).date();
    assert_eq!(today.day, whole.to_string());
}

#[test]
fn it_ends_with_what_it_told_from_and_not_with_the_rest() {
    let room = room();
    let page = room.page("# Trip\n", None);
    let who = everywhere(&[DOCS, TASKS, HISTORY, READ]);
    let stands = |of: Value, left: &[&str]| {
        let pass = pass(&who, "activity.get");
        let args = read(&json!({ "of": [of] }))
            .map_err(|fault: Fault| fault.why)
            .unwrap();
        let said = room.looked(&pass).told(args);
        assert!(said.unwrap().items[0].activity.is_some());
        let approved = Approved::default();
        assert!(approved.open(everywhere(left)));
        pass.stands(&approved)
    };
    let doc = json!({ "doc": page.file });
    assert!(stands(doc.clone(), &[DOCS, HISTORY, READ]));
    assert!(!stands(doc.clone(), &[TASKS, HISTORY, READ]));
    assert!(!stands(doc, &[DOCS, TASKS, READ]));
    let task = json!({ "task": room.task(None).to_string() });
    assert!(stands(task.clone(), &[TASKS, READ]));
    assert!(!stands(task, &[DOCS, HISTORY, READ]));
}

#[test]
fn it_takes_both_reading_it_and_reading_what_happened() {
    let room = room();
    let page = room.page("# Trip\n", None);
    let lacks = |said| matches!(said, Err(Refused::Denied));
    assert!(lacks(room.of(&everywhere(&[READ]), &page)));
    assert!(lacks(
        room.of_task(&everywhere(&[READ, DOCS]), room.task(None))
    ));
    let missing = |said| matches!(said, Err(Refused::Missing));
    assert!(missing(room.of(&everywhere(&[DOCS]), &page)));
}

#[test]
fn held_to_a_folder_it_tells_only_of_what_is_there() {
    let room = room();
    let (mine, other) = (room.folder("Mine"), room.folder("Other"));
    let who = within(mine, &[DOCS, "tasks.read", READ]);
    let (near, far) = (
        room.page("# A\n", Some(mine)),
        room.page("# B\n", Some(other)),
    );
    assert_eq!(room.changes(&who, &near), 1);
    let missing = |said| matches!(said, Err(Refused::Missing));
    assert!(missing(room.of(&who, &far)));
    assert!(missing(room.of_task(&who, room.task(None))));
    room.script("save.sh");
    let script = json!({ "of": { "script": "save.sh" } });
    assert!(missing(room.asked(&who, script)));
}

#[test]
fn a_script_is_told_to_who_may_know_of_the_document_it_hangs_from() {
    let mut room = room();
    let (mine, other) = (room.folder("Mine"), room.folder("Other"));
    let near = event::Thing::Doc(room.page("# A\n", Some(mine)).id);
    let far = event::Thing::Doc(room.page("# B\n", Some(other)).id);
    let task = event::Thing::Task(room.task(None));
    room.now = room.ago(-5);
    room.script_of("gone.sh", event::Thing::Doc(Ulid::generate()));
    for (name, of) in [("near.sh", near), ("far.sh", far), ("task.sh", task)] {
        room.script_of(name, of.clone());
        room.ran_of(1, name, Some(of));
    }
    let of = |who: &Installed, name: &str| room.runs(who, name);
    let missing = |said| matches!(said, Err(Refused::Missing));
    let held = within(mine, &[READ]);
    assert_eq!(of(&held, "near.sh").unwrap(), 1);
    for name in ["far.sh", "gone.sh", "task.sh", "never.sh"] {
        assert!(missing(of(&held, name)), "{name}");
    }
    let all = everywhere(&[READ]);
    assert_eq!(of(&all, "far.sh").unwrap(), 1);
    assert_eq!(of(&all, "task.sh").unwrap(), 1);
    let mut reads_mine = everywhere(&[READ, DOCS]);
    reads_mine.granted[1].within = Some(mine.to_string());
    assert_eq!(of(&reads_mine, "near.sh").unwrap(), 1);
    assert!(missing(of(&reads_mine, "far.sh")));
}

#[test]
fn a_script_of_a_document_is_told_only_while_that_is_in_reach() {
    let mut room = room();
    let (mine, other) = (room.folder("Mine"), room.folder("Other"));
    let page = room.page("# A\n", Some(other));
    let hangs = event::Thing::Entry(page.id, "one".to_owned());
    let goes = |room: &Room, to| {
        let d = Filed {
            folder: Some(Some(to)),
            ..Filed::default()
        };
        room.commit(Op::DocMove { id: page.id, d });
    };
    room.script_of("save.sh", hangs.clone());
    let who = within(mine, &[READ]);
    let missing = |said| matches!(said, Err(Refused::Missing));
    assert!(missing(room.runs(&who, "save.sh")));
    room.ran_of(1, "save.sh", Some(hangs.clone()));
    goes(&room, mine);
    room.now = room.ago(-5);
    room.ran_of(1, "save.sh", Some(hangs));
    assert_eq!(room.runs(&who, "save.sh").unwrap(), 1);
    goes(&room, other);
    assert!(missing(room.runs(&who, "save.sh")));
}

#[test]
fn what_a_script_ran_while_it_hung_from_something_out_of_reach_is_not_told() {
    let mut room = room();
    let (mine, other) = (room.folder("Mine"), room.folder("Other"));
    let near = event::Thing::Doc(room.page("# A\n", Some(mine)).id);
    let far = event::Thing::Doc(room.page("# B\n", Some(other)).id);
    room.now = room.ago(-5);
    room.script_of("save.sh", near.clone());
    for of in [None, Some(far), Some(near)] {
        room.ran_of(1, "save.sh", of);
    }
    assert_eq!(room.runs(&within(mine, &[READ]), "save.sh").unwrap(), 1);
    assert_eq!(room.runs(&everywhere(&[READ]), "save.sh").unwrap(), 3);
}

#[test]
fn held_to_agents_it_tells_nothing_of_another_folder() {
    let room = room();
    let page = room.page("# Trip\n", None);
    let agents = |id| grant(id, Reach::Root(Root::Agents));
    let who = holding(vec![grant(DOCS, Reach::Everything), agents(READ)]);
    assert!(matches!(room.of(&who, &page), Err(Refused::Missing)));
}

#[test]
fn what_happened_before_it_came_within_reach_is_not_counted() {
    let room = room();
    let (mine, other) = (room.folder("Mine"), room.folder("Other"));
    let who = within(mine, &[DOCS, READ]);
    let page = room.page("# A\n", Some(other));
    room.says(&page, "# A\n\nb\n");
    let d = Filed {
        folder: Some(Some(mine)),
        ..Filed::default()
    };
    room.commit(Op::DocMove { id: page.id, d });
    assert_eq!(room.changes(&who, &page), 0);
    room.says(&page, "# A\n\nb c\n");
    assert_eq!(room.changes(&who, &page), 1);
    assert_eq!(room.changes(&everywhere(&[DOCS, READ]), &page), 3);
}

#[test]
fn a_diary_is_not_there_and_nothing_is_told_of_when_it_was_one() {
    let room = room();
    let who = everywhere(&[DOCS, READ]);
    let page = room.page("---\ndiary: on\n---\n\ndear\n", None);
    assert!(matches!(room.of(&who, &page), Err(Refused::Missing)));
    room.says(&page, "# Trip\n");
    if let Ok(said) = room.of(&who, &page) {
        assert!(changes(&said) <= 1);
    }
}

#[test]
fn a_version_is_named_only_to_who_reads_the_history() {
    let room = room();
    let page = room.page("# A\n", None);
    room.keeps(&page);
    room.says(&page, "# B\n");
    let named = |who: &[&str]| {
        let said = room.of(&everywhere(who), &page).unwrap();
        let named = said.latest.into_iter().map(|one| one.version);
        named.collect::<Vec<_>>()
    };
    assert_eq!(named(&[DOCS, READ]), [None, None]);
    let was = Some(print_of_text("# A\n"));
    assert_eq!(named(&[DOCS, READ, HISTORY]), [None, was]);
}

#[test]
fn a_change_names_only_a_version_its_history_names_and_shows_whole() {
    let room = room();
    let who = everywhere(&[DOCS, READ, HISTORY]);
    let covered = format!("# A\n\n{TOKEN}\n");
    let typed = "---\nkind: another/card\n---\n\n# A\n";
    for (body, told) in [("# A\n", true), (&covered, false), (typed, false)] {
        let page = room.page(body, None);
        room.keeps(&page);
        room.says(&page, "# B\n");
        let said = room.of(&who, &page).unwrap();
        let named: Vec<_> = said.latest.into_iter().map(|one| one.version).collect();
        assert_eq!(named, [None, told.then(|| print_of_text(body))], "{body}");
    }
}

#[test]
fn where_no_name_can_be_made_the_rest_is_told() {
    let room = room();
    let who = everywhere(&[DOCS, READ, HISTORY]);
    let page = room.page("# A\n", None);
    room.keeps(&page);
    room.says(&page, "# B\n");
    let private = held(&room.session).paths.private();
    std::fs::create_dir_all(private.join("veil-key")).unwrap();
    let said = room.of(&who, &page).unwrap();
    assert_eq!(said.latest.len(), 2);
    assert!(said.latest.iter().all(|one| one.version.is_none()));
}

#[test]
fn what_it_cannot_tell_of_is_refused_and_never_told_as_nothing() {
    let room = room();
    let page = room.page("# A\n", None);
    let who = everywhere(&[DOCS, READ]);
    for of in [
        json!({ "folder": room.folder("Mine").to_string() }),
        json!({ "text": "loose" }),
        json!({ "own": "key" }),
        json!({ "doc": page.file, "entry": "x" }),
    ] {
        let said = room.asked(&who, json!({ "of": of }));
        assert!(matches!(said, Err(Refused::Unfit)), "{of}");
    }
}

#[test]
fn too_many_days_or_days_the_wrong_way_round_are_refused() {
    let room = room();
    let page = room.page("# A\n", None);
    let who = everywhere(&[DOCS, READ]);
    let asked = |from: &str, to: &str| {
        let args = json!({ "of": { "doc": page.file }, "from": from, "to": to });
        room.asked(&who, args)
    };
    assert_eq!(asked("2025-01-01", "2026-01-01").unwrap().days.len(), 366);
    assert!(matches!(
        asked("2025-01-01", "2026-01-02"),
        Err(Refused::TooBig)
    ));
    assert!(matches!(
        asked("2026-01-02", "2026-01-01"),
        Err(Refused::Invalid)
    ));
}

#[test]
fn a_task_tells_its_changes_and_not_its_journal_to_who_does_not_read_it() {
    let room = room();
    let task = room.task(None);
    let step = StepAdd {
        step: Ulid::generate(),
        text: "Flour".to_owned(),
        order: "a".to_owned(),
    };
    room.commit(Op::StepAdd { id: task, d: step });
    let note = LogAdd::new(Ulid::generate(), "The shop is shut.");
    room.commit(Op::TaskLog { id: task, d: note });
    let told = |who: &[&str]| changes(&room.of_task(&everywhere(who), task).unwrap());
    assert_eq!(told(&[TASKS, READ]), 2);
    assert_eq!(told(&[TASKS, JOURNAL, READ]), 3);
}

#[test]
fn a_task_brought_to_a_list_it_reads_tells_from_then_on() {
    let room = room();
    let (mine, other) = (room.list(), room.list());
    let task = room.task(Some(other));
    let mut who = everywhere(&[TASKS, READ]);
    who.granted[0].within = Some(mine.to_string());
    assert!(matches!(room.of_task(&who, task), Err(Refused::Missing)));
    let d = TaskMove {
        list: Some(Some(mine)),
        ..TaskMove::default()
    };
    room.commit(Op::TaskMove { id: task, d });
    assert_eq!(changes(&room.of_task(&who, task).unwrap()), 1);
    assert_eq!(
        changes(&room.of_task(&everywhere(&[TASKS, READ]), task).unwrap()),
        2
    );
}

#[test]
fn who_leads_a_task_is_at_it_while_its_seat_is_taken() {
    let room = room();
    let task = room.task(None);
    let who = everywhere(&[TASKS, READ]);
    assert!(room.of_task(&who, task).unwrap().now.is_empty());
    let cache = held(&room.session).paths.cache().to_path_buf();
    let seat = seats::Seat::take(&cache).unwrap();
    let lead = seats::Lead {
        seat: seat.id().to_owned(),
        parent: None,
        at: room.now,
    };
    seats::led(&cache, &task.to_string(), &lead);
    let agent = MadeBy {
        kind: Maker::Agent,
        name: None,
    };
    assert_eq!(room.of_task(&who, task).unwrap().now, [agent]);
    drop(seat);
    assert!(room.of_task(&who, task).unwrap().now.is_empty());
}

#[test]
fn a_script_tells_its_runs_and_nothing_of_agents() {
    let room = room();
    let who = everywhere(&[READ]);
    let of = || room.asked(&who, json!({ "of": { "script": "save.sh" } }));
    assert!(matches!(of(), Err(Refused::Missing)));
    room.script("save.sh");
    for n in 0..18 {
        room.ran(2, "scribe:save.sh", Outcome::Ran, Some(0), 100 + n);
    }
    room.ran(1, "scribe:save.sh", Outcome::Ran, Some(1), 2_340);
    room.ran(1, "scribe:save.sh", Outcome::TimedOut, None, 30_000);
    room.ran(1, "scribe:save.sh", Outcome::TurnedOff, None, 1);
    room.ran(1, "other:save.sh", Outcome::Ran, Some(0), 1);
    let said = of().unwrap();
    let sum = |of: fn(&ActivityDay) -> Option<u32>| said.days.iter().filter_map(of).sum::<u32>();
    assert_eq!((sum(|day| day.runs), sum(|day| day.failed)), (21, 2));
    assert!(said.latest.iter().all(|one| one.by == outside()));
    assert_eq!(said.score, None);
    let words: Vec<&str> = said.notes.iter().map(|one| one.said.as_str()).collect();
    assert_eq!(words[0], "It ended well 18 of 20 times.");
    assert!(words.contains(&"It ran out of time 1 time."));
    assert!(words.contains(&"It ended with code 1 1 time."));
    for word in ["agent", "hook", "skill"] {
        assert!(words.iter().all(|one| !one.to_lowercase().contains(word)));
    }
}

#[test]
fn a_script_of_any_kind_gets_a_score_made_of_what_is_seen_of_it() {
    let room = room();
    let who = everywhere(&[READ]);
    room.script("save.sh");
    for day in 1..=20 {
        room.ran(day, "scribe:save.sh", Outcome::Ran, Some(0), 6_000);
    }
    let of = || {
        room.asked(&who, json!({ "of": { "script": "save.sh" } }))
            .unwrap()
    };
    let said = of();
    assert_eq!(said.score, Some(5));
    let parts: Vec<_> = said
        .parts
        .iter()
        .map(|one| (one.name.as_str(), one.score, one.said.as_str()))
        .collect();
    let unseen =
        "Tisty does not see what it did for the program that called it, so this does not count.";
    let any = "Any program may call it at any time, so there is nothing to compare it with and this does not count.";
    assert_eq!(
        parts,
        [
            ("Reliability", Some(5), "It ended well 20 of 20 times."),
            (
                "Speed",
                Some(5),
                "1 in 10 times it takes more than 20% of its limit of 30.0 s."
            ),
            ("Effect", None, unseen),
            ("What it declares", None, any),
        ]
    );
    assert!(said.parts.iter().all(|one| one.advice.is_none()));

    for _ in 0..5 {
        room.ran(1, "scribe:save.sh", Outcome::Ran, Some(1), 6_000);
    }
    let said = of();
    assert_eq!(said.score, Some(2));
    assert_eq!(
        said.parts[0].advice.as_deref(),
        Some("Look at why it fails.")
    );
}

#[test]
fn a_code_its_author_answered_or_nobody_noted_is_no_failure() {
    let room = room();
    let who = everywhere(&[READ]);
    room.script("save.sh");
    for foreseen in [Some(true), None, Some(false)] {
        let two = (Outcome::Ran, Some(2), 10);
        room.ran_foreseen(1, "scribe:save.sh", two, foreseen);
    }
    let said = room
        .asked(&who, json!({ "of": { "script": "save.sh" } }))
        .unwrap();
    assert_eq!(
        said.days.iter().filter_map(|day| day.failed).sum::<u32>(),
        1
    );
    assert_eq!(said.score, None);
    let words: Vec<&str> = said.notes.iter().map(|one| one.said.as_str()).collect();
    assert_eq!(words[0], "It ended well 2 of 3 times.");
    assert!(words.contains(&"It ended with code 2 1 time."));
    assert!(
        words.iter().any(|one| one.starts_with("No score yet")),
        "{words:?}"
    );
}

#[test]
fn another_plugin_is_never_named() {
    let room = room();
    let who = everywhere(&[READ]);
    let pass = passing(&who);
    let looked = room.looked(&pass);
    let state = held(&room.session).state.clone();
    let by = |via| looked.made_by(&state, None, Some(via)).name;
    assert_eq!(by("plugin:scribe").as_deref(), Some("scribe"));
    assert_eq!(by("plugin:kanban"), None);
}

#[test]
fn how_long_it_took_is_said_as_the_person_writes_it() {
    assert_eq!(weighed::spent("en", 940), "940 ms");
    assert_eq!(weighed::spent("en", 2_340), "2.3 s");
    assert_eq!(weighed::spent("es", 9_960), "10,0 s");
}

#[test]
fn several_are_told_in_their_order_and_what_is_not_there_as_what_is_out_of_reach() {
    let room = room();
    let (mine, other) = (room.folder("Mine"), room.folder("Other"));
    let who = within(mine, &[DOCS, TASKS, READ]);
    let near = room.page("# A\n", Some(mine));
    let far = room.page("# B\n", Some(other));
    let task = room.task(None);
    let of = json!([
        { "doc": far.file }, { "doc": near.file }, { "doc": "nowhere" },
        { "task": task.to_string() }, { "script": "none.sh" }, { "doc": near.file },
    ]);
    let said = room.all(&who, json!({ "of": of })).unwrap();
    let there: Vec<bool> = said.iter().map(|one| one.activity.is_some()).collect();
    assert_eq!(there, [false, true, false, false, false, true]);
    let named: Vec<Value> = said.iter().map(|one| json!(one.of)).collect();
    assert_eq!(json!(named), of);
}

#[test]
fn what_it_may_not_read_is_told_as_nothing_unless_that_is_all_it_asked_for() {
    let room = room();
    let page = json!({ "doc": room.page("# A\n", None).file });
    let task = json!({ "task": room.task(None).to_string() });
    room.script("save.sh");
    let script = json!({ "script": "save.sh" });
    let there = |permissions: &[&str], of: Value| -> Result<Vec<bool>, Refused> {
        let said = room.all(&everywhere(permissions), json!({ "of": of }))?;
        Ok(said.iter().map(|one| one.activity.is_some()).collect())
    };
    let all = json!([task, page, script]);
    assert_eq!(
        there(&[DOCS, READ], all.clone()),
        Ok(vec![false, true, true])
    );
    assert_eq!(
        there(&[TASKS, READ], all.clone()),
        Ok(vec![true, false, true])
    );
    assert_eq!(there(&[READ], all), Ok(vec![false, false, true]));

    let lacking = |of: Value| there(&[READ], of).unwrap_err().word();
    let denied = Refused::Denied.word();
    assert_eq!(lacking(json!([task])), denied);
    assert_eq!(lacking(json!([page, task])), denied);
}

#[test]
fn none_or_too_many_things_are_refused() {
    let room = room();
    let who = everywhere(&[DOCS, READ]);
    let of = |many: usize| room.all(&who, json!({ "of": vec![json!({ "doc": "x" }); many] }));
    assert!(matches!(of(0), Err(Refused::Invalid)));
    assert_eq!(of(50).unwrap().len(), 50);
    assert!(matches!(of(51), Err(Refused::Invalid)));
}

#[test]
fn a_moment_leaves_out_what_came_before_it_and_what_came_at_the_last() {
    let mut room = room();
    room.now = "2026-12-29T20:00:00Z".parse().unwrap();
    let who = everywhere(&[READ]);
    room.script("save.sh");
    let cache = held(&room.session).paths.cache().join(scripts::CALLS);
    for at in ["09:00", "14:00", "15:30", "18:00"] {
        let at: Timestamp = format!("2026-12-29T{at}:00Z").parse().unwrap();
        let mut run = hook_runs::Run::asked(at, "scribe:save.sh", "program", "");
        run.outcome = Outcome::Ran;
        assert!(hook_runs::kept(&cache, &run));
    }
    let runs = |from: &str, to: Option<&str>| {
        let mut args = json!({ "of": { "script": "save.sh" }, "from": from });
        if let Some(to) = to {
            args["to"] = json!(to);
        }
        let said = room.asked(&who, args)?;
        Ok(said.days.iter().map(|day| day.runs).collect::<Vec<_>>())
    };
    assert_eq!(runs("2026-12-29", None), Ok(vec![Some(4)]));
    assert_eq!(runs("2026-12-29T14:00", None), Ok(vec![Some(3)]));
    assert_eq!(
        runs("2026-12-29T14:00", Some("2026-12-29T18:00")),
        Ok(vec![Some(2)])
    );
    assert_eq!(
        runs("2026-12-28T23:00", Some("2026-12-29T00:00")),
        Ok(vec![Some(0)])
    );
    assert_eq!(
        runs("2026-12-29T14:00", Some("2026-12-29T14:00")),
        Err(Refused::Invalid)
    );
    assert_eq!(
        runs("2026-12-29", Some("2026-12-30")),
        Ok(vec![Some(4), None])
    );
    assert_eq!(runs("2026-11-20", Some("2026-11-20")), Ok(vec![None]));
}

#[test]
fn as_many_things_and_days_as_may_be_asked_fit_in_what_a_page_is_sent() {
    let room = room();
    let who = everywhere(&[READ]);
    room.script("save.sh");
    let cache = held(&room.session).paths.cache().join(scripts::CALLS);
    for n in 0..60 {
        let at = Timestamp::from_second(room.now.as_second() - 60 * (n + 1)).unwrap();
        let mut run = hook_runs::Run::asked(at, "scribe:save.sh", "program", "");
        run.outcome = Outcome::TimedOut;
        run.tool = Some(format!("{n:0>64}"));
        run.took_ms = Some(600_000);
        assert!(hook_runs::kept(&cache, &run));
    }
    let of = |many: usize| vec![json!({ "script": "save.sh" }); many];
    let days = |back: i64| {
        let day = room.now.to_zoned_datetime(TimeZone::UTC).date();
        day.checked_sub(back.days()).unwrap().to_string()
    };
    let asked = |many, back| room.all(&who, json!({ "of": of(many), "from": days(back) }));
    let said = asked(50, 30).unwrap();
    assert!(serde_json::to_string(&said).unwrap().len() < 1_000_000);
    let one = said[0].activity.as_ref().unwrap();
    assert_eq!(
        (one.latest.len(), one.slowest.len(), one.about.len()),
        (20, 5, 10)
    );
    assert!(matches!(asked(50, 31), Err(Refused::TooBig)));
    assert_eq!(
        asked(4, 365).unwrap()[0]
            .activity
            .as_ref()
            .unwrap()
            .latest
            .len(),
        50
    );
}

#[test]
fn the_runs_of_all_the_lines_of_a_script_are_told_as_its_own() {
    let room = room();
    let who = everywhere(&[READ]);
    let keys = room.script_with("save.sh", &["before", "after"]);
    assert_eq!(keys.len(), 2);
    let other = room.script_with("save-all.sh", &["before"]);
    room.ran(1, &keys[0], Outcome::Ran, Some(0), 100);
    room.ran(1, &keys[1], Outcome::Ran, Some(3), 300);
    room.ran(2, &keys[1], Outcome::TimedOut, None, 500);
    room.ran(1, &other[0], Outcome::Ran, Some(0), 5_000);
    for n in 0..12 {
        let (key, ms) = if n < 8 { (0, 100) } else { (1, 900) };
        room.ran(5, &keys[key], Outcome::Ran, Some(0), ms);
    }
    let said = room
        .asked(&who, json!({ "of": { "script": "save.sh" } }))
        .unwrap();
    let days: Vec<_> = said.days[28..]
        .iter()
        .map(|day| (day.runs, day.failed, day.took_ms))
        .collect();
    assert_eq!(
        days,
        [
            (Some(1), Some(1), Some(500)),
            (Some(2), Some(1), Some(400)),
            (Some(0), Some(0), Some(0)),
        ]
    );
    let words: Vec<&str> = said.notes.iter().map(|one| one.said.as_str()).collect();
    assert_eq!(words[0], "It ended well 13 of 15 times.");
    // Of every line together: each alone takes one of the two.
    let speed = words
        .iter()
        .any(|one| one.contains("100 ms") && one.contains("900 ms"));
    assert!(speed, "{words:?}");
}

#[test]
fn how_long_it_takes_is_told_of_the_time_asked_for_once_enough_were_timed() {
    let room = room();
    let who = everywhere(&[READ]);
    room.script("save.sh");
    room.ran(9, "scribe:save.sh", Outcome::Ran, Some(0), 9_000);
    let from = room.ago(5).to_string();
    let args = json!({ "of": { "script": "save.sh" }, "from": from[..10] });
    let mut timed = 0;
    let mut speed_after = |many: u64| {
        while timed < many {
            timed += 1;
            room.ran(
                2,
                "scribe:save.sh",
                Outcome::Ran,
                Some(0),
                timed.min(9) * 100,
            );
        }
        let said = room.asked(&who, args.clone()).unwrap();
        (said.typical_ms, said.slow_ms)
    };
    assert_eq!(speed_after(0), (None, None));
    assert_eq!(speed_after(4), (None, None));
    assert_eq!(speed_after(5), (Some(300), None));
    assert_eq!(speed_after(9), (Some(500), None));
    assert_eq!(speed_after(11), (Some(600), Some(900)));
}

#[test]
fn a_script_says_it_stopped_its_caller_only_where_its_author_wrote_so() {
    let room = room();
    let who = everywhere(&[READ]);
    room.script("save.sh");
    let cache = held(&room.session).paths.cache().join(scripts::CALLS);
    for (days, stops) in [(1, Some(true)), (1, Some(false)), (1, None), (2, None)] {
        let mut run = hook_runs::Run::asked(room.ago(days), "scribe:save.sh", "program", "");
        run.outcome = Outcome::Ran;
        run.code = Some(2);
        run.acted = stops;
        assert!(hook_runs::kept(&cache, &run));
    }
    let args = json!({ "of": { "script": "save.sh" } });
    let said = room.asked(&who, args).unwrap();
    let days: Vec<_> = said.days.iter().rev().take(3).collect();
    let told = |day: &ActivityDay| (day.runs, day.stopped);
    assert_eq!(told(days[1]), (Some(3), Some(1)));
    assert_eq!(told(days[2]), (Some(1), None));
    assert_eq!(said.who[0].stopped, Some(1));
    let mut each: Vec<_> = said.latest.iter().map(|one| one.stopped).collect();
    each.sort();
    assert_eq!(each, [None, None, Some(false), Some(true)]);
}

#[test]
fn a_script_is_counted_from_the_moment_its_plugin_kept_whatever_days_are_shown() {
    let room = room();
    let who = everywhere(&[READ]);
    room.script("save.sh");
    for day in 1..=20 {
        let code = if day > 10 { 1 } else { 0 };
        for _ in 0..3 {
            room.ran(day, "scribe:save.sh", Outcome::Ran, Some(code), 6_000);
        }
    }
    let day = |ago: i64| room.ago(ago).to_string()[..10].to_owned();
    let told = |from: i64, count: Option<String>| {
        let mut args = json!({ "of": { "script": "save.sh" }, "from": day(from) });
        if let Some(count) = count {
            args["countFrom"] = json!(count);
        }
        let said = room.asked(&who, args).unwrap();
        let runs: u32 = said.days.iter().filter_map(|day| day.runs).sum();
        (runs, (said.score, said.parts, said.notes), said.since)
    };
    let (all, before, _) = told(25, None);
    assert_eq!((all, before.0), (60, Some(2)));
    let (month, counted, _) = told(25, Some(day(10)));
    let (week, same, _) = told(7, Some(day(10)));
    assert_eq!((month, week, counted.0), (30, 21, Some(5)));
    assert_eq!(counted, same);
    assert_eq!(told(25, Some("2020-01-01".to_owned())), told(25, None));
    let (none, nothing, since) = told(25, Some("2999-01-01".to_owned()));
    assert_eq!((none, nothing), (0, (None, vec![], vec![])));
    assert_eq!(since, Some(room.now.to_string()));
    let wrong = json!({ "of": { "script": "save.sh" }, "countFrom": "yesterday" });
    assert_eq!(room.asked(&who, wrong).unwrap_err(), Refused::Invalid);
}

#[test]
fn a_script_is_counted_since_it_was_approved_or_ran_first() {
    let room = room();
    let who = everywhere(&[READ]);
    room.script("save.sh");
    let since = || {
        let said = room
            .asked(&who, json!({ "of": { "script": "save.sh" } }))
            .unwrap();
        said.since.unwrap()
    };
    assert_eq!(since(), room.ago(20).to_string());
    room.ran(25, "scribe:save.sh", Outcome::Ran, Some(0), 1);
    assert_eq!(since()[..10], room.ago(25).to_string()[..10]);
    let said = room
        .asked(&who, json!({ "of": { "script": "save.sh" } }))
        .unwrap();
    assert_eq!((said.latest[0].stopped, said.who[0].stopped), (None, None));
    assert!(said.days.iter().all(|day| day.stopped.is_none()));
}

#[test]
fn how_each_run_ended_is_told() {
    let room = room();
    let who = everywhere(&[READ]);
    room.script("save.sh");
    room.ran(3, "scribe:save.sh", Outcome::NoInterpreter, None, 1);
    room.ran(2, "scribe:save.sh", Outcome::TurnedOff, None, 1);
    room.ran(1, "scribe:save.sh", Outcome::TimedOut, None, 1);
    let said = room
        .asked(&who, json!({ "of": { "script": "save.sh" } }))
        .unwrap();
    let ends: Vec<Option<RunEnd>> = said.latest.iter().map(|one| one.ended).collect();
    let told = [RunEnd::TimedOut, RunEnd::Off, RunEnd::NoInterpreter];
    assert_eq!(ends, told.map(Some));
    let failed: u32 = said.days.iter().filter_map(|day| day.failed).sum();
    assert_eq!(failed, 2);
    assert_eq!(said.ends.len(), 3);
}

mod of_agents {
    use tisty_core::agents::{Event as Moment, Kind, Tools, Trigger, hook_doc};
    use tisty_core::api::mcp::skill_runs;
    use tisty_core::api::syncing::agents::{Ledger, root_of};

    use super::*;
    use crate::answers::agents_sync::tests::{doc_here, room as agents_room};

    // Calls are kept by the second and a page is born now, so what is told of it comes after.
    fn later(desk: &mut Desk, days: i64) {
        let ahead = desk.room.now.as_second() + days * DAY;
        desk.room.now = Timestamp::from_second(ahead).unwrap();
    }

    struct Desk {
        room: Room,
        _left: tempfile::TempDir,
    }

    fn desk(fill: impl FnOnce(&mut crate::answers::agents_sync::tests::Room)) -> Desk {
        let mut made = agents_room();
        made.bring(&[".claude/CLAUDE.md"]);
        fill(&mut made);
        made.session.locale = Some("en-US".to_owned());
        let session = made.session;
        Desk {
            room: Room {
                session: Housed::new(|_| Mutex::new(session)),
                homes: Some(made.homes),
                now: Timestamp::now(),
            },
            _left: made._tmp,
        }
    }

    fn in_agents() -> Installed {
        let agents = |id| grant(id, Reach::Root(Root::Agents));
        holding(vec![agents(DOCS), agents(READ)])
    }

    fn hook(desk: &Desk, folder: Option<FolderId>) -> Page {
        hook_on(desk, folder, None)
    }

    fn hook_on(desk: &Desk, folder: Option<FolderId>, computer: Option<&DeviceId>) -> Page {
        let trigger = Trigger {
            event: Moment::BeforeTool,
            tools: Tools::Shell,
            timeout: 20,
            agents: vec!["claude".to_owned()],
        };
        let body = hook_doc("guard.sh", computer, &trigger, "exit 2\n").unwrap();
        let root = root_of(&held(&desk.room.session).state).unwrap();
        desk.room.page(&body, Some(folder.unwrap_or(root)))
    }

    fn call(desk: &Desk, minutes: i64, outcome: Outcome) {
        called_as(desk, minutes, outcome, None);
    }

    fn called_as(desk: &Desk, minutes: i64, outcome: Outcome, version: Option<String>) {
        let at = desk.room.now.as_second() - minutes * 60;
        let at = Timestamp::from_second(at).unwrap();
        let mut run = hook_runs::Run::asked(at, "guard.sh", "claude-code", "before-tool");
        run.outcome = outcome;
        run.version = version;
        run.took_ms = Some(20);
        run.code = Some(2);
        let cache = held(&desk.room.session).paths.cache().to_path_buf();
        assert!(hook_runs::kept(&cache, &run));
    }

    #[test]
    fn a_hook_tells_the_same_figures_as_its_meter() {
        let mut desk = desk(|_| {});
        let page = hook(&desk, None);
        later(&mut desk, 29);
        for n in 0..40 {
            let outcome = match n % 10 {
                0 => Outcome::TimedOut,
                1 => Outcome::NotAllowed,
                _ => Outcome::Ran,
            };
            call(&desk, 1 + n * 900, outcome);
        }
        let said = desk.room.of(&in_agents(), &page).unwrap();
        let meter = user_hooks::hook_meters(&desk.room.session, Period::Month, None)
            .remove(0)
            .meter;
        assert_eq!(meter.times.calls, 40);
        let sum =
            |of: fn(&ActivityDay) -> Option<u32>| said.days.iter().filter_map(of).sum::<u32>();
        assert_eq!(sum(|day| day.runs), meter.times.calls);
        assert_eq!(sum(|day| day.failed), meter.times.unchecked);
        assert_eq!(said.score, meter.score.and_then(|one| one.grade));
        assert_eq!(said.notes[0].said, "It ended well 32 of 36 times.");
        let run = said.latest.iter().find(|one| one.kind == DeedKind::Ran);
        assert_eq!(run.unwrap().by.name.as_deref(), Some("Claude Code"));
        for one in &said.notes {
            assert!(!one.said.contains("hook") && !one.said.contains("agent"));
        }
    }

    #[test]
    fn a_document_of_the_same_name_tells_nothing_of_one_out_of_reach() {
        let mut desk = desk(|_| {});
        let root = root_of(&held(&desk.room.session).state).unwrap();
        let mine = Ulid::generate();
        let d = folder("Mine", Some(root));
        desk.room.commit(Op::FolderAdd { id: mine, d });
        let page = hook(&desk, Some(mine));
        later(&mut desk, 1);
        call(&desk, 0, Outcome::Ran);
        let runs = |who: &Installed| {
            let said = desk.room.of(who, &page).unwrap();
            (said.days.last().unwrap().runs, said.since.is_some())
        };
        let narrow = within(mine, &[DOCS, READ]);
        assert_eq!(runs(&narrow), (Some(1), true));
        hook(&desk, None);
        assert_eq!(runs(&narrow), (None, false));
        assert_eq!(runs(&in_agents()), (Some(1), true));
    }

    #[test]
    fn what_ran_before_it_came_within_reach_is_not_counted_nor_weighed() {
        let desk = desk(|_| {});
        let page = hook(&desk, None);
        call(&desk, 5, Outcome::Ran);
        let mine = desk.room.folder("Mine");
        let d = |to| Filed {
            folder: Some(Some(to)),
            ..Filed::default()
        };
        let root = root_of(&held(&desk.room.session).state).unwrap();
        desk.room.commit(Op::DocMove {
            id: page.id,
            d: d(mine),
        });
        desk.room.commit(Op::DocMove {
            id: page.id,
            d: d(root),
        });
        let said = desk.room.of(&in_agents(), &page).unwrap();
        assert!(said.days.iter().all(|day| day.runs.unwrap_or(0) == 0));
        assert_eq!(said.days.last().unwrap().runs, Some(0));
        assert!(said.notes.is_empty() && said.parts.is_empty() && said.score.is_none());
    }

    #[test]
    fn a_document_made_later_takes_nothing_of_what_had_its_name() {
        let desk = desk(|_| {});
        call(&desk, 90, Outcome::Ran);
        let page = hook(&desk, None);
        let said = desk.room.of(&in_agents(), &page).unwrap();
        assert!(said.days.iter().all(|day| day.runs.unwrap_or(0) == 0));
        assert_eq!(said.days.last().unwrap().runs, Some(0));
        assert!(said.notes.is_empty() && said.parts.is_empty() && said.score.is_none());
    }

    #[test]
    fn a_score_says_what_it_is_made_of_and_what_holds_it_down() {
        let desk = desk(|_| {});
        for n in 0..120 {
            let outcome = if n % 10 == 0 {
                Outcome::TimedOut
            } else {
                Outcome::Ran
            };
            call(&desk, 1 + n * 60, outcome);
        }
        let cache = held(&desk.room.session).paths.cache().to_path_buf();
        let calls = hook_runs::read_calls(&cache, desk.room.ago(30));
        let told = |lang: &str, kinds: &[SignalKind]| {
            let declared = Declared {
                event: "before-tool".to_owned(),
                tools: "any".to_owned(),
                silent: vec!["codex".to_owned()],
                signals: Some(kinds.iter().map(|one| Signal::of(*one)).collect()),
                ..Declared::default()
            };
            let zone = TimeZone::UTC;
            let meters = hook_meter::measured_with(&calls, desk.room.now, &zone, &|_| {
                Some(declared.clone())
            });
            let score = meters[0].score.as_ref().unwrap();
            weighed::parts(lang, &meters[0], score)
        };
        let parts = told("en", &[]);
        let words: Vec<&str> = parts.iter().map(|one| one.said.as_str()).collect();
        assert_eq!(words[0], "12 of 120 calls went through unchecked.");
        assert_eq!(words[1], "It stopped 108 calls.");
        assert_eq!(words[3], "Codex is on its list and never called it.");
        let advice = "Check it: some program does not run it as you allowed.";
        assert_eq!(parts[0].advice.as_deref(), Some(advice));
        assert!((1..=5).contains(&parts[0].score.unwrap()));
        assert_eq!(parts[0].name, "Reliability");
        let score = |wait, signals| Score {
            grade: None,
            wait,
            before: None,
            cap: None,
            since: None,
            parts: vec![],
            signals,
            versions: vec![],
        };
        let wait = Wait {
            hours: 3,
            of_hours: 8,
            calls: 20,
            of_calls: 100,
        };
        let seen = vec![
            Signal::of(SignalKind::Secret),
            Signal::of(SignalKind::Network),
        ];
        let notes = weighed::remarks("es", &score(Some(wait), Some(seen)));
        let said: Vec<_> = notes
            .iter()
            .map(|one| (one.said.as_str(), one.tone))
            .collect();
        assert_eq!(
            said,
            [
                ("Su script parece llevar una credencial.", NoteTone::Warning),
                ("Su script habla con la red.", NoteTone::Plain),
                ("Sin nota aún: 3 de 8 horas de uso.", NoteTone::Plain),
            ]
        );
    }

    fn runs(said: &Activity) -> Option<u32> {
        said.days
            .iter()
            .filter_map(|day| day.runs)
            .reduce(|one, other| one + other)
    }

    fn folder_in_agents(desk: &Desk, name: &str) -> FolderId {
        let root = root_of(&held(&desk.room.session).state).unwrap();
        let id = Ulid::generate();
        let d = folder(name, Some(root));
        desk.room.commit(Op::FolderAdd { id, d });
        id
    }

    const WAYS: [&str; 8] = [
        "archived",
        "deleted",
        "renamed",
        "moved out of Agents",
        "given to another computer",
        "no longer one",
        "its text cannot be read",
        "brought within reach",
    ];

    fn put_away(desk: &Desk, way: &str, hidden: &Page, mine: FolderId, renamed: &str) {
        let to = |folder| Op::DocMove {
            id: hidden.id,
            d: Filed {
                folder: Some(Some(folder)),
                ..Filed::default()
            },
        };
        match way {
            "archived" => desk.room.commit(Op::DocArchive { id: hidden.id }),
            "deleted" => desk.room.commit(Op::DocDelete { id: hidden.id }),
            "renamed" | "given to another computer" => desk.room.says(hidden, renamed),
            "moved out of Agents" => desk.room.commit(to(desk.room.folder("Elsewhere"))),
            "no longer one" => desk.room.says(hidden, "Only some words.\n"),
            "its text cannot be read" => {
                let file = std::fs::File::create(desk.room.at(hidden)).unwrap();
                file.set_len(200 << 20).unwrap();
            }
            _ => desk.room.commit(to(mine)),
        }
    }

    #[test]
    fn what_a_hidden_namesake_ran_stays_hidden_however_it_leaves_its_name() {
        for way in WAYS {
            let mut desk = desk(|_| {});
            let mine = folder_in_agents(&desk, "Mine");
            let page = hook(&desk, Some(mine));
            let hidden = hook(&desk, None);
            desk.room
                .says(&page, &format!("{}# mine\n", desk.room.body(&page)));
            let body = desk.room.body(&hidden);
            let renamed = match way {
                "renamed" => body.replace("guard.sh", "other.sh"),
                _ => {
                    let other = DeviceId("0000000000000000".to_owned());
                    let page = hook_on(&desk, None, Some(&other));
                    let said = desk.room.body(&page);
                    desk.room.commit(Op::DocDelete { id: page.id });
                    said
                }
            };
            assert_ne!(renamed, body);
            let version = hook_runs::version_of(&print_of_text(&body));
            later(&mut desk, 0);
            desk.room.now = Timestamp::now();
            called_as(&desk, 0, Outcome::TimedOut, version);
            let who = within(mine, &[DOCS, READ, HISTORY]);
            let told = |desk: &Desk| desk.room.of(&who, &page).unwrap();
            assert_eq!(runs(&told(&desk)), None, "{way}");
            put_away(&desk, way, &hidden, mine, &renamed);
            for days in [0, 2] {
                desk.room.now = Timestamp::now();
                later(&mut desk, days);
                let said = told(&desk);
                assert_eq!(runs(&said).unwrap_or(0), 0, "{way}, {days}");
                assert!(said.notes.is_empty() && said.score.is_none(), "{way}");
            }
            if ["archived", "deleted", "moved out of Agents"].contains(&way) {
                call(&desk, 5, Outcome::Ran);
                called_as(
                    &desk,
                    5,
                    Outcome::Ran,
                    hook_runs::version_of("0123456789abcdef"),
                );
                let said = told(&desk);
                assert_eq!(runs(&said), Some(1), "{way}");
                assert_eq!(said.days[0].runs, None, "{way}");
            }
        }
    }

    #[test]
    fn what_a_hidden_skill_was_read_stays_hidden_however_it_leaves_its_name() {
        for way in WAYS {
            let mut file = String::new();
            let mut desk = desk(|room| {
                let name = "pdf-forms/SKILL.md";
                file = doc_here(room, "claude", Kind::Skill, name, "Fill forms.\n");
            });
            let mine = folder_in_agents(&desk, "Mine");
            let hidden = {
                let now = held(&desk.room.session);
                let one = now.state.docs.values().find(|one| one.file == file);
                Page {
                    id: one.unwrap().id,
                    file: file.clone(),
                }
            };
            let body = desk.room.body(&hidden);
            let page = desk.room.page(&body, Some(mine));
            let who = within(mine, &[DOCS, READ]);
            let cache = held(&desk.room.session).paths.cache().to_path_buf();
            desk.room.now = Timestamp::now();
            let run = SkillRun::of(desk.room.now, "claude-code", "pdf-forms", By::Person).unwrap();
            assert!(skill_runs::kept(&cache, &run));
            put_away(
                &desk,
                way,
                &hidden,
                mine,
                &body.replace("pdf-forms", "other-forms"),
            );
            for days in [0, 2] {
                desk.room.now = Timestamp::now();
                later(&mut desk, days);
                let said = desk.room.of(&who, &page).unwrap();
                let reads: u32 = said.days.iter().filter_map(|day| day.reads).sum();
                assert_eq!(reads, 0, "{way}, {days}");
            }
        }
    }

    #[test]
    fn a_hidden_page_that_comes_back_with_what_is_above_it_is_hidden_again() {
        for (deep, born_away) in [(1, false), (1, true), (2, false), (2, true)] {
            let mut file = String::new();
            let desk = desk(|room| {
                let name = "pdf-forms/SKILL.md";
                file = doc_here(room, "claude", Kind::Skill, name, "Fill forms.\n");
            });
            let mine = folder_in_agents(&desk, "Mine");
            let (body, root, first) = {
                let now = held(&desk.room.session);
                let at = now.paths.docs().join(format!("{file}.md"));
                let first = now.state.docs.values().find(|one| one.file == file);
                let root = root_of(&now.state).unwrap();
                (
                    std::fs::read_to_string(at).unwrap(),
                    root,
                    first.unwrap().id,
                )
            };
            desk.room.commit(Op::DocDelete { id: first });
            let page = desk.room.page(&body, Some(mine));
            let top = desk.room.page("Some words.\n", Some(root)).id;
            let away = |away: bool| {
                desk.room.commit(match away {
                    true => Op::DocArchive { id: top },
                    false => Op::DocUnarchive { id: top },
                });
                held(&desk.room.session)
                    .log()
                    .unwrap()
                    .last()
                    .unwrap()
                    .timestamp
            };
            if born_away {
                away(true);
            }
            let hung = |says: &str, up: Ulid| {
                let made = {
                    let now = held(&desk.room.session);
                    docs::create(&now.paths.docs(), &now.config.device_id, says).unwrap()
                };
                let id = Ulid::generate();
                let d = DocAdd {
                    file: made.id.clone(),
                    order: made.id,
                    said: Some(Said::of(says)),
                    folder: Some(root),
                    page_of: Some(up),
                    ..DocAdd::default()
                };
                desk.room.commit(Op::DocAdd { id, d });
                id
            };
            let up = match deep {
                1 => top,
                _ => hung("A page.\n", top),
            };
            let hidden = hung(&body, up);
            if !born_away {
                away(true);
            }
            away(false);
            let who = within(mine, &[DOCS, READ]);
            let pass = passing(&who);
            let looked = desk.room.looked(&pass);
            let still = || {
                let (whole, me) = {
                    let now = held(&desk.room.session);
                    let whole = Whole {
                        log: now.log().unwrap(),
                        state: now.state.clone(),
                        paths: now.paths.clone(),
                    };
                    (whole, now.config.device_id.clone())
                };
                let all = strangers(&whole, &passing(&who), &me, looked.month());
                all.into_iter().find(|one| one.id == hidden).unwrap().until
            };
            assert_eq!(still(), None, "{deep}, {born_away}");
            let last = away(true);
            // Only what is right above puts a page away, so the page of a page stays, and stays hidden.
            let until = (deep == 1).then_some(last);
            assert_eq!(still(), until, "{deep}, {born_away}");
            let mut then = desk.room.looked(&pass);
            then.now = Timestamp::now();
            let args = read(&json!({ "of": [{ "doc": page.file }] }))
                .map_err(|fault: Fault| fault.why)
                .unwrap();
            let said = then.told(args).map_err(|fault| fault.why).unwrap();
            let days = &said.items[0].activity.as_ref().unwrap().days;
            assert!(days.iter().all(|day| day.reads.is_none()));
        }
    }

    /// What was done to a skill, each thing on a day of its own at noon, and the uses there were.
    struct Tale {
        desk: Desk,
        page: Page,
        body: String,
        days: Vec<(usize, i64)>,
    }

    impl Tale {
        fn of(name: &str) -> Self {
            let mut file = String::new();
            let desk = desk(|room| {
                let at = format!("{name}/SKILL.md");
                file = doc_here(room, "claude", Kind::Skill, &at, "Fill forms.\n");
            });
            let id = {
                let now = held(&desk.room.session);
                let one = now.state.docs.values().find(|one| one.file == file);
                one.unwrap().id
            };
            let page = Page { id, file };
            let body = desk.room.body(&page);
            let mut tale = Self {
                desk,
                page,
                body,
                days: Vec::new(),
            };
            tale.on(0, |_| {});
            tale
        }

        fn noon(&self, day: i64) -> Timestamp {
            let first = self.desk.room.ago(20).to_zoned_datetime(TimeZone::UTC);
            let noon = first.date().at(12, 0, 0, 0);
            let at = noon.to_zoned_datetime(TimeZone::UTC).unwrap().timestamp();
            Timestamp::from_second(at.as_second() + day * DAY).unwrap()
        }

        fn on(&mut self, day: i64, does: impl FnOnce(&Self)) {
            does(self);
            let many = held(&self.desk.room.session).log().unwrap().len();
            self.days.push((many, day));
        }

        fn says(&self, page: &Page, body: &str) {
            let paths = held(&self.desk.room.session).paths.clone();
            let ask = named::Asked {
                by: WHO,
                name: None,
                version: None,
                at: self.desk.room.now,
                room: u64::MAX,
                blind: false,
            };
            named::keep(&paths.docs(), paths.data(), &page.file, &ask).unwrap();
            self.desk.room.says(page, body);
        }

        fn labelled(&self, name: &str) -> String {
            let front = format!("---\nname: {name}\ndescription: Forms.\n---\nFill forms.\n");
            self.body.replace("Fill forms.\n", &front)
        }

        fn used(&self, name: &str, day: i64) {
            let cache = held(&self.desk.room.session).paths.cache().to_path_buf();
            let run = SkillRun::of(self.noon(day), "claude-code", name, By::Person).unwrap();
            assert!(skill_runs::kept(&cache, &run));
        }

        /// How often it was read each day, from the first.
        fn reads(&self, who: &Installed, page: &Page) -> Vec<Option<u32>> {
            let pass = passing(who);
            let mut looked = self.desk.room.looked(&pass);
            looked.now = self.noon(20);
            let whole = {
                let now = held(&self.desk.room.session);
                let mut log = now.log().unwrap();
                for (at, event) in log.iter_mut().enumerate() {
                    let (_, day) = self.days.iter().find(|(many, _)| at < *many).unwrap();
                    event.timestamp = self.noon(*day);
                }
                Whole {
                    log,
                    state: now.state.clone(),
                    paths: now.paths.clone(),
                }
            };
            assert!(looked.seen.whole.set(whole).is_ok());
            let from = self.noon(0).to_string();
            let args = json!({ "of": [{ "doc": page.file }], "from": from[..10] });
            let args = read(&args).map_err(|fault: Fault| fault.why).unwrap();
            let said = looked.told(args).map_err(|fault| fault.why).unwrap();
            let one = said.items.into_iter().next().unwrap().activity.unwrap();
            one.days.iter().map(|day| day.reads).collect()
        }
    }

    fn all(days: &[Option<u32>]) -> u32 {
        days.iter().flatten().sum()
    }

    #[test]
    fn a_skill_that_takes_a_name_counts_nothing_that_was_called_so_before() {
        for by_label in [false, true] {
            let mut tale = Tale::of("my-own");
            let taken = match by_label {
                false => tale.body.replace("my-own", "call-the-lawyer"),
                true => tale.labelled("call-the-lawyer"),
            };
            tale.on(5, |tale| tale.says(&tale.page, &taken));
            for day in [2, 5, 7] {
                tale.used("my-own", day);
                tale.used("call-the-lawyer", day);
            }
            let days = tale.reads(&in_agents(), &tale.page);
            let told = [days[1], days[2], days[5], days[6], days[7]];
            // The name of its folder goes on being its own when only the label is another.
            let after = 1 + u32::from(by_label);
            assert_eq!(told, [Some(0), Some(1), None, Some(0), Some(after)]);
            assert_eq!(all(&days), 1 + after, "by its label: {by_label}");
        }
    }

    #[test]
    fn a_name_that_goes_and_comes_back_counts_from_the_second_time() {
        for by_label in [false, true] {
            let mut tale = Tale::of("my-own");
            let named = |tale: &Tale, name: &str| match by_label {
                false => tale.body.replace("my-own", name),
                true => tale.labelled(name),
            };
            tale.on(1, |tale| tale.says(&tale.page, &named(tale, "first")));
            tale.on(5, |tale| tale.says(&tale.page, &named(tale, "second")));
            // As a version brought back from the history leaves it.
            tale.on(10, |tale| tale.says(&tale.page, &named(tale, "first")));
            for day in [3, 7, 12] {
                tale.used("first", day);
            }
            let days = tale.reads(&in_agents(), &tale.page);
            assert_eq!((days[3], days[7], days[10]), (None, None, None));
            assert_eq!((days[11], days[12]), (Some(0), Some(1)));
            assert_eq!(all(&days), 1);
        }
    }

    #[test]
    fn one_that_was_away_counts_nothing_of_while_it_was() {
        let mut tale = Tale::of("my-own");
        let id = tale.page.id;
        tale.on(5, |tale| tale.desk.room.commit(Op::DocArchive { id }));
        tale.on(10, |tale| tale.desk.room.commit(Op::DocUnarchive { id }));
        for day in [2, 7, 10, 12] {
            tale.used("my-own", day);
        }
        let days = tale.reads(&in_agents(), &tale.page);
        assert_eq!((days[7], days[10], days[11]), (None, None, Some(0)));
        assert_eq!((days[12], all(&days)), (Some(1), 1));
    }

    #[test]
    fn another_made_with_the_name_of_one_deleted_counts_only_its_own() {
        let mut tale = Tale::of("my-own");
        let id = tale.page.id;
        tale.on(5, |tale| tale.desk.room.commit(Op::DocDelete { id }));
        let root = root_of(&held(&tale.desk.room.session).state).unwrap();
        let mut made = None;
        tale.on(8, |tale| {
            made = Some(tale.desk.room.page(&tale.body, Some(root)));
        });
        for day in [2, 6, 9] {
            tale.used("my-own", day);
        }
        let days = tale.reads(&in_agents(), &made.unwrap());
        assert_eq!((days[6], days[8], days[9]), (None, Some(0), Some(1)));
        assert_eq!(all(&days), 1);
    }

    #[test]
    fn what_one_out_of_reach_was_called_is_not_counted_while_it_had_the_name() {
        let mut tale = Tale::of("my-own");
        let id = tale.page.id;
        let mine = folder_in_agents(&tale.desk, "Mine");
        let page = tale.desk.room.page(&tale.body, Some(mine));
        tale.on(1, |_| {});
        let who = within(mine, &[DOCS, READ]);
        for day in [2, 5, 7] {
            tale.used("my-own", day);
        }
        assert!(tale.reads(&who, &page).iter().all(Option::is_none));
        tale.on(5, |tale| tale.desk.room.commit(Op::DocDelete { id }));
        let days = tale.reads(&who, &page);
        assert_eq!((days[2], days[5], days[6]), (None, None, Some(0)));
        assert_eq!((days[7], all(&days)), (Some(1), 1));
    }

    #[test]
    fn a_folder_high_above_moved_or_put_away_changes_what_is_reached_and_what_is_hidden() {
        let desk = desk(|_| {});
        let mine = folder_in_agents(&desk, "Mine");
        let far = folder_in_agents(&desk, "Far");
        let deep = |up| {
            let id = Ulid::generate();
            let d = folder("Deep", Some(up));
            desk.room.commit(Op::FolderAdd { id, d });
            id
        };
        let page = hook(&desk, Some(deep(deep(far))));
        let who = within(mine, &[DOCS, READ]);
        let last = || {
            let log = held(&desk.room.session).log().unwrap();
            log.last().unwrap().timestamp
        };
        let looks = || {
            let now = held(&desk.room.session);
            let whole = Whole {
                log: now.log().unwrap(),
                state: now.state.clone(),
                paths: now.paths.clone(),
            };
            let me = now.config.device_id.clone();
            drop(now);
            let kept = &whole.state.docs[&page.id];
            let month = desk.room.ago(30);
            let hidden = strangers(&whole, &passing(&who), &me, month);
            let hidden = hidden.into_iter().find(|one| one.id == page.id);
            (
                doc_since(&whole.log, &passing(&who), kept, &[DOCS, READ]),
                hidden.map(|one| one.until),
            )
        };
        assert_eq!(looks(), (None, Some(None)));
        desk.room.commit(Op::FolderArchive { id: far });
        assert_eq!(looks(), (None, Some(Some(last()))));
        desk.room.commit(Op::FolderUnarchive { id: far });
        assert_eq!(looks(), (None, Some(None)));
        let to = |up: FolderId| Op::FolderMove {
            id: far,
            d: Filed {
                folder: Some(Some(up)),
                ..Filed::default()
            },
        };
        desk.room.commit(to(mine));
        let came = last();
        assert_eq!(looks(), (Some(came), Some(Some(came))));
        desk.room.folder("Of nobody");
        assert_eq!(looks(), (Some(came), Some(Some(came))));
        let root = root_of(&held(&desk.room.session).state).unwrap();
        desk.room.commit(to(root));
        assert_eq!(looks(), (None, Some(None)));
    }

    #[test]
    fn nothing_says_when_another_one_was_deleted() {
        let mut desk = desk(|_| {});
        let mine = folder_in_agents(&desk, "Mine");
        let hidden = hook(&desk, None);
        let page = hook(&desk, Some(mine));
        desk.room.commit(Op::DocDelete { id: hidden.id });
        let gone = held(&desk.room.session)
            .log()
            .unwrap()
            .last()
            .unwrap()
            .timestamp;
        later(&mut desk, 2);
        let who = within(mine, &[DOCS, READ]);
        let since = desk.room.of(&who, &page).unwrap().since.unwrap();
        assert_ne!(since, gone.to_string());
        assert!(since.ends_with("T00:00:00Z"), "{since}");
    }

    #[test]
    fn a_namesake_of_another_computer_hides_nothing_of_this_one() {
        let mut desk = desk(|_| {});
        let mine = folder_in_agents(&desk, "Mine");
        hook_on(&desk, None, Some(&DeviceId("0000000000000000".to_owned())));
        let page = hook(&desk, Some(mine));
        later(&mut desk, 1);
        call(&desk, 5, Outcome::Ran);
        let said = desk.room.of(&within(mine, &[DOCS, READ]), &page).unwrap();
        assert_eq!(runs(&said), Some(1));
    }

    #[test]
    fn one_whose_text_cannot_be_read_does_not_refuse_the_rest() {
        let desk = desk(|_| {});
        let (page, whole) = (hook(&desk, None), hook(&desk, None));
        let at = desk.room.at(&page);
        std::fs::File::create(at)
            .unwrap()
            .set_len(200 << 20)
            .unwrap();
        let of = json!([{ "doc": page.file }, { "doc": whole.file }]);
        let said = desk.room.all(&in_agents(), json!({ "of": of })).unwrap();
        let told = said[0].activity.as_ref().unwrap();
        let today = told.days.last().unwrap();
        assert_eq!(
            (today.changes, today.words, today.runs),
            (Some(1), None, None)
        );
        assert!(
            said[1]
                .activity
                .as_ref()
                .unwrap()
                .days
                .last()
                .unwrap()
                .words
                .is_some()
        );
    }

    #[test]
    fn each_version_has_its_score_for_who_reads_the_history() {
        let mut desk = desk(|_| {});
        let page = hook(&desk, None);
        let before = desk.room.body(&page);
        desk.room.keeps(&page);
        let paths = held(&desk.room.session).paths.clone();
        let now = before.replace("exit 2", "exit 0");
        desk.room.says(&page, &now);
        let (yes, _) = tisty_core::agents::yes_of(&now).unwrap();
        let mut ledger = Ledger::open(paths.data(), &crate::answers::agents_sync::here());
        ledger.register_hook(&page.file, yes);
        ledger.keep(paths.data()).unwrap();
        later(&mut desk, 10);
        let (was, is) = (print_of_text(&before), print_of_text(&now));
        for n in 0..120 {
            called_as(&desk, 1 + n * 60, Outcome::Ran, hook_runs::version_of(&is));
        }
        called_as(
            &desk,
            8 * 24 * 60,
            Outcome::Ran,
            hook_runs::version_of(&was),
        );
        let mut who = in_agents();
        assert!(desk.room.of(&who, &page).unwrap().versions.is_empty());
        who.granted.push(grant(HISTORY, Reach::Root(Root::Agents)));
        let said = desk.room.of(&who, &page).unwrap();
        let named: Vec<&str> = said
            .versions
            .iter()
            .map(|one| one.version.as_str())
            .collect();
        assert_eq!(named, [is.as_str(), was.as_str()]);
        assert_eq!(said.versions[0].score, said.score);
        assert!(said.score.is_some() && !said.parts.is_empty());
    }

    #[test]
    fn versions_are_named_as_the_history_names_them_and_those_it_joins_are_one() {
        let mut desk = desk(|_| {});
        let page = hook(&desk, None);
        let plain = desk.room.body(&page);
        let typed = plain.replacen("---\n", "---\nkind: another/card\n", 1);
        assert_ne!(typed, plain);
        let with = |token: &str| format!("{plain}\n{token}\n");
        let bodies = [typed, with(TOKEN), with(OTHER_TOKEN), plain.clone()];
        for body in &bodies {
            desk.room.says(&page, body);
            desk.room.keeps(&page);
        }
        later(&mut desk, 1);
        for (minutes, body) in (1..).zip(bodies.iter().rev()) {
            let version = hook_runs::version_of(&print_of_text(body));
            called_as(&desk, minutes, Outcome::Ran, version);
        }
        let mut who = in_agents();
        who.granted.push(grant(HISTORY, Reach::Root(Root::Agents)));
        let named = |desk: &Desk| {
            let said = desk.room.of(&who, &page).unwrap().versions;
            let told = said.into_iter().map(|one| (one.version, one.runs));
            told.collect::<Vec<_>>()
        };
        let told = named(&desk);
        let runs: Vec<u32> = told.iter().map(|(_, runs)| *runs).collect();
        assert_eq!((runs, &told[0].0), (vec![1, 2], &print_of_text(&plain)));
        assert!(bodies.iter().all(|one| told[1].0 != print_of_text(one)));

        desk.room.says(&page, &bodies[1]);
        assert_eq!(named(&desk), told);
    }

    #[test]
    fn versions_told_as_one_have_the_score_of_the_last_that_ran_enough() {
        let mut desk = desk(|_| {});
        let page = hook(&desk, None);
        let plain = desk.room.body(&page);
        let with = |token: &str| plain.replace("exit 2", &format!("# {token}\nexit 2"));
        let (was, is) = (with(TOKEN), with(OTHER_TOKEN));
        for body in [&was, &is] {
            desk.room.says(&page, body);
            desk.room.keeps(&page);
        }
        let paths = held(&desk.room.session).paths.clone();
        let mut ledger = Ledger::open(paths.data(), &crate::answers::agents_sync::here());
        for body in [&was, &is] {
            let (yes, _) = tisty_core::agents::yes_of(body).unwrap();
            ledger.register_hook(&page.file, yes);
        }
        ledger.keep(paths.data()).unwrap();
        later(&mut desk, 10);
        let ran = |minutes, body: &str| {
            let version = hook_runs::version_of(&print_of_text(body));
            called_as(&desk, minutes, Outcome::Ran, version);
        };
        ran(1, &is);
        for n in 0..120 {
            ran(2 + n * 60, &was);
        }
        let mut who = in_agents();
        who.granted.push(grant(HISTORY, Reach::Root(Root::Agents)));
        let said = desk.room.of(&who, &page).unwrap().versions;
        assert_eq!(said.len(), 1);
        assert_eq!(said[0].runs, 121);
        assert!(said[0].score.is_some());
    }

    #[test]
    fn what_a_hook_stopped_and_took_is_told_by_day_by_tool_and_by_who() {
        let mut desk = desk(|_| {});
        let page = hook(&desk, None);
        later(&mut desk, 2);
        call(&desk, 5, Outcome::Ran);
        call(&desk, 6, Outcome::Ran);
        call(&desk, 7, Outcome::NotAllowed);
        let said = desk.room.of(&in_agents(), &page).unwrap();
        let sum =
            |of: fn(&ActivityDay) -> Option<u32>| said.days.iter().filter_map(of).sum::<u32>();
        assert_eq!((sum(|day| day.runs), sum(|day| day.stopped)), (3, 2));
        assert_eq!(sum(|day| day.failed), 0);
        assert_eq!(
            said.days.iter().filter_map(|day| day.took_ms).sum::<u64>(),
            40
        );
        let share = |name: Option<&str>, kind| ActivityShare {
            name: name.map(str::to_owned),
            kind,
            times: 3,
            stopped: Some(2),
            took_ms: 40,
        };
        assert_eq!(said.who, [share(Some("Claude Code"), Some(Maker::Agent))]);
        assert_eq!(said.about, [share(None, None)]);
        assert!(said.places.is_empty());
        assert_eq!(said.slowest.len(), 2);
    }

    #[test]
    fn where_it_ran_is_told_only_to_who_may_know_the_distros() {
        let mut desk = desk(|_| {});
        let page = hook(&desk, None);
        later(&mut desk, 2);
        call(&desk, 5, Outcome::Ran);
        let at = Timestamp::from_second(desk.room.now.as_second() - 60).unwrap();
        let mut run = hook_runs::Run::asked(at, "guard.sh", "claude-code", "before-tool");
        run.outcome = Outcome::Ran;
        run.distro = Some("a-distro-of-theirs".to_owned());
        let cache = held(&desk.room.session).paths.cache().to_path_buf();
        assert!(hook_runs::kept(&cache, &run));
        let without = desk.room.of(&in_agents(), &page).unwrap();
        assert!(without.places.is_empty());
        let said = serde_json::to_string(&without).unwrap();
        assert!(!said.contains("a-distro-of-theirs"), "{said}");
        let mut granted = in_agents().granted;
        granted.push(grant("platform.wsl", Reach::Everything));
        let with = desk.room.of(&holding(granted), &page).unwrap();
        let mut named: Vec<_> = with.places.into_iter().map(|one| one.name).collect();
        named.sort();
        assert_eq!(named, [None, Some("a-distro-of-theirs".to_owned())]);
        assert_eq!(runs(&without), Some(2));
    }

    #[test]
    fn the_mark_of_the_person_holds_only_while_no_from_is_sent() {
        let mut desk = desk(|_| {});
        let page = hook(&desk, None);
        later(&mut desk, 3);
        call(&desk, 2 * 24 * 60, Outcome::Ran);
        call(&desk, 5, Outcome::Ran);
        let cache = held(&desk.room.session).paths.cache().to_path_buf();
        hook_meter::mark(&cache, "guard.sh", true, desk.room.ago(1)).unwrap();
        assert_eq!(runs(&desk.room.of(&in_agents(), &page).unwrap()), Some(1));
        let from = desk.room.ago(3).to_string();
        let args = json!({ "of": { "doc": page.file }, "from": from[..10] });
        assert_eq!(runs(&desk.room.asked(&in_agents(), args).unwrap()), Some(2));
    }

    #[test]
    fn the_moment_a_plugin_kept_goes_before_the_mark_of_the_person_and_leaves_it_alone() {
        let mut desk = desk(|_| {});
        let page = hook(&desk, None);
        later(&mut desk, 10);
        let body = desk.room.body(&page);
        let (yes, _) = tisty_core::agents::yes_of(&body).unwrap();
        let paths = held(&desk.room.session).paths.clone();
        let mut ledger = Ledger::open(paths.data(), &crate::answers::agents_sync::here());
        ledger.register_hook(&page.file, yes);
        ledger.keep(paths.data()).unwrap();
        let print = print_of_text(&body);
        for n in 0..120 {
            let version = hook_runs::version_of(&print);
            called_as(&desk, 1 + n * 60, Outcome::Ran, version);
        }
        let cache = held(&desk.room.session).paths.cache().to_path_buf();
        hook_meter::mark(&cache, "guard.sh", true, desk.room.ago(2)).unwrap();
        let person = || user_hooks::hook_meters(&desk.room.session, Period::Month, None);
        let before = (hook_meter::marks(&cache, desk.room.now), person());
        let day = |ago: i64| desk.room.ago(ago).to_string()[..10].to_owned();
        let told = |from: i64, count: i64| {
            let of = json!({ "doc": page.file });
            let args = json!({ "of": of, "from": day(from), "countFrom": day(count) });
            desk.room.asked(&in_agents(), args).unwrap()
        };
        let (month, week) = (told(15, 8), told(3, 8));
        let marked = desk.room.of(&in_agents(), &page).unwrap();
        assert!(runs(&marked) < runs(&week));
        assert_eq!(runs(&month), Some(120));
        assert!(runs(&week) < runs(&month));
        assert!(month.score.is_some());
        assert_eq!((month.score, &month.parts), (week.score, &week.parts));
        let few = told(15, 1);
        assert!(runs(&few) < runs(&week) && few.score.is_none());
        assert_ne!(few.notes, month.notes);
        let after = (hook_meter::marks(&cache, desk.room.now), person());
        assert_eq!(before, after);
    }

    #[test]
    fn a_moment_a_plugin_picks_weighs_nothing_of_a_namesake_out_of_reach() {
        let mut desk = desk(|_| {});
        let mine = folder_in_agents(&desk, "Mine");
        let page = hook(&desk, Some(mine));
        let hidden = hook(&desk, None);
        later(&mut desk, 0);
        desk.room.now = Timestamp::now();
        for _ in 0..3 {
            call(&desk, 0, Outcome::TimedOut);
        }
        desk.room.commit(Op::DocArchive { id: hidden.id });
        desk.room.now = Timestamp::now();
        later(&mut desk, 3);
        call(&desk, 5, Outcome::Ran);
        let who = within(mine, &[DOCS, READ]);
        let told = |count: Option<&str>| {
            let mut args = json!({ "of": { "doc": page.file } });
            if let Some(count) = count {
                args["countFrom"] = json!(count);
            }
            desk.room.asked(&who, args).unwrap()
        };
        assert!(told(None).notes.is_empty());
        let said = told(Some("2020-01-01"));
        assert_eq!(
            (runs(&said), said.since.clone()),
            (Some(1), told(None).since)
        );
        assert_eq!(said.notes[0].said, "It ended well 1 of 1 time.");

        // One of a version that is not its own, after its name was its alone.
        called_as(
            &desk,
            9,
            Outcome::Ran,
            hook_runs::version_of("0123456789abcdef"),
        );
        let today = desk.room.now.to_string();
        for count in ["2020-01-01", &today[..10], &today[..16]] {
            let said = told(Some(count));
            assert!(said.notes.is_empty() && said.parts.is_empty(), "{count}");
            assert_eq!(said.score, None, "{count}");
        }
    }

    #[test]
    fn a_hook_nobody_called_tells_zero_and_not_that_it_is_unknown() {
        let mut desk = desk(|_| {});
        let page = hook(&desk, None);
        later(&mut desk, 2);
        let said = desk.room.of(&in_agents(), &page).unwrap();
        let last: Vec<_> = said.days[27..].iter().map(|day| day.runs).collect();
        assert_eq!(last, [None, Some(0), Some(0), Some(0)]);
        assert!(said.since.is_some());
    }

    #[test]
    fn a_hook_of_another_computer_tells_nothing_of_this_one() {
        let desk = desk(|_| {});
        let other = DeviceId("0000000000000000".to_owned());
        let page = hook_on(&desk, None, Some(&other));
        let said = desk.room.of(&in_agents(), &page).unwrap();
        assert!(said.since.is_none() && said.days.iter().all(|day| day.runs.is_none()));
    }

    #[test]
    fn a_skill_tells_how_often_it_was_read_only_while_the_person_lets_tisty_look() {
        let mut file = String::new();
        let mut desk = desk(|room| {
            file = doc_here(
                room,
                "claude",
                Kind::Skill,
                "pdf-forms/SKILL.md",
                "Fill forms.\n",
            );
        });
        later(&mut desk, 2);
        let cache = held(&desk.room.session).paths.cache().to_path_buf();
        for by in [By::Agent, By::Person] {
            let at = desk.room.ago(1);
            let run = SkillRun::of(at, "claude-code", "pdf-forms", by).unwrap();
            assert!(skill_runs::kept(&cache, &run));
        }
        let told = || {
            let args = json!({ "of": { "doc": file } });
            desk.room.asked(&in_agents(), args).unwrap()
        };
        let reads = || told().days.iter().rev().nth(1).unwrap().reads;
        let data = held(&desk.room.session).paths.data().to_path_buf();
        assert!(Ledger::open(&data, HERE).consented());
        assert_eq!(reads(), Some(2));
        let days = told().days;
        assert_eq!((days[0].reads, days[30].reads), (None, Some(0)));
        assert!(told().unseen.is_empty());
        held(&desk.room.session).config.skill_use = Some(false);
        assert_eq!(reads(), None);
        assert_eq!(told().since, None);
    }
}
