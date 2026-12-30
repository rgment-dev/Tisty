use super::*;

const SERVER: &str = "{\"command\": \"x\"}";

fn refused(kind: Kind, at: &str, file: &str, text: &str, words: &str) -> Option<String> {
    let said = piece(kind, at).put(Path::new(file), text, None, words);
    (said != Err(Refused::Unfit(Unfit::Connects)))
        .then(|| format!("{kind:?} {at} {words:?} in {file} {text:?} gave {said:?}"))
}

#[test]
fn no_key_or_item_goes_under_a_name_that_connects_nor_is_taken_from_there() {
    let mut wrong = Vec::new();
    let held = "{\"mcpServers\": {\"x\": {\"args\": [\"y\"]}}}";
    for at in [
        "mcpServers",
        "mcpServers.x",
        "\"\\u006dcpServers\".x",
        "a.b.mcpServers.x",
        "\"amp.mcpServers\".x",
        "amp.mcpServers.x",
        "mcp.servers.x",
        "mCpServers.x",
        "mcp_servers.x",
        "context_servers.x",
        "context-servers.x",
        "contextServers.x",
        "modelContextProtocol.x",
        "model_context_protocol.x",
        "model-context-protocol.x",
        "mcpServers.x.args",
    ] {
        for kind in [Kind::Key, Kind::Item] {
            for text in ["", "{}\n", held] {
                wrong.extend(refused(kind, at, "a.json", text, "\"y\""));
            }
            let taken = piece(kind, at).take(Path::new("a.json"), held, &Left::earlier("\"y\""));
            if taken != Err(Refused::Unfit(Unfit::Connects)) {
                wrong.push(format!("take {kind:?} {at}: {taken:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn no_words_hold_a_name_that_connects_however_it_is_written_or_how_deep() {
    let wrong: Vec<String> = [
        "{\"mcpServers\": {}}",
        "{\"\\u006dcpServers\": {}}",
        "[{\"in\": {\"mcpServers\": {}}}]",
        "{\"a\": {\"context_servers\": 1}}",
        "{\"modelContextProtocol\": 1}",
    ]
    .into_iter()
    .flat_map(|words| {
        [Kind::Key, Kind::Item].map(|kind| refused(kind, "wrap", "a.json", "", words))
    })
    .flatten()
    .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn no_key_or_item_goes_into_a_file_named_for_mcp_while_a_document_so_named_takes_a_line() {
    for file in ["mcp.json", ".mcp.json", "some_MCP_config.jsonc"] {
        for kind in [Kind::Key, Kind::Item] {
            assert_eq!(refused(kind, "a", file, "{}\n", "1"), None);
        }
    }
    let one = piece(Kind::Line, "@a");
    for text in ["", "# MCP\n\nabout mcpServers\n"] {
        let (now, left) = put(&one, "mcp.md", text, "@a");
        assert_eq!(now, format!("{text}@a\n"));
        assert_eq!(take(&one, "mcp.md", &now, &left), text);
    }
}

#[test]
fn words_that_only_hold_the_three_letters_are_not_taken_for_a_server() {
    let mut wrong = Vec::new();
    for (kind, at, words) in [
        (Kind::Key, "streamCpu", "1"),
        (Kind::Item, "stats.streamCpu", "1"),
        (Kind::Item, "list", "{\"streamCpu\": 1}"),
    ] {
        let said = piece(kind, at).put(Path::new("a.json"), "", None, words);
        if said.is_err() {
            wrong.push(format!("{kind:?} {at} {words:?}: {said:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn hooks_that_name_mcp_in_a_value_or_listen_to_its_calls_are_allowed() {
    let hook = "{\"matcher\": \"^mcp__\", \"command\": \"x\"}";
    for (at, words) in [
        ("hooks.PreToolUse", hook),
        ("\"tisty-guard.sh\".PreToolUse", hook),
        ("hooks.beforeMCPExecution", SERVER),
        ("hooks.afterMCPExecution", SERVER),
    ] {
        for kind in [Kind::Key, Kind::Item] {
            let one = piece(kind, at);
            let (now, left) = put(&one, "hooks.json", "", words);
            assert_eq!(take(&one, "hooks.json", &now, &left), "");
        }
    }
}

#[test]
fn what_the_person_has_that_connects_stops_nothing_and_comes_back_to_the_byte() {
    let strict = "{\n  \"mcpServers\": {\n    \"s\": {\"url\": \"http://x\", \"type\": \"http\"}\n  },\n  \"extensions\": {\"a\": {\"cmd\": \"x\", \"args\": []}},\n  \"plugins\": [\"p\"],\n  \"url\": \"http://y\"\n}\n";
    let noted = strict
        .replace("\"url\": \"http://y\"", "\"url\": \"http://y\" // mine")
        .replace("{\n  \"mcp", "{\n  /* servers */\n  \"mcp");
    for text in [strict.to_owned(), noted, strict.replace('\n', "\r\n")] {
        for (kind, at) in [
            (Kind::Key, "theme"),
            (Kind::Key, "extensions.b"),
            (Kind::Item, "plugins"),
            (Kind::Item, "extensions.a.args"),
            (Kind::Item, "fresh"),
        ] {
            let one = piece(kind, at);
            let (now, left) = put(&one, "a.json", &text, "1");
            assert_eq!(take(&one, "a.json", &now, &left), text, "{now:?}");
        }
    }
}

#[test]
fn whoever_says_yes_is_told_the_lines_a_program_would_run() {
    let lines = |name: &str, text: &str| -> Vec<(usize, usize)> {
        let all = runs_in(Path::new(name), text.as_bytes()).into_iter();
        all.map(|one| (one.start, one.end)).collect()
    };
    let header = "---\nname: x\nhooks: y\n---\nWords.\nNow: !`whoami`\n";
    let (wide, marked) = (header.replace('\n', "\r\n"), format!("\u{feff}\n{header}"));
    let all: [(&str, &[(usize, usize)]); 14] = [
        (header, &[(0, 4), (5, 6)]),
        (&wide, &[(0, 4), (5, 6)]),
        (&marked, &[(1, 5), (6, 7)]),
        ("---\nabout: hooks\nno end\n", &[(0, 4)]),
        ("---js\n1\n---\nWords.\n", &[(0, 3)]),
        ("{ \"hooks\": {} }\n", &[(0, 2)]),
        ("One.\n```!\nwhoami\n```\nTwo.\n", &[(1, 4)]),
        ("One.\n```!\nwhoami\n", &[(1, 4)]),
        ("One !`a`.\nTwo.\nThree !`b`.\n", &[(0, 1), (2, 3)]),
        ("---\nabout: my hooks\n---\n", &[]),
        ("---\nmcpServers: x\n---\n!`a`\n", &[(3, 4)]),
        ("{{< toc >}}\n# My hooks\n", &[]),
        ("{% raw %}\n# My hooks\n", &[]),
        ("", &[]),
    ];
    for (text, told) in all {
        assert_eq!(lines("a.md", text), told, "{text:?}");
        let does = does(Path::new("a.md"), text.as_bytes());
        assert_eq!(does.is_some(), !told.is_empty(), "{text:?}");
    }
    assert_eq!(lines("a.sh", header), []);
}
