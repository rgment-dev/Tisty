use tisty_core::api::documents::awaiting::{Became, Called, Name, Shelf};
use tisty_core::event::{Thing, Whose};
use tisty_plugin::calls::things::{Outcome, Settled};

use super::*;
use crate::Answer;
use crate::plugins::asking::reviews::called::{leave, waiting_at};
use crate::plugins::asking::reviews::calls::{self, CallShown, Caller};
use crate::plugins::asking::reviews::shown_to;
use crate::plugins::calls::reviews::told_to;
use crate::plugins::door::pass::LETS_IN;
use crate::plugins::door::pass::testing::passing;
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::waiting;
use tisty_plugin::record::Installed;

const PROPOSE: &str = "reviews.propose";

fn proposing(lab: &mut Lab) {
    let root = Reach::Root(Root::Agents);
    lab.record.granted.push(grant(PROPOSE, root));
}

fn waiting_rule() -> (Lab, String) {
    let (mut lab, file) = rule_applied();
    proposing(&mut lab);
    (lab, file)
}

fn goes(file: &str, to: &str) -> Value {
    json!({ "items": [fields(file, json!({ "agent": to }))] })
}

impl Lab {
    fn shelf(&self) -> Shelf {
        Shelf::of(&held(&self.lent.session).paths)
    }

    fn waits(&self) -> Vec<Called> {
        self.shelf().calls().unwrap()
    }

    fn leaves(&self, method: Method, args: &Value) -> Result<Settled, Refused> {
        leave(&self.lent.session, &passing(&self.record), method, args).map_err(|fault| fault.why)
    }

    fn left(&self, method: Method, args: &Value) -> ulid::Ulid {
        let left = self.leaves(method, args).unwrap();
        assert_eq!(left.answer, Outcome::Waiting);
        match left.review.unwrap().parse() {
            Ok(Name::Called(id)) => id,
            other => panic!("not a call: {other:?}"),
        }
    }

    fn opens(&self, id: ulid::Ulid) -> Answer<Option<CallShown>> {
        let homes = (&self.lent.homes, HERE);
        calls::asked(
            &self.lent.session,
            (LETS_IN, Caller::On(&self.record)),
            homes,
            id,
        )
    }

    fn question(&self, id: ulid::Ulid) -> Value {
        let shown = self.opens(id).unwrap().unwrap();
        assert!(shown.shut.is_none(), "{shown:?}");
        shown.question.unwrap()
    }

    fn says_yes(&self, id: ulid::Ulid, asked: &Value) -> Answer<Written> {
        let homes = (&self.lent.homes, HERE);
        let ticket = asked["ticket"].as_str().unwrap();
        calls::taken(
            &self.lent.session,
            (LETS_IN, Caller::On(&self.record)),
            homes,
            id,
            ticket,
        )
    }

    fn became(&self, id: ulid::Ulid) -> Became {
        self.shelf().became(id, &self.whose()).unwrap()
    }

    fn whose(&self) -> Whose {
        whose(&self.record)
    }

    fn makes_root(&self) {
        let mut now = held(&self.lent.session);
        let (_, ops) = crate::answers::agents_homes::root_made(&now.state);
        now.commit_all(ops).unwrap();
    }

    fn told(&self) -> usize {
        let now = held(&self.lent.session);
        shown_to(&now, &passing(&self.record)).unwrap().len()
    }

    fn rewords(&self, file: &str, more: &str) {
        self.says(file, format!("{}{more}", self.body(file)));
    }

    fn says(&self, file: &str, body: String) {
        let mut now = held(&self.lent.session);
        crate::answers::papers::written_by_hand(&mut now, file.to_owned(), body, None, None)
            .unwrap();
    }
}

#[test]
fn a_call_left_waiting_writes_nothing_until_the_yes_to_what_it_would_do_then() {
    let (lab, file) = waiting_rule();
    let (before, was) = (lab.all(), lab.body(&file));
    let id = lab.left(method(), &goes(&file, "global/rule/voice.md"));

    assert_eq!((lab.all(), lab.body(&file)), (before, was.clone()));
    assert_eq!((lab.told(), lab.became(id)), (1, Became::Waits));

    let asked = lab.question(id);
    assert_eq!(asked["does"], "words");
    assert_eq!(lab.body(&file), was);
    lab.says_yes(id, &asked).unwrap();

    assert_eq!(lab.body(&file), was.replacen("style.md\n", "voice.md\n", 1));
    assert_eq!((lab.waits().len(), lab.became(id)), (0, Became::Taken));
    assert_eq!(
        lab.says_yes(id, &asked).unwrap_err().code,
        "reviewGone",
        "a yes counts once"
    );
}

#[test]
fn only_who_may_propose_leaves_a_call_waiting_and_only_over_what_an_assistant_obeys() {
    let (lab, file) = rule_applied();
    let args = goes(&file, "global/rule/voice.md");
    assert_eq!(lab.leaves(method(), &args), Err(Refused::Denied));

    let (mut lab, _) = waiting_rule();
    lab.record = organizer(Reach::Everything);
    proposing(&mut lab);
    let plain = lab.plain_doc("# Notes\n");
    let args = json!({ "items": [fields(&plain, json!({ "title": "Mine" }))] });
    assert_eq!(lab.leaves(method(), &args), Err(Refused::Unfit));
    let other = Method::DocsUpdate;
    assert_eq!(lab.leaves(other, &json!({})), Err(Refused::Unknown));
    assert_eq!(lab.waits(), []);
}

#[test]
fn several_new_ones_are_never_left_waiting() {
    let (lab, _) = waiting_rule();
    let several =
        json!({ "items": [{ "text": VOICE }, { "text": VOICE.replace("voice", "tone") }] });
    let said = lab.leaves(Method::DocsCreate, &several);
    assert_eq!(said.map(|one| one.review), Err(Refused::Unfit));
    assert!(lab.waits().is_empty());
}

#[test]
fn what_cannot_be_done_is_told_to_the_person_and_never_to_who_left_it() {
    let (lab, file) = waiting_rule();
    let was = lab.body(&file);
    let id = lab.left(method(), &goes(&file, "nobody/rule/voice.md"));

    let shown = lab.opens(id).unwrap().unwrap();
    assert!(
        shown.question.is_none() && shown.shut.is_some(),
        "{shown:?}"
    );
    let now = held(&lab.lent.session);
    assert_eq!(
        calls::left(&now, id, "another").unwrap_err().code,
        "reviewChanged"
    );
    calls::left(&now, id, &shown.print).unwrap();
    drop(now);
    assert_eq!((lab.body(&file), lab.became(id)), (was, Became::Left));
}

#[test]
fn it_is_judged_over_what_is_there_when_it_is_opened_and_again_with_the_yes() {
    let (lab, file) = waiting_rule();
    let id = lab.left(method(), &goes(&file, "global/rule/voice.md"));
    assert!(!lab.opens(id).unwrap().unwrap().stale);
    lab.rewords(&file, "Short.\n");
    let shown = lab.opens(id).unwrap().unwrap();
    assert!(shown.stale);

    let asked = shown.question.unwrap();
    lab.rewords(&file, "Plain.\n");
    let was = lab.body(&file);
    assert_eq!(lab.says_yes(id, &asked).unwrap_err().code, "changed");
    assert_eq!((lab.body(&file), lab.became(id)), (was, Became::Waits));

    lab.says_yes(id, &lab.question(id)).unwrap();
    assert!(lab.body(&file).contains("Plain."));
}

#[test]
fn a_yes_to_another_question_is_none_to_what_waits() {
    let (lab, file) = waiting_rule();
    let id = lab.left(method(), &goes(&file, "global/rule/voice.md"));
    let was = lab.body(&file);
    let other = lab
        .sets(&[fields(&file, json!({ "agent": "global/rule/other.md" }))])
        .unwrap();
    assert_eq!(lab.says_yes(id, &other).unwrap_err().code, "reviewChanged");
    assert_eq!((lab.body(&file), lab.became(id)), (was, Became::Waits));
}

#[test]
fn out_of_its_reach_or_with_nobody_to_answer_for_it_a_call_can_only_be_left() {
    let (mut lab, file) = waiting_rule();
    let args = goes(&file, "global/rule/voice.md");
    let id = lab.left(method(), &args);
    let asked = lab.question(id);

    let homes = (&lab.lent.homes, HERE);
    for (caller, why) in [
        (Caller::Gone, "reviewByNobody"),
        (Caller::Off(&lab.record), "reviewByOff"),
    ] {
        let shown = calls::asked(&lab.lent.session, (LETS_IN, caller), homes, id);
        assert_eq!(shown.unwrap().unwrap().shut.unwrap().code, why);
        let ticket = asked["ticket"].as_str().unwrap();
        let said = calls::taken(&lab.lent.session, (LETS_IN, caller), homes, id, ticket);
        assert_eq!(said.unwrap_err().code, why);
    }

    let folder = Reach::Folder(ulid::Ulid::generate().to_string());
    let kept = std::mem::replace(
        &mut lab.record.granted,
        vec![
            grant(OPENS, folder),
            grant(PROPOSE, Reach::Root(Root::Agents)),
        ],
    );
    assert_eq!(lab.told(), 0);
    assert_eq!(lab.leaves(method(), &args), Err(Refused::Missing));
    assert!(lab.opens(id).unwrap().unwrap().shut.is_some());
    assert!(lab.says_yes(id, &asked).is_err());

    lab.record.granted = kept;
    lab.record.granted.retain(|one| one.id != PROPOSE);
    let shut = lab.opens(id).unwrap().unwrap().shut.unwrap();
    assert_eq!(shut.code, "reviewOutOfReach");
}

#[test]
fn one_that_says_so_already_is_taken_out_and_only_who_reads_it_hears_that_it_is_done() {
    for (reads, ended) in [(false, Became::Gone), (true, Became::Taken)] {
        let (mut lab, file) = waiting_rule();
        if reads {
            let docs = grant("docs.read", Reach::Root(Root::Agents));
            lab.record.granted.push(docs);
        }
        let args = goes(&file, "global/rule/voice.md");
        let id = lab.left(method(), &args);
        let meanwhile = lab.asks(method(), args).unwrap();
        lab.yes(&meanwhile).unwrap();

        assert!(lab.opens(id).unwrap().is_none());
        assert_eq!((lab.waits().len(), lab.became(id)), (0, ended));
    }
}

fn moves() -> Method {
    Method::named("docs.move").unwrap()
}

#[test]
fn a_move_nobody_pressed_for_tells_nothing_of_what_the_plugin_cannot_see() {
    let mut room = rules_room();
    let one = applied(&mut room, "style.md", "Spanish.\n");
    let other = applied(&mut room, "tone.md", "Kind.\n");
    let mut lab = organizing(room);
    proposing(&mut lab);
    let away = |file: &str| json!({ "ids": [file], "archived": true });
    let answers = |file: &str| {
        let said = lab.leaves(moves(), &away(file)).unwrap();
        (said.answer, said.things.len())
    };
    let alone = answers(&one);
    {
        let mut now = held(&lab.lent.session);
        let id_of = |now: &Session, file: &str| {
            let mut all = now.state.docs.values();
            all.find(|kept| kept.file == file).unwrap().id
        };
        let (from, to) = (id_of(&now, &one), id_of(&now, &other));
        let tied = tisty_core::event::Tongue { of: Some(from) };
        now.commit(Op::DocTongue { id: to, d: tied }).unwrap();
        now.commit(Op::DocLock { id: to }).unwrap();
    }
    assert_eq!(answers(&one), alone);
    assert_eq!(lab.leaves(moves(), &away(&other)), Err(Refused::Missing));

    let into = |at: ulid::Ulid| json!({ "ids": [one], "folder": at.to_string() });
    let folder = lab.mine();
    assert_eq!(lab.leaves(moves(), &into(folder)).unwrap().answer, alone.0);
    held(&lab.lent.session)
        .commit(Op::FolderArchive { id: folder })
        .unwrap();
    assert!(held(&lab.lent.session).state.folder_away(folder));
    for at in [folder, ulid::Ulid::generate()] {
        assert_eq!(lab.leaves(moves(), &into(at)), Err(Refused::Missing));
    }
}

#[test]
fn what_waits_goes_to_one_folder_and_only_to_one_it_reaches() {
    let (lab, file) = waiting_rule();
    let other = lab.plain_doc("# Plain\n");
    let mine = lab.mine();
    let to = |file: &str, at: &str| json!({ "id": file, "folder": at });
    let mine = mine.to_string();
    let id = lab.left(method(), &json!({ "items": [to(&file, &mine)] }));
    assert_eq!(lab.waits()[0].folder.unwrap().to_string(), mine);
    assert!(lab.shelf().take_back(id, &lab.whose()).unwrap());

    let nowhere = Ulid::generate().to_string();
    let lost = json!({ "items": [to(&file, &nowhere)] });
    assert_eq!(lab.leaves(method(), &lost), Err(Refused::Missing));
    let mut lab = lab;
    lab.record.granted.push(grant(OPENS, Reach::Everything));
    let two = json!({ "items": [to(&file, &mine), to(&other, &nowhere)] });
    assert_eq!(lab.leaves(method(), &two), Err(Refused::Unfit));
}

#[test]
fn words_written_with_a_yes_are_never_offered_twice_though_their_call_stayed() {
    let mut room = rules_room();
    let file = applied(&mut room, "style.md", "Spanish.\n");
    let mut lab = adding(room);
    proposing(&mut lab);
    let args = json!({ "id": file, "text": "And kind." });
    let id = lab.left(Method::DocsAppend, &args);
    let asked = lab.question(id);
    let was = lab.waits();
    lab.says_yes(id, &asked).unwrap();
    let written = lab.body(&file);
    assert!(written.contains("And kind."));

    // As it is when Tisty is closed right after it writes.
    let again = lab.left(Method::DocsAppend, &args);
    assert!(lab.opens(again).unwrap().unwrap().question.is_some());
    let leaves = tisty_core::api::documents::docs::print_of_text(&written);
    lab.shelf().agree_call(again, &leaves).unwrap();

    assert!(lab.opens(again).unwrap().is_none());
    assert_eq!((lab.waits().len(), lab.became(again)), (0, Became::Taken));
    assert_eq!((was.len(), lab.body(&file)), (1, written));
}

#[test]
fn a_no_that_comes_once_it_is_decided_says_so() {
    let (lab, file) = waiting_rule();
    let id = lab.left(method(), &goes(&file, "global/rule/voice.md"));
    let shown = lab.opens(id).unwrap().unwrap();
    lab.says_yes(id, &shown.question.unwrap()).unwrap();

    let now = held(&lab.lent.session);
    let late = calls::left(&now, id, &shown.print).unwrap_err();

    assert_eq!(late.code, "reviewGone");
    drop(now);
    assert_eq!(lab.became(id), Became::Taken);
}

#[test]
fn what_waits_goes_with_the_plugin_that_asked_for_it() {
    let (lab, file) = waiting_rule();
    lab.left(method(), &goes(&file, "global/rule/voice.md"));
    let paths = held(&lab.lent.session).paths.clone();
    let mut other = lab.record.clone();
    other.id = ulid::Ulid::generate().to_string();

    waiting::go_with(&paths, &other).unwrap();
    assert_eq!(lab.waits().len(), 1);
    waiting::go_with(&paths, &lab.record).unwrap();
    assert_eq!(lab.waits(), []);
}

#[test]
fn a_new_one_is_told_to_who_asked_for_it_once_the_person_makes_it() {
    let mut lab = adding(rules_room());
    proposing(&mut lab);
    let text = "---\nagent: global/rule/voice.md\n---\n# Voice\n\nKind.\n";
    let id = lab.left(Method::DocsCreate, &json!({ "text": text }));
    assert_eq!(lab.told(), 1);

    let written = lab.says_yes(id, &lab.question(id)).unwrap();

    let made = lab.shelf().made(id, &lab.whose()).unwrap().unwrap();
    let now = held(&lab.lent.session);
    assert_eq!(Some(&now.state.docs[&made].file), written.id.as_ref());
}

#[test]
fn a_new_one_waits_with_no_agents_folder_and_is_told_to_who_would_reach_all_of_it() {
    let mut lab = adding(room());
    proposing(&mut lab);
    let id = lab.left(Method::DocsCreate, &json!({ "text": VOICE }));
    let listed = |reach: Reach| {
        let mut other = organizer(reach.clone());
        other.granted = ["docs.read", "reviews.read"]
            .map(|id| grant(id, reach.clone()))
            .to_vec();
        let all = told_to(&lab.lent.session, &other, "reviews.list", &json!({})).unwrap();
        all["items"].as_array().unwrap().clone()
    };
    let elsewhere = Reach::Folder(ulid::Ulid::generate().to_string());
    assert_eq!(listed(elsewhere), Vec::<Value>::new());
    for reach in [Reach::Everything, Reach::Root(Root::Agents)] {
        let told = listed(reach);
        assert_eq!((told.len(), &told[0]["of"]), (1, &Value::Null));
    }
    assert_eq!(lab.told(), 1);

    let asked = lab.question(id);
    assert!(agents::root_of(&held(&lab.lent.session).state).is_none());
    let file = lab.says_yes(id, &asked).unwrap().id.unwrap();

    let now = held(&lab.lent.session);
    let root = agents::root_of(&now.state).unwrap();
    let mut docs = now.state.docs.values();
    let at = docs.find(|one| one.file == file).unwrap().folder.unwrap();
    assert!(agents::tree(&now.state, root).contains(&at));
}

#[test]
fn a_new_one_waiting_from_before_the_agents_folder_is_told_in_it_once_it_is_there() {
    let mut lab = adding(room());
    proposing(&mut lab);
    let other = "---\nagent: global/rule/tone.md\n---\nKind.\n";
    let [first, _] = [VOICE, other].map(|text| {
        let args = json!({ "text": text });
        lab.left(Method::DocsCreate, &args)
    });
    lab.says_yes(first, &lab.question(first)).unwrap();

    let now = held(&lab.lent.session);
    let root = agents::root_of(&now.state).map(Thing::Folder);
    assert_eq!(waiting_at(&now, root.as_ref()).unwrap().len(), 1);
    drop(now);
    assert_eq!(lab.told(), 1);
}

#[test]
fn the_person_is_told_of_a_new_one_out_of_every_folder_until_there_is_one_for_agents() {
    let mut lab = adding(room());
    proposing(&mut lab);
    let id = lab.left(Method::DocsCreate, &json!({ "text": VOICE }));
    let unfiled = || {
        let all = waiting_at(&held(&lab.lent.session), None).unwrap();
        all.iter().map(|one| one.id).collect::<Vec<_>>()
    };
    assert_eq!(unfiled(), [id]);
    lab.makes_root();
    assert_eq!(unfiled(), []);
}

#[test]
fn a_new_one_left_again_after_the_agents_folder_was_put_away_is_still_told() {
    let mut lab = adding(rules_room());
    proposing(&mut lab);
    let args = json!({ "text": VOICE });
    let id = lab.left(Method::DocsCreate, &args);
    {
        let mut now = held(&lab.lent.session);
        let root = agents::root_of(&now.state).unwrap();
        now.commit(Op::FolderArchive { id: root }).unwrap();
    }
    assert_eq!(lab.left(Method::DocsCreate, &args), id);
    assert_eq!(lab.told(), 1);
}

#[test]
fn what_the_person_chose_for_a_type_holds_before_there_is_an_agents_folder() {
    use tisty_core::api::documents::policy::{Declared, POLICY_FROM, Word};
    let mut lab = adding(room());
    proposing(&mut lab);
    let text = "---\nagent: global/rule/voice.md\nkind: scribe/board\n---\n# Voice\n";
    lab.left(Method::DocsCreate, &json!({ "text": text }));
    let mut other = organizer(Reach::Everything);
    other.id = "another-one".to_owned();
    other.granted = ["docs.read", "reviews.read"]
        .map(|id| grant(id, Reach::Everything))
        .to_vec();
    let told = || {
        shown_to(&held(&lab.lent.session), &passing(&other))
            .unwrap()
            .len()
    };
    assert_eq!(told(), 1);
    let said = Declared {
        kind: "scribe/board".to_owned(),
        d: Word::from(json!({ "plugins": "hidden" })),
    };
    let by = held(&lab.lent.session).store.device().clone();
    let at = POLICY_FROM + jiff::SignedDuration::from_hours(1);
    let chosen = tisty_core::event::Event::new(by, at, Op::DocPolicy(said));
    std::sync::Arc::make_mut(&mut held(&lab.lent.session).state).apply(&chosen);
    assert_eq!(told(), 0);
}

#[test]
fn who_would_not_reach_the_agents_folder_leaves_nothing_waiting_before_there_is_one() {
    let mut lab = adding(room());
    proposing(&mut lab);
    lab.record.granted.retain(|one| one.id != "docs.add");
    let elsewhere = Reach::Folder(ulid::Ulid::generate().to_string());
    lab.record.granted.push(grant("docs.add", elsewhere));
    let left = lab.leaves(Method::DocsCreate, &json!({ "text": VOICE }));
    assert_eq!(left, Err(Refused::Missing));
    assert_eq!(lab.waits(), []);
}

#[test]
fn a_new_one_says_its_type_and_a_reserved_one_waits_out_of_the_sight_of_others() {
    let mut lab = adding(rules_room());
    proposing(&mut lab);
    let reads = ["docs.read", "reviews.read"].map(|id| grant(id, Reach::Everything));
    lab.record.granted.extend(reads.clone());
    lab.record.id = "scribe".to_owned();
    let mut other = organizer(Reach::Everything);
    other.id = "another-one".to_owned();
    other.granted = reads.to_vec();
    let kind = |who: &Installed, id: ulid::Ulid| {
        let all = told_to(&lab.lent.session, who, "reviews.list", &json!({})).unwrap();
        let mut items = all["items"].as_array().unwrap().iter();
        let name = Name::Called(id).to_string();
        let one = items.find(|one| one["review"] == name.as_str());
        one.map(|one| one["docKind"].as_str().unwrap().to_owned())
    };
    let left = |more: &str, name: &str| {
        let text = format!("---\nagent: global/rule/{name}.md\n{more}\n---\n# Voice\n");
        lab.left(Method::DocsCreate, &json!({ "text": text }))
    };
    let board = left("kind: scribe/board", "voice");
    let diary = left("diary: on", "days");

    assert_eq!(kind(&lab.record, board).as_deref(), Some("scribe/board"));
    assert_eq!(kind(&other, board).as_deref(), Some("doc"));
    assert_eq!(kind(&lab.record, diary).as_deref(), Some("diary"));
    assert_eq!(kind(&other, diary), None);

    let args = json!({ "fields": true });
    let all = told_to(&lab.lent.session, &lab.record, "reviews.list", &args).unwrap();
    let mut items = all["items"].as_array().unwrap().iter();
    let name = Name::Called(board).to_string();
    let one = items.find(|one| one["review"] == name.as_str()).unwrap();
    assert_eq!(one["fields"]["agent"], "global/rule/voice.md");
    assert_eq!(one["fields"]["kind"], "scribe/board");
}

#[test]
fn a_call_that_waits_tells_its_headers_to_nobody_who_reads_no_documents() {
    let mut lab = adding(rules_room());
    proposing(&mut lab);
    lab.record.granted.retain(|one| one.id != "docs.read");
    let text = "---\nagent: global/rule/voice.md\n---\n# Voice\n";
    let id = lab.left(Method::DocsCreate, &json!({ "text": text }));

    let args = json!({ "fields": true });
    let all = told_to(&lab.lent.session, &lab.record, "reviews.list", &args).unwrap();

    let one = &all["items"][0];
    assert_eq!(one["review"], Name::Called(id).to_string());
    assert_eq!(one["fields"], Value::Null);
}

fn notes(lab: &Lab, id: ulid::Ulid) -> Vec<String> {
    let all = told_to(&lab.lent.session, &lab.record, "reviews.list", &json!({})).unwrap();
    let mut items = all["items"].as_array().unwrap().iter();
    let name = Name::Called(id).to_string();
    let one = items.find(|one| one["review"] == name.as_str()).unwrap();
    serde_json::from_value(one["notes"].clone()).unwrap()
}

#[test]
fn one_over_several_is_told_as_stale_whichever_of_them_changed() {
    let mut room = rules_room();
    let first = applied(&mut room, "style.md", "Spanish.\n");
    let second = applied(&mut room, "tone.md", "Kind.\n");
    let mut lab = organizing(room);
    proposing(&mut lab);
    let docs = grant("docs.read", Reach::Root(Root::Agents));
    lab.record.granted.push(docs);
    let both = json!({ "items": [
        fields(&first, json!({ "agent": "global/rule/voice.md" })),
        fields(&second, json!({ "agent": "global/rule/sound.md" })),
    ] });
    let id = lab.left(method(), &both);
    let was = notes(&lab, id);

    for file in [&first, &second] {
        let before = lab.body(file);
        lab.says(file, format!("{before}More."));
        assert_eq!(notes(&lab, id).len(), was.len() + 1, "{file}");
        lab.says(file, before);
        assert_eq!(notes(&lab, id), was, "{file}");
    }
}

#[test]
fn a_new_one_that_runs_is_told_as_one_that_runs() {
    let mut lab = adding(rules_room());
    proposing(&mut lab);
    let left = |text: &str| notes(&lab, lab.left(Method::DocsCreate, &json!({ "text": text })));
    let when = Trigger {
        event: Event::BeforeTool,
        tools: Tools::Shell,
        timeout: 20,
        agents: vec!["claude-code".to_owned()],
    };
    let hook = hook_doc("guard.sh", None, &when, "true\n").unwrap();
    let rule = "---\nagent: global/rule/voice.md\n---\n```sh\ntrue\n```\n";

    let (runs, obeyed) = (left(&hook), left(rule));

    assert_eq!((runs.len(), obeyed.len()), (1, 1));
    assert_ne!(runs, obeyed);
    assert!(!runs[0].is_empty() && !obeyed[0].is_empty());
}
