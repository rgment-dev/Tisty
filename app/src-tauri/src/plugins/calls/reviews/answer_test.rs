use std::collections::BTreeMap;
use std::collections::BTreeSet;

use tisty_core::Op;
use tisty_core::event::{
    DeviceId, DeviceKind, DocAdd, Draft, DraftFile, DraftId, DraftMade, FolderAdd, Proposal, Said,
};
use tisty_core::paths::Paths;
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::Grant;
use ulid::Ulid;

use tisty_core::event::Whose;
use tisty_plugin::trust::Provenance;

use super::*;
use crate::housed::Housed;
use crate::native;
use crate::plugins::asking::reviews::brought::made_of_draft;
use crate::plugins::asking::reviews::words;
use crate::plugins::asking::reviews::{DOCS, PROPOSE, READ};
use crate::plugins::door::pass::testing::pass;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::cards;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::waiting::swept;
use crate::plugins::kept::waiting_prints::print_with_key;
use serde_json::json;
use tisty_core::api::documents::awaiting;
use tisty_core::api::documents::awaiting::Asked as Proposing;
use tisty_core::api::documents::awaiting::Name;
use tisty_core::api::documents::awaiting::Proposed;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::api::syncing::agents::{Card, Kind as Written};
use tisty_core::event::Event;
use tisty_core::event::Thing as Kept;
use tisty_plugin::bridge::holds;
use tisty_plugin::manifest::Root;

pub(crate) const WHO: &str = "scribe";
pub(crate) const UNO: &str = "# Acta\n\nuno\n";
pub(crate) const DOS: &str = "# Acta\n\ndos\n";
pub(crate) const TRES: &str = "# Acta\n\ntres\n";
pub(crate) const RULE: &str = "---\nagent: global/rule/a.md\n---\n\nbe kind\n";
pub(crate) const OTHER_RULE: &str = "---\nagent: global/rule/a.md\n---\n\nbe rude\n";
const MEMORY: &str = "---\nagent: global/memory/a.md\n---\n\nbe kind\n";
const HOOK: &str = "---\nagent: global/hook/a.sh\nhook-event: before-tool\nhook-tools: shell\nhook-timeout: 10\nhook-agents: claude-code\n---\n```sh\necho hi\n```\n";
const OTHER_HOOK: &str = "---\nagent: global/hook/a.sh\nhook-event: before-tool\nhook-tools: shell\nhook-timeout: 10\nhook-agents: claude-code\n---\n```sh\necho bye\n```\n";
const DIARY: &str = "---\ndiary: on\n---\n\nquerido uno\n";
const SHEET: &str = "---\nbrainstorm: on\n---\n\n- uno\n";
pub(crate) const TOKEN: &str = "ghp_1234567890abcdefghijklmnopqrstuvwx";

pub(crate) struct Room {
    pub(crate) session: Housed<Mutex<Session>>,
}

pub(crate) struct Page {
    pub(crate) id: Ulid,
    pub(crate) file: String,
}

pub(crate) fn room() -> Room {
    let session = Housed::new(|at| {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        let mut session = Session::at(paths).unwrap();
        session.locale = Some("en-US".to_owned());
        Mutex::new(session)
    });
    Room { session }
}

fn grant(id: &str, reach: Reach) -> Grant {
    Grant {
        id: id.to_owned(),
        required: false,
        reach,
        within: None,
    }
}

pub(crate) fn record(id: &str, provenance: Provenance, granted: Vec<Grant>) -> Installed {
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

pub(crate) fn granted(all: &[(&str, Reach)]) -> Installed {
    let granted = all
        .iter()
        .map(|(id, reach)| grant(id, reach.clone()))
        .collect();
    record(WHO, Provenance::Reviewed, granted)
}

pub(crate) fn all_of_it() -> Installed {
    granted(&[
        (DOCS, Reach::Everything),
        (READ, Reach::Everything),
        (PROPOSE, Reach::Everything),
    ])
}

pub(crate) fn blind() -> Installed {
    granted(&[(READ, Reach::Everything), (PROPOSE, Reach::Everything)])
}

pub(crate) fn over(folder: Ulid) -> Installed {
    let reach = Reach::Folder(folder.to_string());
    granted(&[DOCS, READ, PROPOSE].map(|id| (id, reach.clone())))
}

pub(crate) fn let_into_assistants() -> Installed {
    let reach = Reach::Root(Root::Agents);
    granted(&[DOCS, READ, PROPOSE].map(|id| (id, reach.clone())))
}

fn published() -> Whose {
    Whose {
        plugin: WHO.to_owned(),
        loose: false,
    }
}

fn at(second: i64) -> jiff::Timestamp {
    jiff::Timestamp::from_second(1_800_000_000 + second).unwrap()
}

pub(crate) fn doc(page: &Page) -> Value {
    json!({ "doc": page.file })
}

fn inside(folder: Ulid) -> Value {
    json!({ "folder": folder.to_string() })
}

pub(crate) fn change(page: &Page, was: &str, text: &str) -> Value {
    json!({ "of": doc(page), "text": text, "print": print_of_text(was) })
}

fn named(said: &Value) -> String {
    said["review"].as_str().unwrap().to_owned()
}

fn reviews(said: &Value) -> Vec<String> {
    said["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(named)
        .collect()
}

pub(crate) fn id_of(review: &str) -> Ulid {
    Ulid::from_string(review.strip_prefix("p-").unwrap()).unwrap()
}

impl Room {
    pub(crate) fn paths(&self) -> Paths {
        crate::held(&self.session).paths.clone()
    }

    pub(crate) fn here(&self) -> DeviceId {
        crate::held(&self.session).config.device_id.clone()
    }

    pub(crate) fn page_in(&self, body: &str, folder: Option<Ulid>) -> Page {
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

    pub(crate) fn page(&self, body: &str) -> Page {
        self.page_in(body, None)
    }

    pub(crate) fn commit(&self, op: Op) {
        crate::held(&self.session).commit(op).unwrap();
    }

    fn folder_under(&self, name: &str, icon: Option<&str>, parent: Option<Ulid>) -> Ulid {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: name.into(),
            order: "a0".into(),
            parent,
            icon: icon.map(str::to_owned),
            color: None,
            computer: None,
        };
        self.commit(Op::FolderAdd { id, d });
        id
    }

    pub(crate) fn folder(&self, name: &str) -> Ulid {
        self.folder_under(name, None, None)
    }

    pub(crate) fn assistants(&self) -> Ulid {
        self.folder_under("AGENTS", Some("robot"), None)
    }

    pub(crate) fn body(&self, page: &Page) -> String {
        tisty_core::docs::read(&self.paths().docs(), &page.file).unwrap()
    }

    pub(crate) fn file_says(&self, page: &Page, body: &str) {
        tisty_core::docs::write(&self.paths().docs(), &page.file, body).unwrap();
    }

    pub(crate) fn lay(
        &self,
        by: &Whose,
        of: Option<Kept>,
        was: Option<&str>,
        text: &str,
        second: i64,
    ) -> String {
        let read = was.map(print_of_text);
        let asked = Proposing {
            by,
            of: of.as_ref(),
            text,
            now: was,
            read: read.as_deref(),
            why: None,
            at: at(second),
        };
        match Shelf::of(&self.paths()).propose(&asked).unwrap() {
            Proposed::As(id) => Name::Proposed(id).to_string(),
            other => panic!("{other:?}"),
        }
    }

    pub(crate) fn lay_on(&self, page: &Page, was: &str, text: &str, second: i64) -> String {
        self.lay(
            &published(),
            Some(Kept::Doc(page.id)),
            Some(was),
            text,
            second,
        )
    }

    pub(crate) fn lay_new(&self, folder: Option<Ulid>, text: &str, second: i64) -> String {
        self.lay(&published(), folder.map(Kept::Folder), None, text, second)
    }

    fn cards(&self) -> Vec<awaiting::Proposal> {
        let shelf = Shelf::of(&self.paths());
        shelf
            .cards()
            .unwrap()
            .into_iter()
            .map(|one| shelf.read(one.id).unwrap())
            .collect()
    }

    fn agent(&self) -> DeviceId {
        self.agent_on(self.here())
    }

    pub(crate) fn agent_on(&self, of: DeviceId) -> DeviceId {
        let agent = DeviceId(tisty_core::config::new_device_id());
        tisty_core::Store::open(self.paths().store(), agent.clone())
            .unwrap()
            .append_batch(vec![
                Op::DeviceJoin {
                    d: agent.clone(),
                    k: Some(DeviceKind::Agent),
                    p: None,
                },
                Op::DeviceHost {
                    d: agent.clone(),
                    of,
                    p: None,
                },
            ])
            .unwrap();
        crate::held(&self.session).reload().unwrap();
        agent
    }

    fn agent_says(&self, op: Op) {
        let agent = self.agent();
        tisty_core::Store::open(self.paths().store(), agent)
            .unwrap()
            .append(op)
            .unwrap();
        crate::held(&self.session).reload().unwrap();
    }

    pub(crate) fn agent_changes(&self, page: &Page, body: &str) -> String {
        let d = Proposal {
            body: Some(body.to_owned()),
            base: None,
            settles: None,
            taken: false,
        };
        self.agent_says(Op::DocProposal { id: page.id, d });
        assert!(
            crate::held(&self.session)
                .state
                .proposals
                .contains_key(&page.id)
        );
        Name::AgentChange(page.id).to_string()
    }

    fn agent_drafts(&self, kind: &str) -> String {
        let made = DraftMade {
            kind: kind.into(),
            name: "style".into(),
            whom: "here".into(),
            assistant: None,
            computer: self.here(),
            files: vec![DraftFile {
                path: "style".into(),
                text: "# Style\n".into(),
            }],
            hook: None,
        };
        self.agent_drafts_that(made)
    }

    pub(crate) fn agent_drafts_that(&self, made: DraftMade) -> String {
        let id = DraftId::generate();
        let d = Draft {
            made: Some(made),
            settles: None,
            taken: false,
        };
        self.agent_says(Op::AgentDraft { id, d });
        assert!(crate::held(&self.session).state.drafts.contains_key(&id));
        Name::AgentDraft(id).to_string()
    }

    fn call(&self, who: &Installed, name: &str, args: Value) -> Result<Value, Fault> {
        let desk = Desk {
            session: &self.session,
            pass: &passing(who),
            stopped: &|| false,
        };
        desk.answered(name, &args)
    }

    pub(crate) fn ok(&self, who: &Installed, name: &str, args: Value) -> Value {
        self.call(who, name, args).unwrap()
    }

    fn no(&self, who: &Installed, name: &str, args: Value) -> Refused {
        self.call(who, name, args).unwrap_err().why
    }

    pub(crate) fn proposes(&self, who: &Installed, args: Value) -> String {
        let said = self.ok(who, "reviews.propose", args);
        assert_eq!(said["answer"], "waiting", "{said}");
        named(&said)
    }

    pub(crate) fn listed(&self, who: &Installed, args: Value) -> Value {
        self.ok(who, "reviews.list", args)
    }

    pub(crate) fn card_of(&self, who: &Installed, review: &str) -> Value {
        self.listed(who, json!({}))["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["review"] == review)
            .unwrap()
            .clone()
    }
}

#[test]
fn a_change_waits_under_a_name_and_writes_nothing() {
    let room = room();
    let page = room.page(UNO);

    let review = room.proposes(&all_of_it(), change(&page, UNO, DOS));

    assert!(review.starts_with("p-"), "{review}");
    assert_eq!(room.body(&page), UNO);
    let cards = room.cards();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].text, DOS);
    assert_eq!(cards[0].card.of, Some(Kept::Doc(page.id)));
    assert_eq!(cards[0].card.by, published());
}

#[test]
fn a_change_waits_while_its_document_is_in_the_trash_and_goes_once_it_is_deleted_for_good() {
    let room = room();
    let (page, other) = (room.page(UNO), room.page(UNO));
    let left = room.proposes(&all_of_it(), change(&other, UNO, DOS));
    room.proposes(&all_of_it(), change(&page, UNO, DOS));
    room.commit(Op::DocTrash {
        id: page.id,
        with: None,
    });

    swept(&crate::held(&room.session));
    assert_eq!(room.cards().len(), 2);

    crate::held(&room.session).empty_trash().unwrap();
    let cards = room.cards();
    assert_eq!(cards.len(), 1);
    assert_eq!(Name::Proposed(cards[0].card.id).to_string(), left);
}

#[test]
fn the_same_change_proposed_twice_waits_once() {
    let room = room();
    let page = room.page(UNO);

    let first = room.proposes(&all_of_it(), change(&page, UNO, DOS));
    let second = room.proposes(&all_of_it(), change(&page, UNO, DOS));

    assert_eq!(first, second);
    assert_eq!(room.cards().len(), 1);
}

#[test]
fn words_the_document_says_already_are_done_and_nothing_waits() {
    let room = room();
    let page = room.page(UNO);

    let said = room.ok(&all_of_it(), "reviews.propose", change(&page, UNO, UNO));

    assert_eq!(said["answer"], "done");
    assert_eq!(said["review"], Value::Null);
    assert!(room.cards().is_empty());
}

#[test]
fn a_stale_print_is_told_the_new_one_to_who_may_read_the_document() {
    let room = room();
    let page = room.page(DOS);

    let read = room.call(&all_of_it(), "reviews.propose", change(&page, UNO, TRES));

    assert_eq!(read.unwrap_err(), Fault::changed(print_of_text(DOS)));
    assert!(room.cards().is_empty());
}

#[test]
fn who_may_not_read_a_document_hears_the_same_whatever_it_guesses_of_it() {
    let room = room();
    let page = room.page(UNO);

    let right = room.ok(&blind(), "reviews.propose", change(&page, UNO, UNO));
    let near = room.ok(&blind(), "reviews.propose", change(&page, UNO, TRES));
    let wrong = room.ok(&blind(), "reviews.propose", change(&page, DOS, DOS));

    for said in [&right, &near, &wrong] {
        assert_eq!(said["answer"], "waiting");
        assert!(said["review"].is_string());
    }
    assert_eq!(room.body(&page), UNO);
}

pub(crate) fn blind_among_assistants() -> Installed {
    let reach = Reach::Root(Root::Agents);
    granted(&[(READ, reach.clone()), (PROPOSE, reach)])
}

#[test]
fn who_may_not_read_a_document_hears_nothing_of_its_type_its_header_or_its_lock() {
    let room = room();
    let typed = room.page("---\nscribe: minutes\ntype: scribe/minutes\n---\n\nuno\n");
    let ideas = room.page(SHEET);
    let locked = room.page(UNO);
    let rule = room.page_in(RULE, Some(room.assistants()));
    room.commit(Op::DocLock { id: locked.id });
    let mut unlocks = blind();
    let unlock = grant("docs.locked", Reach::Everything);
    unlocks.declared.push(unlock.clone());
    unlocks.granted.push(unlock);
    let another_place = RULE.replace("rule/a.md", "rule/b.md");

    for (who, page, text) in [
        (blind(), &typed, UNO),
        (blind(), &ideas, UNO),
        (blind(), &rule, UNO),
        (unlocks, &locked, DOS),
        (blind_among_assistants(), &rule, OTHER_RULE),
        (blind_among_assistants(), &rule, another_place.as_str()),
        (blind_among_assistants(), &rule, UNO),
    ] {
        let said = room.call(&who, "reviews.propose", change(page, DOS, text));
        let answer = said.map(|said| said["answer"].clone());
        assert_eq!(
            answer.map_err(|fault| fault.why),
            Ok(json!("waiting")),
            "{text}"
        );
    }
    for page in [&typed, &rule, &ideas] {
        let args = change(page, DOS, OTHER_RULE);
        assert_eq!(room.no(&blind(), "reviews.propose", args), Refused::Unfit);
    }
}

#[test]
fn who_may_not_read_a_document_hears_nothing_of_what_became_of_another_proposal() {
    let room = room();
    let page = room.page(UNO);
    let who = blind();
    let first = room.proposes(&who, change(&page, UNO, TRES));

    room.file_says(&page, DOS);

    assert_eq!(room.proposes(&who, change(&page, UNO, TRES)), first);
    assert_eq!(room.card_of(&who, &first)["notes"], json!([]));
}

#[test]
fn a_secret_at_the_end_of_a_long_title_is_covered_before_it_is_cut() {
    let room = room();
    let text = format!("# {}{TOKEN}\n\nwords\n", "ab ".repeat(35));

    let review = room.proposes(&all_of_it(), json!({ "text": text }));

    let card = room.card_of(&all_of_it(), &review).to_string();
    assert!(!card.contains(&TOKEN[..12]), "{card}");
}

#[test]
fn a_change_needs_a_print_and_something_new_takes_none() {
    let room = room();
    let folder = room.folder("notes");
    let page = room.page(UNO);
    let without = json!({ "of": doc(&page), "text": DOS });
    let loose = json!({ "text": DOS, "print": print_of_text(UNO) });
    let into = json!({ "of": inside(folder), "text": DOS, "print": print_of_text(UNO) });

    for args in [without, loose, into] {
        let fault = room
            .call(&all_of_it(), "reviews.propose", args)
            .unwrap_err();
        assert_eq!(fault, Fault::invalid("print"));
    }
    assert!(room.cards().is_empty());
}

#[test]
fn empty_text_or_text_with_control_characters_is_invalid() {
    let room = room();
    let page = room.page(UNO);

    for text in ["", "  \n ", "uno\u{0}dos\n", "uno\u{7}\n"] {
        assert_eq!(
            room.no(&all_of_it(), "reviews.propose", change(&page, UNO, text)),
            Refused::Invalid,
            "{text:?}"
        );
        assert_eq!(
            room.no(&all_of_it(), "reviews.propose", json!({ "text": text })),
            Refused::Invalid,
            "{text:?}"
        );
    }
    assert!(room.cards().is_empty());
}

#[test]
fn something_new_waits_in_its_folder_or_in_none() {
    let room = room();
    let folder = room.folder("notes");

    let into = room.proposes(&all_of_it(), json!({ "of": inside(folder), "text": UNO }));
    let loose = room.proposes(&all_of_it(), json!({ "text": DOS }));

    let of = |review: &str| {
        let shelf = Shelf::of(&room.paths());
        shelf.read(id_of(review)).unwrap().card.of
    };
    assert_eq!(of(&into), Some(Kept::Folder(folder)));
    assert_eq!(of(&loose), None);
    assert!(crate::held(&room.session).state.docs.is_empty());
}

#[test]
fn what_is_out_of_reach_is_missing_just_as_what_does_not_exist() {
    let room = room();
    let (mine, other) = (room.folder("mine"), room.folder("other"));
    let (near, far) = (
        room.page_in(UNO, Some(mine)),
        room.page_in(UNO, Some(other)),
    );
    let who = over(mine);
    room.proposes(&who, change(&near, UNO, DOS));
    room.proposes(&who, json!({ "of": inside(mine), "text": DOS }));
    let gone = Page {
        id: Ulid::generate(),
        file: "nothing.md".to_owned(),
    };
    let refused = [
        change(&far, UNO, DOS),
        change(&gone, UNO, DOS),
        json!({ "of": inside(other), "text": DOS }),
        json!({ "of": inside(Ulid::generate()), "text": DOS }),
        json!({ "text": DOS }),
    ];

    for args in refused {
        let fault = room
            .call(&who, "reviews.propose", args.clone())
            .unwrap_err();
        assert_eq!(fault, Fault::from(Refused::Missing), "{args}");
    }
    let unknown = json!({ "of": inside(Ulid::generate()), "text": DOS });
    assert_eq!(
        room.no(&all_of_it(), "reviews.propose", unknown),
        Refused::Missing
    );
}

#[test]
fn an_entry_a_version_or_a_task_is_unfit() {
    let room = room();
    let page = room.page(UNO);
    let others = [
        json!({ "doc": page.file, "entry": "one" }),
        json!({ "doc": page.file, "version": print_of_text(UNO) }),
        json!({ "task": Ulid::generate().to_string() }),
    ];

    for of in others {
        let args = json!({ "of": of, "text": DOS, "print": print_of_text(UNO) });
        assert_eq!(
            room.no(&all_of_it(), "reviews.propose", args),
            Refused::Unfit,
            "{of}"
        );
    }
    assert!(room.cards().is_empty());
}

#[test]
fn a_locked_document_is_locked_to_who_may_see_those_and_missing_to_the_rest() {
    let room = room();
    let page = room.page(UNO);
    room.commit(Op::DocLock { id: page.id });
    let mut unlocks = all_of_it();
    let locked = grant("docs.locked", Reach::Everything);
    unlocks.declared.push(locked.clone());
    unlocks.granted.push(locked);

    for (who, why) in [(all_of_it(), Refused::Missing), (unlocks, Refused::Locked)] {
        let args = change(&page, UNO, DOS);
        assert_eq!(room.no(&who, "reviews.propose", args), why);
    }
}

fn missing_to_change(body: &str) {
    let room = room();
    let page = room.page(body);
    let args = change(&page, body, &body.replace("uno", "dos"));

    let said = room.call(&all_of_it(), "reviews.propose", args);

    assert_eq!(said.map_err(|fault| fault.why), Err(Refused::Missing));
}

#[test]
fn a_sheet_of_the_diary_is_missing() {
    missing_to_change(DIARY);
}

#[test]
fn a_sheet_of_ideas_open_to_plugins_takes_a_change_that_waits() {
    let room = room();
    let page = room.page(SHEET);
    let args = change(&page, SHEET, &SHEET.replace("uno", "dos"));

    let said = room.call(&all_of_it(), "reviews.propose", args).unwrap();

    assert_eq!(said["answer"], "waiting");
    assert_eq!(room.body(&page), SHEET);
}

#[test]
fn a_change_of_what_a_document_is_or_of_what_an_agent_takes_it_for_is_unfit() {
    let room = room();
    let page = room.page(UNO);
    for text in [DIARY, SHEET, RULE] {
        assert_eq!(
            room.no(&all_of_it(), "reviews.propose", change(&page, UNO, text)),
            Refused::Unfit,
            "{text}"
        );
        assert_eq!(
            room.no(&all_of_it(), "reviews.propose", json!({ "text": text })),
            Refused::Unfit,
            "new: {text}"
        );
    }
    assert!(room.cards().is_empty());
}

#[test]
fn a_call_stopped_by_the_person_leaves_nothing_waiting() {
    let room = room();
    let page = room.page(UNO);
    let who = all_of_it();
    let desk = Desk {
        session: &room.session,
        pass: &passing(&who),
        stopped: &|| true,
    };

    let fault = desk
        .answered("reviews.propose", &change(&page, UNO, DOS))
        .unwrap_err();

    assert_eq!(fault.why, Refused::Cancelled);
    assert!(room.cards().is_empty());
}

struct Spread {
    room: Room,
    a: Ulid,
    b: Ulid,
    near: String,
    far: String,
    new_near: String,
    new_far: String,
    loose: String,
    agent_rule: String,
    agent_draft: String,
    plugin_rule: String,
    new_rule: String,
}

fn spread() -> Spread {
    let room = room();
    let robots = room.assistants();
    let (a, b) = (room.folder("a"), room.folder("b"));
    let (near_page, far_page) = (room.page_in(UNO, Some(a)), room.page_in(UNO, Some(b)));
    let (ruled, also_ruled) = (
        room.page_in(RULE, Some(robots)),
        room.page_in(RULE, Some(robots)),
    );
    Spread {
        near: room.lay_on(&near_page, UNO, DOS, 1),
        far: room.lay_on(&far_page, UNO, DOS, 2),
        new_near: room.lay_new(Some(a), DOS, 3),
        new_far: room.lay_new(Some(b), DOS, 4),
        loose: room.lay_new(None, DOS, 5),
        agent_rule: room.agent_changes(&ruled, OTHER_RULE),
        agent_draft: room.agent_drafts("rule"),
        plugin_rule: room.lay_on(&also_ruled, RULE, OTHER_RULE, 6),
        new_rule: room.lay_new(Some(robots), TRES, 7),
        room,
        a,
        b,
    }
}

impl Spread {
    fn all(&self) -> [&String; 9] {
        [
            &self.near,
            &self.far,
            &self.new_near,
            &self.new_far,
            &self.loose,
            &self.agent_rule,
            &self.agent_draft,
            &self.plugin_rule,
            &self.new_rule,
        ]
    }

    fn sees(&self, who: &Installed, expected: &[&String]) {
        let said = self.room.listed(who, json!({}));
        let listed: BTreeSet<String> = reviews(&said).into_iter().collect();
        let wanted: BTreeSet<String> = expected.iter().map(|one| (*one).clone()).collect();
        assert_eq!(listed, wanted, "{said}");
        assert_eq!(said["next"], Value::Null);
        for review in self.all() {
            let opened = self
                .room
                .call(who, "reviews.open", json!({ "review": review }));
            assert_eq!(opened.is_ok(), expected.contains(&review), "{review}");
        }
    }
}

fn reading(reach: Reach, docs: Reach) -> Installed {
    granted(&[(READ, reach), (DOCS, docs)])
}

fn over_that(folder: Ulid) -> Reach {
    Reach::Folder(folder.to_string())
}

#[test]
fn reach_over_everything_lists_all_that_waits() {
    let spread = spread();

    spread.sees(
        &reading(Reach::Everything, Reach::Everything),
        &spread.all(),
    );
}

#[test]
fn reach_over_one_folder_lists_only_what_is_in_it() {
    let spread = spread();
    let who = reading(over_that(spread.a), Reach::Everything);

    spread.sees(&who, &[&spread.near, &spread.new_near]);
}

#[test]
fn reach_over_the_folder_of_assistants_lists_only_what_is_in_it() {
    let spread = spread();
    let who = reading(Reach::Root(Root::Agents), Reach::Everything);

    spread.sees(
        &who,
        &[
            &spread.agent_rule,
            &spread.agent_draft,
            &spread.plugin_rule,
            &spread.new_rule,
        ],
    );
}

#[test]
fn a_narrowed_reading_of_documents_leaves_only_what_both_reach() {
    let spread = spread();

    let of_another = |mut who: Installed| {
        who.id = "another-one".to_owned();
        who
    };

    spread.sees(
        &of_another(reading(Reach::Everything, over_that(spread.a))),
        &[&spread.near, &spread.new_near],
    );
    spread.sees(
        &of_another(reading(over_that(spread.a), over_that(spread.b))),
        &[],
    );
    // What it proposed itself it still follows, wherever it may.
    spread.sees(
        &reading(Reach::Root(Root::Agents), over_that(spread.a)),
        &[&spread.plugin_rule, &spread.new_rule],
    );
}

#[test]
fn who_may_not_read_documents_is_shown_only_what_it_proposed_in_its_own_words() {
    let spread = spread();
    let mine = [
        &spread.near,
        &spread.far,
        &spread.new_near,
        &spread.new_far,
        &spread.loose,
        &spread.plugin_rule,
        &spread.new_rule,
    ];

    spread.sees(&blind(), &mine);
    let page = spread.room.page("# Minutes\n");
    let review = spread.room.lay_on(&page, "# Minutes\n", DOS, 8);
    let told = |who: &Installed| spread.room.card_of(who, &review).to_string();
    let (seen, unseen) = (told(&all_of_it()), told(&blind()));
    assert!(seen.contains("A change to “Minutes”"), "{seen}");
    assert!(!unseen.contains("Minutes"), "{unseen}");
    let of = |of: Value| {
        spread
            .room
            .call(&blind(), "reviews.list", json!({ "of": of }))
    };
    assert_eq!(reviews(&of(doc(&page)).unwrap()), [review.as_str()]);
    assert_eq!(reviews(&of(inside(spread.a)).unwrap()).len(), 2);
    let quiet = spread.room.page(UNO);
    for at in [doc(&quiet), inside(spread.room.folder("quiet"))] {
        assert_eq!(of(at).unwrap_err().why, Refused::Missing);
    }
    let mut another = blind();
    another.id = "another-one".to_owned();
    spread.sees(&another, &[]);
}

const SKILL: &str = "---\nagent: global/skill/pr/SKILL.md\n---\n---\nname: pr\ndescription: Opens PRs\n---\nDo it.\n";

#[test]
fn a_proposal_gives_a_skill_no_name_it_could_not_take() {
    let room = room();
    let robots = room.assistants();
    let skill = room.page_in(SKILL, Some(robots));
    let who = let_into_assistants();
    let called = |line: &str| change(&skill, SKILL, &SKILL.replace("name: pr", line));

    for line in [
        "name: tisty-task",
        "name: \"tisty-task\"",
        "name: Tisty",
        "name: Not One",
        "name: pr\nname: tisty-task",
        "\"na\\u006de\": tisty-task",
    ] {
        assert_eq!(
            room.no(&who, "reviews.propose", called(line)),
            Refused::Unfit,
            "{line}"
        );
    }
    room.proposes(&who, called("name: review"));
}

#[test]
fn what_is_out_of_reach_neither_counts_nor_leaves_a_next_page() {
    let room = room();
    let (a, b) = (room.folder("a"), room.folder("b"));
    let near = room.lay_new(Some(a), "near\n", 0);
    for turn in 1..=60 {
        room.lay_new(Some(b), &format!("far {turn}\n"), turn);
    }

    let said = room.listed(&over(a), json!({}));

    assert_eq!(reviews(&said), [near]);
    assert_eq!(said["next"], Value::Null);
}

#[test]
fn a_list_goes_newest_first_in_pages_of_50_that_after_follows() {
    let room = room();
    let (a, b) = (room.folder("a"), room.folder("b"));
    let mut near = Vec::new();
    for turn in 0..55 {
        near.push(room.lay_new(Some(a), &format!("near {turn}\n"), turn * 2));
        room.lay_new(Some(b), &format!("far {turn}\n"), turn * 2 + 1);
    }
    near.reverse();

    let first = room.listed(&over(a), json!({}));
    let second = room.listed(&over(a), json!({ "after": first["next"] }));

    assert_eq!(reviews(&first), near[..50]);
    assert_eq!(reviews(&second), near[50..]);
    assert_eq!(second["next"], Value::Null);
    let fault = room
        .call(&over(a), "reviews.list", json!({ "after": "soon" }))
        .unwrap_err();
    assert_eq!(fault, Fault::invalid("after"));
}

#[test]
fn a_list_of_a_document_or_of_a_folder_holds_what_is_below_it() {
    let room = room();
    let a = room.folder("a");
    let below = room.folder_under("below", None, Some(a));
    let b = room.folder("b");
    let (near, deep, far) = (
        room.page_in(UNO, Some(a)),
        room.page_in(UNO, Some(below)),
        room.page_in(UNO, Some(b)),
    );
    let on_near = room.lay_on(&near, UNO, DOS, 1);
    let on_deep = room.lay_on(&deep, UNO, DOS, 2);
    room.lay_on(&far, UNO, DOS, 3);
    let new_deep = room.lay_new(Some(below), DOS, 4);
    room.lay_new(None, DOS, 5);
    let who = all_of_it();

    assert_eq!(
        reviews(&room.listed(&who, json!({ "of": doc(&near) }))),
        [on_near.as_str()]
    );
    assert_eq!(
        reviews(&room.listed(&who, json!({ "of": inside(a) }))),
        [new_deep.clone(), on_deep.clone(), on_near]
    );
    assert_eq!(
        reviews(&room.listed(&who, json!({ "of": inside(below) }))),
        [new_deep, on_deep]
    );
}

#[test]
fn a_list_of_what_is_out_of_reach_is_missing_and_of_an_entry_is_unfit() {
    let room = room();
    let (a, b) = (room.folder("a"), room.folder("b"));
    let far = room.page_in(UNO, Some(b));
    room.lay_on(&far, UNO, DOS, 1);
    let who = over(a);

    for of in [doc(&far), inside(b), inside(Ulid::generate())] {
        assert_eq!(
            room.no(&who, "reviews.list", json!({ "of": of })),
            Refused::Missing,
            "{of}"
        );
    }
    let entry = json!({ "of": { "doc": far.file, "entry": "one" } });
    assert_eq!(room.no(&who, "reviews.list", entry), Refused::Unfit);
}

#[test]
fn kinds_tell_changes_from_what_is_new() {
    let room = room();
    let page = room.page(UNO);
    let changed = room.lay_on(&page, UNO, DOS, 1);
    let new = room.lay_new(None, DOS, 2);
    let of = |kinds: Value| reviews(&room.listed(&all_of_it(), json!({ "kinds": kinds })));

    assert_eq!(of(json!(["change"])), [changed.as_str()]);
    assert_eq!(of(json!(["new"])), [new.as_str()]);
    assert_eq!(of(json!(["new", "change"])), [new, changed]);
    assert_eq!(of(json!(["clash"])), [""; 0]);
    let unknown = json!({ "kinds": ["leaving"] });
    assert_eq!(
        room.no(&all_of_it(), "reviews.list", unknown),
        Refused::Invalid
    );
}

#[test]
fn a_card_names_no_plugin_but_the_one_that_asks() {
    let room = room();
    let who = all_of_it();
    let painter = Whose {
        plugin: "painter".to_owned(),
        loose: false,
    };
    let removed = room.lay(&published(), None, None, UNO, 1);
    Shelf::of(&room.paths()).left_by(&published()).unwrap();
    let mine = room.lay(&published(), None, None, DOS, 2);
    let theirs = room.lay(&painter, None, None, TRES, 3);

    let by = |review: &str| room.card_of(&who, review)["by"].clone();
    assert_eq!(by(&mine), json!({ "kind": "plugin", "name": WHO }));
    for another in [&theirs, &removed] {
        assert_eq!(by(another), json!({ "kind": "plugin", "name": null }));
    }
    let listed = room.listed(&who, json!({})).to_string();
    assert!(!listed.contains("painter"), "{listed}");
}

#[test]
fn a_card_says_what_waits_and_whether_it_is_the_plugins_own() {
    let room = room();
    let page = room.page(UNO);
    let mine = room.proposes(
        &all_of_it(),
        json!({ "of": doc(&page), "text": DOS, "print": print_of_text(UNO), "why": "because" }),
    );
    let painter = Whose {
        plugin: "painter".to_owned(),
        loose: false,
    };
    let theirs = room.lay(&painter, None, None, TRES, 2);
    let by_hand = Whose {
        plugin: WHO.to_owned(),
        loose: true,
    };
    let loose = room.lay(&by_hand, None, None, UNO, 3);
    let ruled = room.page_in(RULE, Some(room.assistants()));
    let agents = room.agent_changes(&ruled, OTHER_RULE);
    let who = all_of_it();

    let card = room.card_of(&who, &mine);
    assert_eq!(card["kind"], "change");
    assert_eq!(card["of"], doc(&page));
    assert_eq!(card["by"]["kind"], "plugin", "{card}");
    assert_eq!(card["why"], "because");
    assert_eq!(card["title"], "Acta");
    assert_eq!(card["notes"], json!([]));
    assert_eq!(card["mine"], true);
    let new = room.card_of(&who, &theirs);
    assert_eq!(new["kind"], "new");
    assert_eq!(new["of"], Value::Null);
    assert_eq!(new["mine"], false);
    assert_eq!(room.card_of(&who, &loose)["mine"], false);
    let card = room.card_of(&who, &agents);
    assert_eq!(card["by"]["kind"], "agent", "{card}");
    assert_eq!(card["mine"], false);
}

#[test]
fn a_secret_in_the_title_the_why_or_the_name_of_the_document_comes_covered() {
    let room = room();
    let held = format!("# token: {TOKEN}\n\nuno\n");
    let page = room.page(&held);
    let why = format!("token: {TOKEN}");
    let review = room.proposes(
        &all_of_it(),
        json!({ "of": doc(&page), "text": format!("{held}dos\n"), "print": print_of_text(&held), "why": why }),
    );
    let new = room.proposes(&all_of_it(), json!({ "text": held }));

    for one in [review, new] {
        let card = room.card_of(&all_of_it(), &one);
        assert!(!card.to_string().contains(TOKEN), "{card}");
    }
}

#[test]
fn a_change_the_document_moved_under_says_so() {
    let room = room();
    let page = room.page(UNO);
    let review = room.lay_on(&page, UNO, DOS, 1);
    assert_eq!(room.card_of(&all_of_it(), &review)["notes"], json!([]));

    room.file_says(&page, TRES);

    assert_eq!(
        room.card_of(&all_of_it(), &review)["notes"],
        json!([native::text("en", "reviewStale")])
    );
}

fn says_it_runs(room: &Room, review: &str) {
    assert_eq!(
        room.card_of(&let_into_assistants(), review)["notes"],
        json!([native::text("en", "reviewRuns")])
    );
}

#[test]
fn an_agents_change_or_draft_of_a_hook_says_that_it_runs() {
    assert_eq!(Card::of(HOOK).map(|one| one.kind), Some(Written::Hook));
    let room = room();
    let hook = room.page_in(HOOK, Some(room.assistants()));

    let changed = room.agent_changes(&hook, OTHER_HOOK);
    let drafted = room.agent_drafts("hook");

    says_it_runs(&room, &changed);
    says_it_runs(&room, &drafted);
}

#[test]
fn a_plugins_change_to_a_hook_says_that_it_runs() {
    let room = room();
    let hook = room.page_in(HOOK, Some(room.assistants()));

    let review = room.proposes(&let_into_assistants(), change(&hook, HOOK, OTHER_HOOK));

    says_it_runs(&room, &review);
}

#[test]
fn who_only_proposes_follows_its_own_and_nothing_else() {
    let spread = spread();
    let everywhere = granted(&[(PROPOSE, Reach::Everything)]);
    let own = [
        &spread.near,
        &spread.far,
        &spread.new_near,
        &spread.new_far,
        &spread.loose,
        &spread.plugin_rule,
        &spread.new_rule,
    ];
    spread.sees(&everywhere, &own);
    let there = granted(&[(PROPOSE, over_that(spread.a))]);
    spread.sees(&there, &[&spread.near, &spread.new_near]);
    let reads_too = granted(&[(PROPOSE, Reach::Everything), (DOCS, Reach::Everything)]);
    spread.sees(&reads_too, &own);
    let mut another = everywhere;
    another.id = "another-one".to_owned();
    spread.sees(&another, &[]);
}

#[test]
fn what_waits_says_what_its_document_is_as_a_list_of_documents_does() {
    let room = room();
    let page = room.page(UNO);
    let change = room.lay_on(&page, UNO, DOS, 1);
    let mine = "---\nkind: scribe/board\n---\n\n# Board\n";
    let theirs = "---\nkind: another/board\n---\n\n# Board\n";
    let [mine, theirs, plain] = [mine, theirs, DOS].map(|text| room.lay_new(None, text, 2));

    let kind = |who: &Installed, review: &str| room.card_of(who, review)["docKind"].clone();
    let all = all_of_it();
    assert_eq!(kind(&all, &change), "doc");
    assert_eq!(kind(&all, &mine), "scribe/board");
    assert_eq!(kind(&all, &theirs), "doc");
    assert_eq!(kind(&all, &plain), "doc");
    let blind = granted(&[(PROPOSE, Reach::Everything)]);
    assert_eq!(kind(&blind, &change), Value::Null);
}

fn headers_of(room: &Room, who: &Installed, review: &str) -> Value {
    let said = room.listed(who, json!({ "fields": true }));
    let mut items = said["items"].as_array().unwrap().iter();
    let one = items.find(|one| one["review"] == review).unwrap();
    json!([one["fields"], one["wordsFields"]])
}

#[test]
fn what_waits_comes_with_what_its_headers_say_when_they_are_asked_for() {
    let room = room();
    let robots = room.assistants();
    let skill = room.page_in(SKILL, Some(robots));
    let other = SKILL.replace("Opens PRs", "Closes PRs");
    let who = let_into_assistants();
    let own = room.proposes(&who, change(&skill, SKILL, &other));
    let of_agent = room.agent_changes(&skill, &other);
    let file = |path: &str, text: &str| DraftFile {
        path: path.into(),
        text: text.into(),
    };
    let drafted = room.agent_drafts_that(DraftMade {
        kind: "skill".into(),
        name: "notes".into(),
        whom: "global".into(),
        assistant: Some("claude".into()),
        computer: room.here(),
        files: vec![
            file(
                "SKILL.md",
                "---\nname: notes\ndescription: Takes notes\n---\nDo it.\n",
            ),
            file("more.md", "---\nname: other\n---\nMore.\n"),
        ],
        hook: None,
    });
    let board = room.lay_new(
        None,
        "---\nkind: scribe/board\nwidth: 3\n---\n\n# Board\n",
        1,
    );
    let plain = room.lay_new(None, DOS, 2);

    let changed = json!([
        { "agent": "global/skill/pr/SKILL.md" },
        { "name": "pr", "description": "Closes PRs" },
    ]);
    assert_eq!(headers_of(&room, &who, &own), changed);
    assert_eq!(headers_of(&room, &who, &of_agent), changed);
    assert_eq!(
        headers_of(&room, &who, &drafted),
        json!([
            { "agent": "claude/skill/notes/SKILL.md", "title": "claude · notes/SKILL.md" },
            { "name": "notes", "description": "Takes notes" },
        ])
    );
    let all = all_of_it();
    assert_eq!(
        headers_of(&room, &all, &board),
        json!([{ "kind": "scribe/board", "width": 3.0 }, null])
    );
    assert_eq!(headers_of(&room, &all, &plain), json!([null, null]));
    let unasked = room.card_of(&all, &board);
    assert_eq!(unasked["fields"], Value::Null);
}

#[test]
fn the_headers_of_what_waits_are_told_to_who_may_be_shown_its_words() {
    let room = room();
    let page = room.page(UNO);
    let headed = "---\nmood: calm\n---\n\n# Acta\n";
    let change = room.lay_on(&page, UNO, headed, 1);
    let new = room.lay_new(None, headed, 2);
    let mut reader = reading(Reach::Everything, Reach::Everything);
    reader.id = "another-one".to_owned();

    for review in [&change, &new] {
        for who in [all_of_it(), reader.clone(), blind()] {
            assert!(words(&crate::held(&room.session), &passing(&who), review).is_ok());
            let told = json!([{ "mood": "calm" }, null]);
            assert_eq!(headers_of(&room, &who, review), told);
        }
    }
}

#[test]
fn a_type_kept_from_a_plugin_keeps_the_headers_of_its_own_words_too() {
    let room = room();
    let diary = "---\ndiary: on\n---\n\n# Dear\n";
    let page = room.page(UNO);
    let own = [
        room.lay_new(None, diary, 1),
        room.lay_on(&page, UNO, diary, 2),
    ];

    for review in own {
        assert_eq!(headers_of(&room, &blind(), &review), json!([null, null]));
    }
}

#[test]
fn a_draft_of_an_agent_says_whether_it_is_a_rule_a_skill_or_a_hook() {
    use tisty_core::event::DraftHook;
    let room = room();
    room.assistants();
    let hook = DraftHook {
        event: "before-tool".into(),
        tools: "shell".into(),
        timeout: 30,
        agents: vec!["claude".into()],
    };
    for (kind, name, whom, assistant, path, hook, agent) in [
        (
            "rule",
            "notes",
            "here",
            Some("claude"),
            "notes",
            None,
            "claude/rule/rules/notes.md",
        ),
        (
            "skill",
            "notes",
            "global",
            Some("claude"),
            "SKILL.md",
            None,
            "claude/skill/notes/SKILL.md",
        ),
        (
            "hook",
            "guard.sh",
            "global",
            None,
            "guard.sh",
            Some(hook),
            "global/hook/guard.sh",
        ),
    ] {
        let drafted = room.agent_drafts_that(DraftMade {
            kind: kind.into(),
            name: name.into(),
            whom: whom.into(),
            assistant: assistant.map(str::to_owned),
            computer: room.here(),
            files: vec![DraftFile {
                path: path.into(),
                text: "echo hi\n".into(),
            }],
            hook,
        });
        let told = headers_of(&room, &let_into_assistants(), &drafted);
        // One for this computer alone names it beside.
        let said = &told[0]["agent"];
        assert_eq!(said.get(0).unwrap_or(said), agent);
    }
}

#[test]
fn a_secret_in_the_headers_of_what_waits_comes_covered() {
    let room = room();
    let head = format!("mood: calm\ntoken: {TOKEN}\n  more: x\nkeys:\n  - one\n  - {TOKEN}");
    let review = room.lay_new(None, &format!("---\n{head}\n---\n\n# Acta\n"), 1);

    let told = headers_of(&room, &all_of_it(), &review);

    assert!(!told.to_string().contains(TOKEN), "{told}");
    assert_eq!(told[0]["mood"], "calm");
    assert!(told[0]["token"].as_str().unwrap().starts_with('•'));
    assert_eq!(told[0]["keys"], json!(["one", "••••••••"]));
}

#[test]
fn a_page_that_says_it_is_a_diary_is_judged_as_the_page_it_is() {
    let room = room();
    let (up, page) = (room.page("# Up\n"), room.page(UNO));
    room.commit(Op::DocMove {
        id: page.id,
        d: tisty_core::event::Filed {
            page_of: Some(Some(up.id)),
            ..Default::default()
        },
    });
    let review = room.lay_on(&page, UNO, "---\ndiary: on\n---\n\n# Dear\n", 1);

    let told = headers_of(&room, &all_of_it(), &review);

    assert_eq!(told[0]["diary"], "on");
}

fn chooses(room: &Room, kind: &str, plugins: &str) {
    use tisty_core::api::documents::policy::{Declared, POLICY_FROM, Word};
    let said = Declared {
        kind: kind.to_owned(),
        d: Word::from(json!({ "plugins": plugins })),
    };
    let by = DeviceId("dev_a".to_owned());
    let at = POLICY_FROM + jiff::SignedDuration::from_hours(1);
    let chosen = Event::new(by, at, Op::DocPolicy(said));
    std::sync::Arc::make_mut(&mut crate::held(&room.session).state).apply(&chosen);
}

#[test]
fn a_new_document_waits_out_of_the_sight_of_who_could_not_read_it_once_made() {
    let room = room();
    let mut another = all_of_it();
    another.id = "another-one".to_owned();
    let board = "---\nkind: scribe/board\n---\n\n# Board\n";
    let diary = "---\ndiary: on\n---\n\n# Dear\n";
    let [board, diary] = [board, diary].map(|text| room.lay_new(None, text, 1));
    let sees = |who: &Installed, review: &str| {
        let all = room.listed(who, json!({}))["items"].clone();
        let mut all = all.as_array().unwrap().iter();
        all.any(|one| one["review"] == review)
    };
    assert!(sees(&another, &board));
    assert!(!sees(&another, &diary));

    for kept in ["own", "hidden"] {
        chooses(&room, "scribe/board", kept);
        assert!(!sees(&another, &board), "{kept}");
        assert!(sees(&all_of_it(), &board), "{kept}");
    }
}

#[test]
fn how_a_proposal_ended_is_told_to_who_made_it_alone() {
    let room = room();
    let who = granted(&[(PROPOSE, Reach::Everything)]);
    let page = room.page(UNO);
    let [took, left, same] =
        [DOS, TRES, "# Another\n"].map(|text| room.lay_on(&page, UNO, text, 1));
    let told = |review: &str| room.ok(&who, "reviews.outcome", json!({ "review": review }));
    assert_eq!(told(&took), json!({ "answer": "waiting", "things": [] }));

    let shelf = Shelf::of(&room.paths());
    let id = |review: &str| proposed_as(review).unwrap();
    shelf.settle(id(&took), true).unwrap();
    shelf.settle(id(&left), false).unwrap();

    assert_eq!(told(&took), json!({ "answer": "done", "things": [] }));
    assert_eq!(told(&left), json!({ "answer": "declined", "things": [] }));
    let mut another = granted(&[(PROPOSE, Reach::Everything)]);
    another.id = "another-one".to_owned();
    for (who, review) in [
        (&another, &took),
        (&another, &same),
        (&who, &"r-1".to_owned()),
    ] {
        let asked = json!({ "review": review });
        assert_eq!(room.no(who, "reviews.outcome", asked), Refused::Missing);
    }
    room.ok(&who, "reviews.drop", json!({ "review": same }));
    let asked = json!({ "review": same });
    assert_eq!(room.no(&who, "reviews.outcome", asked), Refused::Missing);
}

#[test]
fn open_is_missing_out_of_reach_unknown_or_badly_formed() {
    let room = room();
    let (a, b) = (room.folder("a"), room.folder("b"));
    let near = room.lay_new(Some(a), UNO, 1);
    let far = room.lay_new(Some(b), UNO, 2);
    let who = over(a);
    let unknown = [
        far,
        format!("p-{}", Ulid::generate()),
        format!("c-{}", Ulid::generate()),
        format!("d-{}", Ulid::generate()),
        "o-else".to_owned(),
        "p-nothing".to_owned(),
        "r-41".to_owned(),
        near.trim_start_matches("p-").to_owned(),
    ];

    for review in unknown {
        assert_eq!(
            room.no(&who, "reviews.open", json!({ "review": review })),
            Refused::Missing,
            "{review}"
        );
    }
    room.ok(&who, "reviews.open", json!({ "review": near }));
}

#[test]
fn what_waits_opens_by_the_print_made_with_the_key_of_this_computer_and_by_no_other() {
    let room = room();
    let who = all_of_it();
    let painter = Whose {
        plugin: "painter".to_owned(),
        loose: false,
    };
    let review = room.lay_new(None, UNO, 1);
    let same = room.lay(&painter, None, None, UNO, 2);
    let print = |review: &str| {
        let card = room.card_of(&who, review);
        card["print"].as_str().unwrap().to_owned()
    };
    let args = |print: &str| json!({ "review": review, "print": print });
    let here = print(&review);

    for other in [print_of_text(UNO), print_of_text(DOS), print(&same)] {
        let no = room.no(&who, "reviews.open", args(&other));
        assert_eq!(no, Refused::Changed);
    }
    room.ok(&who, "reviews.open", args(&here));

    let key = room.paths().private().join("veil-key");
    std::fs::write(&key, [7; 32]).unwrap();
    let no = room.no(&who, "reviews.open", args(&here));
    assert_eq!(no, Refused::Changed);
    room.ok(&who, "reviews.open", args(&print(&review)));

    std::fs::remove_file(&key).unwrap();
    std::fs::create_dir(&key).unwrap();
    assert_eq!(print(&review), "", "with no key it is still listed");
    let no = room.no(&who, "reviews.open", args(""));
    assert_eq!(no, Refused::Failed);
    room.ok(&who, "reviews.open", json!({ "review": review }));
}

#[test]
fn open_hands_the_window_a_proposal_a_change_of_an_agent_or_its_draft() {
    let room = room();
    let ruled = room.page_in(RULE, Some(room.assistants()));
    let proposed = room.lay_new(None, UNO, 1);
    let changed = room.agent_changes(&ruled, OTHER_RULE);
    let drafted = room.agent_drafts("rule");
    let who = all_of_it();
    let open = |review: &str| room.ok(&who, "reviews.open", json!({ "review": review }));
    let print = |review: &str| {
        let now = held(&room.session);
        let all = awaiting::of_agents(&now.state, &now.config.device_id);
        let name: Name = review.parse().unwrap();
        let print = all.into_iter().find(|one| one.name == name).unwrap().print;
        let named = print_with_key(&now.paths, &name, &print).unwrap();
        (print, named)
    };
    for review in [&changed, &drafted] {
        let (plain, named) = print(review);
        assert_eq!(room.card_of(&who, review)["print"], named);
        let seen = |print: &str| json!({ "review": review, "print": print });
        let no = room.no(&who, "reviews.open", seen(&plain));
        assert_eq!(no, Refused::Changed);
        room.ok(&who, "reviews.open", seen(&named));
    }

    assert_eq!(
        open(&proposed),
        json!({ "waits": "proposed", "review": proposed })
    );
    assert_eq!(
        open(&changed),
        json!({ "waits": "change", "file": ruled.file, "print": print(&changed).0 })
    );
    assert_eq!(
        open(&drafted),
        json!({ "waits": "draft", "id": drafted.trim_start_matches("d-"), "print": print(&drafted).0 })
    );
}

#[test]
fn what_came_out_of_the_draft_of_an_agent_is_told_to_who_may_read_it() {
    use crate::answers::agent_drafts::{approve, tests as drafts};
    use tisty_core::api::syncing::agents::Whom;
    let mut room = drafts::opened();
    let rule = drafts::rule(&room, "claude", "---\nkind: scribe/board\n---\n# Style\n");
    let mut skill = drafts::rule(&room, "claude", "---\nname: notes\n---\n# Notes\n");
    (skill.kind, skill.name) = ("skill".to_owned(), "notes".to_owned());
    skill.files[0].path = "SKILL.md".to_owned();
    let drafted = [rule, skill].map(|made| {
        let (id, print) = drafts::proposed(&mut room, &made);
        (format!("d-{id}"), id, print)
    });
    let homes = room.homes.clone();
    let session = Mutex::new(room.session);
    let all = all_of_it();
    let listed = told_to(&session, &all, "reviews.list", &json!({})).unwrap();
    let whom = Whom {
        here: true,
        assistant: Some("claude".to_owned()),
    };
    for (review, id, print) in drafted {
        let mut items = listed["items"].as_array().unwrap().iter();
        let card = items.find(|one| one["review"] == review.as_str()).unwrap();
        let mut now = crate::held(&session);
        let doc = approve(&mut now, Some(&homes), &id, &print, &whom).unwrap();
        let told =
            |who: &Installed| json!(made_of_draft(&now, &passing(who), &review, &doc.id).unwrap());

        assert_eq!(told(&all), json!([{ "doc": doc.id }]));
        assert_eq!(told(&blind()), json!([]));
        assert_eq!(told(&over(Ulid::generate())), json!([]));
        let kept = doc_named(&now.state, &doc.id).unwrap();
        assert_eq!(card["docKind"], cards::kind(&now.state, &all.id, kept));
        assert!(made_of_draft(&now, &passing(&all), "p-1", &doc.id).is_err());
    }
}

#[test]
fn a_plugin_takes_back_what_it_proposed() {
    let room = room();
    let review = room.proposes(&all_of_it(), json!({ "text": UNO }));

    let said = room.ok(&all_of_it(), "reviews.drop", json!({ "review": review }));

    assert_eq!(said["answer"], "done");
    assert!(room.cards().is_empty());
    assert_eq!(
        room.no(&all_of_it(), "reviews.drop", json!({ "review": review })),
        Refused::Missing
    );
}

#[test]
fn what_is_not_the_plugins_own_is_missing_to_drop_and_stays() {
    let room = room();
    let ruled = room.page_in(RULE, Some(room.assistants()));
    let by_hand = Whose {
        plugin: WHO.to_owned(),
        loose: true,
    };
    let painter = Whose {
        plugin: "painter".to_owned(),
        loose: false,
    };
    let not_mine = [
        room.lay(&painter, None, None, UNO, 1),
        room.lay(&by_hand, None, None, DOS, 2),
        room.agent_changes(&ruled, OTHER_RULE),
        room.agent_drafts("rule"),
    ];

    for review in &not_mine {
        assert_eq!(
            room.no(&all_of_it(), "reviews.drop", json!({ "review": review })),
            Refused::Missing,
            "{review}"
        );
    }
    assert_eq!(
        reviews(&room.listed(&all_of_it(), json!({}))).len(),
        not_mine.len()
    );
    let mut installed_by_hand = all_of_it();
    installed_by_hand.provenance = Provenance::Loose;
    room.ok(
        &installed_by_hand,
        "reviews.drop",
        json!({ "review": not_mine[1] }),
    );
}

#[test]
fn let_into_the_folder_of_assistants_a_change_to_a_rule_is_proposed() {
    assert!(Card::of(RULE).is_some());
    let room = room();
    let robots = room.assistants();
    let rule = room.page_in(RULE, Some(robots));

    room.proposes(&let_into_assistants(), change(&rule, RULE, OTHER_RULE));

    assert_eq!(room.body(&rule), RULE);
}

#[test]
fn no_other_reach_proposes_a_change_to_a_rule() {
    let room = room();
    let robots = room.assistants();
    let inner = room.folder_under("inner", None, Some(robots));
    let mine = room.folder("mine");
    let rule = room.page_in(RULE, Some(inner));
    let args = change(&rule, RULE, OTHER_RULE);

    for who in [all_of_it(), over(inner)] {
        let fault = room
            .call(&who, "reviews.propose", args.clone())
            .unwrap_err();
        assert_eq!(fault.why, Refused::Unfit);
        let why = fault.reason.map(|reason| reason.code);
        let told = holds(&who, DOCS).then_some("agentDocNotForPlugins");
        assert_eq!(why, told);
    }
    assert_eq!(
        room.no(&over(mine), "reviews.propose", args),
        Refused::Missing
    );
    assert!(room.cards().is_empty());
}

#[test]
fn nothing_new_is_proposed_into_the_folder_of_assistants() {
    let room = room();
    let robots = room.assistants();

    for text in [UNO, RULE] {
        let args = json!({ "of": inside(robots), "text": text });
        for who in [all_of_it(), let_into_assistants()] {
            assert_eq!(
                room.no(&who, "reviews.propose", args.clone()),
                Refused::Unfit
            );
        }
    }
    assert!(room.cards().is_empty());
}

#[test]
fn a_memory_is_never_changed_by_a_proposal() {
    assert!(Card::of(MEMORY).is_some());
    let room = room();
    let memory = room.page_in(MEMORY, Some(room.assistants()));
    let args = change(&memory, MEMORY, &MEMORY.replace("kind", "rude"));

    assert_eq!(
        room.no(&let_into_assistants(), "reviews.propose", args),
        Refused::Unfit
    );
    assert!(room.cards().is_empty());
}

#[test]
fn a_look_at_what_waits_ends_with_what_it_told_from_and_not_with_the_rest() {
    let room = room();
    let page = room.page(UNO);
    room.lay_on(&page, UNO, DOS, 1);
    let everywhere = |all: &[&'static str]| {
        let all: Vec<_> = all.iter().map(|one| (*one, Reach::Everything)).collect();
        granted(&all)
    };
    let who = everywhere(&[READ, DOCS, PROPOSE, "tasks.read"]);
    let stands = |left: &[&'static str]| {
        let pass = pass(&who, "reviews.list");
        let desk = Desk {
            session: &room.session,
            pass: &pass,
            stopped: &|| false,
        };
        let said = desk.answered("reviews.list", &json!({})).unwrap();
        assert_eq!(said["items"].as_array().unwrap().len(), 1);
        let approved = Approved::default();
        assert!(approved.open(everywhere(left)));
        pass.stands(&approved)
    };
    assert!(stands(&[READ, DOCS, PROPOSE]));
    assert!(!stands(&[READ, PROPOSE, "tasks.read"]));
    assert!(!stands(&[DOCS, PROPOSE, "tasks.read"]));
}
