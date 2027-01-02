use std::collections::BTreeMap;

use tisty_core::Op;
use tisty_core::agents::Kind;
use tisty_core::event::DocAdd;
use tisty_plugin::bridge::LOCKED;
use tisty_plugin::cards::PERMISSION;
use tisty_plugin::contributes::Contributes;
use tisty_plugin::manifest::{Reach, Root};
use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;
use crate::answers::agents_sync::tests::{Room, doc_here, room};
use crate::plugins::kept::agent_places::place_named;

fn grant(id: &str, reach: Reach) -> Grant {
    Grant {
        id: id.to_owned(),
        required: true,
        reach,
        within: None,
    }
}

fn over_agents() -> Vec<Grant> {
    vec![
        grant(PERMISSION, Reach::Everything),
        grant("docs.read", Reach::Root(Root::Agents)),
    ]
}

fn bringing(id: &str, provenance: Provenance, granted: Vec<Grant>) -> (Installed, Opened) {
    let record = Installed {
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
    };
    let card = Card {
        id: "file".to_owned(),
        title: "Files".to_owned(),
        root: Stands::Agents,
        kind: None,
        entry: "card.html".to_owned(),
        ahead: Vec::new(),
        panel: Default::default(),
        hides: Vec::new(),
        shows: Vec::new(),
        reading: false,
    };
    let opened = Opened {
        id: id.to_owned(),
        print: "abc".to_owned(),
        name: format!("Name of {id}"),
        provenance: "reviewed",
        contributes: Contributes {
            cards: vec![card],
            ..Contributes::default()
        },
        files: BTreeMap::new(),
        draws_mermaid: false,
        lent_everywhere: false,
        sleeps: false,
        speaks_next: false,
        together: false,
        granted: vec![],
        off: vec![],
        locales: BTreeMap::new(),
        hears: vec![],
        theme: None,
        uses: vec![],
    };
    (record, opened)
}

fn community(id: &str) -> (Installed, Opened) {
    bringing(id, Provenance::Listed, over_agents())
}

fn official() -> (Installed, Opened) {
    bringing("agents", Provenance::ReviewedToChangeTisty, over_agents())
}

fn over(room: &Room, file: &str, keeper: &str, all: &[(Installed, Opened)]) -> Option<Mounted> {
    let (cards, approved) = (Cards::default(), Approved::default());
    cards.keep(all.iter().map(|(record, opened)| (record, opened)));
    for (record, _) in all {
        assert!(approved.open(record.clone()));
    }
    let state = &room.session.state;
    let kept = state.papers().find(|kept| kept.file == file).unwrap();
    let paths = &room.session.paths;
    let given = Given::read(state, &paths.private(), &paths.plugins());
    let (plugin, root) = shower(state, kept, || Some(keeper.to_owned()), &given)?;
    cards.for_doc(&approved, (&plugin, root), state, kept)
}

fn with_a_rule() -> (Room, String) {
    let mut room = room();
    room.bring(&[]);
    let rule = doc_here(&mut room, "claude", Kind::Rule, "rules/a.md", "# Hours\n");
    (room, rule)
}

#[test]
fn a_document_of_the_agents_folder_gets_the_card_of_a_plugin_that_reads_it() {
    let (room, rule) = with_a_rule();

    let mounted = over(&room, &rule, "board", &[community("board")]).unwrap();

    assert_eq!(
        mounted,
        Mounted {
            plugin: "board".to_owned(),
            card: "file".to_owned(),
            entry: "card.html".to_owned(),
            official: false,
        }
    );
    assert!(over(&room, &rule, "board", &[]).is_none());
}

#[test]
fn a_document_out_of_that_folder_gets_none_whatever_the_plugin_reads() {
    let (mut room, _) = with_a_rule();
    let now = &mut room.session;
    let made = tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, "Mine.").unwrap();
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
    let whole = vec![
        grant(PERMISSION, Reach::Everything),
        grant("docs.read", Reach::Everything),
    ];

    let all = [bringing("board", Provenance::Listed, whole)];

    assert!(over(&room, &made.id, "board", &all).is_none());
}

#[test]
fn a_plugin_that_may_not_show_it_or_read_the_document_gets_none() {
    let (room, rule) = with_a_rule();
    for lost in [PERMISSION, "docs.read"] {
        let mut granted = over_agents();
        granted.retain(|one| one.id != lost);
        let all = [bringing("board", Provenance::Listed, granted)];
        assert!(over(&room, &rule, "board", &all).is_none(), "{lost}");
    }
}

#[test]
fn a_locked_document_shows_it_only_to_a_plugin_that_may_open_those() {
    let (mut room, rule) = with_a_rule();
    let id = room.session.state.papers().find(|one| one.file == rule);
    let id = id.unwrap().id;
    room.session.commit(Op::DocLock { id }).unwrap();

    assert!(over(&room, &rule, "board", &[community("board")]).is_none());

    let mut granted = over_agents();
    granted.push(grant(LOCKED, Reach::Everything));
    let all = [bringing("board", Provenance::Listed, granted)];
    assert!(over(&room, &rule, "board", &all).is_some());
}

#[test]
fn only_the_card_of_the_keeper_is_given_in_whatever_order_they_open() {
    let (room, rule) = with_a_rule();

    for all in [
        [community("board"), official()],
        [official(), community("board")],
    ] {
        for (keeper, official) in [("agents", true), ("board", false)] {
            let mounted = over(&room, &rule, keeper, &all).unwrap();
            assert_eq!(
                (mounted.plugin.as_str(), mounted.official),
                (keeper, official)
            );
        }
    }
}

#[test]
fn a_keeper_that_cannot_give_its_card_leaves_no_room_for_another() {
    let (room, rule) = with_a_rule();
    let mut unread = over_agents();
    unread.retain(|one| one.id != "docs.read");
    let shut = bringing("agents", Provenance::ReviewedToChangeTisty, unread);
    let all = [shut, community("board")];

    assert!(over(&room, &rule, "agents", &all).is_none());
    assert!(over(&room, &rule, "gone", &all).is_none());
}

#[test]
fn a_place_is_found_by_how_the_plugin_was_told_it_and_only_among_those_of_the_document() {
    let room = room();
    let at = |rest: &str| room.home.join(rest).to_string_lossy().into_owned();
    let (skill, rule) = (at(".claude/skills/review/SKILL.md"), at(".codex/AGENTS.md"));
    let named = |at: &str| {
        let all = vec![rule.clone(), skill.clone()];
        place_told(&room.homes, at, all)
    };

    assert_eq!(
        named(&place_named(&room.homes, &skill)),
        Some(skill.clone())
    );
    assert_eq!(
        named(&place_named(&room.homes, &at(".gemini/GEMINI.md"))),
        None
    );
    assert_eq!(named("{home}"), None);
    assert_eq!(named("~/.claude/skills/review/SKILL.md"), None);
}

mod given {
    use tisty_core::model::Folder;

    use super::*;

    const CHOSEN: Stands = Stands::Chosen;

    fn folder(room: &mut Room, parent: Option<Ulid>) -> Ulid {
        let mut one = Folder::new(Ulid::generate(), "Clients", "a1");
        one.parent = parent;
        let id = one.id;
        std::sync::Arc::make_mut(&mut room.session.state)
            .folders
            .insert(id, one);
        id
    }

    fn doc(room: &mut Room, folder: Option<Ulid>, page_of: Option<Ulid>) -> (Ulid, String) {
        let (docs, device) = (
            room.session.paths.docs(),
            room.session.config.device_id.clone(),
        );
        let made = tisty_core::docs::create(&docs, &device, "Words.").unwrap();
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
            order: made.id.clone(),
            folder,
            page_of,
            task_of: None,
            edited: None,
            born_open: false,
        };
        room.session.commit(Op::DocAdd { id, d }).unwrap();
        (id, made.id)
    }

    fn bringing_one(id: &str, reach: Option<Reach>) -> (Installed, Opened) {
        let mut granted = vec![grant(PERMISSION, Reach::Everything)];
        granted.extend(reach.map(|reach| grant("docs.read", reach)));
        let (record, mut opened) = bringing(id, Provenance::Listed, granted);
        opened.contributes.cards[0].root = CHOSEN;
        (record, opened)
    }

    fn giving(room: &Room, given: &[(Ulid, &str)]) -> std::path::PathBuf {
        let private = room.session.paths.private();
        std::fs::create_dir_all(&private).unwrap();
        let folders: BTreeMap<String, &str> = given
            .iter()
            .map(|(id, plugin)| (id.to_string(), *plugin))
            .collect();
        let bytes = serde_json::to_vec(&serde_json::json!({ "folders": folders })).unwrap();
        std::fs::write(private.join("addon-places.json"), bytes).unwrap();
        private
    }

    fn drawn(
        room: &Room,
        file: &str,
        given: &[(Ulid, &str)],
        all: &[(Installed, Opened)],
    ) -> Option<Mounted> {
        let private = giving(room, given);
        let installed: Vec<Installed> = all.iter().map(|(record, _)| record.clone()).collect();
        let (cards, approved) = (Cards::default(), Approved::default());
        cards.keep(all.iter().map(|(record, opened)| (record, opened)));
        for record in &installed {
            assert!(approved.open(record.clone()));
        }
        let state = &room.session.state;
        let kept = state.papers().find(|kept| kept.file == file).unwrap();
        let given = Given::among(state, &private, &installed);
        let (plugin, root) = shower(state, kept, || Some("nobody".to_owned()), &given)?;
        cards.for_doc(&approved, (&plugin, root), state, kept)
    }

    #[test]
    fn a_document_of_a_given_folder_and_of_those_under_it_gets_the_card_of_its_plugin() {
        let mut room = room();
        let work = folder(&mut room, None);
        let inner = folder(&mut room, Some(work));
        let ((up, at), (_, under), (_, outside)) = (
            doc(&mut room, Some(work), None),
            doc(&mut room, Some(inner), None),
            doc(&mut room, None, None),
        );
        let (_, page) = doc(&mut room, None, Some(up));
        let all = [bringing_one("clients", Some(Reach::Everything))];
        for file in [&at, &under, &page] {
            let got = drawn(&room, file, &[(work, "clients")], &all);
            assert_eq!(got.map(|one| one.plugin).as_deref(), Some("clients"));
        }
        assert_eq!(drawn(&room, &outside, &[(work, "clients")], &all), None);
        assert_eq!(drawn(&room, &at, &[], &all), None);
    }

    #[test]
    fn the_nearest_folder_given_says_whose_card_it_is() {
        let mut room = room();
        let work = folder(&mut room, None);
        let inner = folder(&mut room, Some(work));
        let (_, file) = doc(&mut room, Some(inner), None);
        let all = [
            bringing_one("clients", Some(Reach::Everything)),
            bringing_one("recipes", Some(Reach::Everything)),
        ];
        let got = drawn(&room, &file, &[(work, "clients"), (inner, "recipes")], &all);
        assert_eq!(got.map(|one| one.plugin).as_deref(), Some("recipes"));
    }

    #[test]
    fn a_document_the_plugin_may_not_read_has_no_card_of_it() {
        let mut room = room();
        let work = folder(&mut room, None);
        let (_, file) = doc(&mut room, Some(work), None);
        let elsewhere = Reach::Folder(folder(&mut room, None).to_string());
        for reach in [None, Some(elsewhere)] {
            let all = [bringing_one("clients", reach)];
            assert_eq!(drawn(&room, &file, &[(work, "clients")], &all), None);
        }
    }

    #[test]
    fn a_card_of_the_agents_is_not_drawn_in_a_given_folder_nor_the_other_way() {
        let (mut room, rule) = with_a_rule();
        let work = folder(&mut room, None);
        let (_, file) = doc(&mut room, Some(work), None);
        let of_agents = [bringing(
            "clients",
            Provenance::Listed,
            vec![
                grant(PERMISSION, Reach::Everything),
                grant("docs.read", Reach::Everything),
            ],
        )];
        assert_eq!(drawn(&room, &file, &[(work, "clients")], &of_agents), None);
        let of_given = [bringing_one("clients", Some(Reach::Everything))];
        assert_eq!(over(&room, &rule, "clients", &of_given), None);
    }

    const RECIPE: &str = "cookbook/recipe";
    const CHOICE: &str = "card:cookbook/recipe";

    /// One with a card over that type of document, and maybe another over the folders the person gives it.
    fn over_type(id: &str, kind: &str, folders: bool, reach: Option<Reach>) -> (Installed, Opened) {
        let (record, mut opened) = bringing_one(id, reach);
        let all = &mut opened.contributes.cards;
        let of_type = Card {
            id: "type".to_owned(),
            root: Stands::Type,
            kind: Some(kind.to_owned()),
            ..all[0].clone()
        };
        all.retain(|_| folders);
        all.push(of_type);
        (record, opened)
    }

    fn everywhere(id: &str) -> (Installed, Opened) {
        over_type(id, RECIPE, false, Some(Reach::Everything))
    }

    /// The same, once the person took back the cards and the rest goes on.
    fn with_no_cards((mut record, opened): (Installed, Opened)) -> (Installed, Opened) {
        record.granted.retain(|one| one.id != PERMISSION);
        let asked = record.declared.iter_mut().find(|one| one.id == PERMISSION);
        asked.unwrap().required = false;
        (record, opened)
    }

    fn recipe(room: &mut Room, folder: Option<Ulid>) -> String {
        let (id, file) = doc(room, folder, None);
        let state = std::sync::Arc::make_mut(&mut room.session.state);
        state.docs.get_mut(&id).unwrap().kinds = Some(vec![RECIPE.to_owned()]);
        file
    }

    fn choosing(plugin: Option<&str>) -> Chosen {
        Chosen {
            kinds: [(CHOICE.to_owned(), plugin.map(str::to_owned))].into(),
            ..Chosen::default()
        }
    }

    /// Whose card goes over that document and which one, with what the person said of its type and of its folder.
    fn whose(
        room: &Room,
        file: &str,
        (chosen, given): (&Chosen, &[(Ulid, &str)]),
        all: &[(Installed, Opened)],
    ) -> Option<(String, String)> {
        let installed: Vec<Installed> = all.iter().map(|(record, _)| record.clone()).collect();
        let private = giving(room, given);
        let (cards, sheets, approved) = (Cards::default(), Sheets::default(), Approved::default());
        cards.keep(all.iter().map(|(record, opened)| (record, opened)));
        sheets.keep(
            all.iter()
                .map(|(record, opened)| (record, &opened.contributes)),
        );
        for record in &installed {
            assert!(approved.open(record.clone()));
        }
        let state = &room.session.state;
        let kept = state.papers().find(|kept| kept.file == file).unwrap();
        let given = Given::among(state, &private, &installed);
        let at = (&**state, &room.session.paths);
        card_over((&cards, &sheets), &approved, (chosen, &given), at, kept)
            .map(|one| (one.plugin, one.card))
    }

    fn of(plugin: &str, card: &str) -> Option<(String, String)> {
        Some((plugin.to_owned(), card.to_owned()))
    }

    #[test]
    fn the_card_over_a_type_is_of_its_maker_until_the_person_chooses_another() {
        let mut room = room();
        let (file, other) = (recipe(&mut room, None), doc(&mut room, None, None).1);
        let both = [everywhere("planner"), everywhere("cookbook")];
        let over = |chosen: &Chosen, all: &[_]| whose(&room, &file, (chosen, &[]), all);

        assert_eq!(over(&Chosen::default(), &both), of("cookbook", "type"));
        assert_eq!(
            over(&choosing(Some("planner")), &both),
            of("planner", "type")
        );
        assert_eq!(over(&choosing(None), &both), None);
        // The one chosen is not there, so its maker goes on with it.
        assert_eq!(
            over(&choosing(Some("planner")), &both[1..]),
            of("cookbook", "type")
        );
        assert_eq!(whose(&room, &other, (&Chosen::default(), &[]), &both), None);
    }

    #[test]
    fn a_card_over_the_type_of_another_waits_for_the_person_though_it_is_the_only_one() {
        let mut room = room();
        let file = recipe(&mut room, None);
        let official = {
            let (mut record, opened) = everywhere("agents");
            record.provenance = Provenance::ReviewedToChangeTisty;
            (record, opened)
        };
        for one in [everywhere("planner"), official] {
            let id = one.0.id.clone();
            let over =
                |chosen: &Chosen| whose(&room, &file, (chosen, &[]), std::slice::from_ref(&one));
            assert_eq!(over(&Chosen::default()), None, "{id}");
            assert_eq!(over(&choosing(Some(&id))), of(&id, "type"));
        }
    }

    #[test]
    fn a_card_over_a_type_shows_nothing_of_a_document_its_plugin_may_not_read() {
        let mut room = room();
        let file = recipe(&mut room, None);
        let elsewhere = Reach::Folder(folder(&mut room, None).to_string());
        for reach in [None, Some(elsewhere)] {
            let all = [over_type("cookbook", RECIPE, false, reach)];
            assert_eq!(whose(&room, &file, (&Chosen::default(), &[]), &all), None);
        }
        let all = [with_no_cards(everywhere("cookbook"))];
        assert_eq!(whose(&room, &file, (&Chosen::default(), &[]), &all), None);
    }

    #[test]
    fn the_card_of_the_folder_goes_before_the_one_of_the_type() {
        let mut room = room();
        let work = folder(&mut room, None);
        let file = recipe(&mut room, Some(work));
        let given = [(work, "clients")];
        let whose = |clients: (Installed, Opened)| {
            let all = [everywhere("cookbook"), clients];
            whose(&room, &file, (&Chosen::default(), &given), &all)
        };

        let reads = bringing_one("clients", Some(Reach::Everything));
        assert_eq!(whose(reads), of("clients", "file"));
        assert_eq!(whose(bringing_one("clients", None)), None);
        // It shows the folder some other way, with no card for what is in it.
        let bare = over_type("clients", "clients/one", false, Some(Reach::Everything));
        assert_eq!(whose(bare), of("cookbook", "type"));
        let rows = with_no_cards(bringing_one("clients", Some(Reach::Everything)));
        assert_eq!(whose(rows), of("cookbook", "type"));
    }

    #[test]
    fn a_document_of_the_agents_has_no_card_but_the_one_of_their_folder() {
        let (mut room, rule) = with_a_rule();
        let state = std::sync::Arc::make_mut(&mut room.session.state);
        let kept = state.docs.values_mut().find(|kept| kept.file == rule);
        kept.unwrap().kinds = Some(vec![RECIPE.to_owned()]);
        let all = [everywhere("cookbook")];

        assert_eq!(whose(&room, &rule, (&Chosen::default(), &[]), &all), None);
    }
}
