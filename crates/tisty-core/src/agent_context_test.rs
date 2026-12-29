use super::*;
use crate::agent_left::Words;
use crate::event::{
    DeviceKind, DocAdd, Event, LogAdd, Mark, RecordAdd, Refer, Restage, StepAdd, StepRef, TaskAdd,
};
use crate::model::{LogId, RecordKind, RecordStage, StepId};
use ulid::Ulid;

pub(super) fn me() -> DeviceId {
    DeviceId("dev_me".into())
}

/// A person's store, with its documents on the disk and its log in memory.
pub(super) struct Desk {
    pub(super) events: Vec<Event>,
    pub(super) clock: i64,
    home: tempfile::TempDir,
}

impl Desk {
    pub(super) fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(Paths::new(home.path(), home.path()).docs()).unwrap();
        Self {
            home,
            events: Vec::new(),
            clock: "2026-12-28T10:00:00Z"
                .parse::<Timestamp>()
                .unwrap()
                .as_second(),
        }
    }

    pub(super) fn paths(&self) -> Paths {
        Paths::new(self.home.path(), self.home.path())
    }

    pub(super) fn by(&mut self, device: &str, op: Op) {
        self.clock += 60;
        let at = Timestamp::from_second(self.clock).unwrap();
        self.events
            .push(Event::new(DeviceId(device.into()), at, op));
    }

    pub(super) fn say(&mut self, op: Op) {
        self.by("dev_me", op);
    }

    pub(super) fn state(&self) -> State {
        State::replay(&self.events)
    }

    pub(super) fn task(&mut self, title: &str) -> TaskId {
        let id = Ulid::generate();
        self.say(Op::TaskAdd {
            id,
            d: TaskAdd::new(title, "a0"),
        });
        id
    }

    fn task_made(&mut self, millisecond: u64, title: &str) -> TaskId {
        let id = Ulid::from_parts(millisecond, 0);
        self.say(Op::TaskAdd {
            id,
            d: TaskAdd::new(title, "a0"),
        });
        id
    }

    pub(super) fn step(&mut self, task: TaskId, text: &str) -> StepId {
        let step = Ulid::generate();
        self.say(Op::StepAdd {
            id: task,
            d: StepAdd {
                step,
                text: text.into(),
                order: format!("a{}", self.events.len()),
            },
        });
        step
    }

    pub(super) fn tick(&mut self, task: TaskId, step: StepId) {
        self.say(Op::StepDone {
            id: task,
            d: StepRef { step },
        });
    }

    pub(super) fn note(&mut self, task: TaskId, body: &str) -> LogId {
        let entry = Ulid::generate();
        self.say(Op::TaskLog {
            id: task,
            d: LogAdd::new(entry, body),
        });
        entry
    }

    pub(super) fn decides(&mut self, task: TaskId, body: &str) -> LogId {
        let target = self.note(task, body);
        self.say(Op::TaskMark {
            id: task,
            d: Mark::new(target, true),
        });
        target
    }

    pub(super) fn pull(&mut self, task: TaskId, number: u64, title: &str) -> Ulid {
        let record = Ulid::generate();
        let url = format!("https://github.com/owner/repo/pull/{number}");
        let mut d = RecordAdd::new(record, RecordKind::Pr, title, RecordStage::Open);
        d.url = Some(url);
        self.say(Op::TaskRecord { id: task, d });
        record
    }

    pub(super) fn refers(&mut self, task: TaskId, kind: &str, target: &str, title: &str) {
        self.say(Op::TaskRef {
            id: task,
            d: Refer {
                new: true,
                kind: Some(kind.into()),
                target: Some(target.into()),
                title: Some(Some(title.into())),
                ..Refer::to(Ulid::generate())
            },
        });
    }

    pub(super) fn doc(&mut self, file: &str, title: &str, body: &str) -> DocId {
        self.doc_by(file, title, body, None)
    }

    pub(super) fn doc_by(
        &mut self,
        file: &str,
        title: &str,
        body: &str,
        by: Option<&str>,
    ) -> DocId {
        let id = Ulid::generate();
        std::fs::write(self.paths().docs().join(format!("{file}.md")), body).unwrap();
        let said = crate::event::Said {
            title: title.into(),
            ..crate::event::Said::of(body)
        };
        self.say(Op::DocAdd {
            id,
            d: DocAdd {
                step_of: None,
                wrote: None,
                guest: by.is_some(),
                sown: false,
                made: None,
                by: by.map(str::to_owned),
                said: Some(said),
                file: file.into(),
                order: "a0".into(),
                folder: None,
                page_of: None,
                task_of: None,
                edited: None,
                born_open: false,
            },
        });
        id
    }

    pub(super) fn about(&self, about: About) -> Result<Context, Refused> {
        let (paths, state, me) = (self.paths(), self.state(), me());
        context(
            &Asking {
                paths: &paths,
                state: &state,
                me: &me,
                zone: &TimeZone::UTC,
            },
            about,
        )
    }
}

#[test]
fn a_document_brings_its_memory_and_its_index() {
    let mut desk = Desk::new();
    let pay = desk.task("Charge the card");
    let doc = desk.doc(
        "pay-0001",
        "Payments",
        &format!("# Payments\n\n[The work](tisty:task/{pay}) and https://example.com/spec\n"),
    );
    let step = desk.step(pay, "Check the card");
    desk.step(pay, "Refund in parts");
    desk.tick(pay, step);
    desk.decides(pay, "**The double notices were ours**, not the provider's.");
    let pull = desk.pull(pay, 7, "Validate the card");
    desk.pull(pay, 9, "Retry");
    desk.say(Op::RecordStage {
        id: pay,
        d: Restage {
            record: pull,
            stage: RecordStage::Merged,
            why: None,
            branch: None,
            commit: None,
        },
    });
    desk.refers(
        pay,
        "ticket",
        "https://acme.atlassian.net/browse/PAY-120",
        "PAY-120",
    );

    let said = desk.about(About::Doc(doc)).unwrap();

    let memory = said.memory.as_deref().unwrap();
    assert!(memory.contains("what: \"PR 9\", title: \"Retry\", since: 2026-12-28"));
    assert!(memory.contains("did: merged, what: \"PR 7\""));
}

impl Desk {
    fn asked<T>(&self, ask: impl FnOnce(&Asking) -> T) -> T {
        let (paths, state, me) = (self.paths(), self.state(), me());
        ask(&Asking {
            paths: &paths,
            state: &state,
            me: &me,
            zone: &TimeZone::UTC,
        })
    }

    fn leaves(&self, about: About, start: Option<&str>, summed: Option<&str>) -> Option<Op> {
        let left = Leaving {
            start_here: start.map(str::to_owned),
            compacted: summed.map(str::to_owned),
        };
        self.asked(|asking| leaving(asking, about, left)).unwrap()
    }

    fn describes(&mut self, task: TaskId, body: &str) {
        self.say(Op::TaskDescribe {
            id: task,
            d: crate::event::Body {
                body: Some(body.into()),
            },
        });
    }

    fn agent_said(&mut self, of: Thing, start: Option<&str>, summed: Option<&str>) {
        self.say(Op::AgentLeft {
            d: AgentLeft {
                of,
                start_here: start.map(|one| Some(one.to_owned())),
                compacted: summed.map(|one| Some(one.to_owned())),
            },
        });
    }

    fn paged(&mut self, task: TaskId, step: Option<StepId>, file: &str, body: &str) -> DocId {
        let id = self.doc(file, "A page", body);
        let added = self.events.last_mut().unwrap();
        if let Op::DocAdd { d, .. } = &mut added.op {
            d.task_of = Some(task);
            d.step_of = step;
        }
        id
    }
}

#[test]
fn tasks_past_the_most_that_are_read_are_counted_once_in_the_index() {
    let mut desk = Desk::new();
    let whole = desk.task_made(1_000, "The whole");
    for n in 0..100 {
        let part = desk.task_made(2_000 + n, &format!("Part {n:03}"));
        desk.say(Op::TaskMove {
            id: part,
            d: crate::event::TaskMove {
                part_of: Some(Some(whole)),
                ..Default::default()
            },
        });
    }
    let doc = desk.doc("many-0001", "Many", "Words.\n");
    with_task(&mut desk, doc, whole);

    let said = desk.about(About::Doc(doc)).unwrap();

    let index = said.index_alone().unwrap();
    assert!(chars(index) <= INDEX_AT_MOST);
    let listed = index.lines().filter(|one| one.starts_with("- ")).count();
    let left: usize = index
        .lines()
        .find_map(|one| one.strip_suffix(" older left out: each task says the rest."))
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(listed + left, 101, "{index}");
}

fn key() -> String {
    format!("ghp_{}", "aB3dE5gH7jK9".repeat(3))
}

fn with_task(desk: &mut Desk, doc: DocId, task: TaskId) {
    let added = desk
        .events
        .iter_mut()
        .find(|one| matches!(&one.op, Op::DocAdd { id, .. } if *id == doc))
        .unwrap();
    if let Op::DocAdd { d, .. } = &mut added.op {
        d.said.as_mut().unwrap().with_task = Some(Some(task));
    }
}

fn everything(said: &Context) -> String {
    [
        said.memory.as_deref().unwrap_or_default(),
        said.index.as_deref().unwrap_or_default(),
        said.index_alone().unwrap_or_default(),
        &said.words,
    ]
    .join("\n")
}

fn without_words(said: &Context) -> String {
    [
        said.memory.as_deref().unwrap_or_default(),
        said.index.as_deref().unwrap_or_default(),
        said.index_alone().unwrap_or_default(),
    ]
    .join("\n")
}

fn chars(text: &str) -> usize {
    text.chars().count()
}

fn section<'a>(memory: &'a str, name: &str) -> Vec<&'a str> {
    memory
        .lines()
        .skip_while(|one| *one != format!("{name}:"))
        .skip(1)
        .take_while(|one| one.starts_with("  "))
        .collect()
}

fn counted(memory: &str, name: &str) -> usize {
    let Some(line) = memory.lines().find(|one| one.starts_with("left_out: ")) else {
        return 0;
    };
    line.split_once(&format!("{name}: "))
        .map_or(0, |(_, rest)| {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().unwrap()
        })
}

fn older(memory: &str) -> usize {
    let line = memory.lines().find_map(|one| one.strip_prefix("older: "));
    line.unwrap().parse().unwrap()
}

fn stands_for(line: &str) -> usize {
    let more = line.rsplit_once(", and: ").map_or(0, |(_, rest)| {
        rest.trim_end_matches(" }").parse::<usize>().unwrap()
    });
    1 + more
}

#[test]
fn a_huge_document_is_cut_to_size_and_says_exactly_how_much_it_left_out() {
    let mut desk = Desk::new();
    let now = desk.clock;
    desk.clock = now - 90 * 86_400;
    let task = desk.task("The long work");
    desk.pull(task, 1, "Opened long ago");
    desk.clock = now;
    for n in 0..150 {
        desk.step(
            task,
            &format!("Still to do number {n} {}", "word ".repeat(30)),
        );
    }
    for n in 0..40 {
        let step = desk.step(task, &format!("Finished number {n}"));
        desk.tick(task, step);
    }
    for n in 0..60 {
        desk.note(task, &format!("Plain note {n} {}", "said ".repeat(60)));
    }
    for n in 0..30 {
        desk.decides(task, &format!("Decision {n} {}", "because ".repeat(60)));
    }
    for n in 0..25 {
        let url = format!("https://example.com/kept/{n}");
        desk.refers(task, "web", &url, &format!("Kept page {n}"));
    }
    let mut body = format!("[The work](tisty:task/{task})\n\n");
    for n in 0..80 {
        body.push_str(&format!(
            "## Part {n}\n\n[spec](https://example.com/spec/{n}) {}\n\n",
            "filler ".repeat(100)
        ));
    }
    assert!(chars(&body) > WORDS_AT_MOST);
    let doc = desk.doc("big-0001", "Big", &body);

    let said = desk.about(About::Doc(doc)).unwrap();

    let memory = said.memory.as_deref().unwrap();
    assert!(chars(memory) <= MEMORY_AT_MOST, "{}", chars(memory));
    let index = said.index.as_deref().unwrap();
    assert!(chars(index) <= INDEX_AT_MOST, "{}", chars(index));
    let alone = said.index_alone().unwrap();
    assert!(chars(alone) <= INDEX_AT_MOST, "{}", chars(alone));
    assert!(
        chars(&said.words) <= WORDS_AT_MOST,
        "{}",
        chars(&said.words)
    );
    assert!(said.words.starts_with("# Document: Big\n"));
    assert!(said.words.contains("- Part 0 (lines "));

    let open = section(memory, "open");
    let decided = section(memory, "decided");
    let trail = section(memory, "trail");
    assert!(decided.len() <= 12, "{}", decided.len());
    assert!(trail.len() <= 20, "{}", trail.len());
    assert!(open.iter().any(|one| one.contains("\"PR 1\"")), "{memory}");
    assert!(counted(memory, "open") > 0, "{memory}");
    assert_eq!(open.len() + counted(memory, "open"), 150 + 1);
    assert_eq!(decided.len() + counted(memory, "decided"), 30);
    let shown: usize = trail.iter().map(|one| stands_for(one)).sum();
    assert_eq!(shown + older(memory), 40 + 60 + 25 + 1, "{memory}");

    let steps_named = open.iter().filter(|one| one.contains("what: step")).count();
    let listed = index.lines().filter(|one| one.starts_with("- ")).count();
    let left: usize = index
        .lines()
        .find_map(|one| one.strip_suffix(" older left out: each task says the rest."))
        .unwrap()
        .parse()
        .unwrap();
    let all = 1 + (150 - steps_named) + 26 + 80;
    assert_eq!(listed + left, all, "{index}");
}

#[test]
fn a_document_with_nothing_noted_gives_its_words_alone() {
    let mut desk = Desk::new();
    let doc = desk.doc("bare-0001", "Bare", "Only words.\n");

    let said = desk.about(About::Doc(doc)).unwrap();

    assert_eq!(said.memory, None);
    assert_eq!(said.index, None);
    assert_eq!(said.index_alone(), None);
    assert!(said.words.ends_with("Only words.\n"), "{}", said.words);
}

#[test]
fn a_replaced_decision_gives_way_to_the_newer_one() {
    let mut desk = Desk::new();
    let task = desk.task("Work");
    let old = desk.decides(task, "olddecision");
    let entry = Ulid::generate();
    let mut d = LogAdd::new(entry, "newdecision");
    d.replaces = Some(old);
    desk.say(Op::TaskLog { id: task, d });
    desk.say(Op::TaskMark {
        id: task,
        d: Mark::new(entry, true),
    });

    let said = desk.about(About::Task(task)).unwrap();

    let memory = said.memory.unwrap();
    assert_eq!(section(&memory, "decided").len(), 1, "{memory}");
    assert!(memory.contains("newdecision"), "{memory}");
    assert!(!memory.contains("olddecision"), "{memory}");
}

#[test]
fn commits_that_follow_one_another_take_one_line_of_the_trail() {
    let mut desk = Desk::new();
    let task = desk.task("Work");
    for n in 1..=3 {
        let sha = format!("{n}").repeat(40);
        let url = format!("https://github.com/owner/repo/commit/{sha}");
        desk.refers(task, "commit", &url, &format!("Commit {n}"));
    }

    let memory = desk.about(About::Task(task)).unwrap().memory.unwrap();

    let trail = section(&memory, "trail");
    assert_eq!(trail.len(), 1, "{memory}");
    assert!(trail[0].ends_with(", and: 2 }"), "{memory}");
    assert_eq!(older(&memory), 0, "{memory}");
}

#[test]
fn start_here_counts_only_what_moved_after_it_was_left() {
    let mut desk = Desk::new();
    let task = desk.task("Work");
    desk.note(task, "before");
    desk.agent_said(Thing::Task(task), Some("go on"), None);
    let fresh = desk.about(About::Task(task)).unwrap().memory.unwrap();
    desk.note(task, "after one");
    desk.note(task, "after two");

    let memory = desk.about(About::Task(task)).unwrap().memory.unwrap();

    assert!(fresh.contains("newer: 0, text: \"go on\""), "{fresh}");
    assert!(memory.contains("newer: 2, text: \"go on\""), "{memory}");
}

#[test]
fn a_page_of_a_task_or_of_a_step_answers_as_its_task() {
    let mut desk = Desk::new();
    let task = desk.task("Paged work");
    let step = desk.step(task, "A step");
    desk.decides(task, "keep it small");
    let page = desk.paged(task, None, "tpg-0001", "pagewords\n");
    let of_step = desk.paged(task, Some(step), "spg-0001", "stepwords\n");

    let asked = desk.about(About::Task(task)).unwrap();

    for doc in [page, of_step] {
        let said = desk.about(About::Doc(doc)).unwrap();
        assert_eq!(said.memory, asked.memory);
        assert_eq!(said.words, asked.words);
    }
    assert!(
        asked.words.starts_with("# Task: Paged work\n"),
        "{}",
        asked.words
    );
}

#[test]
fn the_index_beside_the_memory_leaves_out_the_steps_it_names_and_alone_keeps_them() {
    let mut desk = Desk::new();
    let task = desk.task("Work");
    desk.step(task, "namedstep");
    desk.refers(task, "web", "https://example.com/d", "A page");

    let said = desk.about(About::Task(task)).unwrap();

    assert!(said.memory.as_deref().unwrap().contains("namedstep"));
    let index = said.index.as_deref().unwrap();
    assert!(!index.contains("namedstep"), "{index}");
    let alone = said.index_alone().unwrap();
    assert!(alone.contains("- step · \"namedstep\""), "{alone}");
}

#[test]
fn leaving_the_same_words_again_writes_nothing() {
    let mut desk = Desk::new();
    let task = desk.task("Work");
    let long = "word ".repeat(400);
    let first = desk.leaves(About::Task(task), Some(&long), Some("summed"));
    desk.say(first.unwrap());

    assert_eq!(
        desk.leaves(About::Task(task), Some(&long), Some("summed")),
        None
    );
    assert_eq!(desk.leaves(About::Task(task), None, Some("summed")), None);
    assert_eq!(desk.leaves(About::Task(task), None, None), None);
}

#[test]
fn leaving_words_that_held_a_secret_again_writes_nothing() {
    let mut desk = Desk::new();
    crate::store::secret(&desk.paths()).unwrap();
    let task = desk.task("Work");
    let start = format!("start {}", key());
    let summed = format!("summed {}", key());
    let first = desk.leaves(About::Task(task), Some(&start), Some(&summed));
    desk.say(first.unwrap());

    assert_eq!(
        desk.leaves(About::Task(task), Some(&start), Some(&summed)),
        None,
        "both halves again"
    );
    assert_eq!(
        desk.leaves(About::Task(task), None, Some(&summed)),
        None,
        "one half again"
    );
}

#[test]
fn an_empty_half_lets_go_and_the_half_not_given_stays() {
    let mut desk = Desk::new();
    let task = desk.task("Work");
    assert_eq!(desk.leaves(About::Task(task), Some(""), Some("  ")), None);
    let first = desk.leaves(About::Task(task), Some("go on"), Some("summed"));
    desk.say(first.unwrap());

    let gone = desk.leaves(About::Task(task), Some(""), None).unwrap();
    desk.say(gone);

    let left = desk.state().agent_left[&task].clone();
    assert_eq!(left.start_here, None);
    assert_eq!(
        left.compacted.map(|one: Words| one.text),
        Some("summed".into())
    );
}

#[test]
fn what_is_left_is_cut_to_the_size_of_each_half() {
    let mut desk = Desk::new();
    let task = desk.task("Work");
    let long = "word ".repeat(1_000);

    let op = desk.leaves(About::Task(task), Some(&long), Some(&long));

    let Some(Op::AgentLeft { d }) = op else {
        panic!("nothing left");
    };
    assert!(chars(&d.start_here.unwrap().unwrap()) <= START_HERE_AT_MOST);
    assert!(chars(&d.compacted.unwrap().unwrap()) <= COMPACTED_AT_MOST);
}

#[test]
fn nothing_is_left_on_a_diary_document_even_when_agents_see_the_diary() {
    let mut desk = Desk::new();
    let diary = desk.doc("dia-0002", "Days", "---\ndiary: on\n---\n\n# Days\n");
    desk.say(Op::DiaryAgents { open: true });
    assert!(desk.state().diary_open);
    let left = Leaving {
        start_here: Some("go on".into()),
        compacted: None,
    };

    let said = desk.asked(|asking| leaving(asking, About::Doc(diary), left));

    assert_eq!(said, Err(Refused::KeptFromAgents));
}

fn settled(desk: &Desk, task: TaskId, id: Ulid) -> Option<(i64, String)> {
    let state = desk.state();
    let one = state.tasks[&task].settled.get(&id)?;
    Some((one.at.as_second(), one.by.0.clone()))
}

#[test]
fn a_step_ticked_again_keeps_the_time_it_settled_and_unticked_loses_it() {
    let mut desk = Desk::new();
    let task = desk.task("Work");
    let step = desk.step(task, "Do");
    desk.tick(task, step);
    let first = settled(&desk, task, step);
    assert_eq!(first, Some((desk.clock, "dev_me".into())));

    desk.tick(task, step);
    assert_eq!(settled(&desk, task, step), first, "settled moved");

    desk.say(Op::StepUndone {
        id: task,
        d: StepRef { step },
    });
    assert_eq!(settled(&desk, task, step), None, "settled stayed");
}

#[test]
fn a_persons_tick_over_what_an_agent_said_is_what_settled_it() {
    let mut desk = Desk::new();
    desk.by(
        "dev_agent",
        Op::DeviceJoin {
            d: DeviceId("dev_agent".into()),
            k: Some(DeviceKind::Agent),
            p: None,
        },
    );
    let task = desk.task("Work");
    let step = desk.step(task, "Do");
    desk.by(
        "dev_agent",
        Op::StepSaid {
            id: task,
            d: StepRef { step },
        },
    );
    assert_eq!(
        settled(&desk, task, step),
        Some((desk.clock, "dev_agent".into())),
        "settled by the word"
    );

    desk.tick(task, step);

    assert_eq!(
        settled(&desk, task, step),
        Some((desk.clock, "dev_me".into()))
    );
}

#[test]
fn a_record_settled_when_its_stage_last_changed_and_not_when_it_was_said_again() {
    let mut desk = Desk::new();
    let task = desk.task("Work");
    let record = desk.pull(task, 5, "Change");
    let stage = |stage| Op::RecordStage {
        id: task,
        d: Restage {
            record,
            stage,
            why: None,
            branch: None,
            commit: None,
        },
    };
    desk.say(stage(RecordStage::Merged));
    let merged = desk.clock;
    assert_eq!(settled(&desk, task, record).map(|one| one.0), Some(merged));

    desk.say(stage(RecordStage::Merged));

    assert_eq!(settled(&desk, task, record).map(|one| one.0), Some(merged));
}

#[test]
fn a_step_set_aside_and_said_done_again_settled_the_second_time() {
    let mut desk = Desk::new();
    let task = desk.task("Work");
    let step = desk.step(task, "Do");
    let said = Op::StepSaid {
        id: task,
        d: StepRef { step },
    };
    desk.say(said.clone());
    desk.say(Op::StepDrop {
        id: task,
        d: crate::event::StepDrop {
            step,
            why: "Not now".into(),
            at: None,
            by: None,
            via: None,
        },
    });
    assert_eq!(settled(&desk, task, step), None, "settled stayed");
    desk.say(Op::StepUndrop {
        id: task,
        d: StepRef { step },
    });

    desk.say(said);

    assert_eq!(
        settled(&desk, task, step).map(|one| one.0),
        Some(desk.clock)
    );
}

#[path = "agent_context_links_test.rs"]
mod links;

#[path = "agent_context_attack_test.rs"]
mod attack;

#[path = "agent_context_kept_test.rs"]
mod kept;

#[path = "agent_context_attack_again_test.rs"]
mod attack_again;
