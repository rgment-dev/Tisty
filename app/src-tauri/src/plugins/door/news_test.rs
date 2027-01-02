use tisty_core::Op;
use tisty_core::event::{DeviceId, Event, ListAdd, TaskAdd, TaskMove};
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;

fn apply(state: &mut State, millis: i64, op: Op) {
    state.apply(&Event::new(
        DeviceId("dev_a".into()),
        jiff::Timestamp::from_millisecond(millis).unwrap(),
        op,
    ));
}

fn list(state: &mut State) -> ListId {
    let id = Ulid::generate();
    let d = ListAdd {
        name: "Casa".into(),
        order: "a0".into(),
        color: None,
    };
    apply(state, 1, Op::ListAdd { id, d });
    id
}

fn task(state: &mut State, list: Option<ListId>) -> TaskId {
    let id = Ulid::generate();
    let mut d = TaskAdd::new("Buy milk", "a0");
    d.list = list;
    apply(state, 2, Op::TaskAdd { id, d });
    id
}

fn moved(state: &mut State, id: TaskId, list: Option<ListId>) {
    let d = TaskMove {
        list: Some(list),
        ..Default::default()
    };
    apply(state, 3, Op::TaskMove { id, d });
}

fn holding(granted: Vec<Grant>) -> Installed {
    Installed {
        id: "kanban-board".to_owned(),
        name: "Kanban".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Reviewed,
        declared: granted.clone(),
        granted,
        guides: Default::default(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
        sealed_by: None,
    }
}

fn reading(reach: Reach) -> Installed {
    holding(vec![Grant {
        id: READS.to_owned(),
        required: true,
        reach,
        within: None,
    }])
}

fn reader() -> Installed {
    reading(Reach::Everything)
}

fn naming(tasks: &[TaskId]) -> Written {
    Written {
        layers: [Layer::Tasks].into_iter().collect(),
        tasks: tasks.iter().copied().collect(),
        ..Default::default()
    }
}

fn one(id: TaskId, change: Became) -> Option<Partly<TaskChange>> {
    Some(Partly {
        items: vec![TaskChange {
            id: id.to_string(),
            change,
        }],
        more: false,
    })
}

fn unsaid() -> Option<Partly<TaskChange>> {
    Some(Partly {
        items: Vec::new(),
        more: true,
    })
}

fn after(
    record: &Installed,
    state: &mut State,
    id: TaskId,
    write: impl FnOnce(&mut State),
) -> Option<Partly<TaskChange>> {
    let before = stands(state);
    write(state);
    told(record, &naming(&[id]), &before, &stands(state))
}

#[test]
fn a_task_that_was_not_there_is_told_as_created() {
    let mut state = State::default();
    let before = stands(&state);
    let id = task(&mut state, None);
    assert_eq!(
        told(&reader(), &naming(&[id]), &before, &stands(&state)),
        one(id, Became::Created)
    );
}

#[test]
fn a_task_moved_between_two_lists_in_reach_is_told_as_changed() {
    let mut state = State::default();
    let from = list(&mut state);
    let to = list(&mut state);
    let id = task(&mut state, Some(from));
    let said = after(&reader(), &mut state, id, |state| {
        moved(state, id, Some(to))
    });
    assert_eq!(said, one(id, Became::Changed));
}

#[test]
fn a_late_event_that_changes_nothing_in_state_is_told_as_changed() {
    let mut state = State::default();
    let id = task(&mut state, None);
    assert_eq!(
        after(&reader(), &mut state, id, |_| {}),
        one(id, Became::Changed)
    );
}

#[test]
fn a_task_closed_and_then_opened_again_is_told_as_closed_and_reopened() {
    let mut state = State::default();
    let id = task(&mut state, None);
    let closed = after(&reader(), &mut state, id, |state| {
        apply(state, 3, Op::TaskDone { id, filled: false });
    });
    assert_eq!(closed, one(id, Became::Closed));
    let reopened = after(&reader(), &mut state, id, |state| {
        apply(state, 4, Op::TaskReopen { id });
    });
    assert_eq!(reopened, one(id, Became::Reopened));
}

#[test]
fn a_task_deleted_hidden_or_dropped_is_told_as_removed() {
    type Gone = fn(TaskId) -> Op;
    let ways: [(&str, Gone); 3] = [
        ("deleted", |id| Op::TaskDelete { id }),
        ("hidden", |id| Op::TaskHide { id }),
        ("dropped", |id| Op::TaskDrop { id }),
    ];
    for (name, way) in ways {
        let mut state = State::default();
        let id = task(&mut state, None);
        let said = after(&reader(), &mut state, id, |state| apply(state, 3, way(id)));
        assert_eq!(said, one(id, Became::Removed), "{name}");
    }
}

#[test]
fn a_task_that_leaves_the_one_list_of_a_plugin_is_removed_and_one_that_enters_it_is_created() {
    let mut state = State::default();
    let mine = list(&mut state);
    let other = list(&mut state);
    let record = reading(Reach::List(mine.to_string()));
    let id = task(&mut state, Some(mine));

    let left = after(&record, &mut state, id, |state| {
        moved(state, id, Some(other));
    });
    assert_eq!(left, one(id, Became::Removed));
    let entered = after(&record, &mut state, id, |state| {
        moved(state, id, Some(mine));
    });
    assert_eq!(entered, one(id, Became::Created));
}

#[test]
fn a_task_out_of_reach_before_and_after_is_not_told() {
    let mut state = State::default();
    let mine = list(&mut state);
    let other = list(&mut state);
    let id = task(&mut state, Some(other));
    let said = after(
        &reading(Reach::List(mine.to_string())),
        &mut state,
        id,
        |state| apply(state, 3, Op::TaskDone { id, filled: false }),
    );
    assert_eq!(said, None);
}

#[test]
fn a_plugin_without_tasks_read_is_told_only_that_there_is_more() {
    let mut state = State::default();
    let id = task(&mut state, None);
    assert_eq!(
        after(&holding(Vec::new()), &mut state, id, |_| {}),
        unsaid()
    );
}

fn of_a_list(list: ListId, tasks: &[TaskId]) -> Written {
    Written {
        lists: [list].into(),
        unnamed: true,
        ..naming(tasks)
    }
}

#[test]
fn a_change_in_lists_is_told_only_to_a_plugin_that_may_read_one_of_them() {
    let mut state = State::default();
    let (mine, other) = (list(&mut state), list(&mut state));
    let near = task(&mut state, Some(mine));
    let stood = stands(&state);
    let record = reading(Reach::List(mine.to_string()));
    let said = |record, written| told(record, &written, &stood, &stood);
    assert_eq!(said(&record, of_a_list(mine, &[near])), unsaid());
    assert_eq!(said(&record, of_a_list(other, &[])), None);
    let beside = said(&record, of_a_list(other, &[near]));
    assert_eq!(beside, one(near, Became::Changed));
    assert_eq!(said(&reader(), of_a_list(other, &[])), unsaid());
}

#[test]
fn a_save_that_could_not_be_read_is_told_to_every_plugin_that_reads_tasks() {
    let none = Stands::new();
    let written = Written {
        unnamed: true,
        unread: true,
        ..naming(&[])
    };
    for reach in [Reach::Everything, Reach::List(Ulid::generate().to_string())] {
        assert_eq!(told(&reading(reach), &written, &none, &none), unsaid());
    }
}

#[test]
fn as_many_changes_as_fit_are_named_and_one_more_names_none() {
    let stood = Stood {
        open: true,
        folded: false,
        list: None,
    };
    let ids: Vec<TaskId> = (0..=MOST_CHANGES).map(|_| Ulid::generate()).collect();
    let now: Stands = ids.iter().map(|id| (*id, stood)).collect();
    let none = Stands::new();

    let full = told(&reader(), &naming(&ids[..MOST_CHANGES]), &none, &now).unwrap();
    assert_eq!(MOST_CHANGES, 200);
    assert_eq!(full.items.len(), 200);
    assert!(!full.more);
    assert_eq!(told(&reader(), &naming(&ids), &none, &now), unsaid());
}

mod watched {
    use tisty_core::event::DocAdd;

    use super::*;

    fn page(state: &mut State, task_of: Option<TaskId>) -> DocId {
        let id = Ulid::generate();
        let d = DocAdd {
            file: format!("dev_a-{id}"),
            order: "a0".into(),
            task_of,
            ..DocAdd::default()
        };
        apply(state, 2, Op::DocAdd { id, d });
        id
    }

    fn of(record: &Installed, written: &Written, was: &State, now: &State) -> Vec<Layer> {
        touched(record, written, (&stands(was), &stands(now)), (was, now))
    }

    fn done(state: &State, id: TaskId) -> State {
        let mut now = state.clone();
        apply(&mut now, 3, Op::TaskDone { id, filled: false });
        now
    }

    #[test]
    fn a_plugin_is_woken_only_by_what_it_reaches() {
        let mut state = State::default();
        let (mine, other) = (list(&mut state), list(&mut state));
        let (near, far) = (task(&mut state, Some(mine)), task(&mut state, Some(other)));
        let paper = page(&mut state, None);
        let record = reading(Reach::List(mine.to_string()));
        let near_done = of(&record, &naming(&[near]), &state, &done(&state, near));
        assert_eq!(near_done, [Layer::Tasks]);
        let far_done = of(&record, &naming(&[far]), &state, &done(&state, far));
        assert!(far_done.is_empty());
        let mut left = state.clone();
        moved(&mut left, near, Some(other));
        let gone = of(&record, &naming(&[near]), &state, &left);
        assert_eq!(gone, [Layer::Tasks]);
        let written = Written {
            layers: [Layer::Docs].into_iter().collect(),
            docs: [paper].into_iter().collect(),
            ..Written::default()
        };
        assert!(of(&record, &written, &state, &state).is_empty());
    }

    #[test]
    fn what_moves_a_task_moves_the_pages_it_holds() {
        let mut state = State::default();
        let (mine, other) = (list(&mut state), list(&mut state));
        let (near, far) = (task(&mut state, Some(mine)), task(&mut state, Some(other)));
        page(&mut state, Some(near));
        page(&mut state, Some(far));
        let grant = |id: &str, reach| Grant {
            id: id.to_owned(),
            required: true,
            reach,
            within: None,
        };
        let record = holding(vec![
            grant(READS, Reach::List(mine.to_string())),
            grant(READS_DOCS, Reach::Everything),
        ]);
        let near_done = of(&record, &naming(&[near]), &state, &done(&state, near));
        assert_eq!(near_done, [Layer::Tasks, Layer::Docs]);
        let far_done = of(&record, &naming(&[far]), &state, &done(&state, far));
        assert!(far_done.is_empty());
    }

    #[test]
    fn a_list_written_on_is_told_only_to_who_reaches_it() {
        let mut state = State::default();
        let (mine, other) = (list(&mut state), list(&mut state));
        let record = reading(Reach::List(mine.to_string()));
        let said = |id| of(&record, &of_a_list(id, &[]), &state, &state);
        assert!(said(other).is_empty());
        assert_eq!(said(mine), [Layer::Tasks]);
    }

    #[test]
    fn a_document_put_away_with_a_task_out_of_reach_is_told() {
        let mut state = State::default();
        let task = task(&mut state, None);
        let id = Ulid::generate();
        let body = format!("---\nwith_task: {task}\n---\n\nWords\n");
        let d = DocAdd {
            file: format!("dev_a-{id}"),
            order: "a0".into(),
            said: Some(tisty_core::event::Said::of(&body)),
            ..DocAdd::default()
        };
        apply(&mut state, 2, Op::DocAdd { id, d });
        let grant = Grant {
            id: READS_DOCS.to_owned(),
            required: true,
            reach: Reach::Everything,
            within: None,
        };
        let record = holding(vec![grant]);
        let said = of(&record, &naming(&[task]), &state, &done(&state, task));
        assert_eq!(said, [Layer::Docs]);
    }
}

mod named {
    use tisty_core::api::documents::policy::{self, Plugins, Policy};
    use tisty_core::event::{DocAdd, FolderAdd, Said};

    use super::*;

    fn reads(api: &str, reach: Reach) -> Installed {
        let grant = Grant {
            id: READS_DOCS.to_owned(),
            required: true,
            reach,
            within: None,
        };
        Installed {
            api: api.to_owned(),
            ..holding(vec![grant])
        }
    }

    fn folder(state: &mut State) -> FolderId {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: "Recipes".into(),
            order: "a0".into(),
            parent: None,
            icon: None,
            color: None,
            computer: None,
        };
        apply(state, 1, Op::FolderAdd { id, d });
        id
    }

    fn doc(state: &mut State, folder: Option<FolderId>) -> DocId {
        let id = Ulid::generate();
        let d = DocAdd {
            file: format!("dev_a-{id}"),
            order: "a0".into(),
            folder,
            said: Some(Said::of("Words\n")),
            ..DocAdd::default()
        };
        apply(state, 2, Op::DocAdd { id, d });
        id
    }

    fn of(docs: &[DocId], folders: &[FolderId]) -> Written {
        Written {
            layers: [Layer::Docs].into_iter().collect(),
            docs: docs.iter().copied().collect(),
            folders: folders.iter().copied().collect(),
            ..Written::default()
        }
    }

    fn shut(state: &State, id: DocId) -> State {
        let mut now = state.clone();
        apply(&mut now, 3, Op::DocLock { id });
        now
    }

    fn named(id: DocId, change: Became) -> Option<Partly<TaskChange>> {
        let items = vec![TaskChange {
            id: format!("dev_a-{id}"),
            change,
        }];
        Some(Partly { items, more: false })
    }

    #[test]
    fn a_document_is_named_by_how_it_stood_and_how_it_stands_for_the_plugin() {
        let before = State::default();
        let mut state = before.clone();
        let id = doc(&mut state, None);
        let record = reads("1.1.0", Reach::Everything);
        let told = |was: &State, now: &State| docs_told(&record, &of(&[id], &[]), was, now);

        assert_eq!(told(&before, &state), named(id, Became::Created));
        assert_eq!(told(&state, &state), named(id, Became::Changed));
        let locked = shut(&state, id);
        assert_eq!(told(&state, &locked), named(id, Became::Removed));
        assert_eq!(told(&locked, &state), named(id, Became::Created));
        assert_eq!(told(&locked, &locked), None);
    }

    #[test]
    fn one_out_of_reach_that_changed_too_is_neither_named_nor_counted() {
        let mut state = State::default();
        let (mine, other) = (folder(&mut state), folder(&mut state));
        let near = doc(&mut state, Some(mine));
        let far = doc(&mut state, Some(other));
        let record = reads("1.1.0", Reach::Folder(mine.to_string()));

        let both = docs_told(&record, &of(&[near, far], &[]), &state, &state);
        assert_eq!(both, named(near, Became::Changed));
        let alone = docs_told(&record, &of(&[far], &[]), &state, &state);
        assert_eq!(alone, None);
        let beside = docs_told(&record, &of(&[near], &[other]), &state, &state);
        assert_eq!(beside, named(near, Became::Changed));
        let holding = docs_told(&record, &of(&[near], &[mine]), &state, &state);
        assert_eq!(holding, unsaid());
    }

    #[test]
    fn the_pages_that_go_or_come_with_a_document_are_named_with_it() {
        let mut state = State::default();
        let book = doc(&mut state, None);
        let page = Ulid::generate();
        let d = DocAdd {
            file: format!("dev_a-{page}"),
            order: "a0".into(),
            page_of: Some(book),
            said: Some(Said::of("Words\n")),
            ..DocAdd::default()
        };
        apply(&mut state, 2, Op::DocAdd { id: page, d });
        let locked = shut(&state, book);
        let record = reads("1.1.0", Reach::Everything);
        let told = |was: &State, now: &State| {
            let said = docs_told(&record, &of(&[book], &[]), was, now).unwrap();
            assert!(!said.more);
            let mut all: Vec<_> = said
                .items
                .into_iter()
                .map(|one| (one.id, one.change))
                .collect();
            all.sort_by(|one, other| one.0.cmp(&other.0));
            all
        };
        let both = |change: Became| {
            let mut all = [book, page].map(|id| (format!("dev_a-{id}"), change));
            all.sort_by(|one, other| one.0.cmp(&other.0));
            all.to_vec()
        };

        assert_eq!(told(&state, &locked), both(Became::Removed));
        assert_eq!(told(&locked, &state), both(Became::Created));
        let alone = vec![(format!("dev_a-{book}"), Became::Changed)];
        assert_eq!(told(&state, &state), alone);

        let mut holding = record.clone();
        holding.granted.push(Grant {
            id: "docs.locked".to_owned(),
            required: true,
            reach: Reach::Everything,
            within: None,
        });
        holding.declared = holding.granted.clone();
        let said = docs_told(&holding, &of(&[book], &[]), &state, &locked).unwrap();
        let mut all: Vec<_> = said
            .items
            .into_iter()
            .map(|one| (one.id, one.change))
            .collect();
        all.sort_by(|one, other| one.0.cmp(&other.0));
        assert_eq!(all, both(Became::Changed));
    }

    #[test]
    fn who_watches_is_woken_by_a_page_that_goes_with_a_document_it_never_read() {
        let mut state = State::default();
        let (book, page) = (Ulid::generate(), Ulid::generate());
        for (id, page_of) in [(book, None), (page, Some(book))] {
            let d = DocAdd {
                file: format!("dev_a-{id}"),
                order: "a0".into(),
                page_of,
                said: Some(Said::of("Words\n")),
                ..DocAdd::default()
            };
            apply(&mut state, 2, Op::DocAdd { id, d });
        }
        state.docs.get_mut(&book).unwrap().brainstorm = true;
        let kept_apart = Policy {
            plugins: Some(Plugins::Hidden),
            ..Policy::default()
        };
        let ideas = policy::IDEAS.to_owned();
        state.policies.kinds.insert(ideas, kept_apart);
        let locked = shut(&state, book);
        let record = reads("1.1.0", Reach::Everything);
        let written = of(&[book], &[]);

        let told = docs_told(&record, &written, &state, &locked);
        assert_eq!(told, named(page, Became::Removed));
        let before = (&stands(&state), &stands(&locked));
        let woken = touched(&record, &written, before, (&state, &locked));
        assert_eq!(woken, [Layer::Docs]);
        assert_eq!(docs_told(&record, &written, &state, &state), None);
    }

    #[test]
    fn one_made_for_the_first_minor_is_told_only_that_some_changed() {
        let mut state = State::default();
        let id = doc(&mut state, None);
        let record = reads("1.0.0", Reach::Everything);
        let told = docs_told(&record, &of(&[id], &[]), &state, &state);
        assert_eq!(told, unsaid());
    }

    #[test]
    fn past_the_most_it_names_it_says_only_that_there_is_more() {
        let mut state = State::default();
        let all: Vec<DocId> = (0..=MOST_CHANGES).map(|_| doc(&mut state, None)).collect();
        let record = reads("1.1.0", Reach::Everything);
        let told = |docs: &[DocId]| docs_told(&record, &of(docs, &[]), &state, &state).unwrap();
        assert_eq!(told(&all[1..]).items.len(), MOST_CHANGES);
        assert_eq!(Some(told(&all)), unsaid());
    }
}

mod reviews {
    use serde_json::json;

    use super::*;
    use crate::plugins::kept::watches::testing::holding;

    #[test]
    fn what_agents_ask_for_moves_when_it_comes_and_when_it_is_settled() {
        use tisty_core::event::DeviceId;
        use tisty_core::model::{DocId, Proposed};
        let none = State::default();
        let mut asked = none.clone();
        let proposed = Proposed {
            body: "# Rule".to_owned(),
            print: "abc".to_owned(),
            base: None,
            at: jiff::Timestamp::UNIX_EPOCH,
            by: DeviceId("another_one".to_owned()),
            via: None,
        };
        asked.proposals.insert(DocId::generate(), proposed);
        assert!(!waits_moved((&none, &none)));
        assert!(!waits_moved((&asked, &asked)));
        assert!(waits_moved((&none, &asked)));
        assert!(waits_moved((&asked, &none)));

        let mut drafted = none.clone();
        let draft = json!({
            "made": {
                "kind": "rule", "name": "tone", "whom": "me", "computer": "another_one", "files": [],
            },
            "print": "abc", "at": "2026-12-30T10:00:00Z", "by": "another_one",
        });
        let draft = serde_json::from_value(draft).unwrap();
        drafted.drafts.insert(DocId::generate(), draft);
        assert!(waits_moved((&none, &drafted)));
        assert!(waits_moved((&drafted, &none)));
    }

    #[test]
    fn a_written_document_is_told_to_who_reads_its_past_without_reading_documents() {
        use tisty_core::event::{DeviceId, DocAdd, Event, Op};
        use tisty_core::model::{DocId, FolderId};
        let id = DocId::generate();
        let added = Op::DocAdd {
            id,
            d: DocAdd {
                file: "2026-12-30-sheet.md".to_owned(),
                ..DocAdd::default()
            },
        };
        let empty = State::default();
        let mut now = empty.clone();
        let from = DeviceId("another_one".to_owned());
        now.apply(&Event::new(from, jiff::Timestamp::now(), added));
        let nothing = Written::default();
        let mut doc = Written::default();
        doc.docs.insert(id);
        let mut folder = Written::default();
        folder.folders.insert(FolderId::generate());

        for permission in [PAST, WAITING] {
            let record = holding(&[permission]);
            let moved = |written, states| papers_moved(&record, permission, written, states);
            assert!(moved(&doc, (&now, &now)), "{permission}");
            assert!(moved(&doc, (&empty, &now)), "{permission}");
            assert!(moved(&doc, (&now, &empty)), "{permission}");
            assert!(moved(&folder, (&now, &now)), "{permission}");
            assert!(!moved(&doc, (&empty, &empty)), "{permission}");
            assert!(!moved(&nothing, (&now, &now)), "{permission}");
            assert!(!papers_moved(
                &holding(&["docs.read"]),
                permission,
                &doc,
                (&now, &now)
            ));
        }
    }

    #[test]
    fn what_agents_ask_for_is_told_to_who_reads_reviews_and_not_to_who_only_proposes() {
        use tisty_core::model::{DocId, Proposed};
        let was = State::default();
        let mut now = was.clone();
        let proposed = Proposed {
            body: "# Rule".to_owned(),
            print: "abc".to_owned(),
            base: None,
            at: jiff::Timestamp::UNIX_EPOCH,
            by: DeviceId("another_one".to_owned()),
            via: None,
        };
        now.proposals.insert(DocId::generate(), proposed);
        let told = |held: &[&str], written: &Written, states| {
            reviews_moved(&holding(held), written, states)
        };
        let nothing = Written::default();
        assert!(told(&[WAITING], &nothing, (&was, &now)));
        assert!(!told(&[WAITING], &nothing, (&now, &now)));
        assert!(!told(&["reviews.propose"], &nothing, (&was, &now)));
        assert!(!told(&["docs.read", PAST], &nothing, (&was, &now)));

        let mut folder = Written::default();
        folder.folders.insert(FolderId::generate());
        assert!(told(&["reviews.propose"], &folder, (&now, &now)));
        assert!(!told(&["docs.read", PAST], &folder, (&now, &now)));
        assert!(past_moved(&holding(&[PAST]), &folder, (&now, &now)));
        assert!(!past_moved(&holding(&[WAITING]), &folder, (&now, &now)));
    }
}
