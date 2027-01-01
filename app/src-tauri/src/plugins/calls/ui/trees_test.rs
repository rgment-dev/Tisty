use std::collections::BTreeMap;

use serde_json::json;
use tisty_core::agents::Kind;
use tisty_core::model::Folder;
use tisty_plugin::manifest::{Reach, Root};
use tisty_plugin::package::Package;
use tisty_plugin::record::{Grant, Installed, PACKAGES};
use tisty_plugin::trees::PERMISSION;
use tisty_plugin::trust::Provenance;

use super::*;
use crate::answers::agents_sync::tests::{Room, doc_here, room};
use crate::plugins::calls::agents::tests::hide_from_plugins;
use crate::plugins::door::pass::testing::passing;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::trees::{A_SECOND, FILE, Ground, Shelf, forget};
use crate::plugins::running::trees::{Standing, forget_all_but, standing};

fn grant(id: &str, reach: Reach) -> Grant {
    Grant {
        id: id.to_owned(),
        required: false,
        reach,
        within: None,
    }
}

fn installed(cache: &Path, id: &str, reach: Option<Reach>) -> Installed {
    let asked = json!([
        { "id": PERMISSION, "why": "It shows them.", "required": true },
        { "id": "ui.commands", "why": "It runs them.", "required": true },
    ]);
    let manifest = json!({
        "id": id, "name": "Helpers", "version": "1.0.0", "api": "1.0.0", "description": "Rows.",
        "author": { "name": "Ana", "url": "https://example.com" },
        "repository": "https://example.com/helpers", "license": "MIT", "tisty": ">=1.0.0",
        "platforms": ["windows", "macos", "linux"], "permissions": asked,
        "contributes": { "trees": [{
            "id": "agents", "root": "agents",
            "sections": [{ "id": "rules", "title": "Rules" }],
            "states": [{ "id": "synced", "title": "Up to date", "tone": "ok" }],
            "notes": [{ "id": "only", "title": "Only {name}" }],
            "actions": [{ "id": "new-rule", "title": "New rule", "command": "rule-new" }],
        }], "commands": [{ "id": "rule-new", "title": "New rule" }] },
    });
    let files = BTreeMap::from([
        (
            "manifest.json".to_owned(),
            manifest.to_string().into_bytes(),
        ),
        ("index.html".to_owned(), b"<p>main</p>".to_vec()),
    ]);
    let folder = cache.join(PACKAGES).join(id);
    std::fs::create_dir_all(&folder).unwrap();
    for (name, bytes) in &files {
        std::fs::write(folder.join(name), bytes).unwrap();
    }
    let granted: Vec<Grant> = [
        Some(grant(PERMISSION, Reach::Everything)),
        reach.map(|reach| grant("docs.read", reach)),
    ]
    .into_iter()
    .flatten()
    .collect();
    Installed {
        id: id.to_owned(),
        name: "Helpers".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: Package::from_contents(files).unwrap().print(),
        provenance: Provenance::Loose,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
        sealed_by: None,
    }
}

fn ground(room: &Room) -> Ground<'_> {
    (&room.session.paths, room.session.store.device())
}

struct Stage {
    room: Room,
    rule: String,
    skill: String,
    trees: Trees,
    approved: Approved,
    record: Installed,
    at: Instant,
    said: std::cell::Cell<u32>,
}

fn stage() -> Stage {
    reaching(Some(Reach::Root(Root::Agents)))
}

fn reaching(reach: Option<Reach>) -> Stage {
    let mut room = room();
    room.bring(&[]);
    let rule = doc_here(&mut room, "claude", Kind::Rule, "rules/a.md", "# Hours\n");
    let skill = doc_here(&mut room, "global", Kind::Skill, "x/SKILL.md", "Body.\n");
    let record = installed(&room.session.paths.plugins(), "helpers", reach);
    let approved = Approved::default();
    assert!(approved.open(record.clone()));
    Stage {
        room,
        rule,
        skill,
        trees: Trees::default(),
        approved,
        record,
        at: Instant::now(),
        said: std::cell::Cell::new(0),
    }
}

impl Stage {
    fn private(&self) -> std::path::PathBuf {
        self.room.session.paths.private()
    }

    fn show_at(&self, record: &Installed, rows: &Value, at: Instant) -> Result<bool, Fault> {
        let paths = &self.room.session.paths;
        let here = Here {
            cache: &paths.plugins(),
            private: &paths.private(),
            state: &self.room.session.state,
        };
        let args = json!({ "tree": "agents", "rows": rows });
        show(&self.trees, &here, &passing(record), &args, at, &|| false)
    }

    fn show(&self, rows: &Value) -> Result<bool, Fault> {
        self.said.set(self.said.get() + 1);
        self.show_at(&self.record, rows, self.at + A_SECOND * self.said.get())
    }

    fn now(&self) -> Vec<Standing> {
        standing(
            &self.private(),
            &self.approved,
            &self.record.id,
            (&self.room.session.state, ground(&self.room)),
        )
    }

    fn rows(&self) -> Value {
        serde_json::to_value(&self.now()[0].rows).unwrap()
    }

    fn write(&mut self, file: &str) {
        let state = Arc::make_mut(&mut self.room.session.state);
        let kept = state
            .docs
            .values_mut()
            .find(|kept| kept.file == file)
            .unwrap();
        kept.print = Some("another".to_owned());
    }

    fn root(&self) -> String {
        let kept = doc_named(&self.room.session.state, &self.rule).unwrap();
        kept.folder.unwrap().to_string()
    }

    /// One folder in the root of the agents and another beside it.
    fn folders(&mut self) -> [String; 2] {
        let root = self.root().parse().unwrap();
        let state = Arc::make_mut(&mut self.room.session.state);
        [Some(root), None].map(|parent| {
            let id = ulid::Ulid::generate();
            let mut one = Folder::new(id, "Notes", "a1");
            one.parent = parent;
            state.folders.insert(id, one);
            id.to_string()
        })
    }
}

#[test]
fn what_a_plugin_shows_is_kept_and_told_as_it_said_it() {
    let stage = stage();
    let rows = json!([{ "kind": "section", "id": "rules", "rows": [{ "kind": "doc", "id": stage.rule, "state": "synced" }] }]);
    assert_eq!(stage.show(&rows), Ok(true));
    let now = stage.now();
    assert_eq!(
        (now[0].plugin.as_str(), now[0].tree.as_str()),
        ("helpers", "agents")
    );
    assert_eq!(stage.rows(), rows);
    assert!(now[0].unsure.is_empty());
}

#[test]
fn the_same_tree_again_writes_nothing_and_another_takes_its_place() {
    let stage = stage();
    let rows = json!([{ "kind": "doc", "id": stage.rule }]);
    assert_eq!(stage.show(&rows), Ok(true));
    assert_eq!(stage.show(&rows), Ok(false));
    assert_eq!(stage.show(&json!([])), Ok(true));
    assert_eq!(stage.rows(), json!([]));
}

#[test]
fn a_row_the_plugin_may_not_read_is_left_out_and_it_is_not_told() {
    let mut stage = stage();
    hide_from_plugins(&mut stage.room, &stage.rule.clone());
    let rows = json!([{ "kind": "doc", "id": stage.rule }, { "kind": "doc", "id": "nothing-of-the-sort" }, { "kind": "doc", "id": stage.skill }]);
    assert_eq!(stage.show(&rows), Ok(true));
    assert_eq!(stage.rows(), json!([{ "kind": "doc", "id": stage.skill }]));
    let kept = std::fs::read_to_string(stage.private().join(FILE)).unwrap();
    assert!(!kept.contains(&stage.rule), "{kept}");
}

#[test]
fn without_the_right_to_read_documents_every_document_and_folder_is_left_out() {
    let mut stage = reaching(None);
    let [folder, _] = stage.folders();
    let rows = json!([{ "kind": "doc", "id": stage.rule }, { "kind": "folder", "id": folder, "rows": [] }, { "kind": "section", "id": "rules", "rows": [] }]);
    stage.show(&rows).unwrap();
    assert_eq!(
        stage.rows(),
        json!([{ "kind": "section", "id": "rules", "rows": [] }])
    );
}

#[test]
fn what_stops_being_readable_leaves_what_was_kept() {
    let mut stage = stage();
    stage
        .show(&json!([{ "kind": "doc", "id": stage.rule }, { "kind": "doc", "id": stage.skill }]))
        .unwrap();
    hide_from_plugins(&mut stage.room, &stage.rule.clone());
    assert_eq!(stage.rows(), json!([{ "kind": "doc", "id": stage.skill }]));
}

#[test]
fn the_folder_itself_and_one_outside_it_are_no_rows_of_it() {
    let mut stage = reaching(Some(Reach::Everything));
    let [folder, outside] = stage.folders();
    let rows = json!([
        { "kind": "folder", "id": stage.root(), "rows": [] },
        { "kind": "folder", "id": folder, "rows": [] },
        { "kind": "folder", "id": outside, "rows": [] },
        { "kind": "folder", "id": "not an id", "rows": [] },
    ]);
    stage.show(&rows).unwrap();
    assert_eq!(
        stage.rows(),
        json!([{ "kind": "folder", "id": folder, "rows": [] }])
    );
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_plugin_made_for_the_first_minor_asks_for_no_documents_in_its_rows() {
    let stage = stage();
    let rule = json!({ "kind": "doc", "id": stage.rule });
    let asks = json!({ "kind": "docs", "where": {} });
    let group = json!({ "kind": "group", "name": "Notes", "rows": [asks] });
    for rows in [json!([asks]), json!([rule, group])] {
        assert_eq!(stage.show(&rows), Err(Fault::invalid("rows")), "{rows}");
    }
    assert_eq!(stage.show(&json!([rule])), Ok(true));
}

#[test]
fn a_document_that_changed_is_unsure_until_the_plugin_speaks_again() {
    let mut stage = stage();
    let rows = json!([{ "kind": "doc", "id": stage.rule, "state": "synced" }, { "kind": "doc", "id": stage.skill }]);
    stage.show(&rows).unwrap();
    let (rule, skill) = (stage.rule.clone(), stage.skill.clone());
    stage.write(&rule);
    stage.write(&skill);
    assert_eq!(stage.now()[0].unsure, [rule]);
    assert_eq!(
        stage.show(&rows),
        Ok(true),
        "the same rows over newer words are news"
    );
    assert!(stage.now()[0].unsure.is_empty());
}

#[test]
fn a_fifth_tree_in_a_second_waits() {
    let stage = stage();
    for _ in 0..MOST_IN_A_SECOND {
        stage.show_at(&stage.record, &json!([]), stage.at).unwrap();
    }
    let again = |at| stage.show_at(&stage.record, &json!([]), at);
    assert_eq!(again(stage.at), Err(Refused::Busy.into()));
    again(stage.at + A_SECOND).unwrap();
}

#[test]
fn a_tree_the_manifest_does_not_declare_is_missing() {
    let stage = stage();
    let paths = &stage.room.session.paths;
    let here = Here {
        cache: &paths.plugins(),
        private: &paths.private(),
        state: &stage.room.session.state,
    };
    let args = json!({ "tree": "other", "rows": [] });
    assert_eq!(
        show(
            &stage.trees,
            &here,
            &passing(&stage.record),
            &args,
            stage.at,
            &|| { false }
        ),
        Err(Refused::Missing.into())
    );
}

#[test]
fn a_call_let_go_meanwhile_keeps_nothing() {
    let stage = stage();
    let paths = &stage.room.session.paths;
    let here = Here {
        cache: &paths.plugins(),
        private: &paths.private(),
        state: &stage.room.session.state,
    };
    let args = json!({ "tree": "agents", "rows": [] });
    assert_eq!(
        show(
            &stage.trees,
            &here,
            &passing(&stage.record),
            &args,
            stage.at,
            &|| { true }
        ),
        Err(Refused::Cancelled.into())
    );
    assert!(stage.now().is_empty());
}

#[test]
fn a_plugin_not_open_yet_shows_nothing_and_loses_nothing() {
    let stage = stage();
    stage
        .show(&json!([{ "kind": "doc", "id": stage.rule }]))
        .unwrap();
    let waiting = Approved::default();
    let state = &stage.room.session.state;
    assert!(
        standing(
            &stage.private(),
            &waiting,
            "helpers",
            (state, ground(&stage.room))
        )
        .is_empty()
    );
    assert_eq!(stage.now().len(), 1);
}

#[test]
fn turned_off_removed_or_updated_a_plugin_takes_its_rows_with_it() {
    let stage = stage();
    let rows = json!([{ "kind": "doc", "id": stage.rule }]);
    let kept = || Shelf::read(&stage.private()).0.len();

    stage.show(&rows).unwrap();
    forget_all_but(&stage.private(), [&stage.record].into_iter());
    assert_eq!(kept(), 1);
    forget_all_but(&stage.private(), std::iter::empty());
    assert_eq!(kept(), 0);

    stage.show(&rows).unwrap();
    let updated = Installed {
        print: "newer".to_owned(),
        ..stage.record.clone()
    };
    forget_all_but(&stage.private(), [&updated].into_iter());
    assert_eq!(kept(), 0);

    stage.show(&rows).unwrap();
    let without = Installed {
        granted: Vec::new(),
        ..stage.record.clone()
    };
    forget_all_but(&stage.private(), [&without].into_iter());
    assert_eq!(kept(), 0);

    stage.show(&rows).unwrap();
    forget(&stage.private(), "another");
    assert_eq!(kept(), 1);
    forget(&stage.private(), "helpers");
    assert_eq!(kept(), 0);
}

#[test]
fn only_the_rows_of_the_keeper_are_given_be_it_tistys_own_or_another() {
    let stage = stage();
    let cache = stage.room.session.paths.plugins();
    let own = Installed {
        provenance: Provenance::ReviewedToChangeTisty,
        ..installed(&cache, "agents", Some(Reach::Root(Root::Agents)))
    };
    assert!(own.is_official());
    assert!(stage.approved.open(own.clone()));
    stage.show(&json!([])).unwrap();
    stage.show_at(&own, &json!([]), stage.at).unwrap();

    for keeper in ["helpers", "agents"] {
        let now = standing(
            &stage.private(),
            &stage.approved,
            keeper,
            (&stage.room.session.state, ground(&stage.room)),
        );
        let plugins: Vec<&str> = now.iter().map(|one| one.plugin.as_str()).collect();
        assert_eq!(plugins, [keeper]);
    }
}

#[test]
fn a_keeper_that_has_shown_nothing_gives_no_rows_though_another_has() {
    let stage = stage();
    let cache = stage.room.session.paths.plugins();
    let quiet = installed(&cache, "quiet", Some(Reach::Root(Root::Agents)));
    assert!(stage.approved.open(quiet));
    stage.show(&json!([])).unwrap();

    let state = &stage.room.session.state;

    assert!(
        standing(
            &stage.private(),
            &stage.approved,
            "quiet",
            (state, ground(&stage.room))
        )
        .is_empty()
    );
}

#[test]
fn an_action_row_is_kept_and_read_back_and_only_one_the_manifest_declares() {
    let stage = stage();
    let rows = json!([
        { "kind": "action", "id": "new-rule", "state": "synced" },
        { "kind": "section", "id": "rules", "rows": [{ "kind": "action", "id": "new-rule" }] },
    ]);
    assert_eq!(stage.show(&rows), Ok(true));
    assert_eq!(stage.rows(), rows);
    assert_eq!(
        stage.show(&json!([{ "kind": "action", "id": "gone" }])),
        Err(Fault::invalid("rows"))
    );
    assert_eq!(stage.rows(), rows);
}

#[cfg(tisty_flag = "plugin_api_next")]
mod given {
    use tisty_core::Op;
    use tisty_core::event::DocAdd;
    use tisty_core::model::FolderId;
    use tisty_plugin::record::RECORDS;
    use ulid::Ulid;

    use super::*;
    use crate::plugins::running::trees::standing_in;

    struct Place {
        room: Room,
        approved: Approved,
        trees: Trees,
        at: std::cell::Cell<Instant>,
    }

    fn place(plugins: &[(&str, Option<Reach>)]) -> Place {
        let room = room();
        let place = Place {
            room,
            approved: Approved::default(),
            trees: Trees::default(),
            at: std::cell::Cell::new(Instant::now()),
        };
        for (id, reach) in plugins {
            place.install(id, reach.clone());
        }
        place
    }

    impl Place {
        fn install(&self, id: &str, reach: Option<Reach>) {
            let cache = self.room.session.paths.plugins();
            let mut record = installed(&cache, id, reach);
            let at = cache.join(PACKAGES).join(id).join("manifest.json");
            let said = std::fs::read_to_string(&at).unwrap();
            let said = said
                .replace("\"root\":\"agents\"", "\"root\":\"chosen\"")
                .replace("\"api\":\"1.0.0\"", "\"api\":\"1.1.0\"");
            std::fs::write(&at, &said).unwrap();
            let files = BTreeMap::from([
                ("manifest.json".to_owned(), said.into_bytes()),
                ("index.html".to_owned(), b"<p>main</p>".to_vec()),
            ]);
            record.print = Package::from_contents(files).unwrap().print();
            "1.1.0".clone_into(&mut record.api);
            let records = cache.join(RECORDS);
            std::fs::create_dir_all(&records).unwrap();
            let bytes = serde_json::to_vec(&record).unwrap();
            std::fs::write(records.join(format!("{id}.json")), bytes).unwrap();
            assert!(self.approved.open(record));
        }

        fn folder(&mut self, name: &str, parent: Option<FolderId>) -> FolderId {
            let mut one = Folder::new(Ulid::generate(), name, "a1");
            one.parent = parent;
            let id = one.id;
            Arc::make_mut(&mut self.room.session.state)
                .folders
                .insert(id, one);
            id
        }

        fn doc(&mut self, folder: Option<FolderId>) -> String {
            self.doc_saying("Words.", folder)
        }

        fn doc_saying(&mut self, body: &str, folder: Option<FolderId>) -> String {
            let session = &mut self.room.session;
            let device = session.config.device_id.clone();
            let made = tisty_core::docs::create(&session.paths.docs(), &device, body).unwrap();
            let file = made.id.clone();
            let d = DocAdd {
                step_of: None,
                wrote: None,
                guest: false,
                sown: false,
                made: None,
                by: None,
                said: None,
                file: made.id.clone(),
                order: made.id,
                folder,
                page_of: None,
                task_of: None,
                edited: None,
                born_open: false,
            };
            let id = Ulid::generate();
            session.commit(Op::DocAdd { id, d }).unwrap();
            file
        }

        fn give(&self, all: &[(FolderId, Option<&str>)]) {
            let said: serde_json::Map<String, Value> = all
                .iter()
                .map(|(id, plugin)| (id.to_string(), json!(plugin)))
                .collect();
            let private = self.room.session.paths.private();
            std::fs::create_dir_all(&private).unwrap();
            let bytes = serde_json::to_vec(&json!({ "folders": said })).unwrap();
            std::fs::write(private.join("addon-places.json"), bytes).unwrap();
        }

        fn show(
            &self,
            plugin: &str,
            folder: Option<FolderId>,
            rows: &Value,
        ) -> Result<bool, Fault> {
            self.at.set(self.at.get() + A_SECOND);
            let paths = &self.room.session.paths;
            let here = Here {
                cache: &paths.plugins(),
                private: &paths.private(),
                state: &self.room.session.state,
            };
            let mut args = json!({ "tree": "agents", "rows": rows });
            if let Some(folder) = folder {
                args["folder"] = json!(folder.to_string());
            }
            let record = self.approved.record(plugin).unwrap();
            show(
                &self.trees,
                &here,
                &passing(&record),
                &args,
                self.at.get(),
                &|| false,
            )
        }

        fn standing(&self) -> Vec<(String, String, Value)> {
            let paths = &self.room.session.paths;
            let state = &self.room.session.state;
            let given = Given::read(state, &paths.private(), &paths.plugins());
            standing_in(
                &paths.private(),
                &self.approved,
                &given,
                (state, ground(&self.room)),
            )
            .into_iter()
            .map(|one| {
                assert_eq!(one.root, Stands::Chosen);
                let rows = serde_json::to_value(&one.rows).unwrap();
                (one.plugin, one.folder.unwrap(), rows)
            })
            .collect()
        }
    }

    fn row(id: &str) -> Value {
        json!({ "kind": "doc", "id": id })
    }

    #[test]
    fn two_plugins_put_rows_in_two_folders_and_taking_one_away_leaves_the_other() {
        let all = Some(Reach::Everything);
        let mut place = place(&[("recipes", all.clone()), ("clients", all)]);
        let (kitchen, work) = (place.folder("Kitchen", None), place.folder("Work", None));
        let (bread, ana) = (place.doc(Some(kitchen)), place.doc(Some(work)));
        place.give(&[(kitchen, Some("recipes")), (work, Some("clients"))]);

        place
            .show("recipes", Some(kitchen), &json!([row(&bread)]))
            .unwrap();
        place
            .show("clients", Some(work), &json!([row(&ana)]))
            .unwrap();
        let mut both = place.standing();
        both.sort_by(|one, other| one.0.cmp(&other.0));
        assert_eq!(
            both[0],
            ("clients".into(), work.to_string(), json!([row(&ana)]))
        );
        assert_eq!(
            both[1],
            ("recipes".into(), kitchen.to_string(), json!([row(&bread)]))
        );

        place.give(&[(work, Some("clients"))]);
        let left = place.standing();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].0, "clients");
    }

    #[test]
    fn a_folder_that_is_not_its_own_is_missing_whatever_the_reason() {
        let mut place = place(&[
            ("recipes", Some(Reach::Everything)),
            ("clients", Some(Reach::Everything)),
            ("blind", None),
        ]);
        let work = place.folder("Work", None);
        let other = place.folder("Other", None);
        let dark = place.folder("Dark", None);
        place.give(&[(work, Some("clients")), (dark, Some("blind"))]);

        let missing = Err(Refused::Missing.into());
        assert_eq!(place.show("recipes", Some(work), &json!([])), missing);
        assert_eq!(place.show("recipes", Some(other), &json!([])), missing);
        assert_eq!(
            place.show("recipes", Some(Ulid::generate()), &json!([])),
            missing
        );
        assert_eq!(place.show("blind", Some(dark), &json!([])), missing);
        assert_eq!(
            place.show("clients", None, &json!([])),
            Err(Fault::invalid(FOLDER))
        );
        assert!(place.standing().is_empty());
    }

    #[test]
    fn what_goes_with_another_folder_is_no_row_of_the_one_above() {
        let all = Some(Reach::Everything);
        let mut place = place(&[("recipes", all.clone()), ("clients", all)]);
        let work = place.folder("Work", None);
        let [mine, theirs, plain] =
            ["Mine", "Theirs", "Plain"].map(|name| place.folder(name, Some(work)));
        let docs = [work, mine, theirs, plain].map(|folder| place.doc(Some(folder)));
        let outside = place.doc(None);
        place.give(&[
            (work, Some("clients")),
            (theirs, Some("recipes")),
            (plain, None),
        ]);

        let mut rows: Vec<Value> = docs.iter().map(|id| row(id)).collect();
        rows.push(row(&outside));
        rows.extend(
            [work, mine, theirs, plain]
                .map(|id| json!({ "kind": "folder", "id": id.to_string(), "rows": [] })),
        );
        place.show("clients", Some(work), &json!(rows)).unwrap();

        let expected = json!([
            row(&docs[0]),
            row(&docs[1]),
            { "kind": "folder", "id": mine.to_string(), "rows": [] },
        ]);
        assert_eq!(place.standing()[0].2, expected);
    }

    #[test]
    fn rows_kept_before_do_not_come_back_with_what_was_given_to_another_since() {
        let all = Some(Reach::Everything);
        let mut place = place(&[("recipes", all.clone()), ("clients", all)]);
        let work = place.folder("Work", None);
        let mine = place.folder("Mine", Some(work));
        let (kept, moved) = (place.doc(Some(work)), place.doc(Some(mine)));
        place.give(&[(work, Some("clients"))]);
        place
            .show("clients", Some(work), &json!([row(&kept), row(&moved)]))
            .unwrap();

        place.give(&[(work, Some("clients")), (mine, Some("recipes"))]);
        assert_eq!(place.standing()[0].2, json!([row(&kept)]));

        place.give(&[(work, Some("recipes"))]);
        assert!(place.standing().is_empty());
    }

    #[test]
    fn a_document_out_of_reach_is_left_out_of_a_folder_that_was_given() {
        let mut place = place(&[]);
        let work = place.folder("Work", None);
        let seen = place.folder("Seen", Some(work));
        let (hidden, told) = (place.doc(Some(work)), place.doc(Some(seen)));
        place.install("clients", Some(Reach::Folder(seen.to_string())));
        place.give(&[(work, Some("clients")), (seen, Some("clients"))]);

        assert_eq!(
            place.show("clients", Some(work), &json!([row(&hidden)])),
            Err(Refused::Missing.into())
        );
        place
            .show("clients", Some(seen), &json!([row(&hidden), row(&told)]))
            .unwrap();
        assert_eq!(place.standing()[0].2, json!([row(&told)]));
    }

    #[test]
    fn a_plugin_says_the_rows_of_all_its_folders_at_once() {
        let mut place = place(&[("clients", Some(Reach::Everything))]);
        let folders: Vec<FolderId> = (0..6)
            .map(|n| place.folder(&format!("Work {n}"), None))
            .collect();
        let all: Vec<(FolderId, Option<&str>)> =
            folders.iter().map(|id| (*id, Some("clients"))).collect();
        place.give(&all);
        let paths = &place.room.session.paths;
        let here = Here {
            cache: &paths.plugins(),
            private: &paths.private(),
            state: &place.room.session.state,
        };
        let record = place.approved.record("clients").unwrap();
        let at = place.at.get();
        let says = |folder: &FolderId| {
            let args = json!({ "tree": "agents", "folder": folder.to_string(), "rows": [] });
            show(&place.trees, &here, &passing(&record), &args, at, &|| false)
        };
        for folder in &folders {
            assert_eq!(says(folder), Ok(true));
        }
        for _ in folders.len()..folders.len() * MOST_IN_A_SECOND {
            says(&folders[0]).unwrap();
        }
        assert_eq!(says(&folders[0]), Err(Refused::Busy.into()));
    }

    #[test]
    fn a_plugin_is_told_which_folders_it_shows_and_none_it_may_not_read() {
        let mut place = place(&[("recipes", Some(Reach::Everything))]);
        let work = place.folder("Work", None);
        let mine = place.folder("Mine", None);
        let inner = place.folder("Inner", Some(mine));
        let dark = place.folder("Dark", None);
        place.install("clients", Some(Reach::Folder(mine.to_string())));
        place.give(&[
            (work, Some("recipes")),
            (mine, Some("clients")),
            (dark, Some("clients")),
        ]);

        let paths = &place.room.session.paths;
        let state = &place.room.session.state;
        let given = Given::read(state, &paths.private(), &paths.plugins());
        let told = |plugin: &str| -> BTreeMap<String, bool> {
            let record = place.approved.record(plugin).unwrap();
            let all = crate::plugins::calls::docs::cards::folders_given(
                state,
                &passing(&record),
                &given,
                &tisty_core::DeviceId("here".into()),
            );
            all.items
                .into_iter()
                .map(|one| (one.id, one.shown))
                .collect()
        };
        let clients = told("clients");
        assert_eq!(
            clients,
            BTreeMap::from([(mine.to_string(), true), (inner.to_string(), false)])
        );
        let recipes = told("recipes");
        assert!(recipes[&work.to_string()]);
        assert!(!recipes[&mine.to_string()]);
    }

    #[test]
    fn a_tisty_that_knows_nothing_of_them_still_reads_the_rows_of_the_agents() {
        #[derive(serde::Deserialize)]
        struct Before {
            trees: BTreeMap<String, Value>,
        }
        let mut place = place(&[("clients", Some(Reach::Everything))]);
        let work = place.folder("Work", None);
        place.give(&[(work, Some("clients"))]);
        place.show("clients", Some(work), &json!([])).unwrap();

        let bytes = std::fs::read(place.room.session.paths.private().join(FILE)).unwrap();
        let read: BTreeMap<String, Before> = serde_json::from_slice(&bytes).unwrap();
        assert!(read["clients"].trees.is_empty());
    }

    mod asked {
        use tisty_plugin::calls::trees::MOST_ROWS;

        use super::*;
        use crate::plugins::kept::trees::asked::Apart;

        fn clients() -> (Place, FolderId) {
            let mut place = place(&[("clients", Some(Reach::Everything))]);
            let work = place.folder("Work", None);
            place.give(&[(work, Some("clients"))]);
            (place, work)
        }

        fn card(status: &str, name: &str) -> String {
            format!("---\nstatus: {status}\ncard: {name}\n---\n# {name}\n")
        }

        fn asks(place: &Place, work: FolderId, row: Value) -> Value {
            let done = place.show("clients", Some(work), &json!([row]));
            assert_eq!(done, Ok(true));
            place.standing().remove(0).2
        }

        fn group(name: &str, docs: &[&String]) -> Value {
            let rows: Vec<Value> = docs.iter().map(|id| row(id)).collect();
            json!({ "kind": "group", "name": name, "rows": rows })
        }

        #[test]
        fn a_changed_field_moves_the_row_with_nothing_said_again() {
            let (mut place, work) = clients();
            let ana = place.doc_saying(&card("ready", "ana"), Some(work));
            let ben = place.doc_saying(&card("later", "ben"), Some(work));
            let zoe = place.doc_saying(&card("ready", "zoe"), Some(work));
            place.doc(Some(work));
            let rows = asks(
                &place,
                work,
                json!({
                    "kind": "docs", "where": {}, "by": ["status"], "sort": "title",
                    "first": ["waits", "later"], "names": { "ready": "Up to date" },
                }),
            );
            assert_eq!(
                rows,
                json!([group("later", &[&ben]), group("Up to date", &[&ana, &zoe])])
            );

            let at = place.room.session.paths.docs();
            tisty_core::docs::write(&at, &zoe, &card("later", "zoe")).unwrap();
            assert_eq!(
                place.standing()[0].2,
                json!([group("later", &[&ben, &zoe]), group("Up to date", &[&ana])])
            );
        }

        #[test]
        fn what_the_plugin_may_not_read_makes_no_group_and_is_told_by_nothing() {
            let mut place = place(&[("clients", Some(Reach::Everything)), ("blind", None)]);
            let work = place.folder("Work", None);
            let other = place.folder("Other", None);
            place.give(&[(work, Some("clients")), (other, None)]);
            place.doc_saying(&card("ready", "ana"), Some(other));
            place.doc_saying(&card("ready", "ben"), None);
            let every = json!({ "kind": "docs", "where": {}, "by": ["status"] });
            assert_eq!(asks(&place, work, every), json!([]));

            let hers = place.doc_saying(&card("secret", "zoe"), Some(work));
            hide_from_plugins(&mut place.room, &hers);
            let every = json!({ "kind": "docs", "where": {} });
            assert_eq!(asks(&place, work, every), json!([]));
        }

        #[test]
        fn each_document_comes_once_where_it_is_named_and_then_in_the_first_that_asks() {
            let (mut place, work) = clients();
            let [ana, ben, zoe] = ["ana", "ben", "zoe"]
                .map(|name| place.doc_saying(&card("ready", name), Some(work)));
            let ready = json!({ "kind": "docs", "where": { "fields": { "card": ["ana", "ben"] } }, "sort": "title" });
            let every = json!({ "kind": "docs", "where": {} });
            let rows = json!([
                ready,
                every,
                { "kind": "section", "id": "rules", "rows": [row(&ana)] },
            ]);
            place.show("clients", Some(work), &rows).unwrap();
            assert_eq!(
                place.standing()[0].2,
                json!([row(&ben), row(&zoe), { "kind": "section", "id": "rules", "rows": [row(&ana)] }])
            );
        }

        #[test]
        fn the_head_goes_first_and_one_alone_needs_no_group() {
            let (mut place, work) = clients();
            let card = |at: &str| format!("---\nplace: ana/recipe/{at}\n---\n");
            let photo = place.doc_saying(&card("soup/a.md"), Some(work));
            let main = place.doc_saying(&card("soup/MAIN.md"), Some(work));
            let alone = place.doc_saying(&card("bread/MAIN.md"), Some(work));
            let rows = asks(
                &place,
                work,
                json!({
                    "kind": "docs", "by": ["who", "name"],
                    "where": {
                        "fields": { "place": "{who}/recipe/{name}/{file...}" },
                        "head": { "place": "{who}/recipe/{name}/MAIN.md" },
                    },
                }),
            );
            assert_eq!(rows, json!([row(&alone), group("soup", &[&main, &photo])]));
        }

        #[test]
        fn how_it_stands_and_its_words_come_from_what_it_says_and_are_never_unsure() {
            let (mut place, work) = clients();
            let ana = place.doc_saying(&card("synced", "a\u{202e}b"), Some(work));
            let row = json!({
                "kind": "docs", "where": { "fields": { "status": "{how}" } }, "state": "how", "icon": "puzzle",
                "names": { "synced": "Everyone" }, "note": { "id": "only", "from": "Status" },
            });
            assert_eq!(
                asks(&place, work, row),
                json!([{ "kind": "doc", "id": ana, "state": "synced", "icon": "puzzle", "note": { "id": "only", "name": "Everyone" } }])
            );
            let paths = &place.room.session.paths;
            let given = Given::read(
                &place.room.session.state,
                &paths.private(),
                &paths.plugins(),
            );
            let state = (&*place.room.session.state, ground(&place.room));
            let now = standing_in(&paths.private(), &place.approved, &given, state);
            assert!(now[0].unsure.is_empty());
        }

        fn stood(place: &Place) -> Standing {
            let session = &place.room.session;
            let given = Given::read(
                &session.state,
                &session.paths.private(),
                &session.paths.plugins(),
            );
            let state = (&*session.state, ground(&place.room));
            standing_in(&session.paths.private(), &place.approved, &given, state).remove(0)
        }

        #[test]
        fn one_that_is_held_goes_after_the_rows_and_tisty_says_why() {
            let (mut place, work) = clients();
            let ana = place.doc_saying(&card("ready", "ana"), Some(work));
            let odd = place.doc_saying(&card("[ready, sealed]", "ben"), Some(work));
            let gone = place.doc_saying(&card("ready", "zoe"), Some(work));
            let docs = place.room.session.paths.docs();
            std::fs::remove_file(tisty_core::docs::resolve(&docs, &gone).unwrap()).unwrap();
            let row = json!({
                "kind": "docs", "by": ["status"],
                "where": { "fields": { "status": "ready" }, "beside": { "status": [] } },
            });
            assert_eq!(asks(&place, work, row), json!([group("ready", &[&ana])]));
            let now = stood(&place);
            assert!(now.asks);
            let apart = BTreeMap::from([(odd, Apart::Strange), (gone, Apart::Unread)]);
            assert_eq!(now.apart, apart);

            let named = json!([super::row(&ana)]);
            place.show("clients", Some(work), &named).unwrap();
            let now = stood(&place);
            assert!(!now.asks && now.apart.is_empty());
        }

        #[test]
        fn what_does_not_fit_in_the_rows_of_a_tree_is_told_apart() {
            let (mut place, work) = clients();
            for at in 0..9 {
                place.doc_saying(&card(["a", "b", "c"][at % 3], "x"), Some(work));
            }
            let mut rows = vec![json!({ "kind": "group", "name": "g", "rows": [] }); MOST_ROWS - 7];
            rows.push(json!({ "kind": "docs", "where": {}, "by": ["status"] }));
            place.show("clients", Some(work), &json!(rows)).unwrap();
            let now = stood(&place);
            let drawn: Vec<usize> = (now.rows.iter())
                .map(|one| one.rows().len())
                .filter(|many| *many > 0)
                .collect();
            assert_eq!(drawn, [3, 2]);
            assert_eq!(now.rows.len() + 5, MOST_ROWS);
            assert_eq!(now.apart.len(), 4);
            assert!(now.apart.values().all(|why| *why == Apart::Full));
        }

        #[test]
        fn an_earlier_tisty_still_reads_the_rows_it_knows() {
            let (mut place, work) = clients();
            let ana = place.doc_saying(&card("ready", "ana"), Some(work));
            let rows = json!([row(&ana), { "kind": "docs", "where": {} }]);
            place.show("clients", Some(work), &rows).unwrap();
            let kept = std::fs::read(place.room.session.paths.private().join(FILE)).unwrap();
            let kept: Value = serde_json::from_slice(&kept).unwrap();
            let shown = &kept["clients"]["folders"][work.to_string()]["agents"];
            assert_eq!(shown["rows"], json!([row(&ana)]));
            assert_eq!(shown["asked"][1]["kind"], "docs");
        }

        #[test]
        fn a_row_that_asks_for_what_nobody_can_look_for_is_refused() {
            let (place, work) = clients();
            let deep = (0..5).fold(
                json!([{ "kind": "docs", "where": {}, "by": ["a"] }]),
                |rows, at| json!([{ "kind": "group", "name": format!("g{at}"), "rows": rows }]),
            );
            let many: Vec<Value> = vec![json!({ "kind": "docs", "where": {} }); 51];
            for (rows, why) in [
                (
                    json!([{ "kind": "docs", "where": { "parent": "gone-1" } }]),
                    Refused::Invalid,
                ),
                (json!([{ "kind": "docs" }]), Refused::Invalid),
                (
                    json!([{ "kind": "docs", "where": { "fields": { "a": "{" } } }]),
                    Refused::Invalid,
                ),
                (
                    json!([{ "kind": "docs", "where": {}, "by": ["a", "b", "c", "d"] }]),
                    Refused::Invalid,
                ),
                (
                    json!([{ "kind": "docs", "where": {}, "icon": "nope" }]),
                    Refused::Invalid,
                ),
                (
                    json!([{ "kind": "docs", "where": {}, "note": { "id": "gone" } }]),
                    Refused::Invalid,
                ),
                (
                    json!([{ "kind": "docs", "where": {}, "note": { "id": "only" } }]),
                    Refused::Invalid,
                ),
                (
                    json!([{ "kind": "docs", "where": {}, "rows": [] }]),
                    Refused::Invalid,
                ),
                (json!(many), Refused::Invalid),
                (deep, Refused::TooBig),
            ] {
                let said = place.show("clients", Some(work), &rows).unwrap_err();
                assert_eq!(said.why, why, "{rows}");
            }
        }
    }
}
