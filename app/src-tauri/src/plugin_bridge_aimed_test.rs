use std::collections::BTreeMap;

use super::*;
use serde_json::json;
use tisty_core::Op;
use tisty_core::event::{DeviceId, DocAdd, Event, Said};
use tisty_plugin::bridge::{LOCKED, PRIVATE, READ};
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

const BODY: &str = "# Día\n\nñ — [web](https://a.example/x) y [doc](tisty:doc/dev_a-9).\n";
const WEB: &str = "https://a.example/x";

fn apply(state: &mut State, op: Op) {
    let at = "2026-12-01T00:00:00Z".parse().unwrap();
    state.apply(&Event::new(DeviceId("dev_a".into()), at, op));
}

struct Room {
    docs: tempfile::TempDir,
    state: State,
}

impl Room {
    fn new() -> Self {
        Self {
            docs: tempfile::tempdir().unwrap(),
            state: State::default(),
        }
    }

    fn doc(&mut self, said: Option<Said>) -> (Ulid, String) {
        let id = Ulid::generate();
        let file = format!("dev_a-{}", self.state.docs.len() + 1);
        std::fs::write(self.docs.path().join(format!("{file}.md")), BODY).unwrap();
        let d = DocAdd {
            file: file.clone(),
            order: "a0".into(),
            said,
            ..DocAdd::default()
        };
        apply(&mut self.state, Op::DocAdd { id, d });
        (id, file)
    }

    fn ask(&self, who: &Installed, args: Value) -> Result<String, Refused> {
        match aimed(&self.state, self.docs.path(), who, None, &args) {
            Ok(Aimed::To(to)) => Ok(to),
            Ok(widget) => panic!("{widget:?}"),
            Err(fault) => Err(fault.why),
        }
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
        id: "kanban-board".to_owned(),
        name: "Kanban".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Listed,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

fn everything(ids: &[&str]) -> Installed {
    holding(ids.iter().map(|id| grant(id, Reach::Everything)).collect())
}

fn reader() -> Installed {
    everything(&[READ, OPENS])
}

fn at(written: &str) -> usize {
    BODY.find(written).unwrap()
}

fn args(file: &str, link: usize) -> Value {
    json!({"id": file, "print": print_of_text(BODY), "link": link})
}

fn lacked(room: &Room, who: &Installed, args: &Value) -> Value {
    let fault = aimed(&room.state, room.docs.path(), who, None, args).unwrap_err();
    fault.data.unwrap()["lacks"]["permission"].clone()
}

#[test]
fn a_link_of_a_document_within_reach_is_told_by_the_byte_it_starts_at() {
    let mut room = Room::new();
    let (_, file) = room.doc(None);
    let ask = |written| room.ask(&reader(), args(&file, at(written)));

    assert_eq!(ask("[web]").as_deref(), Ok(WEB));
    assert_eq!(ask("[doc]").as_deref(), Ok("tisty:doc/dev_a-9"));
}

#[test]
fn a_private_type_alone_opens_the_links_of_what_it_reads() {
    let mut room = Room::new();
    let diary = Said {
        diary: true,
        ..Said::default()
    };
    let (_, book) = room.doc(Some(diary));
    let (_, plain) = room.doc(None);
    let who = holding(vec![
        grant(PRIVATE, Reach::Type("diary".to_owned())),
        grant(OPENS, Reach::Everything),
    ]);

    assert_eq!(room.ask(&who, args(&book, at("[web]"))).as_deref(), Ok(WEB));
    assert_eq!(
        room.ask(&who, args(&plain, at("[web]"))),
        Err(Refused::Missing)
    );
    assert_eq!(
        room.ask(&reader(), args(&book, at("[web]"))),
        Err(Refused::Missing)
    );
}

#[test]
fn it_takes_both_reading_the_document_and_opening() {
    let mut room = Room::new();
    let (_, file) = room.doc(None);
    let asked = args(&file, at("[web]"));

    assert_eq!(lacked(&room, &everything(&[READ]), &asked), OPENS);
    assert_eq!(lacked(&room, &everything(&[OPENS]), &asked), READ);
}

#[test]
fn a_document_out_of_reach_or_unknown_is_missing() {
    let mut room = Room::new();
    let (_, file) = room.doc(None);
    let elsewhere = holding(vec![
        grant(READ, Reach::Folder(Ulid::generate().to_string())),
        grant(OPENS, Reach::Everything),
    ]);

    assert_eq!(
        room.ask(&elsewhere, args(&file, at("[web]"))),
        Err(Refused::Missing)
    );
    assert_eq!(
        room.ask(&reader(), args("dev_a-404", at("[web]"))),
        Err(Refused::Missing)
    );
}

#[test]
fn a_locked_or_archived_document_needs_leave_to_see_it() {
    let shut: [fn(Ulid) -> Op; 2] = [|id| Op::DocLock { id }, |id| Op::DocArchive { id }];
    for put_away in shut {
        let mut room = Room::new();
        let (id, file) = room.doc(None);
        apply(&mut room.state, put_away(id));
        let asked = args(&file, at("[web]"));

        assert_eq!(room.ask(&reader(), asked.clone()), Err(Refused::Missing));
        assert_eq!(
            room.ask(&everything(&[READ, OPENS, LOCKED]), asked)
                .as_deref(),
            Ok(WEB)
        );
    }
}

#[test]
fn a_number_given_for_other_words_is_refused_as_changed() {
    let mut room = Room::new();
    let (_, file) = room.doc(None);
    let asked = json!({"id": file, "print": print_of_text("other words"), "link": at("[web]")});

    assert_eq!(room.ask(&reader(), asked), Err(Refused::Changed));
}

#[test]
fn a_number_where_no_link_starts_is_missing() {
    let mut room = Room::new();
    let (_, file) = room.doc(None);
    let inside_a_character = at("ñ") + 1;

    for link in [
        0,
        inside_a_character,
        at("[web]") + 1,
        BODY.len(),
        u32::MAX as usize,
    ] {
        assert_eq!(
            room.ask(&reader(), args(&file, link)),
            Err(Refused::Missing),
            "{link}"
        );
    }
}

#[test]
fn arguments_that_are_not_what_it_takes_are_invalid() {
    let mut room = Room::new();
    let (_, file) = room.doc(None);
    let print = print_of_text(BODY);

    for bad in [
        json!(null),
        json!({}),
        json!({"print": print, "link": 0}),
        json!({"id": file, "link": 0}),
        json!({"id": file, "print": print}),
        json!({"id": file, "print": print, "link": 0, "to": WEB}),
        json!({"id": file, "print": print, "link": -1}),
        json!({"id": file, "print": print, "link": 1.5}),
        json!({"id": file, "print": print, "link": "0"}),
        json!({"id": file, "print": print, "link": u64::from(u32::MAX) + 1}),
    ] {
        assert_eq!(
            room.ask(&reader(), bad.clone()),
            Err(Refused::Invalid),
            "{bad}"
        );
    }
}

#[test]
fn the_card_of_a_widget_is_told_by_the_words_of_its_fence() {
    let mut room = Room::new();
    let (_, file) = room.doc(None);
    let body = "# Día\n\n```widget\n{\"kind\":\"clock\"}\n```\n";
    std::fs::write(room.docs.path().join(format!("{file}.md")), body).unwrap();
    let from = body.find("```widget").unwrap();
    let asked = |link: usize| {
        let args = json!({"id": file, "print": print_of_text(body), "link": link});
        aimed(&room.state, room.docs.path(), &reader(), None, &args).map_err(|fault| fault.why)
    };

    let said = asked(from).unwrap();

    assert_eq!(
        serde_json::to_value(&said).unwrap(),
        json!({"widget": "{\"kind\":\"clock\"}\n"})
    );
    assert_eq!(asked(from + 1), Err(Refused::Missing));
}

#[test]
fn an_address_is_told_to_the_window_as_where_it_goes() {
    assert_eq!(
        serde_json::to_value(Aimed::To(WEB.to_owned())).unwrap(),
        json!({"to": WEB})
    );
}

#[test]
fn what_a_page_was_drawn_is_shown_only_while_the_document_cites_it_and_the_plugin_reads_it() {
    const TO: &str = "tisty:doc/dev_a-9";
    let mut room = Room::new();
    let (_, file) = room.doc(None);
    let shows = |room: &Room, who: &Installed, to: &str| {
        still_cites(&room.state, room.docs.path(), who, None, (&file, to))
            .map_err(|fault| fault.why)
    };
    let who = everything(&[READ]);

    assert_eq!(shows(&room, &who, TO), Ok(()));
    assert_eq!(
        shows(&room, &who, "tisty:doc/dev_a-8"),
        Err(Refused::Missing)
    );
    assert_eq!(
        shows(&room, &everything(&[OPENS]), TO),
        Err(Refused::Denied)
    );

    std::fs::write(room.docs.path().join(format!("{file}.md")), "# Día\n").unwrap();
    assert_eq!(shows(&room, &who, TO), Err(Refused::Missing));
}

#[test]
fn a_private_type_alone_shows_what_its_documents_cite_and_no_other() {
    let mut room = Room::new();
    let diary = Said {
        diary: true,
        ..Said::default()
    };
    let (_, book) = room.doc(Some(diary));
    let (_, plain) = room.doc(None);
    let who = holding(vec![grant(PRIVATE, Reach::Type("diary".to_owned()))]);
    let shows = |file: &str| {
        let link = (file, "tisty:doc/dev_a-9");
        still_cites(&room.state, room.docs.path(), &who, None, link).map_err(|fault| fault.why)
    };

    assert_eq!(shows(&book), Ok(()));
    assert_eq!(shows(&plain), Err(Refused::Missing));
}

#[test]
fn where_a_link_leads_and_who_wrote_it_are_told_of_one_reading() {
    let mut room = Room::new();
    let (_, file) = room.doc(None);
    let readings = std::cell::Cell::new(0);
    let changing = |_: &str| {
        readings.set(readings.get() + 1);
        Ok(match readings.get() {
            1 => BODY.to_owned(),
            _ => BODY.replace(WEB, "https://b.example/y"),
        })
    };

    let ask = args(&file, at("[web]"));
    let said = led(&room.state, &reader(), &ask, &changing).unwrap_or_else(|_| panic!());

    assert_eq!(readings.get(), 1);
    assert!(matches!(said.to, Aimed::To(to) if to == WEB));
    assert_eq!(
        (said.kept.file.as_str(), said.whole.as_str()),
        (file.as_str(), BODY)
    );
}

fn kept() -> Kept {
    let mut room = Room::new();
    let (id, _) = room.doc(None);
    let mut kept = room.state.docs[&id].clone();
    kept.print = Some(print_of_text(BODY));
    kept.hands.clear();
    kept
}

fn theirs(kept: &Kept) -> bool {
    by_the_person(
        kept,
        BODY,
        &|hand| matches!(hand, Hand::Sheet(id) if id == "diary"),
    )
}

#[test]
fn a_document_that_may_hold_what_an_agent_told_a_plugin_is_not_the_persons() {
    let mut kept = kept();
    kept.hands.insert(Hand::Sheet("diary".to_owned()));
    assert!(theirs(&kept));
    kept.talked = true;
    assert!(!theirs(&kept));
}

#[test]
fn only_a_document_nobody_else_wrote_in_is_the_persons() {
    assert!(theirs(&kept()));
    let sheet = |id: &str| Hand::Sheet(id.to_owned());
    let mut typed = kept();
    typed.hands.insert(sheet("diary"));
    assert!(theirs(&typed));

    for hand in [
        Hand::Assistant,
        Hand::Earlier,
        Hand::Unknown,
        Hand::Mirror("skills".to_owned()),
        Hand::Plugin("diary".to_owned()),
        Hand::Plugin("kanban-board".to_owned()),
        sheet("kanban-board"),
    ] {
        let mut one = typed.clone();
        one.hands.insert(hand.clone());
        assert!(!theirs(&one), "{hand:?}");
    }
}

#[test]
fn a_document_changed_on_the_disk_of_another_or_of_a_task_is_nobodys() {
    let changes: [fn(&mut Kept); 5] = [
        |one| one.print = None,
        |one| one.print = Some(print_of_text("other words")),
        |one| one.guest = true,
        |one| one.task_of = Some(Ulid::generate()),
        |one| one.step_of = Some(Ulid::generate()),
    ];
    for (n, change) in changes.into_iter().enumerate() {
        let mut one = kept();
        change(&mut one);
        assert!(!theirs(&one), "{n}");
    }
}

#[test]
fn a_site_is_let_through_for_good_only_from_a_document_the_plugin_never_wrote_in() {
    let room = tempfile::tempdir().unwrap();
    plugin_sites::keep(room.path(), "one", "a.example").unwrap();
    let to = Url::parse(WEB).unwrap();
    let shown = |id: &str, stands, talks| {
        to_show(room.path(), id, (&to, stands), talks).map(|one| one.link().unwrap())
    };
    assert!(shown("one", Stands::InADocument, false).is_none());
    let other = shown("two", Stands::InADocument, false).unwrap();
    assert_eq!(
        (other.site.as_deref(), other.own_words),
        (Some("a.example"), false)
    );

    for (stands, talks) in [
        (Stands::InADocument, true),
        (Stands::ItMayHaveWritten, false),
        (Stands::ItMayHaveWritten, true),
        (Stands::InItsText, false),
        (Stands::InItsText, true),
    ] {
        for id in ["one", "two"] {
            let seen = shown(id, stands, talks).unwrap();
            let own_words = stands == Stands::InItsText;
            assert_eq!(
                (seen.site, seen.own_words),
                (None, own_words),
                "{id} {stands:?}"
            );
        }
    }
}

#[test]
fn a_document_may_hold_words_of_a_plugin_it_wrote_in_and_so_may_the_page_of_a_task() {
    let mut one = kept();
    assert_eq!(Stands::of(&one, "kanban-board"), Stands::InADocument);
    for hand in [
        Hand::Plugin("other-board".to_owned()),
        Hand::Sheet("other-board".to_owned()),
        Hand::Assistant,
    ] {
        one.hands.insert(hand);
    }
    assert_eq!(Stands::of(&one, "kanban-board"), Stands::InADocument);
    for hand in [
        Hand::Plugin("kanban-board".to_owned()),
        Hand::Sheet("kanban-board".to_owned()),
    ] {
        let mut its = one.clone();
        its.hands.insert(hand);
        assert_eq!(Stands::of(&its, "kanban-board"), Stands::ItMayHaveWritten);
    }
    let pages: [fn(&mut Kept); 2] = [
        |one| one.task_of = Some(Ulid::generate()),
        |one| one.step_of = Some(Ulid::generate()),
    ];
    for of_a_task in pages {
        let mut page = kept();
        of_a_task(&mut page);
        assert_eq!(Stands::of(&page, "kanban-board"), Stands::ItMayHaveWritten);
    }
}

#[test]
fn a_site_let_through_opens_its_plain_pages_and_shows_every_other() {
    let room = tempfile::tempdir().unwrap();
    let passes = |id: &str, to: &str| let_through(room.path(), id, &Url::parse(to).unwrap(), false);
    assert!(!passes("one", WEB));
    plugin_sites::keep(room.path(), "one", "a.example").unwrap();

    assert!(passes("one", WEB));
    let key = concat!("https://a.example/", "sk_live_", "abc123def456ghi789jkl");
    for to in [
        "https://a.example/x?what=read",
        "https://a.example/x#read",
        "https://read.a.example/x",
        "https://a.example.evil.example/x",
        key,
    ] {
        assert!(!passes("one", to), "{to}");
    }
    assert!(!passes("two", WEB));
}
