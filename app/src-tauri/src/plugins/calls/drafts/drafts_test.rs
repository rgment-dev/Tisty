use std::sync::Mutex;

use jiff::Timestamp;
use tisty_core::api::documents::entries::By as Cut;
use tisty_core::api::documents::{docs, policy};
use tisty_core::api::programs::held_drafts::{By, HeldDrafts, Holding, Landing, Sent};
use tisty_core::event::DocAdd;
use tisty_core::model::Kept;
use tisty_core::{Op, Paths};
use tisty_markdown::diagrams::{Place, Seek, sought_in};
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;
use crate::housed::Housed;
use crate::plugins::asking::writing::drafted::Said;
use crate::plugins::asking::writing::{self, Hand};
use crate::plugins::door::pass::testing::passing;
use crate::plugins::kept::drafts::{key_of, left_behind, purged, times, turned};
use crate::plugins::kept::synced::whose;
use crate::plugins::kept::talked;
use crate::viewing::Paper;
use crate::{Session, held};

const BODY: &str = "# Notes\n\none\n\n<pre>\na\n\n\n\nb\n</pre>\n\ntwo\n";
const BOARD: &str = "# Board\n\n```board\none\n```\n\ntext\n\n```board\ntwo\n```\n";

struct Room {
    session: Housed<Mutex<Session>>,
    drafts: HeldDrafts,
    saves: Mutex<()>,
}

fn paths_of(session: &Mutex<Session>) -> Paths {
    held(session).paths.clone()
}

fn room() -> Room {
    let session = Housed::new(|at| {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        let mut session = Session::at(paths).unwrap();
        session.locale = Some("en-US".to_owned());
        Mutex::new(session)
    });
    let drafts = HeldDrafts::at(&paths_of(&session));
    Room {
        session,
        drafts,
        saves: Mutex::default(),
    }
}

fn plugin(id: &str, provenance: Provenance, granted: &[&str]) -> Installed {
    let grant = |id: &&str| Grant {
        id: (*id).to_owned(),
        required: false,
        reach: Reach::Everything,
        within: None,
    };
    let mut granted: Vec<Grant> = granted.iter().map(grant).collect();
    let diary = granted.iter().find(|one| one.id == DOCS).cloned();
    granted.extend(diary.map(|one| Grant {
        reach: Reach::Diary,
        ..one
    }));
    Installed {
        id: id.to_owned(),
        name: id.to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: Default::default(),
        linked: Vec::new(),
        stated: Default::default(),
    }
}

fn scribe() -> Installed {
    plugin("scribe", Provenance::Loose, &[DOCS, "docs.read"])
}

fn official() -> Installed {
    let mut who = plugin(
        "diary",
        Provenance::ReviewedToChangeTisty,
        &[DOCS, "docs.read"],
    );
    who.granted.push(Grant {
        id: "docs.private".to_owned(),
        required: false,
        reach: Reach::Type("diary".to_owned()),
        within: None,
    });
    who.declared.clone_from(&who.granted);
    who
}

fn drawer() -> Installed {
    plugin("scribe", Provenance::Loose, &["ui.blocks", BLOCKS])
}

/// Shows blocks and was never let write them by itself.
fn shower() -> Installed {
    plugin("scribe", Provenance::Loose, &["ui.blocks"])
}

type Answer = Result<Value, Refused>;

impl Room {
    fn doc(&self, body: &str) -> String {
        let mut now = held(&self.session);
        let (root, device) = (now.paths.docs(), now.config.device_id.clone());
        let made = docs::create(&root, &device, body).unwrap();
        let d = DocAdd {
            step_of: None,
            wrote: None,
            guest: false,
            sown: false,
            made: None,
            by: None,
            said: None,
            file: made.id.clone(),
            order: made.id.clone(),
            folder: None,
            page_of: None,
            task_of: None,
            edited: None,
            born_open: false,
        };
        let id = Ulid::generate();
        now.commit(Op::DocAdd { id, d }).unwrap();
        made.id
    }

    fn body(&self, doc: &str) -> String {
        docs::read(&paths_of(&self.session).docs(), doc).unwrap()
    }

    fn print(&self, doc: &str) -> String {
        docs::print_of_text(&self.body(doc))
    }

    fn else_writes(&self, doc: &str, body: &str) {
        let since = Some(self.print(doc));
        let (doc, body) = (doc.to_owned(), body.to_owned());
        let saved = crate::answers::laying::saved(&self.session, doc, body, None, since, None);
        assert!(saved.is_ok(), "{:?}", saved.err());
    }

    /// Tisty starts again: only what is on the disk is there.
    fn again(&mut self) {
        self.drafts = HeldDrafts::at(&paths_of(&self.session));
    }

    fn at<T>(&self, who: &Installed, page: Page<'_>, run: impl FnOnce(&Desk<'_>) -> T) -> T {
        let hand = page.hand.map(|kind| HandAt {
            kind: kind.to_owned(),
            doc: page.shown.map(str::to_owned),
        });
        run(&Desk {
            kept: Keeping {
                session: &self.session,
                drafts: &self.drafts,
                saves: &self.saves,
                key: key_of(&whose(who)),
            },
            pass: &passing(who),
            writer: page.name,
            hand: hand.as_ref(),
            chosen: &|_| true,
            stopped: &|| false,
            blocks: match page.block {
                None => Blocks::None,
                Some((doc, nth)) => Blocks::Open(Box::new(self.fenced(doc, nth))),
            },
        })
    }

    fn call(&self, who: &Installed, page: Page<'_>, name: &str, args: Value) -> Answer {
        let answered = self.at(who, page, |desk| desk.answered(name, &args));
        answered.map(|(value, _)| value).map_err(|fault| fault.why)
    }

    fn closes(&self, who: &Installed, page: &str) -> Vec<Did> {
        let left = self.drafts.closed(|one| one == page);
        self.at(who, Page::gone(), |desk| {
            let desk = Desk {
                blocks: Blocks::Any,
                kept: desk.kept.clone(),
                ..*desk
            };
            desk.closed(left.iter().map(|(_, id)| id.as_str()))
        })
    }

    fn begins(&self, who: &Installed) {
        self.at(who, Page::gone(), |desk| {
            let desk = Desk {
                blocks: Blocks::Any,
                kept: desk.kept.clone(),
                ..*desk
            };
            let left = desk.kept.left(&who.id).unwrap();
            desk.closed(left.iter().map(|one| one.id.as_str()));
        });
    }

    fn fenced(&self, doc: &str, nth: usize) -> Fenced {
        let body = self.body(doc);
        let found = sought_in(&body, Seek::Fence("board"));
        let one = &found[nth];
        Fenced {
            paper: Paper {
                id: String::new(),
                file: doc.to_owned(),
                title: String::new(),
                place: String::new(),
            },
            place: Place {
                at: one.at.start,
                nth,
            },
            was: one.source.clone(),
            knew: body.as_str().into(),
            language: "board".to_owned(),
            plugin: "scribe".to_owned(),
        }
    }

    fn items(&self, who: &Installed, page: Page<'_>) -> Vec<Value> {
        let all = self.call(who, page, "drafts.get", said!({})).unwrap();
        all["items"].as_array().unwrap().clone()
    }

    fn texts(&self, who: &Installed) -> Vec<String> {
        let items = self.items(who, Page::one("asks"));
        let text = |one: &Value| one["text"].as_str().unwrap().to_owned();
        items.iter().map(text).collect()
    }

    /// The document of a kind, once there is one.
    fn of_kind(&self, kind: &str) -> Option<String> {
        let now = held(&self.session);
        let root = now.paths.docs();
        let of = |kept: &&Kept| policy::class_unread(&now.state, kept) == kind;
        let all = now.state.papers().filter(of);
        let bodies: Vec<String> = all
            .filter_map(|one| docs::read(&root, &one.file).ok())
            .collect();
        (!bodies.is_empty()).then(|| bodies.join("\n"))
    }
}

#[derive(Clone, Copy)]
struct Page<'a> {
    name: &'a str,
    hand: Option<&'a str>,
    shown: Option<&'a str>,
    block: Option<(&'a str, usize)>,
}

impl<'a> Page<'a> {
    fn one(name: &'a str) -> Self {
        Self {
            name,
            hand: None,
            shown: None,
            block: None,
        }
    }

    fn gone() -> Self {
        Self::one("")
    }

    fn over(name: &'a str, doc: &'a str, nth: usize) -> Self {
        Self {
            block: Some((doc, nth)),
            ..Self::one(name)
        }
    }
}

fn of(doc: &str) -> Value {
    said!({ "of": { "doc": doc } })
}

fn holding(to: Value, print: Option<&str>) -> Value {
    let mut args = said!({ "to": to, "text": "words\n" });
    if let Some(print) = print {
        args["print"] = print.into();
    }
    args
}

#[test]
fn what_a_page_left_is_gone_on_with_by_the_next_and_saved_once() {
    let room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let (first, next) = (Page::one("first"), Page::one("next"));
    let hold = |page, args| room.call(&who, page, "drafts.hold", args).unwrap();
    let text = BODY.replace("one", "one, and more");
    let one = hold(
        first,
        said!({ "to": of(&doc), "text": text, "print": room.print(&doc) }),
    );
    assert_eq!(one["state"], "same");
    assert_eq!(one["to"], of(&doc));

    let left = room.items(&who, next);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["text"], text.as_str());
    let more = text.replace("two", "two, and the end");
    let same = hold(
        next,
        said!({ "to": of(&doc), "text": more, "draft": left[0]["draft"] }),
    );
    assert_eq!(same["draft"], one["draft"]);
    assert_eq!(room.texts(&who), [more.as_str()]);
    assert_eq!(room.body(&doc), BODY);

    let named = said!({ "draft": one["draft"] });
    let saved = room.call(&who, next, "drafts.save", named.clone()).unwrap();
    assert_eq!(room.body(&doc), more);
    let done = said!({
        "answer": "done", "things": [{ "doc": doc }], "print": room.print(&doc), "review": null,
    });
    assert_eq!(saved, done);
    assert!(room.texts(&who).is_empty());
    // Said again, as by a page that did not hear the first answer, it is not written again.
    let again = room.call(&who, next, "drafts.save", named.clone()).unwrap();
    assert_eq!(again, done);
    assert_eq!(room.body(&doc), more);
    assert!(room.call(&who, next, "drafts.drop", named).is_ok());
}

#[test]
fn what_somebody_else_wrote_meanwhile_stays_byte_by_byte() {
    let room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let page = Page::one("page");
    let args = said!({
        "to": of(&doc), "text": BODY.replace("two", "two, mine"), "print": room.print(&doc),
    });
    let one = room.call(&who, page, "drafts.hold", args).unwrap();
    room.else_writes(&doc, &BODY.replace("one", "one, theirs"));
    assert_eq!(room.items(&who, page)[0]["state"], "changed");

    let named = said!({ "draft": one["draft"] });
    let saved = room.call(&who, page, "drafts.save", named).unwrap();

    assert_eq!(saved["answer"], "done");
    let both = BODY
        .replace("one", "one, theirs")
        .replace("two", "two, mine");
    assert_eq!(room.body(&doc), both);
}

#[test]
fn what_does_not_fit_waits_with_nothing_written_and_nothing_lost() {
    let mut room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let page = Page::one("page");
    let mine = BODY.replace("one", "mine");
    let theirs = BODY.replace("one", "theirs");
    let args = said!({ "to": of(&doc), "text": mine, "print": room.print(&doc) });
    let one = room.call(&who, page, "drafts.hold", args).unwrap();
    room.else_writes(&doc, &theirs);

    let named = said!({ "draft": one["draft"] });
    let waits = said!({ "answer": "waiting", "things": [], "print": null, "review": null });
    for _ in 0..2 {
        let saved = room.call(&who, page, "drafts.save", named.clone());
        assert_eq!(saved.unwrap(), waits);
        assert_eq!(room.body(&doc), theirs);
        assert_eq!(room.texts(&who), [mine.as_str()]);
    }
    assert!(room.closes(&who, "page").is_empty());
    room.again();
    room.begins(&who);
    assert_eq!(room.body(&doc), theirs);
    assert_eq!(room.texts(&who), [mine.as_str()]);

    // The person goes on from what is there now, and it goes in.
    let args = said!({
        "to": of(&doc), "text": theirs.replace("theirs", "both"), "print": room.print(&doc),
        "draft": one["draft"],
    });
    let next = room.call(&who, page, "drafts.hold", args).unwrap();
    let named = said!({ "draft": next["draft"] });
    room.call(&who, page, "drafts.save", named).unwrap();
    assert_eq!(room.body(&doc), BODY.replace("one", "both"));
}

#[test]
fn each_place_needs_its_own_permission_in_all_four_calls() {
    let room = room();
    let doc = room.doc(BOARD);
    let page = Page::over("page", &doc, 0);
    let places = [
        (DOCS, of(&doc), Some(room.print(&doc))),
        (BLOCKS, said!({ "block": "open" }), None),
        (
            "docs.add",
            said!({ "kind": "ideas", "title": "Ideas" }),
            None,
        ),
    ];
    let all = plugin(
        "scribe",
        Provenance::Loose,
        &["ui.blocks", DOCS, BLOCKS, "docs.add", "docs.read"],
    );
    for (needs, to, print) in &places {
        let args = holding(to.clone(), print.as_deref());
        let one = room.call(&all, page, "drafts.hold", args.clone()).unwrap();
        for granted in [DOCS, BLOCKS, "docs.add", "ui.blocks"] {
            let who = plugin("scribe", Provenance::Loose, &[granted, "docs.read"]);
            let opens = granted == *needs
                || (*needs == "docs.add" && granted == DOCS)
                || (*needs == BLOCKS && granted == "ui.blocks");
            // One that waits for its piece opens nothing yet, whoever holds it.
            let may = opens && tisty_plugin::bridge::holds(&who, granted);
            let got = room.items(&who, page);
            let named = |one_of: &&Value| one_of["draft"] == one["draft"];
            assert_eq!(got.iter().any(|one| named(&one)), may, "{needs} {granted}");
            if may {
                continue;
            }
            let held = room.call(&who, page, "drafts.hold", args.clone());
            assert!(matches!(held, Err(Refused::Denied)), "{needs} {granted}");
            for (_, to, print) in &places {
                let mut stolen = holding(to.clone(), print.as_deref());
                stolen["draft"] = one["draft"].clone();
                let held = room.call(&who, page, "drafts.hold", stolen);
                assert!(held.is_err(), "{needs} {granted} {to}");
            }
            let named = said!({ "draft": one["draft"] });
            for name in ["drafts.save", "drafts.drop"] {
                let done = room.call(&who, page, name, named.clone());
                assert_eq!(done, Err(Refused::Missing), "{needs} {granted} {name}");
            }
        }
        let named = said!({ "draft": one["draft"] });
        room.call(&all, page, "drafts.drop", named).unwrap();
    }
    assert_eq!(room.body(&doc), BOARD);
}

#[test]
fn a_document_out_of_reach_is_told_as_one_that_is_not_there() {
    let room = room();
    let doc = room.doc(BODY);
    let mut who = scribe();
    let page = Page::one("page");
    let args = said!({ "to": of(&doc), "text": "mine\n", "print": room.print(&doc) });
    let one = room.call(&who, page, "drafts.hold", args.clone()).unwrap();
    who.granted.truncate(1);
    who.granted[0].reach = Reach::Folder(Ulid::generate().to_string());

    assert_eq!(
        room.call(&who, page, "drafts.hold", args),
        Err(Refused::Missing)
    );
    let named = said!({ "draft": one["draft"] });
    for name in ["drafts.save", "drafts.drop"] {
        assert_eq!(
            room.call(&who, page, name, named.clone()),
            Err(Refused::Missing)
        );
    }
    assert!(room.texts(&who).is_empty());
    assert_eq!(room.texts(&scribe()), ["mine\n"]);
}

#[test]
fn what_cannot_be_held_is_refused_by_what_is_wrong_with_it() {
    let room = room();
    let doc = room.doc(BODY);
    let page = Page::one("page");
    let refused = |args: Value| {
        let held = room.at(&scribe(), page, |desk| desk.answered("drafts.hold", &args));
        held.map(|_| ()).unwrap_err()
    };
    let field = |args: Value| {
        let fault = refused(args);
        assert_eq!(fault.why, Refused::Invalid);
        fault.data.unwrap()["field"].as_str().unwrap().to_owned()
    };
    let print = room.print(&doc);
    assert_eq!(field(said!({ "to": of(&doc), "text": "mine" })), "print");
    let bell = said!({ "to": of(&doc), "text": "a\u{7}", "print": print });
    assert_eq!(field(bell), "text");
    let both = said!({ "to": of(&doc), "text": "mine", "print": print, "was": BODY });
    assert_eq!(field(both), "was");
    assert_eq!(
        field(said!({ "to": { "kind": "none" }, "text": "mine" })),
        "kind"
    );
    assert_eq!(
        field(said!({ "to": { "kind": "ideas" }, "text": "mine" })),
        "title"
    );
    let task = said!({ "of": { "task": Ulid::generate().to_string() } });
    assert_eq!(field(said!({ "to": task, "text": "mine" })), "to");
    let long = said!({ "to": of(&doc), "text": "é".repeat(LONGEST_HELD + 1), "print": print });
    assert_eq!(refused(long).why, Refused::TooBig);
    let most = said!({ "to": of(&doc), "text": "é".repeat(LONGEST_HELD), "print": print });
    assert!(room.call(&scribe(), page, "drafts.hold", most).is_ok());
    assert_eq!(room.body(&doc), BODY);
}

#[test]
fn who_kept_the_words_and_not_their_print_says_the_words() {
    let room = room();
    let doc = room.doc(BODY);
    let page = Page::one("page");
    room.else_writes(&doc, &BODY.replace("one", "one, theirs"));
    let args = said!({ "to": of(&doc), "text": BODY.replace("two", "mine"), "was": BODY });
    let one = room.call(&scribe(), page, "drafts.hold", args).unwrap();
    assert_eq!(one["state"], "changed");
    let named = said!({ "draft": one["draft"] });
    room.call(&scribe(), page, "drafts.save", named).unwrap();

    let both = BODY.replace("one", "one, theirs").replace("two", "mine");
    assert_eq!(room.body(&doc), both);
}

#[test]
fn a_document_that_changed_before_the_first_word_is_still_put_together() {
    let room = room();
    let doc = room.doc(BODY);
    let print = room.print(&doc);
    let append = said!({ "id": doc, "text": "from a plugin" });
    let method = tisty_plugin::bridge::Method::DocsAppend;
    let hand = Hand::default();
    writing::testing::call(&room.session, &scribe(), method, &append, &hand, &|| false).unwrap();
    let args = said!({ "to": of(&doc), "text": BODY.replace("one", "mine"), "print": print });
    let page = Page::one("page");
    let one = room.call(&scribe(), page, "drafts.hold", args).unwrap();
    let named = said!({ "draft": one["draft"] });
    let saved = room.call(&scribe(), page, "drafts.save", named).unwrap();

    assert_eq!(saved["answer"], "done");
    let body = room.body(&doc);
    assert!(
        body.contains("mine") && body.contains("from a plugin"),
        "{body}"
    );
}

#[test]
fn only_what_was_to_be_saved_goes_in_when_its_page_closes() {
    let room = room();
    let who = scribe();
    for (says, saves) in [("save", true), ("keep", false), ("ask", false)] {
        let doc = room.doc(BODY);
        let text = BODY.replace("one", says);
        let args = said!({
            "to": of(&doc), "text": text, "print": room.print(&doc), "whenClosed": says,
        });
        let one = room
            .call(&who, Page::one("page"), "drafts.hold", args)
            .unwrap();
        assert_eq!(one["whenClosed"], says);

        assert_eq!(
            room.closes(&who, "page").len(),
            usize::from(saves),
            "{says}"
        );
        assert_eq!(room.body(&doc) == text, saves, "{says}");
        assert_eq!(room.texts(&who).contains(&text), !saves, "{says}");
    }
}

#[test]
fn what_tisty_was_cut_before_saving_goes_in_at_the_next_start_and_only_once() {
    let mut room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let page = Page::one("page");
    let text = BODY.replace("one", "mine");
    let args = said!({ "to": of(&doc), "text": text, "print": room.print(&doc) });
    room.call(&who, page, "drafts.hold", args).unwrap();
    let new = said!({ "to": { "kind": "diary" }, "text": "Slept well\n\nand long" });
    room.call(&who, page, "drafts.hold", new).unwrap();

    for _ in 0..2 {
        room.again();
        room.begins(&who);
        assert_eq!(room.body(&doc), text);
        assert_eq!(
            room.of_kind("diary").unwrap().matches("Slept well").count(),
            1
        );
        assert!(room.texts(&who).is_empty());
    }
}

#[test]
fn a_new_entry_cut_right_after_it_was_written_is_not_written_twice() {
    for kind in ["diary", "ideas"] {
        for note in [false, true] {
            if note && kind == "ideas" {
                continue;
            }
            let mut room = room();
            let who = scribe();
            let page = Page::one("page");
            let to = match kind {
                "ideas" => said!({ "kind": kind, "title": "Ideas" }),
                _ => said!({ "kind": kind, "note": note }),
            };
            // It says so once already, in an entry of its own.
            for _ in 0..2 {
                let args = said!({ "to": to, "text": "Slept well\n\nand long" });
                let one = room.call(&who, page, "drafts.hold", args).unwrap();
                let named = said!({ "draft": one["draft"] });
                let kept = room
                    .drafts
                    .one(&key_of(&whose(&who)), one["draft"].as_str().unwrap());
                assert!(room.call(&who, page, "drafts.save", named).is_ok());
                room.again();
                let mut kept = kept.unwrap();
                let body = room.of_kind(kind).unwrap();
                let was = body.matches("Slept well").count();
                kept.sent = None;
                let holding = Holding {
                    draft: None,
                    to: &kept.to,
                    text: &kept.text,
                    print: None,
                    base: None,
                    closed: kept.closed,
                    whole: false,
                    by: kept.by.clone(),
                };
                let at = Timestamp::now();
                let held = room
                    .drafts
                    .hold(&key_of(&whose(&who)), "page", holding, at)
                    .unwrap();
                let had = times(&body, kind, &kept.text);
                let out = |had: usize| Sent {
                    text: kept.text.clone(),
                    doc: String::new(),
                    print: String::new(),
                    to: kept.to.clone(),
                    had,
                    at: None,
                    over: None,
                };
                assert!(had >= was, "{kind}");
                let sending = |out| {
                    room.drafts
                        .sending(&key_of(&whose(&who)), &held.draft.id, out)
                };
                sending(out(had - had / was)).unwrap();
                room.again();
                room.begins(&who);
                assert_eq!(room.of_kind(kind).unwrap(), body, "{kind} {note}");
                assert!(room.texts(&who).is_empty(), "{kind} {note}");
            }
        }
    }
}

#[test]
fn words_that_were_there_before_do_not_pass_for_the_ones_that_never_went_in() {
    let mut room = room();
    let who = scribe();
    let page = Page::one("page");
    let args = said!({ "to": { "kind": "ideas", "title": "Ideas" }, "text": "again" });
    let one = room.call(&who, page, "drafts.hold", args.clone()).unwrap();
    let named = said!({ "draft": one["draft"] });
    room.call(&who, page, "drafts.save", named).unwrap();
    let body = room.of_kind("ideas").unwrap();
    let two = room
        .call(&who, Page::one("other"), "drafts.hold", args)
        .unwrap();
    let id = two["draft"].as_str().unwrap();
    let kept = room.drafts.one(&key_of(&whose(&who)), id).unwrap();
    let out = Sent {
        text: kept.text.clone(),
        doc: String::new(),
        print: docs::print_of_text(&body),
        to: kept.to.clone(),
        had: times(&body, "ideas", &kept.text),
        at: None,
        over: None,
    };
    room.drafts.sending(&key_of(&whose(&who)), id, out).unwrap();
    room.again();
    room.begins(&who);

    assert_eq!(room.of_kind("ideas").unwrap().matches("again").count(), 2);
    assert!(room.texts(&who).is_empty());
}

#[test]
fn nothing_is_written_of_a_new_entry_with_no_words() {
    let room = room();
    let page = Page::one("page");
    let args = said!({ "to": { "kind": "diary" }, "text": " \n" });
    let one = room.call(&scribe(), page, "drafts.hold", args).unwrap();
    let named = said!({ "draft": one["draft"] });
    let saved = room.call(&scribe(), page, "drafts.save", named).unwrap();

    assert_eq!(saved["things"], said!([]));
    assert!(room.of_kind("diary").is_none());
}

fn told_of(room: &Room, who: &Installed, holds: &[(&str, Option<&str>)]) -> bool {
    let mut draft = Value::Null;
    for (text, hand) in holds {
        let page = Page {
            hand: *hand,
            ..Page::one("page")
        };
        let mut args = said!({ "to": { "kind": "diary" }, "text": text });
        if !draft.is_null() {
            args["draft"] = draft;
        }
        draft = room.call(who, page, "drafts.hold", args).unwrap()["draft"].clone();
    }
    match room.closes(who, "page").as_slice() {
        [Did::Written(written)] => written.told,
        _ => panic!("it was not saved"),
    }
}

#[test]
fn it_goes_in_as_the_persons_only_when_every_word_came_from_their_hand() {
    let typed = Some("diary");
    let who = official();
    assert!(!told_of(&room(), &who, &[("a", typed), ("a b", typed)]));
    assert!(told_of(&room(), &who, &[("a", None), ("a b", typed)]));
    assert!(told_of(
        &room(),
        &who,
        &[("a", typed), ("a b", None), ("a b c", typed)]
    ));
    assert!(told_of(&room(), &who, &[("a", Some("ideas"))]));
    // Said again as it was, with no hand behind, it is still what the person typed.
    assert!(!told_of(&room(), &who, &[("a", typed), ("a", None)]));
    // Whoever's plugin it is.
    assert!(!told_of(&room(), &scribe(), &[("a", typed)]));
    assert!(told_of(&room(), &scribe(), &[("a", None)]));
}

#[test]
fn what_an_agent_may_have_said_is_marked_even_once_the_plugin_talks_no_more() {
    let room = room();
    let who = official();
    let to = To::New {
        kind: "diary".to_owned(),
        title: None,
        note: false,
        fields: Default::default(),
    };
    let said = Holding {
        draft: None,
        to: &to,
        text: "a",
        print: None,
        base: None,
        closed: held_drafts::WhenClosed::Save,
        whole: false,
        by: By {
            hand: Some("diary".to_owned()),
            shown: Some("month".to_owned()),
            talks: true,
        },
    };
    let at = Timestamp::now();
    let kept = room
        .drafts
        .hold(&key_of(&whose(&who)), "page", said, at)
        .unwrap();
    let hand = room.at(&who, Page::gone(), |desk| desk.hand_of(&kept.draft));

    assert!(!talked::converses(&who));
    assert!(hand.talked && hand.chosen);
    assert_eq!(hand.sheet.as_deref(), Some("diary"));
    assert_eq!(hand.doc.as_deref(), Some("month"));
}

#[test]
fn held_in_a_sheet_the_words_are_the_persons_only_in_the_document_it_shows() {
    const NOTED: &str = "---\nview: notes\n---\n\n# Notes\n\n> [!IDEA]\n> One\n";
    let told = |sees: &[&str]| {
        let room = room();
        let docs = [room.doc(NOTED), room.doc(NOTED)];
        let mut draft = Value::Null;
        for (nth, seen) in sees.iter().enumerate() {
            let page = Page {
                hand: Some("ideas"),
                shown: Some(if *seen == "it" { &docs[0] } else { &docs[1] }),
                ..Page::one("page")
            };
            let text = NOTED.replace("One", &format!("One{}", "!".repeat(nth + 1)));
            let mut args = said!({ "to": of(&docs[0]), "text": text });
            match draft.is_null() {
                true => args["print"] = said!(room.print(&docs[0])),
                false => args["draft"] = draft,
            }
            draft = room.call(&official(), page, "drafts.hold", args).unwrap()["draft"].clone();
        }
        match room.closes(&official(), "page").as_slice() {
            [Did::Written(written)] => written.told,
            _ => panic!("it was not saved"),
        }
    };
    assert!(!told(&["it"]));
    assert!(!told(&["it", "it"]));
    assert!(told(&["another"]));
    assert!(told(&["it", "another"]));
    assert!(told(&["another", "it"]));
}

#[test]
fn a_block_is_held_for_its_own_window_and_goes_in_alone() {
    let room = room();
    let who = drawer();
    let doc = room.doc(BOARD);
    let (first, second) = (Page::over("first", &doc, 0), Page::over("second", &doc, 1));
    let args = said!({ "to": { "block": "open" }, "text": "changed\n" });
    let one = room
        .call(&who, second, "drafts.hold", args.clone())
        .unwrap();
    assert_eq!(one["to"], said!({ "block": "open" }));
    assert_eq!(room.items(&who, second).len(), 1);
    assert!(room.items(&who, first).is_empty());
    assert!(room.items(&who, Page::one("view")).is_empty());
    let named = said!({ "draft": one["draft"] });
    let elsewhere = room.call(&who, first, "drafts.save", named.clone());
    assert_eq!(elsewhere, Err(Refused::Missing));
    let no_window = room.call(&who, Page::one("view"), "drafts.hold", args);
    assert_eq!(no_window, Err(Refused::Missing));

    let saved = room.call(&who, second, "drafts.save", named).unwrap();
    assert_eq!(saved["answer"], "done");
    assert_eq!(saved["things"], said!([{ "doc": doc }]));
    assert_eq!(room.body(&doc), BOARD.replace("two", "changed"));
    assert!(room.items(&who, second).is_empty());
}

#[test]
fn a_block_is_held_and_let_go_of_by_who_may_only_show_it_and_never_written() {
    let room = room();
    let who = shower();
    let doc = room.doc(BOARD);
    let (first, second) = (Page::over("first", &doc, 0), Page::over("second", &doc, 1));
    let args = said!({ "to": { "block": "open" }, "text": "mine\n" });
    let one = room
        .call(&who, second, "drafts.hold", args.clone())
        .unwrap();
    assert_eq!(room.items(&who, second)[0]["text"], "mine\n");
    let named = said!({ "draft": one["draft"] });
    for page in [first, Page::one("view")] {
        assert!(room.items(&who, page).is_empty());
        for name in ["drafts.save", "drafts.drop"] {
            let done = room.call(&who, page, name, named.clone());
            assert_eq!(done, Err(Refused::Missing), "{name}");
        }
    }

    let saved = room.call(&who, second, "drafts.save", named.clone());
    assert_eq!(saved, Err(Refused::Denied));
    assert_eq!(room.items(&who, second)[0]["text"], "mine\n");
    assert!(room.closes(&who, "second").is_empty());
    room.begins(&who);
    assert_eq!(room.body(&doc), BOARD);
    assert_eq!(room.items(&who, second)[0]["text"], "mine\n");

    room.call(&who, second, "drafts.drop", named).unwrap();
    assert!(room.items(&who, second).is_empty());
}

#[test]
fn the_person_is_asked_about_a_block_its_plugin_may_not_write() {
    for (who, said, does) in [
        (shower(), None, "ask"),
        (shower(), Some("save"), "ask"),
        (shower(), Some("ask"), "ask"),
        (shower(), Some("keep"), "keep"),
        (drawer(), None, "save"),
    ] {
        let room = room();
        let doc = room.doc(BOARD);
        let page = Page::over("page", &doc, 1);
        let mut args = said!({ "to": { "block": "open" }, "text": "mine\n" });
        if let Some(said) = said {
            args["whenClosed"] = said.into();
        }
        let one = room.call(&who, page, "drafts.hold", args).unwrap();
        assert_eq!(one["whenClosed"], does, "{said:?}");

        // Closed without saving, once asked: what they were asked about goes, and nothing else.
        room.drafts.unwanted(|one| one == "page").unwrap();
        let left = room.items(&who, page).len();
        assert_eq!(left, usize::from(does != "ask"), "{said:?}");
        assert_eq!(room.body(&doc), BOARD);
    }
}

#[test]
fn a_permission_that_comes_or_goes_loses_nothing_held_of_a_block() {
    let room = room();
    let (all, less) = (drawer(), shower());
    let doc = room.doc(BOARD);
    let page = Page::over("page", &doc, 1);
    let hold = |who: &Installed, text: &str, from: Option<&Value>| {
        let mut args = said!({ "to": { "block": "open" }, "text": text });
        if let Some(from) = from {
            args["draft"] = from["draft"].clone();
            args["print"] = from["print"].clone();
        }
        room.call(who, page, "drafts.hold", args).unwrap()
    };
    let one = hold(&all, "mi\n", None);
    assert!(room.closes(&less, "page").is_empty());
    let left = &room.items(&less, page)[0];
    assert_eq!(left["text"], "mi\n");

    let more = hold(&less, "mine\n", Some(left));
    assert_eq!(more["draft"], one["draft"]);
    assert_eq!(more["whenClosed"], "ask");
    assert_eq!(room.items(&all, page)[0]["text"], "mine\n");
    let again = hold(&all, "mine\n", Some(left));
    assert_eq!(again["whenClosed"], "save");
    assert_eq!(room.closes(&all, "page").len(), 1);
    assert_eq!(room.body(&doc), BOARD.replace("two", "mine"));
}

#[test]
fn a_block_somebody_else_changed_waits_whole() {
    let room = room();
    let who = drawer();
    let doc = room.doc(BOARD);
    let page = Page::over("page", &doc, 1);
    let args = said!({ "to": { "block": "open" }, "text": "mine\n" });
    let one = room.call(&who, page, "drafts.hold", args).unwrap();
    let theirs = BOARD.replace("two", "theirs");
    room.else_writes(&doc, &theirs);
    let named = said!({ "draft": one["draft"] });

    let saved = room.call(&who, page, "drafts.save", named).unwrap();
    assert_eq!(saved["answer"], "waiting");
    assert_eq!(room.body(&doc), theirs);
    assert_eq!(room.items(&who, page)[0]["text"], "mine\n");
}

#[test]
fn a_block_goes_in_once_its_window_is_gone_wherever_it_was_moved() {
    let room = room();
    let who = drawer();
    let doc = room.doc(BOARD);
    let page = Page::over("page", &doc, 1);
    let args = said!({ "to": { "block": "open" }, "text": "mine\n" });
    room.call(&who, page, "drafts.hold", args).unwrap();
    room.else_writes(&doc, &format!("```board\nzero\n```\n\n{BOARD}"));

    assert_eq!(room.closes(&who, "page").len(), 1);
    let moved = format!("```board\nzero\n```\n\n{BOARD}").replace("two", "mine");
    assert_eq!(room.body(&doc), moved);
}

fn open_in<'a>(desk: &'a Desk<'_>) -> &'a Fenced {
    match &desk.blocks {
        Blocks::Open(open) => open,
        _ => panic!("no block open"),
    }
}

/// The person says yes to these words for the block of that page.
fn accepts(room: &Room, who: &Installed, page: Page<'_>, now: &str) {
    let (doc, nth) = page.block.unwrap();
    let was = room.fenced(doc, nth).was;
    let says = room.at(who, page, |desk| {
        desk.kept.accepting(open_in(desk), now, || {
            room.else_writes(
                doc,
                &room.body(doc).replacen(was.trim_end(), now.trim_end(), 1),
            );
            Ok(None)
        })
    });
    assert!(says.is_ok_and(|says| says.is_none()));
}

#[test]
fn what_the_person_accepted_is_never_offered_again() {
    for who in [&drawer(), &shower()] {
        let room = room();
        let doc = room.doc(BOARD);
        let page = Page::over("page", &doc, 1);
        let args = said!({ "to": { "block": "open" }, "text": "mine\n" });
        let one = room.call(who, page, "drafts.hold", args).unwrap();

        accepts(&room, who, page, "mine\n");
        assert_eq!(room.body(&doc), BOARD.replace("two", "mine"));
        assert!(room.items(who, page).is_empty());
        let named = said!({ "draft": one["draft"] });
        let done = room.call(who, page, "drafts.drop", named).unwrap();
        assert_eq!(done["answer"], "done");

        room.else_writes(&doc, &BOARD.replace("two", "theirs"));
        assert!(room.items(who, page).is_empty());
        assert!(room.closes(who, "page").is_empty());
        assert_eq!(room.body(&doc), BOARD.replace("two", "theirs"));
    }
}

#[test]
fn accepting_a_change_keeps_what_was_typed_since_and_what_is_of_another_block() {
    for who in [&drawer(), &shower()] {
        let room = room();
        let doc = room.doc(BOARD);
        let (first, second) = (Page::over("first", &doc, 0), Page::over("second", &doc, 1));
        let hold = |page, text: &str| {
            let args = said!({ "to": { "block": "open" }, "text": text });
            room.call(who, page, "drafts.hold", args).unwrap();
        };
        hold(first, "mine\n");
        hold(second, "mine and more\n");

        accepts(&room, who, second, "mine\n");
        assert_eq!(room.items(who, first)[0]["text"], "mine\n");
        assert_eq!(room.items(who, second)[0]["text"], "mine and more\n");
    }
}

#[test]
fn a_change_that_did_not_get_in_leaves_its_words_held() {
    let room = room();
    let less = shower();
    let doc = room.doc(BOARD);
    let page = Page::over("page", &doc, 1);
    let args = said!({ "to": { "block": "open" }, "text": "mine\n" });
    room.call(&drawer(), page, "drafts.hold", args).unwrap();

    let theirs = || Ok(Some("theirs\n".to_owned()));
    let says = room.at(&less, page, |desk| {
        desk.kept.accepting(open_in(desk), "mine\n", theirs)
    });
    assert_eq!(says.ok().flatten().as_deref(), Some("theirs\n"));
    let shut = || Err(crate::Refusal::of("blockKept"));
    let says = room.at(&less, page, |desk| {
        desk.kept.accepting(open_in(desk), "mine\n", shut)
    });
    assert!(says.is_err());
    assert_eq!(room.items(&drawer(), page)[0]["text"], "mine\n");
}

#[test]
fn the_last_one_written_goes_last_and_a_document_brings_its_own() {
    let room = room();
    let who = plugin(
        "scribe",
        Provenance::Loose,
        &["ui.blocks", DOCS, BLOCKS, "docs.read"],
    );
    let (doc, other) = (room.doc(BOARD), room.doc(BODY));
    let page = Page::over("page", &doc, 0);
    let hold = |to: Value, print: Option<String>| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        let args = holding(to, print.as_deref());
        room.call(&who, page, "drafts.hold", args).unwrap()["draft"].clone()
    };
    let one = hold(of(&other), Some(room.print(&other)));
    let two = hold(said!({ "block": "open" }), None);
    let three = hold(of(&doc), Some(room.print(&doc)));
    let named = |of: Value| {
        let all = room.call(&who, page, "drafts.get", of).unwrap();
        let all = all["items"].as_array().unwrap().clone();
        all.iter()
            .map(|one| one["draft"].clone())
            .collect::<Vec<_>>()
    };

    assert_eq!(named(said!({})), [one, two.clone(), three.clone()]);
    assert_eq!(named(of(&doc)), [two, three]);
    let entry = said!({ "of": { "doc": doc, "entry": "0" } });
    assert!(named(entry).is_empty());
}

#[test]
fn one_installed_by_hand_never_reads_what_the_published_one_holds() {
    let room = room();
    let published = plugin(
        "scribe",
        Provenance::ReviewedToChangeTisty,
        &[DOCS, "docs.read"],
    );
    let doc = room.doc(BODY);
    let args = said!({ "to": of(&doc), "text": "mine\n", "print": room.print(&doc) });
    let one = room
        .call(&published, Page::one("page"), "drafts.hold", args)
        .unwrap();

    assert!(room.texts(&scribe()).is_empty());
    let named = said!({ "draft": one["draft"] });
    let taken = room.call(&scribe(), Page::one("page"), "drafts.drop", named);
    assert_eq!(taken, Err(Refused::Missing));
    assert_eq!(room.texts(&published), ["mine\n"]);
}

#[test]
fn a_plugin_removed_leaves_its_words_apart_and_a_document_deleted_takes_them() {
    let mut room = room();
    let who = scribe();
    let (doc, other) = (room.doc(BODY), room.doc(BODY));
    let page = Page::one("page");
    for doc in [&doc, &other] {
        let args = said!({ "to": of(doc), "text": doc, "print": room.print(doc) });
        room.call(&who, page, "drafts.hold", args).unwrap();
    }
    let paths = paths_of(&room.session);
    purged(&paths, &doc);
    assert_eq!(room.texts(&who), [other.as_str()]);
    left_behind(&paths.private(), &who.id);
    room.again();

    assert!(room.texts(&who).is_empty());
    assert_eq!(room.drafts.left().unwrap()[0].text, other);
}

#[test]
fn two_that_save_and_one_that_starts_never_wait_for_each_other() {
    let room = room();
    let doc = room.doc(BODY);
    let all: Vec<Installed> = ["scribe", "other", "third"]
        .map(|id| plugin(id, Provenance::Loose, &[DOCS, "docs.read"]))
        .into();
    std::thread::scope(|scope| {
        for who in &all {
            let (room, doc) = (&room, &doc);
            scope.spawn(move || {
                for turn in 0..15 {
                    let page = Page::one(&who.id);
                    let args = said!({
                        "to": { "kind": "ideas", "title": "Ideas" },
                        "text": format!("{} {turn} {doc}", who.id),
                    });
                    let one = room.call(who, page, "drafts.hold", args).unwrap();
                    let named = said!({ "draft": one["draft"] });
                    room.begins(who);
                    room.call(who, page, "drafts.save", named).unwrap();
                }
            });
        }
    });
    assert_eq!(room.of_kind("ideas").unwrap().matches(&doc).count(), 45);
}

const TWINS: &str = "# Board\n\n```board\none\n```\n\nfirst\n\n```board\none\n```\n\nsecond\n";

#[test]
fn of_two_blocks_that_say_the_same_only_its_own_takes_the_words() {
    let below = "\n```board\none\n```\n\nsecond\n";
    let more = format!("```board\none\n```\n\n{TWINS}");
    let less = TWINS.replace(below, "\nsecond\n");
    for closes in [false, true] {
        for (now, goes) in [
            (TWINS, true),
            (more.as_str(), false),
            (less.as_str(), false),
        ] {
            let room = room();
            let who = drawer();
            let doc = room.doc(TWINS);
            let mut opened = room.fenced(&doc, 1);
            opened.knew = TWINS.into();
            let args = said!({ "to": { "block": "open" }, "text": "mine\n" });
            let page = Page::over("page", &doc, 1);
            let one = room.call(&who, page, "drafts.hold", args).unwrap();
            if now != TWINS {
                room.else_writes(&doc, now);
            }
            if closes {
                assert_eq!(room.closes(&who, "page").len(), usize::from(goes));
            } else {
                let draft = one["draft"].as_str().unwrap();
                let blocks = Blocks::Open(Box::new(opened));
                let saved = room.at(&who, Page::one("page"), |desk| {
                    let desk = Desk {
                        blocks,
                        kept: desk.kept.clone(),
                        ..*desk
                    };
                    desk.save(draft).map(|saved| saved.settled.answer)
                });
                let waits = saved.unwrap() == Outcome::Waiting;
                assert_eq!(waits, !goes, "{now}");
            }
            let mine = "# Board\n\n```board\none\n```\n\nfirst\n\n```board\nmine\n```\n\nsecond\n";
            assert_eq!(room.body(&doc), if goes { mine } else { now });
            let kept = room.drafts.all(&key_of(&whose(&who))).unwrap();
            assert_eq!(kept.len(), usize::from(!goes), "{now}");
        }
    }
}

#[test]
fn the_same_words_in_another_block_do_not_pass_for_the_ones_that_never_went_in() {
    let room = room();
    let who = drawer();
    let doc = room.doc(BOARD);
    let page = Page::over("page", &doc, 0);
    let args = said!({ "to": { "block": "open" }, "text": "two\n" });
    room.call(&who, page, "drafts.hold", args).unwrap();
    let theirs = BOARD.replace("one", "theirs");
    room.else_writes(&doc, &theirs);
    assert!(room.closes(&who, "page").is_empty());

    assert_eq!(room.body(&doc), theirs);
    let kept = room.drafts.all(&key_of(&whose(&who))).unwrap();
    assert_eq!(kept[0].text, "two\n");
}

#[test]
fn what_is_typed_while_a_new_entry_goes_in_does_not_say_it_twice_by_itself() {
    let room = room();
    let who = scribe();
    let to = said!({ "kind": "ideas", "title": "Ideas" });
    let args = said!({ "to": to, "text": "abc" });
    let one = room
        .call(&who, Page::one("one"), "drafts.hold", args)
        .unwrap();
    let id = one["draft"].as_str().unwrap();
    let going = room.drafts.one(&key_of(&whose(&who)), id).unwrap();
    let more = said!({ "to": to, "text": "abc def", "draft": id });
    room.call(&who, Page::one("one"), "drafts.hold", more)
        .unwrap();
    let saved = room.at(&who, Page::one("two"), |desk| {
        desk.anew(
            &going,
            "ideas",
            said!({ "kind": "ideas", "title": "Ideas" }),
        )
    });
    assert!(saved.is_ok());
    assert!(room.closes(&who, "one").is_empty());

    assert_eq!(room.of_kind("ideas").unwrap().matches("abc").count(), 1);
    assert_eq!(room.texts(&who), ["abc def"]);
}

#[test]
fn what_is_typed_while_the_page_writes_its_block_itself_stays_in_one_draft() {
    let room = room();
    let who = drawer();
    let doc = room.doc(BOARD);
    let page = Page::over("page", &doc, 1);
    let hold = |text: &str, draft: Option<&Value>| {
        let mut args = said!({ "to": { "block": "open" }, "text": text, "whenClosed": "ask" });
        if let Some(draft) = draft {
            args["draft"] = draft.clone();
        }
        room.call(&who, page, "drafts.hold", args).unwrap()["draft"].clone()
    };
    let left = || -> Vec<String> {
        let all = room.items(&who, page);
        let text = |one: &Value| one["text"].as_str().unwrap().to_owned();
        all.iter().map(text).collect()
    };
    let one = hold("two\nmine\n", None);
    let one = hold("two\nmine\nlater\n", Some(&one));
    room.else_writes(&doc, &BOARD.replace("two", "two\nmine"));
    let one = hold("two\nmine\nlater on\n", Some(&one));
    assert_eq!(left(), ["two\nmine\nlater on\n"]);
    let named = said!({ "draft": one });
    room.call(&who, page, "drafts.drop", named).unwrap();
    assert!(left().is_empty(), "{:?}", left());
}

#[test]
fn a_page_that_writes_its_block_itself_saves_the_rest_and_one_written_by_somebody_else_waits() {
    for (holds_after, theirs) in [(true, false), (false, false), (true, true), (false, true)] {
        let room = room();
        let who = drawer();
        let doc = room.doc(BOARD);
        let page = Page::over("page", &doc, 1);
        let hold = |text: &str, draft: Option<&Value>| {
            let mut args = said!({ "to": { "block": "open" }, "text": text });
            if let Some(draft) = draft {
                args["draft"] = draft.clone();
            }
            room.call(&who, page, "drafts.hold", args).unwrap()["draft"].clone()
        };
        // A page may leave the last line with no end, though a block always has one.
        let one = hold("two\nmine", None);
        let one = hold("two\nmine\nlater\n", Some(&one));
        let put = if theirs { "two\ntheirs" } else { "two\nmine" };
        room.else_writes(&doc, &BOARD.replace("two", put));
        let one = match holds_after {
            true => hold("two\nmine\nlater\n", Some(&one)),
            false => one,
        };
        let saved = room.call(&who, page, "drafts.save", said!({ "draft": one }));
        let (answer, says) = match theirs {
            true => ("waiting", "two\ntheirs"),
            false => ("done", "two\nmine\nlater"),
        };
        assert_eq!(saved.unwrap()["answer"], answer, "{holds_after}");
        assert_eq!(room.body(&doc), BOARD.replace("two", says));
        assert_eq!(room.items(&who, page).len(), usize::from(theirs));
    }
}

#[test]
fn words_a_page_says_were_there_are_under_its_draft_only_if_the_block_says_them() {
    let room = room();
    let who = drawer();
    let doc = room.doc(BOARD);
    let to = said!({ "block": "open" });
    let first = said!({ "to": to, "text": "two\nleft\n" });
    let left = room.call(&who, Page::over("before", &doc, 1), "drafts.hold", first);
    let draft = left.unwrap()["draft"].clone();
    let page = Page::over("page", &doc, 1);
    room.items(&who, page);
    for text in ["two\nleft, more\n", "two\nleft\n", "two\nleft again\n"] {
        let args = said!({ "to": to, "text": text, "draft": draft, "was": "two\nleft\n" });
        let held = room.call(&who, page, "drafts.hold", args).unwrap();
        assert_eq!(held["draft"], draft);
        assert_eq!(held["state"], "same", "{text}");
    }
    let saved = room.call(&who, page, "drafts.save", said!({ "draft": draft }));
    assert_eq!(saved.unwrap()["answer"], "done");
    assert_eq!(room.body(&doc), BOARD.replace("two", "two\nleft again"));
}

#[path = "drafts_attack_test.rs"]
mod attack;
#[path = "drafts_entries_attack_test.rs"]
mod entries_attack;
#[path = "drafts_entries_test.rs"]
mod entries_held;
