use std::collections::BTreeMap;
use std::sync::Mutex;

use serde_json::json;
use tisty_core::api::documents::policy::{Declared, POLICY_FROM, Word};
use tisty_core::event::{DocAdd, Event, Said};
use tisty_core::{Op, Paths};
use tisty_plugin::bridge::{LOCKED, Method};
use tisty_plugin::contributes::Contributes;
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::Grant;
use tisty_plugin::sheets;
use tisty_plugin::trust::Provenance;
use tisty_plugin::{cards, trees};
use ulid::Ulid;

use super::*;

const OWN_KIND: &str = "notebook/page";

struct Room {
    session: Mutex<Session>,
    _tmp: tempfile::TempDir,
}

fn room() -> Room {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    std::fs::create_dir_all(paths.docs()).unwrap();
    let mut session = Session::at(paths).unwrap();
    session.locale = Some("en-US".to_owned());
    Room {
        _tmp: tmp,
        session: Mutex::new(session),
    }
}

impl Room {
    fn private(&self) -> std::path::PathBuf {
        held(&self.session).paths.private()
    }

    fn doc(&self, body: &str) -> Ulid {
        self.doc_in(body, None, None)
    }

    fn doc_in(&self, body: &str, folder: Option<Ulid>, page_of: Option<Ulid>) -> Ulid {
        let mut now = held(&self.session);
        let made =
            tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, body).unwrap();
        let id = Ulid::generate();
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
            page_of,
            task_of: None,
            edited: None,
            born_open: false,
        };
        now.commit(Op::DocAdd { id, d }).unwrap();
        id
    }

    fn of_kind(&self, kind: &str) -> Ulid {
        let id = self.doc("A page of ours.");
        let d = Said {
            title: "Our page".to_owned(),
            kinds: Some(vec![kind.to_owned()]),
            ..Said::default()
        };
        held(&self.session).commit(Op::DocSaid { id, d }).unwrap();
        id
    }

    fn titled(&self, kind: &str, title: &str, up: Option<Ulid>) -> Ulid {
        let id = self.doc_in("A page.", None, up);
        let said = Said {
            title: title.to_owned(),
            kinds: Some(vec![kind.to_owned()]),
            ..Said::default()
        };
        held(&self.session)
            .commit(Op::DocSaid { id, d: said })
            .unwrap();
        id
    }

    fn written(&self, kind: &str, args: serde_json::Value) -> Ulid {
        let who = writer(kind);
        let method = Method::DocsAddEntry;
        let mut args = args;
        args["kind"] = json!(kind);
        let said = crate::plugins::asking::writing::testing::call(
            &self.session,
            &who,
            method,
            &args,
            &crate::plugins::asking::writing::Hand::default(),
            &|| false,
        )
        .unwrap()
        .said;
        let now = held(&self.session);
        let file = said["id"].as_str().unwrap();
        now.state.papers().find(|one| one.file == file).unwrap().id
    }

    fn diary(&self) -> Ulid {
        self.written("diary", json!({"text": "dear diary"}))
    }

    fn idea(&self) -> Ulid {
        self.written("ideas", json!({"title": "Ideas", "text": "an idea"}))
    }

    fn file(&self, id: Ulid) -> String {
        crate::held(&self.session).state.docs[&id].file.clone()
    }

    fn lock(&self, id: Ulid) {
        held(&self.session).commit(Op::DocLock { id }).unwrap();
    }

    fn policy(&self, kind: &str, word: serde_json::Value) {
        let mut now = held(&self.session);
        let device = now.config.device_id.clone();
        let at = POLICY_FROM + jiff::SignedDuration::from_hours(1);
        let op = Op::DocPolicy(Declared {
            kind: kind.into(),
            d: Word::from(word),
        });
        std::sync::Arc::make_mut(&mut now.state).apply(&Event::new(device, at, op));
    }

    fn mounted(&self, sheets: &Sheets, approved: &Approved, id: Ulid) -> Option<Mounted> {
        let now = held(&self.session);
        let kept = &now.state.docs[&id];
        let today = jiff::civil::date(2026, 12, 21);
        let root = now.paths.docs();
        sheets.for_doc(approved, &Chosen::default(), &root, &now.state, kept, today)
    }

    fn book_of(&self, id: Ulid) -> Ulid {
        held(&self.session).state.docs[&id].page_of.unwrap()
    }
}

fn grant(id: &str, reach: Reach) -> Grant {
    Grant {
        id: id.to_owned(),
        required: true,
        reach,
        within: None,
    }
}

fn record(id: &str, provenance: Provenance, granted: Vec<Grant>) -> Installed {
    Installed {
        id: id.to_owned(),
        name: format!("Name of {id}"),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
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

fn writer(kind: &str) -> Installed {
    let granted = docs_grants(kind, true, true)[1..].to_vec();
    record("writer", Provenance::Reviewed, granted)
}

fn kind_grant(plugin: &str, kind: &str) -> Grant {
    grant(
        sheets::permission_for(plugin, kind),
        Reach::Type(kind.to_owned()),
    )
}

fn docs_grants(kind: &str, reads: bool, writes: bool) -> Vec<Grant> {
    docs_for(
        sheets::owner_of(kind).unwrap_or_default(),
        kind,
        reads,
        writes,
    )
}

fn docs_for(plugin: &str, kind: &str, reads: bool, writes: bool) -> Vec<Grant> {
    let (read, write) = match kind == "diary" {
        true => (
            grant("docs.private", Reach::Type(kind.to_owned())),
            grant("docs.write", Reach::Diary),
        ),
        false => (
            grant("docs.read", Reach::Everything),
            grant("docs.write", Reach::Everything),
        ),
    };
    let mut all = vec![kind_grant(plugin, kind)];
    all.extend(reads.then_some(read));
    all.extend(writes.then_some(write));
    all
}

fn page(kind: &str) -> Sheet {
    Sheet {
        kind: kind.to_owned(),
        entry: "sheet.html".to_owned(),
        menu: vec![],
        row: None,
        panel: Default::default(),
        hides: vec![],
    }
}

fn opened(id: &str, sheets: Vec<Sheet>) -> Opened {
    Opened {
        id: id.to_owned(),
        print: "abc".to_owned(),
        name: format!("Name of {id}"),
        provenance: "reviewed",
        contributes: Contributes {
            sheets,
            ..Contributes::default()
        },
        files: BTreeMap::new(),
        draws_mermaid: false,
        granted: vec![],
        off: vec![],
        locales: BTreeMap::new(),
        hears: vec![],
        theme: None,
        uses: vec![],
        lent_everywhere: false,
        sleeps: false,
        speaks_next: false,
        together: false,
    }
}

fn showing(
    id: &str,
    provenance: Provenance,
    kind: &str,
    granted: Vec<Grant>,
) -> (Installed, Opened) {
    (
        record(id, provenance, granted),
        opened(id, vec![page(kind)]),
    )
}

fn official_diary() -> (Installed, Opened) {
    let granted = docs_grants("diary", true, true);
    showing("diary", Provenance::ReviewedToChangeTisty, "diary", granted)
}

fn community_diary(id: &str) -> (Installed, Opened) {
    let granted = docs_grants("diary", true, true);
    showing(id, Provenance::Listed, "diary", granted)
}

fn kept_in(all: &[(Installed, Opened)]) -> (Sheets, Approved) {
    let sheets = Sheets::default();
    let approved = Approved::default();
    sheets.keep(all.iter().map(|(record, opened)| (record, opened)));
    for (record, _) in all {
        assert!(approved.open(record.clone()));
    }
    (sheets, approved)
}

fn the_way<'a>(ways: &'a [Way], kind: &str) -> &'a Way {
    ways.iter().find(|one| one.kind == kind).unwrap()
}

fn text(list: &[&str]) -> Vec<String> {
    list.iter().map(|one| (*one).to_owned()).collect()
}

#[test]
fn the_official_one_opens_the_diary_by_default() {
    let (sheets, approved) = kept_in(&[official_diary()]);

    let ways = sheets.ways(&approved, &Chosen::default());

    let diary = the_way(&ways, "diary");
    assert_eq!(diary.plugin.as_deref(), Some("diary"));
    assert!(!diary.plain);
    assert!(diary.others.is_empty() && diary.fresh.is_empty());
    assert_eq!(ways.len(), 1);
}

#[test]
fn a_plugin_draws_the_diary_by_choice_only_once_the_person_said_so() {
    let (sheets, approved) = kept_in(&[community_diary("scribe")]);
    let scribe = community_diary("scribe").0;
    let chose = |chosen: &Chosen| sheets.chose(&approved, chosen, "diary", &scribe);

    assert!(!chose(&Chosen::default()));
    assert!(chose(&chosen_for(Some("scribe"))));
    assert!(!chose(&chosen_for(None)));
    assert!(!sheets.chose(&approved, &chosen_for(Some("scribe")), "ideas", &scribe));
}

#[test]
fn one_of_tistys_that_draws_the_type_of_another_was_not_chosen() {
    let granted = docs_grants("diary", true, true);
    let ideas = showing("ideas", Provenance::ReviewedToChangeTisty, "diary", granted);
    let (sheets, approved) = kept_in(std::slice::from_ref(&ideas));
    let chose = |chosen: &Chosen| sheets.chose(&approved, chosen, "diary", &ideas.0);

    assert!(!chose(&Chosen::default()));
    assert!(chose(&chosen_for(Some("ideas"))));
}

#[test]
fn the_one_that_makes_a_type_needs_no_choice_to_draw_it() {
    let (sheets, approved) = kept_in(&[notebook(true, true), reader(true, true)]);
    let chose = |who: &Installed| sheets.chose(&approved, &Chosen::default(), OWN_KIND, who);

    assert!(chose(&notebook(true, true).0));
    assert!(!chose(&reader(true, true).0));
}

#[test]
fn the_official_one_needs_no_choice_and_loses_it_to_the_one_chosen() {
    let (sheets, approved) = kept_in(&[community_diary("scribe"), official_diary()]);
    let diary = official_diary().0;

    assert!(sheets.chose(&approved, &Chosen::default(), "diary", &diary));
    assert!(!sheets.chose(&approved, &chosen_for(Some("scribe")), "diary", &diary));
}

#[test]
fn a_second_plugin_does_not_take_the_diary_and_is_told_to_the_person_as_new() {
    let (sheets, approved) = kept_in(&[community_diary("scribe"), official_diary()]);

    let ways = sheets.ways(&approved, &Chosen::default());

    let diary = the_way(&ways, "diary");
    assert_eq!(diary.plugin.as_deref(), Some("diary"));
    assert_eq!(diary.others, text(&["scribe"]));
    assert_eq!(diary.fresh, text(&["scribe"]));
}

#[test]
fn once_settled_nobody_is_new_and_the_holder_is_written_down() {
    let room = room();
    let (sheets, approved) = kept_in(&[community_diary("scribe"), official_diary()]);

    settled(&room.private(), &sheets, &approved, "diary").unwrap();

    let chosen = Chosen::read(&room.private());
    let diary = the_way(&sheets.ways(&approved, &chosen), "diary")
        .fresh
        .len();
    assert_eq!(diary, 0);
    assert_eq!(chosen.kinds["diary"], Some("diary".to_owned()));
    assert!(chosen.told["diary"].contains("scribe"));
}

#[test]
fn a_plugin_that_arrives_after_settling_is_the_only_new_one() {
    let room = room();
    let (sheets, approved) = kept_in(&[community_diary("scribe"), official_diary()]);
    settled(&room.private(), &sheets, &approved, "diary").unwrap();

    let (sheets, approved) = kept_in(&[
        community_diary("scribe"),
        community_diary("later"),
        official_diary(),
    ]);

    let ways = sheets.ways(&approved, &Chosen::read(&room.private()));
    let diary = the_way(&ways, "diary");
    assert_eq!(diary.fresh, text(&["later"]));
    assert_eq!(diary.plugin.as_deref(), Some("diary"));
}

#[test]
fn settling_changes_nothing_when_nothing_is_offered() {
    let room = room();
    let (sheets, approved) = kept_in(&[]);

    settled(&room.private(), &sheets, &approved, "diary").unwrap();

    assert!(!room.private().join(CHOSEN).exists());
}

#[test]
fn choosing_another_plugin_hands_it_the_diary_and_keeps_the_official_among_the_others() {
    let room = room();
    let (sheets, approved) = kept_in(&[community_diary("scribe"), official_diary()]);

    let ways = chose(
        &room.private(),
        &sheets,
        &approved,
        "diary",
        Some("scribe".to_owned()),
    )
    .unwrap();

    let diary = the_way(&ways, "diary");
    assert_eq!(diary.plugin.as_deref(), Some("scribe"));
    assert_eq!(diary.others, text(&["diary"]));
    assert_eq!(
        Chosen::read(&room.private()).kinds["diary"],
        Some("scribe".to_owned())
    );
}

#[test]
fn choosing_none_leaves_the_diary_plain_and_nobody_steps_in() {
    let room = room();
    let (sheets, approved) = kept_in(&[community_diary("scribe"), official_diary()]);

    let ways = chose(&room.private(), &sheets, &approved, "diary", None).unwrap();

    let diary = the_way(&ways, "diary");
    assert!(diary.plain);
    assert_eq!(diary.plugin, None);
    assert_eq!(diary.others.len(), 2);
}

#[test]
fn a_kind_nobody_offers_or_a_plugin_that_does_not_offer_it_is_refused() {
    let room = room();
    let (sheets, approved) = kept_in(&[official_diary()]);
    let refusals = [
        chose(&room.private(), &sheets, &approved, OWN_KIND, None),
        chose(&room.private(), &sheets, &approved, "calendar", None),
        chose(
            &room.private(),
            &sheets,
            &approved,
            "diary",
            Some("ghost".to_owned()),
        ),
        chose(
            &room.private(),
            &sheets,
            &approved,
            "ideas",
            Some("diary".to_owned()),
        ),
    ];

    for refused in refusals {
        assert_eq!(refused.unwrap_err().code, "notAllowed");
    }
    assert!(!room.private().join(CHOSEN).exists());
}

fn chosen_for(diary: Option<&str>) -> Chosen {
    let mut chosen = Chosen::default();
    chosen
        .kinds
        .insert("diary".to_owned(), diary.map(str::to_owned));
    chosen
}

#[test]
fn with_the_holder_gone_the_official_steps_in() {
    let (sheets, approved) = kept_in(&[community_diary("other"), official_diary()]);

    let ways = sheets.ways(&approved, &chosen_for(Some("scribe")));

    assert_eq!(the_way(&ways, "diary").plugin.as_deref(), Some("diary"));
}

#[test]
fn with_the_holder_gone_no_community_plugin_steps_in() {
    let (sheets, approved) = kept_in(&[community_diary("other"), community_diary("another")]);

    let ways = sheets.ways(&approved, &chosen_for(Some("scribe")));

    let diary = the_way(&ways, "diary");
    assert_eq!(diary.plugin, None);
    assert_eq!(diary.others.len(), 2);
}

#[test]
fn a_plugin_without_the_permission_to_show_the_diary_is_not_offered() {
    let lacking = showing(
        "scribe",
        Provenance::Listed,
        "diary",
        docs_grants("diary", true, true)[1..].to_vec(),
    );
    let (sheets, approved) = kept_in(&[lacking, official_diary()]);

    let ways = sheets.ways(&approved, &Chosen::default());

    assert!(the_way(&ways, "diary").others.is_empty());
}

#[test]
fn the_diary_is_shown_by_the_official_with_what_the_page_is_told() {
    let room = room();
    let page = room.diary();
    let (sheets, approved) = kept_in(&[official_diary()]);

    let got = room.mounted(&sheets, &approved, page).unwrap();

    assert_eq!(got.plugin, "diary");
    assert_eq!(got.kind, "diary");
    assert_eq!(got.entry, "sheet.html");
    assert_eq!(got.sheet.doc, room.file(page));
    assert_eq!(got.sheet.today, "2026-12-21");
    assert!(got.sheet.writable);
}

#[test]
fn the_ideas_are_shown_to_a_plugin_that_may_read_and_write_them() {
    let room = room();
    let sheet = room.idea();
    let one = showing(
        "ideas",
        Provenance::ReviewedToChangeTisty,
        "ideas",
        docs_grants("ideas", true, true),
    );
    let (sheets, approved) = kept_in(&[one]);

    let got = room.mounted(&sheets, &approved, sheet).unwrap();

    assert_eq!(got.kind, "ideas");
    assert_eq!(got.sheet.doc, room.file(sheet));
    assert!(got.sheet.writable);
}

#[test]
fn a_sheet_of_tisty_needs_both_reading_and_writing() {
    let room = room();
    let (page, sheet) = (room.diary(), room.idea());
    for (kind, id) in [("diary", page), ("ideas", sheet)] {
        for (reads, writes) in [(false, true), (true, false), (false, false)] {
            let one = showing(
                "limited",
                Provenance::Reviewed,
                kind,
                docs_grants(kind, reads, writes),
            );
            let (sheets, approved) = kept_in(&[one]);

            let got = room.mounted(&sheets, &approved, id);

            assert!(got.is_none(), "{kind} reads {reads} writes {writes}");
        }
    }
}

#[test]
fn a_class_the_person_hides_from_plugins_is_not_shown() {
    for kind in ["diary", "ideas"] {
        let room = room();
        let id = match kind {
            "diary" => room.diary(),
            _ => room.idea(),
        };
        let one = showing(
            "shower",
            Provenance::Reviewed,
            kind,
            docs_grants(kind, true, true),
        );
        let (sheets, approved) = kept_in(&[one]);
        assert!(room.mounted(&sheets, &approved, id).is_some(), "{kind}");

        room.policy(kind, json!({"plugins": "hidden"}));

        assert!(room.mounted(&sheets, &approved, id).is_none(), "{kind}");
    }
}

#[test]
fn the_diary_is_not_shown_to_a_reach_wider_than_the_diary() {
    let room = room();
    let page = room.diary();
    let mut granted = vec![kind_grant("wide", "diary")];
    granted.push(grant("docs.read", Reach::Everything));
    granted.push(grant("docs.write", Reach::Everything));
    let wide = showing("wide", Provenance::Reviewed, "diary", granted);
    let (sheets, approved) = kept_in(&[wide]);

    assert!(room.mounted(&sheets, &approved, page).is_none());
}

#[test]
fn a_common_document_is_not_given_to_a_sheet_of_the_diary_or_the_ideas() {
    let room = room();
    let plain = room.doc("# Notes\n\nplain\n");
    for kind in ["diary", "ideas"] {
        let one = showing(
            "shower",
            Provenance::Reviewed,
            kind,
            docs_grants(kind, true, true),
        );
        let (sheets, approved) = kept_in(&[one]);

        assert!(room.mounted(&sheets, &approved, plain).is_none(), "{kind}");
    }
}

fn official_ideas(more: Vec<Grant>) -> (Installed, Opened) {
    showing(
        "ideas",
        Provenance::ReviewedToChangeTisty,
        "ideas",
        [docs_grants("ideas", true, true), more].concat(),
    )
}

#[test]
fn a_document_that_says_it_is_seen_as_notes_is_shown_as_the_ideas_are() {
    let room = room();
    let notes = room.doc("---\nview: notes\n---\n\n# Trip\n\n> [!IDEA] 2026-01-05 09:00\n> Pack\n");
    let (sheets, approved) = kept_in(&[official_ideas(vec![])]);

    let got = room.mounted(&sheets, &approved, notes).unwrap();

    assert_eq!(got.kind, "ideas");
    assert_eq!(got.sheet.doc, room.file(notes));
    assert!(got.sheet.writable);
}

#[test]
fn a_locked_sheet_of_ideas_is_only_read_and_only_by_one_let_into_what_is_locked() {
    let room = room();
    let sheet = room.idea();
    room.lock(sheet);
    let (sheets, approved) = kept_in(&[official_ideas(vec![])]);
    assert!(room.mounted(&sheets, &approved, sheet).is_none());

    let let_in = official_ideas(vec![grant("docs.locked", Reach::Everything)]);
    let (sheets, approved) = kept_in(&[let_in]);
    let got = room.mounted(&sheets, &approved, sheet).unwrap();

    assert_eq!(got.sheet.doc, room.file(sheet));
    assert!(!got.sheet.writable);
}

#[test]
fn a_permission_taken_back_after_keeping_the_sheets_shows_nothing() {
    let room = room();
    let page = room.diary();
    let (sheets, approved) = kept_in(&[official_diary()]);
    assert!(room.mounted(&sheets, &approved, page).is_some());

    let (mut taken, _) = official_diary();
    taken.granted.retain(|one| one.id != sheets::OTHERS);
    approved.renew(taken);

    assert!(room.mounted(&sheets, &approved, page).is_none());
    let ways = sheets.ways(&approved, &Chosen::default());
    assert!(ways.is_empty());
}

fn notebook(reads: bool, writes: bool) -> (Installed, Opened) {
    showing(
        "notebook",
        Provenance::Listed,
        OWN_KIND,
        docs_grants(OWN_KIND, reads, writes),
    )
}

#[test]
fn a_type_of_its_own_needs_only_to_read_and_says_it_cannot_write_without_docs_write() {
    let room = room();
    let id = room.of_kind(OWN_KIND);
    let (sheets, approved) = kept_in(&[notebook(true, false)]);

    let got = room.mounted(&sheets, &approved, id).unwrap();

    assert_eq!(got.plugin, "notebook");
    assert_eq!(got.kind, OWN_KIND);
    assert_eq!(got.sheet.doc, room.file(id));
    assert_eq!(got.sheet.title.as_deref(), Some("Our page"));
    assert!(!got.sheet.writable);
}

#[test]
fn a_type_of_its_own_is_writable_with_docs_write() {
    let room = room();
    let id = room.of_kind(OWN_KIND);
    let (sheets, approved) = kept_in(&[notebook(true, true)]);

    assert!(room.mounted(&sheets, &approved, id).unwrap().sheet.writable);
}

#[test]
fn a_type_of_its_own_is_not_shown_without_docs_read() {
    let room = room();
    let id = room.of_kind(OWN_KIND);
    let (sheets, approved) = kept_in(&[notebook(false, true)]);

    assert!(room.mounted(&sheets, &approved, id).is_none());
}

fn reader(reads: bool, writes: bool) -> (Installed, Opened) {
    showing(
        "reader",
        Provenance::Listed,
        OWN_KIND,
        docs_for("reader", OWN_KIND, reads, writes),
    )
}

#[test]
fn a_plugin_showing_the_type_of_another_does_not_take_it_unasked() {
    let room = room();
    let id = room.of_kind(OWN_KIND);
    let (sheets, approved) = kept_in(&[notebook(true, true), reader(true, true)]);

    let ways = sheets.ways(&approved, &Chosen::default());
    let got = room.mounted(&sheets, &approved, id).unwrap();

    let way = the_way(&ways, OWN_KIND);
    assert_eq!(way.plugin.as_deref(), Some("notebook"));
    assert_eq!(way.others, text(&["reader"]));
    assert_eq!(way.fresh, text(&["reader"]));
    assert_eq!(got.plugin, "notebook");
}

#[test]
fn the_person_may_choose_the_plugin_that_shows_the_type_of_another() {
    let room = room();
    let id = room.of_kind(OWN_KIND);
    let (sheets, approved) = kept_in(&[notebook(true, true), reader(true, true)]);

    let ways = chose(
        &room.private(),
        &sheets,
        &approved,
        OWN_KIND,
        Some("reader".to_owned()),
    )
    .unwrap();

    assert_eq!(the_way(&ways, OWN_KIND).plugin.as_deref(), Some("reader"));
    let chosen = Chosen::read(&room.private());
    let now = held(&room.session);
    let kept = &now.state.docs[&id];
    let today = jiff::civil::date(2026, 12, 21);
    let got = sheets.for_doc(
        &approved,
        &chosen,
        &now.paths.docs(),
        &now.state,
        kept,
        today,
    );
    assert_eq!(got.unwrap().plugin, "reader");
}

#[test]
fn a_plugin_showing_the_type_of_another_needs_to_write_in_it_too() {
    let room = room();
    let id = room.of_kind(OWN_KIND);
    let (sheets, approved) = kept_in(&[reader(true, false)]);

    assert!(room.mounted(&sheets, &approved, id).is_none());
}

#[cfg(tisty_flag = "plugin_api_next")]
fn next_reader(writes: bool) -> (Installed, Opened) {
    let (mut record, opened) = reader(true, writes);
    record.api = "1.1.0".to_owned();
    (record, opened)
}

#[cfg(tisty_flag = "plugin_api_next")]
fn mounted_with(room: &Room, all: &[(Installed, Opened)], chosen: &Chosen) -> Option<Mounted> {
    let (sheets, approved) = kept_in(all);
    let id = room.of_kind(OWN_KIND);
    let now = held(&room.session);
    let today = jiff::civil::date(2026, 12, 21);
    let root = now.paths.docs();
    let kept = &now.state.docs[&id];
    sheets.for_doc(&approved, chosen, &root, &now.state, kept, today)
}

#[cfg(tisty_flag = "plugin_api_next")]
fn named(plugin: Option<&str>) -> Chosen {
    Chosen {
        kinds: [(OWN_KIND.to_owned(), plugin.map(str::to_owned))].into(),
        answered: [OWN_KIND.to_owned()].into(),
        ..Chosen::default()
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn one_that_only_reads_shows_the_type_of_another_once_chosen_and_says_it_cannot_write() {
    let room = room();

    let got = mounted_with(&room, &[next_reader(false)], &named(Some("reader"))).unwrap();

    assert_eq!(got.plugin, "reader");
    assert!(!got.sheet.writable);
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn one_that_only_reads_takes_the_type_of_another_from_nobody_unasked() {
    let room = room();
    let all = [next_reader(false)];
    let (sheets, approved) = kept_in(&all);

    let ways = sheets.ways(&approved, &Chosen::default());
    let way = the_way(&ways, OWN_KIND);

    assert_eq!(way.plugin, None);
    assert_eq!(way.others, text(&["reader"]));
    assert_eq!(way.fresh, text(&["reader"]));
    assert!(mounted_with(&room, &all, &Chosen::default()).is_none());
    assert!(mounted_with(&room, &all, &named(None)).is_none());
    assert!(mounted_with(&room, &all, &named(Some("gone"))).is_none());
}

#[cfg(tisty_flag = "plugin_api_next")]
fn without_write(mut one: (Installed, Opened)) -> (Installed, Opened) {
    one.0.granted.retain(|grant| grant.id != "docs.write");
    // Taken back while required, the plugin would not open at all.
    let mut asked = one.0.declared.iter_mut();
    asked
        .find(|grant| grant.id == "docs.write")
        .unwrap()
        .required = false;
    one
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn one_whose_write_is_taken_back_still_shows_the_type_it_was_chosen_for_and_only_reads() {
    let room = room();
    let all = [without_write(next_reader(true))];

    let got = mounted_with(&room, &all, &named(Some("reader"))).unwrap();

    assert_eq!(got.plugin, "reader");
    assert!(!got.sheet.writable);
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn one_nobody_chose_loses_the_type_of_another_when_its_write_is_taken_back() {
    let room = room();

    let had = mounted_with(&room, &[next_reader(true)], &Chosen::default()).unwrap();
    let all = [without_write(next_reader(true))];
    let got = mounted_with(&room, &all, &Chosen::default());

    assert!(had.sheet.writable);
    assert!(got.is_none());
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn being_written_down_as_who_shows_a_type_is_not_being_chosen_for_it() {
    let room = room();
    let (sheets, approved) = kept_in(&[next_reader(true)]);
    let told = [(OWN_KIND.to_owned(), ["reader".to_owned()].into())].into();
    let seen = Chosen {
        told,
        ..Chosen::default()
    };
    write(&seen, &room.private()).unwrap();
    settled(&room.private(), &sheets, &approved, OWN_KIND).unwrap();
    let kept = Chosen::read(&room.private());
    assert_eq!(kept.kinds[OWN_KIND].as_deref(), Some("reader"));

    let all = [without_write(next_reader(true))];
    assert!(mounted_with(&room, &all, &kept).is_none());

    let (sheets, approved) = kept_in(&all);
    chose(
        &room.private(),
        &sheets,
        &approved,
        OWN_KIND,
        Some("reader".to_owned()),
    )
    .unwrap();
    let kept = Chosen::read(&room.private());
    assert!(!mounted_with(&room, &all, &kept).unwrap().sheet.writable);
}

#[test]
fn a_type_left_as_markdown_can_go_back_to_the_one_that_makes_it() {
    let room = room();
    let left = Chosen {
        kinds: [(OWN_KIND.to_owned(), None)].into(),
        ..Chosen::default()
    };
    let (sheets, approved) = kept_in(&[notebook(true, true)]);

    let ways = sheets.ways(&approved, &left);

    let way = the_way(&ways, OWN_KIND);
    assert!(way.plain && way.plugin.is_none());
    assert_eq!(way.others, text(&["notebook"]));
    let ways = chose(
        &room.private(),
        &sheets,
        &approved,
        OWN_KIND,
        Some("notebook".to_owned()),
    );
    assert!(ways.is_ok());
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn one_let_write_only_in_another_folder_leaves_the_document_as_markdown_though_chosen() {
    let room = room();
    let had = mounted_with(&room, &[next_reader(true)], &named(Some("reader"))).unwrap();
    let mut narrowed = next_reader(true);
    let grants = narrowed.0.granted.iter_mut();
    for one in grants.filter(|one| one.id == "docs.write") {
        one.within = Some(Ulid::generate().to_string());
    }

    let got = mounted_with(&room, &[narrowed], &named(Some("reader")));

    assert!(had.sheet.writable);
    assert!(got.is_none());
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn the_official_diary_whose_write_is_taken_back_still_opens_the_diary_unasked_and_only_reads() {
    let room = room();
    let page = room.diary();
    let mut diary = without_write(official_diary());
    diary.0.api = "1.1.0".to_owned();
    let (sheets, approved) = kept_in(&[diary]);

    let got = room.mounted(&sheets, &approved, page).unwrap();

    assert_eq!(got.plugin, "diary");
    assert_eq!(got.kind, "diary");
    assert!(!got.sheet.writable);
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn another_official_that_only_reads_does_not_take_the_diary_unasked() {
    let room = room();
    let page = room.diary();
    let mut other = showing(
        "ideas",
        Provenance::ReviewedToChangeTisty,
        "diary",
        docs_for("ideas", "diary", true, false),
    );
    other.0.api = "1.1.0".to_owned();
    let (sheets, approved) = kept_in(&[other]);
    let chosen = Chosen {
        kinds: [("diary".to_owned(), Some("ideas".to_owned()))].into(),
        answered: ["diary".to_owned()].into(),
        ..Chosen::default()
    };

    let unasked = room.mounted(&sheets, &approved, page);
    let now = held(&room.session);
    let (root, kept) = (now.paths.docs(), &now.state.docs[&page]);
    let today = jiff::civil::date(2026, 12, 21);
    let asked = sheets.for_doc(&approved, &chosen, &root, &now.state, kept, today);

    assert!(unasked.is_none());
    assert!(!asked.unwrap().sheet.writable);
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn one_made_for_the_first_api_still_needs_to_write_in_the_type_of_another() {
    let room = room();

    assert!(mounted_with(&room, &[reader(true, false)], &named(Some("reader"))).is_none());
}

#[cfg(tisty_flag = "plugin_api_next")]
fn carding(id: &str, kind: &str) -> (Installed, Opened) {
    let (mut who, mut one) = match owner_of(kind) == Some(id) {
        true => notebook(true, true),
        false => showing(id, Provenance::Listed, kind, docs_for(id, kind, true, true)),
    };
    let card = json!([{
        "id": "over", "title": "Over", "root": "type", "kind": kind, "entry": "card.html"
    }]);
    one.contributes.cards = serde_json::from_value(card).unwrap();
    let mut may = grant(cards::PERMISSION, Reach::Everything);
    may.required = false;
    who.declared.push(may.clone());
    who.granted.push(may);
    (who, one)
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_card_over_the_type_of_another_is_told_as_new_and_leaving_it_out_leaves_the_sheet() {
    let room = room();
    let id = room.of_kind(OWN_KIND);
    let kind = format!("card:{OWN_KIND}");
    let (sheets, approved) = kept_in(&[carding("reader", OWN_KIND)]);
    let private = room.private();
    let ways = || sheets.ways(&approved, &Chosen::read(&private));

    let before = ways();
    let way = the_way(&before, &kind);
    assert_eq!((&way.plugin, &way.fresh), (&None, &text(&["reader"])));

    chose(
        &private,
        &sheets,
        &approved,
        &kind,
        Some("reader".to_owned()),
    )
    .unwrap();
    assert_eq!(the_way(&ways(), &kind).plugin.as_deref(), Some("reader"));
    chose(&private, &sheets, &approved, &kind, None).unwrap();
    assert_eq!(the_way(&ways(), &kind).plugin, None);

    assert_eq!(the_way(&ways(), OWN_KIND).plugin.as_deref(), Some("reader"));
    assert_eq!(
        room.mounted(&sheets, &approved, id).unwrap().plugin,
        "reader"
    );
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn leaving_out_the_card_of_another_does_not_leave_out_the_one_of_its_maker() {
    let room = room();
    let kind = format!("card:{OWN_KIND}");
    let private = room.private();
    let reader = carding("reader", OWN_KIND);
    let (sheets, approved) = kept_in(std::slice::from_ref(&reader));

    settled(&private, &sheets, &approved, &kind).unwrap();

    let chosen = Chosen::read(&private);
    assert!(
        the_way(&sheets.ways(&approved, &chosen), &kind)
            .fresh
            .is_empty()
    );
    let (sheets, approved) = kept_in(&[reader, carding(owner_of(OWN_KIND).unwrap(), OWN_KIND)]);
    assert_eq!(
        sheets.carder(&approved, &chosen, OWN_KIND).as_deref(),
        owner_of(OWN_KIND)
    );
}

#[test]
fn the_type_of_a_plugin_that_is_not_there_is_shown_by_the_only_one_that_offers_it() {
    let room = room();
    let id = room.of_kind(OWN_KIND);
    let (sheets, approved) = kept_in(&[reader(true, true)]);

    let ways = sheets.ways(&approved, &Chosen::default());

    assert_eq!(the_way(&ways, OWN_KIND).plugin.as_deref(), Some("reader"));
    assert_eq!(
        room.mounted(&sheets, &approved, id).unwrap().plugin,
        "reader"
    );
}

#[test]
fn the_only_community_plugin_shows_the_diary_when_nobody_else_does() {
    let (sheets, approved) = kept_in(&[community_diary("scribe")]);

    let ways = sheets.ways(&approved, &Chosen::default());

    assert_eq!(the_way(&ways, "diary").plugin.as_deref(), Some("scribe"));
}

#[test]
fn a_type_nobody_else_shows_needs_no_choice_from_its_maker() {
    let (sheets, approved) = kept_in(&[notebook(true, true)]);

    assert!(sheets.ways(&approved, &Chosen::default()).is_empty());
}

#[test]
fn the_ideas_drawn_on_their_own_are_offered() {
    let own = showing(
        "ideas",
        Provenance::ReviewedToChangeTisty,
        "ideas",
        docs_grants("ideas", true, true),
    );
    let (sheets, approved) = kept_in(&[own]);

    assert_eq!(sheets.ways(&approved, &Chosen::default()).len(), 1);
}

#[test]
fn a_permission_under_the_wrong_id_offers_nothing() {
    let wrong = showing(
        "scribe",
        Provenance::Listed,
        "diary",
        vec![
            grant(sheets::OWN, Reach::Type("diary".to_owned())),
            grant("docs.private", Reach::Type("diary".to_owned())),
            grant("docs.write", Reach::Diary),
        ],
    );
    let (sheets, approved) = kept_in(&[wrong]);

    assert!(sheets.ways(&approved, &Chosen::default()).is_empty());
}

#[test]
fn choosing_marks_everyone_offered_as_told_so_nothing_is_fresh() {
    let room = room();
    let three = [
        community_diary("scribe"),
        community_diary("later"),
        official_diary(),
    ];
    let (sheets, approved) = kept_in(&three);

    let ways = chose(
        &room.private(),
        &sheets,
        &approved,
        "diary",
        Some("later".to_owned()),
    )
    .unwrap();

    let diary = the_way(&ways, "diary");
    assert!(diary.fresh.is_empty());
    assert_eq!(diary.plugin.as_deref(), Some("later"));
    assert_eq!(diary.others.len(), 2);
    let again = sheets.ways(&approved, &Chosen::read(&room.private()));
    assert!(the_way(&again, "diary").fresh.is_empty());
}

#[test]
fn the_common_sheet_stays_when_two_community_plugins_are_left_one() {
    let room = room();
    let (sheets, approved) = kept_in(&[community_diary("scribe"), community_diary("other")]);
    chose(&room.private(), &sheets, &approved, "diary", None).unwrap();

    let (sheets, approved) = kept_in(&[community_diary("scribe")]);
    let ways = sheets.ways(&approved, &Chosen::read(&room.private()));

    let diary = the_way(&ways, "diary");
    assert_eq!(diary.plugin, None);
    assert!(diary.plain);
    assert_eq!(diary.others, text(&["scribe"]));
}

#[test]
fn settling_with_nobody_holding_the_kind_writes_the_common_sheet_down() {
    let room = room();
    let (sheets, approved) = kept_in(&[community_diary("scribe"), community_diary("other")]);

    settled(&room.private(), &sheets, &approved, "diary").unwrap();

    let chosen = Chosen::read(&room.private());
    assert_eq!(chosen.kinds["diary"], None);
    assert_eq!(chosen.told["diary"].len(), 2);
    let (sheets, approved) = kept_in(&[community_diary("scribe")]);
    let ways = sheets.ways(&approved, &chosen);
    assert_eq!(the_way(&ways, "diary").plugin, None);
}

#[test]
fn a_locked_month_is_seen_as_any_other_document_by_who_may_not_open_what_is_locked() {
    let room = room();
    let page = room.diary();
    let (sheets, approved) = kept_in(&[official_diary()]);
    assert!(room.mounted(&sheets, &approved, page).is_some());

    room.lock(room.book_of(page));

    assert!(room.mounted(&sheets, &approved, page).is_none());
}

#[test]
fn a_locked_diary_page_is_told_again_to_a_plugin_that_may_open_what_is_locked() {
    let room = room();
    let page = room.diary();
    let (mut who, opened) = official_diary();
    who.granted.push(grant(LOCKED, Reach::Everything));
    room.lock(room.book_of(page));
    let (sheets, approved) = kept_in(&[(who, opened)]);

    let got = room.mounted(&sheets, &approved, page).unwrap();

    assert_eq!(got.sheet.doc, room.file(page));
    assert!(!got.sheet.writable);
}

#[test]
fn a_locked_document_of_a_plugin_s_own_type_is_not_given() {
    let room = room();
    let id = room.of_kind(OWN_KIND);
    let (sheets, approved) = kept_in(&[notebook(true, true)]);
    assert!(room.mounted(&sheets, &approved, id).is_some());

    held(&room.session).commit(Op::DocLock { id }).unwrap();

    assert!(room.mounted(&sheets, &approved, id).is_none());
}

#[test]
fn the_kinds_of_a_document_are_the_diary_the_ideas_or_its_own_marks() {
    let room = room();
    let (page, sheet, own) = (room.diary(), room.idea(), room.of_kind(OWN_KIND));
    let now = held(&room.session);
    let kinds = |id: Ulid| kinds_of(&now.state, &now.state.docs[&id]);

    assert_eq!(kinds(page), text(&["diary"]));
    assert_eq!(kinds(sheet), text(&["ideas"]));
    assert_eq!(kinds(own), text(&[OWN_KIND]));
}

fn both_kinds(id: &str, provenance: Provenance) -> (Installed, Opened) {
    let mut granted = docs_grants("diary", true, true);
    granted.extend(docs_grants("ideas", true, true));
    let open = opened(id, vec![page("diary"), page("ideas")]);
    (record(id, provenance, granted), open)
}

#[test]
fn answering_the_question_of_one_kind_leaves_the_other_kind_fresh() {
    let room = room();
    let (sheets, approved) = kept_in(&[
        both_kinds("scribe", Provenance::Listed),
        both_kinds("diary", Provenance::ReviewedToChangeTisty),
    ]);
    let before = sheets.ways(&approved, &Chosen::default());
    assert_eq!(the_way(&before, "diary").fresh, text(&["scribe"]));
    assert_eq!(the_way(&before, "ideas").fresh, text(&["scribe"]));

    settled(&room.private(), &sheets, &approved, "diary").unwrap();

    let after = sheets.ways(&approved, &Chosen::read(&room.private()));
    assert!(the_way(&after, "diary").fresh.is_empty());
    assert_eq!(the_way(&after, "ideas").fresh, text(&["scribe"]));
    assert!(!Chosen::read(&room.private()).kinds.contains_key("ideas"));
}

#[test]
fn settling_a_kind_nobody_offers_writes_nothing() {
    let room = room();
    let (sheets, approved) = kept_in(&[official_diary()]);

    settled(&room.private(), &sheets, &approved, "ideas").unwrap();

    assert!(!room.private().join(CHOSEN).exists());
}

fn reading_everything() -> (Installed, Opened) {
    showing(
        "notebook",
        Provenance::Listed,
        OWN_KIND,
        docs_grants(OWN_KIND, true, false),
    )
}

#[test]
fn the_title_of_the_document_above_is_told_when_the_plugin_reads_it() {
    let room = room();
    let book = room.titled(OWN_KIND, "The book", None);
    let page = room.titled(OWN_KIND, "The page", Some(book));
    let (sheets, approved) = kept_in(&[reading_everything()]);

    let got = room.mounted(&sheets, &approved, page).unwrap();

    assert_eq!(got.sheet.page_of_title.as_deref(), Some("The book"));
}

#[test]
fn the_title_of_a_sheet_of_ideas_closed_to_plugins_is_not_told_from_a_page_under_it() {
    let room = room();
    let ideas = room.idea();
    let page = room.titled(OWN_KIND, "The page", Some(ideas));
    let (sheets, approved) = kept_in(&[reading_everything()]);
    let above = room
        .mounted(&sheets, &approved, page)
        .unwrap()
        .sheet
        .page_of_title;
    assert!(above.is_some());

    room.policy("ideas", json!({ "plugins": "hidden" }));

    let got = room.mounted(&sheets, &approved, page).unwrap();
    assert_eq!(got.sheet.title.as_deref(), Some("The page"));
    assert_eq!(got.sheet.page_of_title, None);
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_page_names_what_it_is_of_and_its_day_to_a_plugin_of_the_next_minor_alone() {
    let room = room();
    let book = room.titled(OWN_KIND, "The book", None);
    let page = room.titled(OWN_KIND, "The page", Some(book));
    let day = room.diary();
    for next in [true, false] {
        let granted = docs_grants("diary", true, true);
        let days = showing("scribe", Provenance::Listed, "diary", granted);
        let both = [reading_everything(), days].map(|(mut record, opened)| {
            record.api = if next { "1.1.0" } else { "1.0.0" }.to_owned();
            (record, opened)
        });
        let (sheets, approved) = kept_in(&both);
        let told = |id| room.mounted(&sheets, &approved, id).unwrap().sheet;

        let (under, loose, dated) = (told(page), told(book), told(day));
        let named = under.parent.map(|up| (up.id, up.title));
        let file = held(&room.session).state.docs[&book].file.clone();
        assert_eq!(named, next.then(|| (file, Some("The book".to_owned()))));
        assert_eq!((loose.parent, loose.current), (None, None));
        assert_eq!((under.current, dated.doc), (None, room.file(day)));
        let now = held(&room.session);
        let kept = &now.state.docs[&day];
        let (year, month) = month_of(&now.state, kept).unwrap();
        let first = jiff::civil::date(year, month, 1);
        let on = |today| {
            let (chosen, docs) = (Chosen::default(), now.paths.docs());
            let got = sheets.for_doc(&approved, &chosen, &docs, &now.state, kept, today);
            got.unwrap().sheet.current
        };
        assert_eq!(on(first), next.then(|| first.to_string()));
        assert_eq!(on(first.yesterday().unwrap()), None);
    }
}

fn over_folder(id: &str, provenance: Provenance, card: bool, tree: bool) -> (Installed, Opened) {
    let mut granted = Vec::new();
    granted.extend(card.then(|| grant(cards::PERMISSION, Reach::Everything)));
    granted.extend(tree.then(|| grant(trees::PERMISSION, Reach::Everything)));
    let mut one = opened(id, vec![]);
    one.contributes = serde_json::from_value(json!({
        "cards": if card {
            json!([{ "id": "file", "title": "Files", "root": "agents", "entry": "card.html" }])
        } else {
            json!([])
        },
        "trees": if tree {
            json!([{ "id": "agents", "root": "agents", "sections": [], "states": [] }])
        } else {
            json!([])
        },
    }))
    .unwrap();
    let mut who = record(id, provenance, granted);
    // None is required, so the plugin stays open when the person takes one back.
    for one in &mut who.declared {
        one.required = false;
    }
    (who, one)
}

fn official_folder() -> (Installed, Opened) {
    over_folder("agents", Provenance::ReviewedToChangeTisty, true, true)
}

fn community_folder(id: &str) -> (Installed, Opened) {
    over_folder(id, Provenance::Listed, true, true)
}

#[test]
fn the_official_one_keeps_the_folder_of_the_agents_and_another_is_new() {
    let (sheets, approved) = kept_in(&[community_folder("board"), official_folder()]);

    let ways = sheets.ways(&approved, &Chosen::default());

    let folder = the_way(&ways, FOLDER);
    assert_eq!(folder.plugin.as_deref(), Some("agents"));
    assert_eq!(folder.others, text(&["board"]));
    assert_eq!(folder.fresh, text(&["board"]));
    assert_eq!(
        sheets.keeper(&approved, &Chosen::default()).as_deref(),
        Some("agents")
    );
}

#[test]
fn a_community_plugin_nobody_chose_does_not_take_the_folder_though_it_is_the_only_one() {
    let (sheets, approved) = kept_in(&[community_folder("board")]);

    let ways = sheets.ways(&approved, &Chosen::default());

    let folder = the_way(&ways, FOLDER);
    assert_eq!(folder.plugin, None);
    assert!(!folder.plain);
    assert_eq!(folder.fresh, text(&["board"]));
    assert_eq!(sheets.keeper(&approved, &Chosen::default()), None);
}

#[test]
fn a_community_plugin_the_person_chose_keeps_the_folder() {
    let room = room();
    let (sheets, approved) = kept_in(&[community_folder("board"), official_folder()]);

    let ways = chose(
        &room.private(),
        &sheets,
        &approved,
        FOLDER,
        Some("board".to_owned()),
    )
    .unwrap();

    assert_eq!(the_way(&ways, FOLDER).plugin.as_deref(), Some("board"));
    let chosen = Chosen::read(&room.private());
    assert_eq!(sheets.keeper(&approved, &chosen).as_deref(), Some("board"));
}

#[test]
fn a_folder_left_with_none_goes_back_to_the_official_once_it_is_open() {
    let room = room();
    let (sheets, approved) = kept_in(&[community_folder("board")]);
    settled(&room.private(), &sheets, &approved, FOLDER).unwrap();
    let chosen = Chosen::read(&room.private());
    assert_eq!(sheets.keeper(&approved, &chosen), None);

    let (sheets, approved) = kept_in(&with_board(vec![official_folder()]));

    assert_eq!(sheets.keeper(&approved, &chosen).as_deref(), Some("agents"));
    let ways = sheets.ways(&approved, &chosen);
    assert!(!the_way(&ways, FOLDER).plain);
    assert!(the_way(&ways, FOLDER).fresh.is_empty());
}

#[test]
fn a_plugin_with_only_a_card_or_only_a_tree_is_offered_the_folder() {
    for (card, tree) in [(true, false), (false, true)] {
        let one = over_folder("board", Provenance::Listed, card, tree);
        let (sheets, approved) = kept_in(&[one]);

        let ways = sheets.ways(&approved, &Chosen::default());

        assert_eq!(
            the_way(&ways, FOLDER).others,
            text(&["board"]),
            "{card} {tree}"
        );
    }
}

#[test]
fn a_plugin_without_the_permission_of_its_card_or_tree_is_not_offered_the_folder() {
    for (card, tree) in [(true, false), (false, true)] {
        let (mut who, one) = over_folder("board", Provenance::Listed, card, tree);
        let other = if card {
            trees::PERMISSION
        } else {
            cards::PERMISSION
        };
        who.granted = vec![grant(other, Reach::Everything)];
        let (sheets, approved) = kept_in(&[(who, one)]);

        assert!(
            sheets.ways(&approved, &Chosen::default()).is_empty(),
            "{card} {tree}"
        );
    }
}

fn chosen_keeper(official: bool) -> (Room, Sheets, Approved, Vec<(Installed, Opened)>) {
    let room = room();
    let mut all = with_board(official.then(official_folder).into_iter().collect());
    let (sheets, approved) = kept_in(&all);
    chose(
        &room.private(),
        &sheets,
        &approved,
        FOLDER,
        Some("board".to_owned()),
    )
    .unwrap();
    all.remove(0);
    (room, sheets, approved, all)
}

fn stands_aside_and_comes_back(
    room: &Room,
    gone: (&Sheets, &Approved),
    stand_in: Option<&str>,
    back: &[(Installed, Opened)],
) {
    let (sheets, approved) = gone;
    let chosen = Chosen::read(&room.private());
    assert_eq!(sheets.keeper(approved, &chosen).as_deref(), stand_in);

    settled(&room.private(), sheets, approved, FOLDER).unwrap();

    let chosen = Chosen::read(&room.private());
    assert_eq!(chosen.kinds[FOLDER], Some("board".to_owned()));
    let (sheets, approved) = kept_in(back);
    assert_eq!(sheets.keeper(&approved, &chosen).as_deref(), Some("board"));
    let ways = sheets.ways(&approved, &chosen);
    assert!(the_way(&ways, FOLDER).fresh.is_empty());
}

fn with_board(others: Vec<(Installed, Opened)>) -> Vec<(Installed, Opened)> {
    let mut all = vec![community_folder("board")];
    all.extend(others);
    all
}

#[test]
fn a_chosen_plugin_no_longer_open_stands_aside_until_it_is_back() {
    for (official, stand_in) in [(true, Some("agents")), (false, None)] {
        let (room, _, _, others) = chosen_keeper(official);
        let (sheets, approved) = kept_in(&others);
        let back = with_board(others);

        stands_aside_and_comes_back(&room, (&sheets, &approved), stand_in, &back);
    }
}

#[test]
fn a_chosen_plugin_that_was_stopped_stands_aside_until_it_is_back() {
    for (official, stand_in) in [(true, Some("agents")), (false, None)] {
        let (room, sheets, approved, others) = chosen_keeper(official);
        approved.close("board");
        let back = with_board(others);

        stands_aside_and_comes_back(&room, (&sheets, &approved), stand_in, &back);
    }
}

#[test]
fn a_chosen_plugin_whose_permission_was_taken_back_stands_aside_until_it_is_back() {
    for (official, stand_in) in [(true, Some("agents")), (false, None)] {
        let (room, sheets, approved, others) = chosen_keeper(official);
        let (mut taken, _) = community_folder("board");
        taken.granted.clear();
        approved.renew(taken);
        assert!(approved.record("board").is_some());
        let back = with_board(others);

        stands_aside_and_comes_back(&room, (&sheets, &approved), stand_in, &back);
    }
}

#[test]
fn what_is_read_from_disk_names_the_keeper_the_open_ones_do() {
    let all = [
        vec![],
        vec![official_folder()],
        with_board(vec![]),
        with_board(vec![official_folder()]),
        vec![over_folder("board", Provenance::Listed, false, true)],
        vec![over_folder("board", Provenance::Listed, false, false)],
    ];
    for (at, installed) in all.iter().enumerate() {
        for choice in [None, Some(None), Some(Some("board")), Some(Some("agents"))] {
            let room = room();
            let paths = held(&room.session).paths.clone();
            let mut chosen = Chosen::default();
            if let Some(plugin) = choice {
                let plugin = plugin.map(str::to_owned);
                chosen.kinds.insert(FOLDER.to_owned(), plugin);
            }
            write(&chosen, &paths.private()).unwrap();
            let records = paths.plugins().join(tisty_plugin::record::RECORDS);
            std::fs::create_dir_all(&records).unwrap();
            for (record, _) in installed {
                let bytes = serde_json::to_vec(record).unwrap();
                std::fs::write(records.join(format!("{}.json", record.id)), bytes).unwrap();
            }
            let (sheets, approved) = kept_in(installed);

            assert_eq!(
                folder_keeper(&paths.plugins(), &paths.private(), true).map(|one| one.id),
                sheets.keeper(&approved, &chosen),
                "{at} {choice:?}"
            );
        }
    }
}

fn rowed(kind: &str) -> Sheet {
    let row = sheets::Row {
        title: "Our pages".to_owned(),
        icon: "book".to_owned(),
    };
    Sheet {
        row: Some(row),
        ..page(kind)
    }
}

fn with_row((record, mut opened): (Installed, Opened)) -> (Installed, Opened) {
    for sheet in &mut opened.contributes.sheets {
        *sheet = rowed(&sheet.kind);
    }
    (record, opened)
}

fn row_of(kind: &str, plugin: &str) -> Rowed {
    Rowed {
        kind: kind.to_owned(),
        plugin: plugin.to_owned(),
    }
}

#[test]
fn a_type_has_a_row_only_while_the_plugin_that_shows_it_gives_it_one() {
    let (sheets, approved) = kept_in(&[official_diary(), with_row(notebook(true, true))]);
    assert_eq!(
        sheets.rows(&approved, &Chosen::default()),
        [row_of(OWN_KIND, "notebook")]
    );
}

#[test]
fn the_row_of_the_diary_goes_to_the_one_the_person_chose_and_away_with_the_common_sheet() {
    let (sheets, approved) = kept_in(&[
        with_row(official_diary()),
        with_row(community_diary("journal")),
    ]);
    let official = official_diary().0.id;
    for (chosen, holder) in [
        (Chosen::default(), Some(official.as_str())),
        (chosen_for(Some("journal")), Some("journal")),
        (chosen_for(None), None),
    ] {
        let expected: Vec<Rowed> = holder.map(|id| row_of("diary", id)).into_iter().collect();
        assert_eq!(sheets.rows(&approved, &chosen), expected);
    }
}

#[test]
fn the_document_of_a_type_is_made_once_and_the_oldest_is_the_one_that_opens() {
    let room = room();
    let begin = || begun(&mut held(&room.session), OWN_KIND, "Our pages").unwrap();
    let made = begin();
    {
        let now = held(&room.session);
        let kept = now.state.papers().find(|one| one.file == made).unwrap();
        assert_eq!(kinds_of(&now.state, kept), [OWN_KIND]);
        assert_eq!(kept.title.as_deref(), Some("Our pages"));
    }
    room.of_kind(OWN_KIND);
    assert_eq!(begin(), made);
}

#[test]
fn a_document_whose_marks_nobody_read_yet_is_opened_and_no_second_one_is_made() {
    let room = room();
    let old = room.doc("---\nkind: notebook/page\n---\n\n# Old page\n");
    assert_eq!(held(&room.session).state.docs[&old].kinds, None);
    let opened = begun(&mut held(&room.session), OWN_KIND, "Our pages").unwrap();
    assert_eq!(opened, room.file(old));
}

#[test]
fn a_document_of_a_type_still_in_the_cloud_is_the_one_opened() {
    let room = room();
    let first = begun(&mut held(&room.session), OWN_KIND, "Our pages").unwrap();
    let at = docs::resolve(&held(&room.session).paths.docs(), &first).unwrap();
    let name = at.file_name().unwrap().to_str().unwrap();
    std::fs::rename(&at, at.with_file_name(format!(".{name}.icloud"))).unwrap();
    assert_eq!(
        begun(&mut held(&room.session), OWN_KIND, "Our pages").unwrap(),
        first
    );
}

#[test]
fn a_document_nobody_read_yet_is_not_pulled_down_from_the_cloud_to_learn_its_type() {
    let room = room();
    let old = room.doc("---\nkind: notebook/page\n---\n\n# Old page\n");
    let file = room.file(old);
    let at = docs::resolve(&held(&room.session).paths.docs(), &file).unwrap();
    let name = at.file_name().unwrap().to_str().unwrap();
    std::fs::write(at.with_file_name(format!(".{name}.icloud")), "").unwrap();
    let opened = begun(&mut held(&room.session), OWN_KIND, "Our pages").unwrap();
    assert_ne!(opened, room.file(old));
}

#[test]
fn an_archived_document_of_a_type_is_left_alone_and_a_new_one_is_made() {
    let room = room();
    let old = room.of_kind(OWN_KIND);
    held(&room.session)
        .commit(Op::DocArchive { id: old })
        .unwrap();
    let made = begun(&mut held(&room.session), OWN_KIND, "Our pages").unwrap();
    assert_ne!(made, room.file(old));
}

#[test]
fn a_type_of_tisty_is_never_made_as_the_type_of_a_plugin() {
    let room = room();
    for kind in ["diary", "ideas", FOLDER] {
        assert!(
            begun(&mut held(&room.session), kind, "Mine").is_err(),
            "{kind}"
        );
    }
    assert_eq!(held(&room.session).state.papers().count(), 0);
}
