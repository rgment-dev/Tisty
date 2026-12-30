use serde_json::json;
use tisty_core::Op;
use tisty_core::api::documents::docs;
use tisty_core::event::{
    DocAdd, Filed, FolderAdd, ListAdd, LogAdd, Said, StepAdd, TaskAdd, TaskMove,
};
use tisty_core::model::{FolderId, ListId};
use tisty_plugin::manifest::{Reach, Root};
use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;
use crate::answers::agents_sync::tests::HERE;
use crate::housed::Housed;

const WHO: &str = "scribe";
const DAY: i64 = 24 * 60 * 60;

struct Room {
    session: Housed<Mutex<Session>>,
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

    fn says(&self, page: &Page, body: &str) {
        let at = held(&self.session)
            .paths
            .docs()
            .join(format!("{}.md", page.file));
        std::fs::write(at, body).unwrap();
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

    fn asked(&self, who: &Installed, args: Value) -> Result<Activity, Refused> {
        let looked = Looked {
            session: &self.session,
            record: who,
            stopped: &|| false,
            here: HERE,
            now: self.now,
            zone: TimeZone::UTC,
        };
        let args = read(&args).map_err(|fault: Fault| fault.why)?;
        looked.told(args).map_err(|fault| fault.why)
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
        let wanted = scripts::Wanted {
            owner: WHO.to_owned(),
            name: name.to_owned(),
            script: "git commit".to_owned(),
            place: None,
            distro: None,
            seconds: 30,
        };
        let home = held(&self.session).paths.plugins();
        scripts::approve(&home, &wanted, self.ago(20)).unwrap();
    }

    fn ran(&self, days: i64, key: &str, outcome: Outcome, code: Option<i32>, ms: u64) {
        let mut run = hook_runs::Run::asked(self.ago(days), key, "program", "");
        run.outcome = outcome;
        run.code = code;
        run.took_ms = Some(ms);
        run.timeout_s = 30;
        let cache = held(&self.session).paths.cache().join(scripts::CALLS);
        assert!(hook_runs::kept(&cache, &run));
    }
}

fn changes(said: &Activity) -> u32 {
    said.days.iter().map(|day| day.changes).sum()
}

#[test]
fn each_day_is_told_and_one_with_nothing_is_zero() {
    let room = room();
    let page = room.page("# Trip\n\none two\n", None);
    let said = room.of(&everywhere(&[DOCS, READ]), &page).unwrap();
    assert_eq!(said.days.len(), 31);
    let (today, before) = said.days.split_last().unwrap();
    assert_eq!((today.changes, today.words), (1, Some(4)));
    assert!(before.iter().all(|day| {
        (day.changes, day.reads, day.runs, day.failed, day.words) == (0, 0, 0, 0, None)
    }));
    let whole = room.now.to_zoned_datetime(TimeZone::UTC).date();
    assert_eq!(today.day, whole.to_string());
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
    room.says(&page, "# B\n");
    let said = room.of(&everywhere(&[DOCS, READ]), &page).unwrap();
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
    let sum = |of: fn(&ActivityDay) -> u32| said.days.iter().map(of).sum::<u32>();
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
fn another_plugin_is_never_named() {
    let room = room();
    let who = everywhere(&[READ]);
    let looked = Looked {
        session: &room.session,
        record: &who,
        stopped: &|| false,
        here: HERE,
        now: room.now,
        zone: TimeZone::UTC,
    };
    let state = held(&room.session).state.clone();
    let by = |via| looked.made_by(&state, None, Some(via)).name;
    assert_eq!(by("plugin:scribe").as_deref(), Some("scribe"));
    assert_eq!(by("plugin:kanban"), None);
}

#[test]
fn how_long_it_took_is_said_as_the_person_writes_it() {
    assert_eq!(spent("en", 940), "940 ms");
    assert_eq!(spent("en", 2_340), "2.3 s");
    assert_eq!(spent("es", 9_960), "10,0 s");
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
        let trigger = Trigger {
            event: Moment::BeforeTool,
            tools: Tools::Shell,
            timeout: 20,
            agents: vec!["claude".to_owned()],
        };
        let body = hook_doc("guard.sh", None, &trigger, "exit 2\n").unwrap();
        let root = root_of(&held(&desk.room.session).state).unwrap();
        desk.room.page(&body, Some(folder.unwrap_or(root)))
    }

    fn call(desk: &Desk, minutes: i64, outcome: Outcome) {
        let at = desk.room.now.as_second() - minutes * 60;
        let at = Timestamp::from_second(at).unwrap();
        let mut run = hook_runs::Run::asked(at, "guard.sh", "claude-code", "before-tool");
        run.outcome = outcome;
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
        let meter = user_hooks::hook_meters(&desk.room.session, Period::Month)
            .remove(0)
            .meter;
        assert_eq!(meter.times.calls, 40);
        let sum = |of: fn(&ActivityDay) -> u32| said.days.iter().map(of).sum::<u32>();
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
        call(&desk, 5, Outcome::Ran);
        let runs = |who: &Installed| {
            let said = desk.room.of(who, &page).unwrap();
            said.days.iter().map(|day| day.runs).sum::<u32>()
        };
        assert_eq!(runs(&within(mine, &[DOCS, READ])), 1);
        hook(&desk, None);
        assert_eq!(runs(&within(mine, &[DOCS, READ])), 0);
        assert_eq!(runs(&in_agents()), 1);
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
        assert!(said.days.iter().all(|day| day.runs == 0));
        assert!(said.notes.is_empty() && said.score.is_none());
    }

    #[test]
    fn a_document_made_later_takes_nothing_of_what_had_its_name() {
        let desk = desk(|_| {});
        call(&desk, 90, Outcome::Ran);
        let page = hook(&desk, None);
        let said = desk.room.of(&in_agents(), &page).unwrap();
        assert!(said.days.iter().all(|day| day.runs == 0));
        assert!(said.notes.is_empty() && said.score.is_none());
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
        let reads = || {
            let args = json!({ "of": { "doc": file } });
            let said = desk.room.asked(&in_agents(), args).unwrap();
            said.days.iter().map(|day| day.reads).sum::<u32>()
        };
        let data = held(&desk.room.session).paths.data().to_path_buf();
        assert!(Ledger::open(&data, HERE).consented());
        assert_eq!(reads(), 2);
        held(&desk.room.session).config.skill_use = Some(false);
        assert_eq!(reads(), 0);
    }
}
