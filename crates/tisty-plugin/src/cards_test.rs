use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::*;
use crate::locale;
use crate::manifest::{self, Manifest};
use crate::package::Package;
use crate::record::Grant;
use crate::trust::Provenance;

fn asking(id: &str) -> Value {
    json!({"id": id, "why": "It shows them.", "required": true})
}

fn reading(more: Value) -> Value {
    let mut all = asking("docs.read");
    all.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    all
}

fn card(id: &str) -> Value {
    json!({"id": id, "title": "Agents", "root": "agents", "entry": "card.html"})
}

fn written(permissions: &[Value], cards: &[Value]) -> Vec<u8> {
    json!({
        "id": "notebook", "name": "Notebook", "version": "1.0.0", "api": crate::api::newest().to_string(),
        "description": "A notebook.",
        "author": {"name": "Ana", "url": "https://example.com"},
        "repository": "https://example.com/notebook", "license": "MIT", "tisty": ">=1.0.0",
        "platforms": ["windows"], "permissions": permissions,
        "contributes": {"cards": cards},
    })
    .to_string()
    .into_bytes()
}

fn read_with(permissions: &[Value], cards: &[Value]) -> Result<Manifest, Refusal> {
    manifest::read(&written(permissions, cards))
}

fn over_agents() -> Vec<Value> {
    vec![asking(PERMISSION), reading(json!({"root": "agents"}))]
}

fn why(read: Result<Manifest, Refusal>) -> &'static str {
    match read {
        Err(Refusal::BadContribution {
            kind: "cards", why, ..
        }) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_card_over_the_agents_folder_is_read_and_its_page_is_one_tisty_opens() {
    let read = read_with(&over_agents(), &[card("agent")]).unwrap();

    let one = &read.contributes.cards[0];
    assert_eq!(
        (one.id.as_str(), one.title.as_str(), one.root),
        ("agent", "Agents", Stands::Agents)
    );
    assert!(!read.contributes.is_empty());
    assert!(read.contributes.entries().contains("card.html"));
}

#[test]
fn a_card_says_what_stands_around_its_document() {
    let plain = &read_with(&over_agents(), &[card("agent")]).unwrap();
    let one = &plain.contributes.cards[0];
    assert_eq!((one.panel, one.hides.len()), (Panel::Hidden, 0));

    let mut said = card("agent");
    said["panel"] = json!("shown");
    said["hides"] = json!(["move"]);
    let read = read_with(&over_agents(), &[said.clone()]).unwrap();
    let one = &read.contributes.cards[0];
    assert_eq!(
        (one.panel, one.hides.as_slice()),
        (Panel::Shown, &[DocOption::Move][..])
    );

    said["hides"] = json!(["delete"]);
    assert!(matches!(
        read_with(&over_agents(), &[said]),
        Err(Refusal::Unreadable(_))
    ));
}

#[test]
fn a_card_says_what_it_draws_so_tisty_does_not_draw_it_too() {
    let plain = &read_with(&over_agents(), &[card("agent")]).unwrap();
    assert!(plain.contributes.cards[0].shows.is_empty());

    let mut said = card("agent");
    said["shows"] = json!(["proposal"]);
    let read = read_with(&over_agents(), &[said.clone()]).unwrap();
    assert_eq!(read.contributes.cards[0].shows, [Shows::Proposal]);

    said["shows"] = json!(["draft"]);
    assert!(matches!(
        read_with(&over_agents(), &[said]),
        Err(Refusal::Unreadable(_))
    ));
}

#[test]
fn a_card_says_whether_its_document_opens_to_be_read() {
    let mut said = card("agent");
    let read = read_with(&over_agents(), &[said.clone()]).unwrap();
    assert!(!read.contributes.cards[0].reading);

    said["reading"] = json!(true);
    let read = read_with(&over_agents(), &[said.clone()]).unwrap();
    assert!(read.contributes.cards[0].reading);

    said["reading"] = json!("yes");
    assert!(matches!(
        read_with(&over_agents(), &[said]),
        Err(Refusal::Unreadable(_))
    ));
}

#[test]
fn a_card_needs_its_permission_and_to_read_the_folder_it_stands_in() {
    let whole = [asking(PERMISSION), asking("docs.read")];
    assert!(read_with(&whole, &[card("agent")]).is_ok());

    assert_eq!(
        read_with(&over_agents()[1..], &[card("agent")]),
        Err(Refusal::ContributionUnasked {
            kind: "cards",
            permission: PERMISSION
        })
    );
    let unread = "it stands in a folder the plugin does not ask to read";
    assert_eq!(
        why(read_with(&[asking(PERMISSION)], &[card("agent")])),
        unread
    );
    let elsewhere = [asking(PERMISSION), reading(json!({"folder": "Recipes"}))];
    assert_eq!(why(read_with(&elsewhere, &[card("agent")])), unread);
}

#[test]
fn a_card_stands_only_in_a_folder_tisty_knows_and_one_to_each() {
    let mut other = card("agent");
    other["root"] = json!("recipes");
    assert_eq!(
        why(read_with(&over_agents(), &[other])),
        "its root is not a folder Tisty itself knows"
    );
    assert_eq!(
        why(read_with(&over_agents(), &[card("agent"), card("second")])),
        "its folder already has a card"
    );
}

#[test]
fn a_card_with_a_page_a_title_or_a_field_it_may_not_have_is_refused() {
    for (field, value) in [
        ("entry", json!("../card.html")),
        ("entry", json!("card.js")),
        ("title", json!(" ")),
        ("title", json!("Approved\u{202e}")),
        ("id", json!("Not An Id")),
    ] {
        let mut one = card("agent");
        one[field] = value.clone();
        assert!(
            matches!(
                read_with(&over_agents(), &[one]),
                Err(Refusal::BadContribution { kind: "cards", .. })
            ),
            "{field}: {value}"
        );
    }
    let mut more = card("agent");
    more["folder"] = json!("Recipes");
    assert!(matches!(
        read_with(&over_agents(), &[more]),
        Err(Refusal::Unreadable(_))
    ));
}

#[test]
fn its_title_is_said_in_each_language_and_only_of_a_card_it_adds() {
    let read = |said: &str| {
        let manifest = written(&over_agents(), &[card("agent")]);
        let package = Package::from_contents(BTreeMap::from([
            ("manifest.json".to_owned(), manifest.clone()),
            ("locales/es.json".to_owned(), said.as_bytes().to_vec()),
        ]))
        .unwrap();
        locale::read(&manifest::read(&manifest).unwrap(), &package)
    };

    let said = read(r#"{"cards":{"agent":"Agentes"}}"#).unwrap();
    assert_eq!(said["es"].cards["agent"], "Agentes");
    assert!(matches!(
        read(r#"{"cards":{"other":"Agentes"}}"#),
        Err(Refusal::BadLocale { .. })
    ));
}

#[test]
fn a_card_shows_only_while_the_person_leaves_it_on() {
    let holding = |granted: Vec<Grant>| Installed {
        id: "notebook".to_owned(),
        name: "Notebook".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Loose,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: crate::runs::Stated::default(),
    };
    let granted = Grant {
        id: PERMISSION.to_owned(),
        required: true,
        reach: crate::manifest::Reach::Everything,
        within: None,
    };

    assert!(may_show(&holding(vec![granted])));
    assert!(!may_show(&holding(Vec::new())));
}

fn asks_ahead(permissions: &[Value], ahead: Value) -> Result<Manifest, Refusal> {
    let mut one = card("agent");
    one["ahead"] = ahead;
    read_with(permissions, &[one])
}

#[test]
fn any_card_asks_ahead_for_what_it_reads_of_its_document() {
    let ahead = json!([{"method": "docs.get"}, {"method": "agents.get"}]);
    let reads = [
        asking(PERMISSION),
        asking("docs.read"),
        asking("agents.read"),
    ];

    let read = asks_ahead(&reads, ahead.clone()).unwrap();
    let said = serde_json::to_value(&read.contributes.cards[0]).unwrap();
    assert_eq!(said["ahead"], ahead);

    let none = read_with(&reads, &[card("agent")]).unwrap();
    assert_eq!(
        serde_json::to_value(&none.contributes.cards[0]).unwrap(),
        card("agent")
    );
}

#[test]
fn what_a_card_asks_ahead_wrong_is_said() {
    for (ahead, said) in [
        (
            json!([{"method": "docs.list"}]),
            "it asks ahead for a call that cannot be made ahead",
        ),
        (
            json!([{"method": "docs.update"}]),
            "it asks ahead for a call that cannot be made ahead",
        ),
        (
            json!([{"method": "agents.get"}]),
            "it asks ahead for a call whose permission it does not ask for",
        ),
        (
            json!([{"method": "docs.get", "args": {"id": "other.md"}}]),
            "it gives arguments to a call it asks ahead, and Tisty gives its document",
        ),
        (
            json!([{"method": "docs.get"}, {"method": "docs.get"}]),
            "it asks ahead for the same call twice",
        ),
        (
            json!([{"method": "a"}, {"method": "b"}, {"method": "c"}, {"method": "d"}]),
            "it asks ahead for too many calls",
        ),
    ] {
        assert_eq!(why(asks_ahead(&over_agents(), ahead)), said);
    }
}

#[test]
fn every_call_a_card_makes_ahead_is_a_read_that_takes_only_its_document() {
    for (name, fits) in AHEAD {
        assert!(crate::bridge::Method::named(name).is_some(), "{name}");
        let (_, does) = name.split_once('.').expect(name);
        assert!(
            does.starts_with("get") || does.starts_with("list"),
            "{name}"
        );
        let its_document = Value::Object(of_its_document(name));
        assert!(fits(&its_document).is_ok(), "{name}");
        assert!(its_document.to_string().contains("a-document.md"), "{name}");
    }
}

#[test]
fn a_card_asks_ahead_for_its_mirrors_and_reviews_with_any_permission_that_opens_them() {
    let refused = "it asks ahead for a call whose permission it does not ask for";
    for (method, opens) in [
        ("mirror.list", ["mirror.in", "mirror.out"]),
        ("reviews.list", ["reviews.propose", "reviews.read"]),
    ] {
        let ahead = json!([{"method": method}]);
        for one in opens {
            let asked = [over_agents(), vec![asking(one)]].concat();
            let read = asks_ahead(&asked, ahead.clone());
            assert!(read.is_ok(), "{method} {one}: {read:?}");
        }
        assert_eq!(why(asks_ahead(&over_agents(), ahead)), refused);
    }
}

#[test]
fn a_card_of_the_folders_the_person_gives_asks_to_read_none_of_them() {
    let mut given = card("client");
    given["root"] = json!("chosen");
    let read = read_with(&[asking(PERMISSION)], &[given.clone()]).unwrap();
    assert_eq!(read.contributes.cards[0].root, Stands::Chosen);

    let both = read_with(&over_agents(), &[card("agent"), given]).unwrap();
    assert_eq!(both.contributes.cards.len(), 2);
}

fn over(kind: Value) -> Value {
    let mut said = card("recipe");
    said["root"] = json!("type");
    said["kind"] = kind;
    said
}

#[test]
fn a_card_over_a_type_of_document_says_which_and_there_is_one_to_each() {
    let permissions = [asking(PERMISSION)];
    let read = read_with(&permissions, &[over(json!("diary"))]).unwrap();
    let one = &read.contributes.cards[0];
    assert_eq!(
        (one.root, one.kind.as_deref()),
        (Stands::Type, Some("diary"))
    );

    let mut other = over(json!("cookbook/recipe"));
    other["id"] = json!("other");
    let both = [over(json!("diary")), other.clone()];
    assert_eq!(
        read_with(&permissions, &both)
            .unwrap()
            .contributes
            .cards
            .len(),
        2
    );
    other["kind"] = json!("diary");
    let twice = [over(json!("diary")), other];
    assert_eq!(
        why(read_with(&permissions, &twice)),
        "its type already has a card"
    );
}

#[test]
fn a_card_over_a_type_said_wrong_is_refused() {
    let mut named = card("client");
    named["root"] = json!("chosen");
    named["kind"] = json!("diary");
    for (said, reason) in [
        (over(Value::Null), "it says no type of document in kind"),
        (
            over(json!("folder:agents")),
            "its kind is not the name of a type",
        ),
        (
            over(json!("notebook/recipe")),
            "it is over a type the plugin does not declare",
        ),
        (named, "only a card whose root is type says a kind"),
    ] {
        assert_eq!(why(read_with(&[asking(PERMISSION)], &[said])), reason);
    }
}

#[test]
fn a_card_over_a_type_of_document_changes_nothing_around_it() {
    for (field, value) in [
        ("panel", json!("shown")),
        ("hides", json!(["move"])),
        ("shows", json!(["proposal"])),
        ("reading", json!(true)),
    ] {
        let mut said = over(json!("diary"));
        said[field] = value;
        assert_eq!(
            why(read_with(&[asking(PERMISSION)], &[said])),
            "it changes more than its card over a type of document",
            "{field}"
        );
    }
}

#[test]
fn a_card_of_a_folder_of_the_persons_changes_nothing_around_it() {
    for (field, value) in [
        ("panel", json!("shown")),
        ("hides", json!(["move"])),
        ("shows", json!(["proposal"])),
        ("reading", json!(true)),
    ] {
        let mut said = card("client");
        said["root"] = json!("chosen");
        said[field] = value;
        assert_eq!(
            why(read_with(&[asking(PERMISSION)], &[said])),
            "it changes more than its card in a folder of the person's",
            "{field}"
        );
    }
}
