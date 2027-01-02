use super::*;
use crate::manifest;

fn read_with(bar: &str, documents: &str) -> Result<BarItem, Refusal> {
    let asked = ["ui.commands", "ui.bars", "agents.read"]
        .map(|id| format!(r#"{{"id":"{id}","why":"It needs it.","required":true}}"#))
        .join(",");
    let bytes = format!(
        r#"{{"id":"kanban","name":"Kanban","version":"1.0.0","api":"1.1.0","description":"A board.",
        "author":{{"name":"Ana","url":"https://example.com"}},"repository":"https://example.com/kanban",
        "license":"MIT","tisty":">=1.0.0","platforms":["windows"],"permissions":[{asked}],
        "contributes":{{"commands":[{{"id":"go","title":"Go"}}],
        "bars":[{{"id":"send","title":"Send","command":"go",{bar}}}]}},"documents":[{documents}]}}"#
    );
    manifest::read(bytes.as_bytes()).map(|one| one.contributes.bars[0].clone())
}

fn read_bar(bar: &str) -> Result<BarItem, Refusal> {
    read_with(bar, "")
}

const CARD: &str = r#"{"kind":"kanban/card","marker":{"field":"kind","value":"kanban/card"},"madeBy":"plugin",
    "write":{"mode":"free","signed":false,"rewrite":"yes","attach":true}}"#;

fn why(said: Result<BarItem, Refusal>) -> &'static str {
    match said {
        Err(Refusal::BadContribution {
            kind: "bars", why, ..
        }) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_option_goes_in_each_menu_tisty_opens_to_plugins() {
    for (named, at) in [
        ("doc", Bar::Doc),
        ("task", Bar::Task),
        ("folder", Bar::Folder),
        ("list", Bar::List),
        ("view", Bar::View),
    ] {
        let read = read_bar(&format!(r#""where":"{named}""#)).unwrap();
        assert_eq!((read.at, read.icon, read.when), (at, None, None), "{named}");
    }
}

#[test]
fn its_icon_is_one_tisty_draws() {
    for icon in ["network", "robot", "idea", "book-heart", "graph", "puzzle"] {
        let read = read_bar(&format!(r#""where":"doc","icon":"{icon}""#)).unwrap();
        assert_eq!(read.icon.as_deref(), Some(icon));
    }
    let said = read_bar(r#""where":"doc","icon":"<svg>""#);
    assert_eq!(why(said), "its icon is not one Tisty draws");
}

#[test]
fn its_conditions_are_read_as_declared() {
    let said =
        r#""where":"doc","when":{"kinds":["doc","kanban/card"],"locked":false,"archived":true}"#;
    let read = read_with(said, CARD).unwrap();
    assert_eq!(
        read.when,
        Some(When {
            kinds: vec!["doc".to_owned(), "kanban/card".to_owned()],
            locked: Some(false),
            archived: Some(true),
            ..When::default()
        })
    );
    let written = serde_json::to_string(&read).unwrap();
    assert_eq!(serde_json::from_str::<BarItem>(&written).unwrap(), read);
}

#[test]
fn a_condition_tisty_does_not_know_is_refused_by_name() {
    for when in [r#"{"pinned":true}"#, r#"{"locked":true,"mood":"calm"}"#] {
        let said = read_bar(&format!(r#""where":"doc","when":{when}"#));
        assert_eq!(
            why(said),
            "its `when` names a condition Tisty does not know",
            "{when}"
        );
    }
    assert_eq!(
        why(read_bar(r#""where":"doc","when":{}"#)),
        "its `when` names no condition"
    );
}

#[test]
fn a_condition_goes_only_where_the_place_has_it() {
    for (at, when) in [
        ("task", r#"{"archived":true}"#),
        ("view", r#"{"archived":false}"#),
        ("folder", r#"{"locked":true}"#),
        ("list", r#"{"kinds":["doc"]}"#),
    ] {
        let said = read_bar(&format!(r#""where":"{at}","when":{when}"#));
        assert_eq!(
            why(said),
            "its `when` names a condition that place does not have",
            "{at}"
        );
    }
    for at in ["folder", "list"] {
        let said = format!(r#""where":"{at}","when":{{"archived":false}}"#);
        assert!(read_bar(&said).is_ok(), "{at}");
    }
}

#[test]
fn a_condition_takes_only_the_value_it_means() {
    for when in [
        r#"{"locked":"yes"}"#,
        r#"{"archived":null}"#,
        r#"{"kinds":[]}"#,
        r#"{"kinds":"doc"}"#,
        r#"{"kinds":["doc",3]}"#,
        r#"{"kinds":["other/card"]}"#,
        r#"{"kinds":["kanban/Bad Name"]}"#,
        r#"{"kinds":["agents"]}"#,
    ] {
        let said = read_bar(&format!(r#""where":"doc","when":{when}"#));
        assert!(why(said).starts_with("its `when` takes"), "{when}");
    }
}

#[test]
fn a_type_of_the_plugin_is_waited_for_only_when_it_is_declared() {
    let said = r#""where":"doc","when":{"kinds":["kanban/card"]}"#;
    assert_eq!(
        why(read_bar(said)),
        "its `when` names a type the plugin does not declare"
    );
    assert!(read_with(said, CARD).is_ok());
}

#[test]
fn its_reason_is_a_text_as_its_title_is() {
    let read = read_bar(r#""where":"doc","reason":"No board is open""#).unwrap();
    assert_eq!(read.reason.as_deref(), Some("No board is open"));
    let said = read_bar(r#""where":"doc","reason":" ""#);
    assert_eq!(
        why(said),
        "its title is empty, too long or carries control characters"
    );
}

fn read_block(bars: &str) -> Result<BarItem, Refusal> {
    let asked = ["ui.bars", "ui.blocks"]
        .map(|id| format!(r#"{{"id":"{id}","why":"It needs it.","required":true}}"#))
        .join(",");
    let bytes = format!(
        r#"{{"id":"kanban","name":"Kanban","version":"1.0.0","api":"1.0.0","description":"A board.",
        "author":{{"name":"Ana","url":"https://example.com"}},"repository":"https://example.com/kanban",
        "license":"MIT","tisty":">=1.0.0","platforms":["windows"],"permissions":[{asked}],
        "contributes":{{"bars":[{bars}],
        "blocks":[{{"language":"kanban:board","title":"T","entry":"a.html","window":"w.html"}}]}}}}"#
    );
    manifest::read(bytes.as_bytes()).map(|one| one.contributes.bars[0].clone())
}

fn in_block(fields: &str) -> Result<BarItem, Refusal> {
    read_block(&format!(
        r#"{{"id":"send","title":"Send","where":"block",{fields}}}"#
    ))
}

fn titled(title: &str, at: &str) -> String {
    format!(r#"{{"id":"send","title":"{title}","where":"{at}","command":"go"}}"#)
}

#[test]
fn a_button_of_a_block_window_runs_a_command_it_need_not_declare() {
    let read = in_block(r#""command":"send-it","menu":true,"reason":"Nothing to send""#).unwrap();
    assert_eq!(
        (read.at, read.command.as_deref(), read.menu),
        (Bar::Block, Some("send-it"), true)
    );
    let written = serde_json::to_string(&read).unwrap();
    assert_eq!(serde_json::from_str::<BarItem>(&written).unwrap(), read);
}

#[test]
fn words_of_a_block_window_are_read_with_no_command() {
    let read = read_block(r#"{"id":"draft","title":"Draft","where":"block"}"#).unwrap();
    assert_eq!((read.command.as_deref(), read.menu), (None, false));
    let written = serde_json::to_string(&read).unwrap();
    assert!(!written.contains("command") && !written.contains("menu"));
}

#[test]
fn the_command_of_a_button_of_a_block_window_is_well_formed() {
    for command in ["", "Send", "send_it", "-send", "send it"] {
        let said = in_block(&format!(r#""command":"{command}""#));
        assert_eq!(
            why(said),
            "its command is not lowercase letters, digits and dashes",
            "{command}"
        );
    }
}

#[test]
fn a_button_of_a_block_window_takes_no_icon() {
    let said = in_block(r#""command":"send","icon":"graph""#);
    assert_eq!(why(said), "a button of a block's window takes no icon");
}

#[test]
fn only_a_button_of_a_block_window_opens_a_menu() {
    let said = read_bar(r#""where":"doc","menu":true"#);
    assert_eq!(why(said), "only a button of a block's window opens a menu");
}

#[test]
fn words_with_no_command_take_no_menu_icon_or_reason() {
    for more in [r#""menu":true"#, r#""icon":"graph""#, r#""reason":"No""#] {
        assert_eq!(
            why(in_block(more)),
            "words with no command take no menu, icon or reason",
            "{more}"
        );
    }
}

#[test]
fn an_option_anywhere_else_runs_a_command() {
    for at in ["doc", "task", "folder", "list", "view"] {
        let said = read_block(&format!(r#"{{"id":"send","title":"Send","where":"{at}"}}"#));
        assert_eq!(why(said), "it runs no command", "{at}");
    }
}

#[test]
fn a_block_window_takes_three_buttons_and_words_do_not_count() {
    let button = |id: u8| format!(r#"{{"id":"b{id}","title":"B","where":"block","command":"go"}}"#);
    let words = |id: u8| format!(r#"{{"id":"w{id}","title":"W","where":"block"}}"#);
    let mut all = vec![words(1), button(1), button(2), button(3), words(2)];
    assert!(read_block(&all.join(",")).is_ok());
    all.push(button(4));
    assert_eq!(
        why(read_block(&all.join(","))),
        "a block's window takes 3 buttons"
    );
}

#[test]
fn a_title_of_a_block_window_names_the_document_once_and_takes_no_other_braces() {
    assert!(read_block(&titled("Send {document} now", "block")).is_ok());
    for title in [
        "{document} and {document}",
        "Send {name}",
        "Send {document} {",
        "Send }",
        "{{document}}",
    ] {
        assert_eq!(why(read_block(&titled(title, "block"))), BRACES, "{title}");
    }
}

#[test]
fn only_a_title_of_a_block_window_names_the_document() {
    let asked = ["ui.commands", "ui.bars"]
        .map(|id| format!(r#"{{"id":"{id}","why":"It needs it.","required":true}}"#))
        .join(",");
    for title in ["Send {document}", "Send {"] {
        let bar = titled(title, "doc");
        let bytes = format!(
            r#"{{"id":"kanban","name":"Kanban","version":"1.0.0","api":"1.0.0","description":"A board.",
            "author":{{"name":"Ana","url":"https://example.com"}},"repository":"https://example.com/kanban",
            "license":"MIT","tisty":">=1.0.0","platforms":["windows"],"permissions":[{asked}],
            "contributes":{{"commands":[{{"id":"go","title":"Go"}}],"bars":[{bar}]}}}}"#
        );
        let said = manifest::read(bytes.as_bytes()).map(|one| one.contributes.bars[0].clone());
        assert_eq!(why(said), BRACES, "{title}");
    }
}

#[test]
fn an_option_of_a_block_window_waits_for_no_condition() {
    for when in [
        r#"{"kinds":["doc"]}"#,
        r#"{"locked":true}"#,
        r#"{"archived":false}"#,
    ] {
        let said = in_block(&format!(r#""command":"send","when":{when}"#));
        assert_eq!(
            why(said),
            "its `when` names a condition that place does not have",
            "{when}"
        );
    }
}

#[test]
fn an_option_of_a_folder_of_agents_says_which_folders_and_whether_they_sync() {
    for (when, agents, syncs) in [
        (r#"{"agents":"root"}"#, OfAgents::Root, None),
        (
            r#"{"agents":"assistant","syncs":true}"#,
            OfAgents::Assistant,
            Some(true),
        ),
        (
            r#"{"agents":"root","syncs":false}"#,
            OfAgents::Root,
            Some(false),
        ),
    ] {
        let read = read_bar(&format!(r#""where":"folder","when":{when}"#)).unwrap();
        let said = read.when.clone().unwrap();
        assert_eq!((said.agents, said.syncs), (Some(agents), syncs), "{when}");
        let written = serde_json::to_string(&read).unwrap();
        assert_eq!(serde_json::from_str::<BarItem>(&written).unwrap(), read);
    }
}

#[test]
fn only_an_option_of_a_folder_waits_for_agents() {
    for at in ["doc", "task", "list", "view"] {
        for when in [r#"{"agents":"root"}"#, r#"{"syncs":true}"#] {
            let said = read_bar(&format!(r#""where":"{at}","when":{when}"#));
            assert_eq!(
                why(said),
                "its `when` names a condition that place does not have",
                "{at} {when}"
            );
        }
    }
}

#[test]
fn a_sync_is_asked_only_beside_agents_and_agents_takes_two_words() {
    assert_eq!(
        why(read_bar(r#""where":"folder","when":{"syncs":true}"#)),
        "its `when` takes syncs only beside agents"
    );
    for when in [r#"{"agents":"all"}"#, r#"{"agents":true}"#] {
        let said = read_bar(&format!(r#""where":"folder","when":{when}"#));
        assert_eq!(
            why(said),
            "its `when` takes root or assistant for agents",
            "{when}"
        );
    }
    let said = read_bar(r#""where":"folder","when":{"agents":"root","syncs":"yes"}"#);
    assert_eq!(
        why(said),
        "its `when` takes true or false for locked, archived and syncs"
    );
}

#[test]
fn a_title_of_a_folder_says_one_name_and_no_other_braces() {
    let said = |title: &str, agents: &str| {
        let bar = format!(
            r#"{{"id":"send","title":"{title}","where":"folder","command":"go","when":{{"agents":"{agents}"}}}}"#
        );
        read_with_bar(&bar)
    };
    assert!(said("Pause {name}", "assistant").is_ok());
    for (title, agents) in [
        ("{name} and {name}", "assistant"),
        ("Send {document}", "assistant"),
    ] {
        assert_eq!(why(said(title, agents)), BRACES, "{title} {agents}");
    }
    for (title, at) in [("{name}, {name}", "folder"), ("Open {name}", "list")] {
        assert_eq!(why(read_with_bar(&titled(title, at))), BRACES, "{title}");
    }
}

const BRACES: &str = "its title takes {document} once in a block's window, {name} once in the menu of a folder, and no other braces";

fn read_with_bar(bar: &str) -> Result<BarItem, Refusal> {
    read_asking(&["ui.commands", "ui.bars", "agents.read"], bar)
}

fn read_asking(permissions: &[&str], bar: &str) -> Result<BarItem, Refusal> {
    let asked = permissions
        .iter()
        .map(|id| format!(r#"{{"id":"{id}","why":"It needs it.","required":true}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let bytes = format!(
        r#"{{"id":"kanban","name":"Kanban","version":"1.0.0","api":"1.0.0","description":"A board.",
        "author":{{"name":"Ana","url":"https://example.com"}},"repository":"https://example.com/kanban",
        "license":"MIT","tisty":">=1.0.0","platforms":["windows"],"permissions":[{asked}],
        "contributes":{{"commands":[{{"id":"go","title":"Go"}}],"bars":[{bar}]}}}}"#
    );
    manifest::read(bytes.as_bytes()).map(|one| one.contributes.bars[0].clone())
}

#[test]
fn a_plugin_of_anyone_waits_for_agents_as_the_one_that_keeps_them_does() {
    let read = read_with_bar(
        r#"{"id":"send","title":"Pause {name}","where":"folder","command":"go","icon":"pause",
        "when":{"agents":"assistant","syncs":true}}"#,
    )
    .unwrap();
    let said = read.when.unwrap();
    assert_eq!(
        (said.agents, said.syncs, read.icon.as_deref()),
        (Some(OfAgents::Assistant), Some(true), Some("pause"))
    );
    for icon in ["refresh", "download"] {
        let bar = format!(
            r#"{{"id":"send","title":"T","where":"folder","command":"go","icon":"{icon}"}}"#
        );
        assert!(read_with_bar(&bar).is_ok(), "{icon}");
    }
}

#[test]
fn an_option_that_waits_for_agents_is_refused_without_the_permission_to_read_them() {
    for when in [
        r#"{"agents":"root"}"#,
        r#"{"agents":"assistant","syncs":true}"#,
    ] {
        let bar = format!(
            r#"{{"id":"send","title":"Send","where":"folder","command":"go","when":{when}}}"#
        );
        assert_eq!(
            why(read_asking(&["ui.commands", "ui.bars"], &bar)),
            "its `when` waits for agents and the plugin does not ask for agents.read",
            "{when}"
        );
        assert!(read_with_bar(&bar).is_ok(), "{when}");
    }
}

#[test]
fn an_option_that_waits_for_no_agents_needs_no_permission_to_read_them() {
    let bar =
        r#"{"id":"send","title":"Send","where":"folder","command":"go","when":{"archived":false}}"#;
    assert!(read_asking(&["ui.commands", "ui.bars"], bar).is_ok());
}

#[test]
fn an_option_waits_for_what_a_document_says_or_for_a_folder_the_person_gave() {
    let filter = r#"{"fields":{"state":["draft","ready"]},"tags":["work"]}"#;
    let when = |at: &str, when: &str| {
        read_bar(&format!(r#""where":"{at}","when":{when}"#)).map(|one| one.when.unwrap())
    };

    let said = when("doc", &format!(r#"{{"filter":{filter}}}"#)).unwrap();
    assert!(said.looks());
    assert_eq!(said.filter, serde_json::from_str(filter).ok());

    for at in ["doc", "folder"] {
        let said = when(at, r#"{"folder":"chosen"}"#).unwrap();
        assert_eq!((said.folder, said.looks()), (Some(OfFolders::Chosen), true));
    }
    let said = when("folder", r#"{"folder":"told"}"#).unwrap();
    assert_eq!((said.folder, said.looks()), (Some(OfFolders::Told), true));
    assert!(!when("doc", r#"{"locked":true}"#).unwrap().looks());
}

#[test]
fn a_filter_of_an_option_names_nothing_of_the_person_and_says_something() {
    let folder = "01MB1BZ3K6NP6KR21Q57HWWDP2";
    for filter in [
        "{}".to_owned(),
        "[]".to_owned(),
        "true".to_owned(),
        r#"{"mood":"calm"}"#.to_owned(),
        format!(r#"{{"folder":"{folder}"}}"#),
        r#"{"parent":"pc-1"}"#.to_owned(),
        r#"{"tags":["work"],"head":{"lang":"en"}}"#.to_owned(),
    ] {
        let said = read_bar(&format!(r#""where":"doc","when":{{"filter":{filter}}}"#));
        assert!(
            why(said).starts_with("its `when` takes a filter"),
            "{filter}"
        );
    }
    for (at, folder) in [
        ("doc", "all"),
        ("doc", "root"),
        ("doc", "told"),
        ("folder", "all"),
    ] {
        let said = read_bar(&format!(r#""where":"{at}","when":{{"folder":"{folder}"}}"#));
        assert_eq!(
            why(said),
            "its `when` takes chosen for folder, and root or told in the menu of one",
            "{at} {folder}"
        );
    }
}

#[test]
fn a_filter_and_a_folder_go_only_where_there_is_one() {
    let filter = r#"{"filter":{"tags":["work"]}}"#;
    let chosen = r#"{"folder":"chosen"}"#;
    for (at, when) in [
        ("folder", filter),
        ("task", filter),
        ("list", chosen),
        ("task", chosen),
    ] {
        let said = read_bar(&format!(r#""where":"{at}","when":{when}"#));
        assert_eq!(
            why(said),
            "its `when` names a condition that place does not have",
            "{at} {when}"
        );
    }
}

fn read_keeping(permissions: &[&str], at: &str, when: &str) -> Result<BarItem, Refusal> {
    let asked = permissions
        .iter()
        .map(|id| format!(r#"{{"id":"{id}","why":"It needs it.","required":true}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let bytes = format!(
        r#"{{"id":"kanban","name":"Kanban","version":"1.0.0","api":"1.1.0","description":"A board.",
        "author":{{"name":"Ana","url":"https://example.com"}},"repository":"https://example.com/kanban",
        "license":"MIT","tisty":">=1.0.0","platforms":["windows"],"permissions":[{asked}],
        "contributes":{{"commands":[{{"id":"go","title":"Go"}}],
        "bars":[{{"id":"send","title":"Send","where":"{at}","command":"go","when":{when}}}]}}}}"#
    );
    manifest::read(bytes.as_bytes()).map(|one| one.contributes.bars[0].clone())
}

const MIRRORS: &[&str] = &["ui.commands", "ui.bars", "mirror.out"];

#[test]
fn an_option_waits_for_how_a_mirror_stands_on_a_document_or_a_folder() {
    for at in ["doc", "folder"] {
        for (word, stands) in [("kept", OfMirrors::Kept), ("paused", OfMirrors::Paused)] {
            let read = read_keeping(MIRRORS, at, &format!(r#"{{"mirror":"{word}"}}"#)).unwrap();
            let when = read.when.unwrap();
            assert_eq!((when.mirror, when.looks()), (Some(stands), true), "{at}");
        }
    }
    for said in [r#""running""#, "true", r#"["kept"]"#] {
        let read = read_keeping(MIRRORS, "doc", &format!(r#"{{"mirror":{said}}}"#));
        assert_eq!(
            why(read),
            "its `when` takes kept or paused for mirror",
            "{said}"
        );
    }
    for at in ["list", "task", "view"] {
        let read = read_keeping(MIRRORS, at, r#"{"mirror":"kept"}"#);
        assert_eq!(
            why(read),
            "its `when` names a condition that place does not have",
            "{at}"
        );
    }
}

#[test]
fn an_option_that_waits_for_a_mirror_is_refused_where_none_may_be_kept() {
    let when = r#"{"mirror":"paused"}"#;
    let without = read_keeping(&["ui.commands", "ui.bars"], "doc", when);
    assert_eq!(
        why(without),
        "its `when` waits for a mirror and the plugin asks for neither mirror.out nor mirror.in"
    );
    for one in ["mirror.out", "mirror.in"] {
        let read = read_keeping(&["ui.commands", "ui.bars", one], "doc", when);
        assert!(read.is_ok(), "{one}: {read:?}");
    }
}
