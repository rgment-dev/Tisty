use std::path::Path;

use super::*;

#[path = "pieces/earlier_test.rs"]
mod earlier_test;
#[path = "pieces/item_test.rs"]
mod item_test;
#[path = "pieces/key_test.rs"]
mod key_test;
#[path = "pieces/line_test.rs"]
mod line_test;
#[path = "pieces/mcp_test.rs"]
mod mcp_test;
#[path = "pieces/random_test.rs"]
mod random_test;
#[path = "pieces/section_test.rs"]
mod section_test;

fn piece(kind: Kind, at: &str) -> Piece {
    Piece {
        kind,
        at: at.to_owned(),
    }
}

fn put(one: &Piece, file: &str, text: &str, words: &str) -> (String, Left) {
    one.put(Path::new(file), text, None, words)
        .unwrap_or_else(|why| panic!("{why:?}: {one:?} {words:?} in {file} {text:?}"))
}

fn again(one: &Piece, file: &str, text: &str, left: &Left, words: &str) -> (String, Left) {
    one.put(Path::new(file), text, Some(left), words)
        .unwrap_or_else(|why| panic!("{why:?}: {one:?} {words:?} in {file} {text:?}"))
}

fn take(one: &Piece, file: &str, text: &str, left: &Left) -> String {
    one.take(Path::new(file), text, left)
        .unwrap_or_else(|why| panic!("{why:?}: {one:?} from {file} {text:?}"))
}

fn keeps(was: &str, now: &str) -> bool {
    let mut now = now.bytes();
    was.bytes().all(|one| now.any(|other| other == one))
}

const PROSE: &[&str] = &[
    "",
    "\u{feff}",
    "one",
    "one\n",
    "# Title\n\nwords of mine\n",
    "# Title\r\n\r\nwords of mine\r\n",
    "\u{feff}# Title\n\n## Other\n\n- é ñ 漢\n",
    "```\n## Rules\nexport A=0\n```\n",
    "```\nnever closed\n",
    "~~~\ncode\n~~~\n\n\n",
    "## Other\nno last end",
    "## Rules\n\n## Other\ntext\n",
    "trailing spaces   \n\ttab\n   \n",
];

const JSON: &[&str] = &[
    "{\n  // mine\n  \"theme\": \"dark\",\n  \"list\": [\n    \"a\", // why\n    \"b\",\n  ],\n}\n",
    "{\r\n  \"theme\": \"dark\",\r\n  \"list\": [\r\n    \"a\",\r\n    \"b\"\r\n  ]\r\n}\r\n",
    "\u{feff}{\n\t\"theme\": \"dark\",\n\t\"list\": [\n\t\t\"a\"\n\t]\n}\n",
    "{\n  \"theme\": \"dark\",\n  \"list\": [\n    \"a\"\n  ]\n}",
    "{\"theme\":\"dark\",\"list\":[\"a\",\"b\"]}",
    "{\"theme\": \"é\", \"list\": [\"ñ\", ],}\n",
    "/* head */\n{\n  \"list\": [ /* none yet */ \"a\" ] // after\n}\n// tail\n",
];

fn crossed(file: &str, texts: &[&str], pieces: &[(Kind, &str, &str, &str)]) {
    let mut wrong = Vec::new();
    for text in texts {
        for (kind, at, words, other) in pieces {
            let one = piece(*kind, at);
            let path = Path::new(file);
            let case = format!("{kind:?} {at} {words:?} in {text:?}");
            let (now, left) = match one.put(path, text, None, words) {
                Ok(done) => done,
                Err(why) => {
                    wrong.push(format!("put {why:?}: {case}"));
                    continue;
                }
            };
            if left.made.is_none() || !keeps(text, &now) {
                wrong.push(format!("moved bytes: {case} -> {now:?}"));
            }
            let crlf = text.contains("\r\n");
            if crlf && now.matches('\n').count() != now.matches("\r\n").count() {
                wrong.push(format!("mixed line ends: {case} -> {now:?}"));
            }
            match one.take(path, &now, &left) {
                Ok(back) if back == *text => {}
                back => wrong.push(format!("take: {case} -> {now:?} -> {back:?}")),
            }
            match one.put(path, &now, Some(&left), words) {
                Ok((same, kept)) if same == now && kept == left => {}
                said => wrong.push(format!("second put: {case} -> {said:?}")),
            }
            match one.put(path, &now, Some(&left), other) {
                Ok((changed, kept)) => match one.take(path, &changed, &kept) {
                    Ok(back) if back == *text => {}
                    back => wrong.push(format!(
                        "take after change: {case} -> {changed:?} -> {back:?}"
                    )),
                },
                Err(why) => wrong.push(format!("change {why:?}: {case}")),
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_line_taken_right_after_it_is_put_gives_back_every_text_to_the_byte() {
    crossed(
        "NOTES.md",
        PROSE,
        &[
            (Kind::Line, "@shared.md", "@shared.md", "@shared.md extra"),
            (Kind::Line, "export A=", "export A=1", "export A=é"),
        ],
    );
}

#[test]
fn a_key_or_item_taken_right_after_it_is_put_gives_back_every_json_to_the_byte() {
    crossed(
        "settings.json",
        JSON,
        &[
            (Kind::Key, "extra", "true", "false"),
            (Kind::Key, "deep.er.name", "\"é\"", "{\"a\": 1}"),
            (Kind::Key, "\"with.dot\".on", "1", "[1, 2]"),
            (Kind::Item, "list", "\"z\"", "\"w\""),
            (Kind::Item, "list", "{\n  \"x\": 1\n}", "{\n  \"x\": 2\n}"),
            (Kind::Item, "fresh.list", "\"z\"", "\"w\""),
        ],
    );
}

#[test]
fn each_kind_is_refused_by_format_wherever_it_is_not_taken_however_the_words_are() {
    const WORDS: &[&str] = &["", "1", "\"x\"", "a: 1", "a\nb", "{", "\0"];
    const PROSE_FILES: &[&str] = &["a.md", "a.markdown", "a.mdc", "a.txt"];
    const SET: &[&str] = &["a.json", "a.jsonc", "a.code-workspace"];
    const NEITHER: &[&str] = &[
        "a.toml", "a.yaml", "a.yml", "a.sh", "a.conf", ".zshrc", "noending",
    ];
    let left = Left::earlier("a");
    for (kind, files) in [
        (Kind::Key, [PROSE_FILES, NEITHER].concat()),
        (Kind::Item, [PROSE_FILES, NEITHER].concat()),
        (Kind::Line, [SET, NEITHER].concat()),
    ] {
        for file in files {
            let one = piece(kind, "a");
            let path = Path::new(file);
            let refusal = Refused::Unfit(Unfit::Format);
            assert_eq!(one.fits(path), Err(Unfit::Format), "{kind:?} {file}");
            for text in ["", "a: 1\n", "{\"a\": [1]}\n", "{ /* open"] {
                assert_eq!(one.take(path, text, &left), Err(refusal));
                for words in WORDS {
                    let case = format!("{kind:?} {file} {words:?} {text:?}");
                    for known in [None, Some(&left)] {
                        let found = one.find(path, text, known, words);
                        assert_eq!(found, Err(Unfit::Format), "{case}");
                        let done = one.put(path, text, known, words);
                        assert_eq!(done, Err(refusal), "{case}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_way_that_cannot_be_read_is_refused() {
    for at in [
        "", " a", "a ", "a.", ".a", "a..b", "\"a", "\"\"", "\"a\"b", "a\nb",
    ] {
        assert_eq!(
            piece(Kind::Key, at).fits(Path::new("a.json")),
            Err(Unfit::At),
            "{at:?}"
        );
    }
}

fn swept(kind: Kind, at: &str, file: &str, text: &str, words: &str) {
    let one = piece(kind, at);
    let path = Path::new(file);
    let _ = one.fits(path);
    let _ = one.find(path, text, None, words);
    if let Ok((now, left)) = one.put(path, text, None, words) {
        let _ = one.take(path, &now, &left);
        let _ = one.put(path, &now, Some(&left), "2");
        for cut in (0..=now.len()).filter(|one| now.is_char_boundary(*one)) {
            let _ = one.take(path, &now[..cut], &left);
            let _ = one.put(path, &now[cut..], Some(&left), words);
        }
    }
    let forged = Left {
        said: words.to_owned(),
        made: Some(Made {
            lead: "é".to_owned(),
            trail: "é".to_owned(),
            old: "é".to_owned(),
            levels: 9,
            alone: true,
            heir: 3,
        }),
    };
    let _ = one.find(path, text, Some(&forged), words);
    let _ = one.put(path, text, Some(&forged), words);
    let _ = one.take(path, text, &forged);
}

#[test]
fn no_odd_text_way_or_words_makes_it_panic() {
    let texts = [
        "",
        "\u{feff}",
        "\u{feff}\u{feff}",
        "{",
        "}",
        "[",
        "\"",
        "/*",
        "{/*",
        "{\"a\":\"",
        "{\"a\": 1,,}",
        "```",
        "~~~~\n",
        "#",
        "# ",
        "---",
        "---\n",
        "é",
        "{é}",
        "\"é",
        "{\"é\":\"ñ\"}é",
        "a = \"\"\"",
        "[[a]]\n[a]",
        "\r",
        "\r\n\r\n",
        "\\",
        "\\u",
        "\\u{",
        "\\x1é",
        "{\"a\": \"\\ud800\"}",
        "{\"\\ud800\":1}",
        "\0",
        "  \n  ",
        "## é",
        "## é\né",
        "{\"é\": [1 /*é*/]}",
        "{\"é\":[\n1 // é\r\n]}",
        "é = [ # é\n]",
        "é = [\"é\",]",
        "{\"é\":{}}é",
        "{\"é\": {\r\n}}",
        "# é\n# é\n",
    ];
    let ways = [
        "é",
        "a",
        "é.é",
        "\"é\".é",
        "\"é",
        "\"\\",
        "a.",
        "##",
        "# é",
        "{",
        "\\u",
    ];
    let words = [
        "",
        "é",
        "1",
        "\"é\"",
        "{\"é\":1}",
        "[",
        "é: é",
        "`",
        "# é\né",
        "{é",
    ];
    let files = ["a.json", "a.toml", "a.yaml", "a.md", "a.sh", "a"];
    for file in files {
        for kind in [Kind::Key, Kind::Line, Kind::Item] {
            for at in ways {
                for text in texts {
                    for said in words {
                        swept(kind, at, file, text, said);
                    }
                }
            }
        }
    }
}

#[test]
fn very_deep_texts_words_and_ways_are_answered_without_a_panic() {
    let long = vec!["a"; 300].join(".");
    let deep = [
        "[".repeat(100_000),
        "{\"a\":".repeat(100_000),
        format!("{{\"a\":{}1{}}}", "[".repeat(5_000), "]".repeat(5_000)),
        format!("a = {}{}", "[".repeat(5_000), "]".repeat(5_000)),
        format!("a = {}1{}", "{a=".repeat(5_000), "}".repeat(5_000)),
        format!("[{}]\n", vec!["a"; 5_000].join(".")),
    ];
    for text in &deep {
        for file in ["a.json", "a.toml", "a.yaml", "a.md"] {
            for kind in [Kind::Key, Kind::Line, Kind::Item] {
                let one = piece(kind, "a");
                let path = Path::new(file);
                let _ = one.find(path, text, None, "1");
                let _ = one.put(path, text, None, "1");
                let _ = one.put(path, "", None, text);
            }
        }
    }
    for file in ["a.json", "a.toml"] {
        for kind in [Kind::Key, Kind::Item] {
            let one = piece(kind, &long);
            let _ = one.put(Path::new(file), "", None, "1");
        }
    }
}

fn strict(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')).is_ok()
}

#[test]
fn words_with_comments_or_a_comma_too_many_go_only_where_the_file_has_them_already() {
    let one = piece(Kind::Key, "a");
    let path = Path::new("a.json");
    for words in ["{\"b\": 1,}", "[1, // c\n2]", "{/* c */ \"b\": 1}"] {
        for text in ["", "{}\n", "{\"x\": [1]}"] {
            assert_eq!(
                one.put(path, text, None, words),
                Err(Refused::Unfit(Unfit::Words)),
                "{words:?} in {text:?}"
            );
        }
        for text in ["// mine\n{}\n", "{\"x\": 1,}"] {
            let (now, left) = put(&one, "a.json", text, words);
            assert_eq!(take(&one, "a.json", &now, &left), text, "{now:?}");
        }
    }
}

#[test]
fn a_strict_json_stays_strict_after_every_put_change_and_take() {
    let texts = JSON.iter().copied().filter(|one| strict(one)).chain([
        "{}",
        "{}\n",
        "{\"list\": []}",
        "{\"list\": [\"a\", \"old\"]}",
    ]);
    let mut many = 0;
    for text in texts {
        many += 1;
        for (kind, at, words, other) in [
            (Kind::Key, "extra", "true", "[1]"),
            (Kind::Key, "deep.er", "1", "{\"a\": []}"),
            (Kind::Item, "list", "\"z\"", "\"w\""),
            (Kind::Item, "list", "{\n  \"x\": 1\n}", "2"),
            (Kind::Item, "fresh.list", "1", "2"),
        ] {
            let one = piece(kind, at);
            let (now, left) = put(&one, "a.json", text, words);
            let (changed, kept) = again(&one, "a.json", &now, &left, other);
            let back = take(&one, "a.json", &changed, &kept);
            assert!(strict(&now) && strict(&changed), "{text:?}: {now:?}");
            assert_eq!(back, text);
            let around = changed.replacen('{', "{\"mine\": 0, ", 1);
            let cut = take(&one, "a.json", &around, &kept);
            assert!(strict(&cut), "{around:?} gave {cut:?}");
        }
    }
    assert!(many > 6);
    let one = piece(Kind::Item, "list");
    for text in [
        "{\"list\": [\"a\", \"old\"]}",
        "{\"list\": [\n  \"old\"\n]}",
    ] {
        let back = take(&one, "a.json", text, &Left::earlier("\"old\""));
        assert!(strict(&back), "{text:?} gave {back:?}");
    }
}

// Comments become blanks, so what is left can be read or searched.
fn blanked(text: &str) -> (Vec<u8>, Vec<String>) {
    let mut raw = text.as_bytes().to_vec();
    let (mut at, mut noted) = (0, Vec::new());
    while at < raw.len() {
        let from = at;
        match raw[at] {
            b'"' => {
                at += 1;
                while at < raw.len() && raw[at] != b'"' {
                    at += 1 + usize::from(raw[at] == b'\\');
                }
                at += 1;
                continue;
            }
            b'/' if raw.get(at + 1) == Some(&b'/') => {
                at += text[at..].find('\n').unwrap_or(text.len() - at);
            }
            b'/' if raw.get(at + 1) == Some(&b'*') => {
                at = text[at + 2..]
                    .find("*/")
                    .map_or(text.len(), |to| at + to + 4);
            }
            _ => {
                at += 1;
                continue;
            }
        }
        noted.push(text[from..at].trim_end().to_owned());
        raw[from..at].fill(b' ');
    }
    (raw, noted)
}

fn meant(text: &str) -> Option<serde_json::Value> {
    let (mut raw, _) = blanked(text.trim_start_matches('\u{feff}'));
    let (mut at, mut comma) = (0, None);
    while at < raw.len() {
        match raw[at] {
            b'"' => {
                at += 1;
                while at < raw.len() && raw[at] != b'"' {
                    at += 1 + usize::from(raw[at] == b'\\');
                }
                comma = None;
            }
            b',' => comma = Some(at),
            b']' | b'}' => {
                if let Some(one) = comma.take() {
                    raw[one] = b' ';
                }
            }
            one if !one.is_ascii_whitespace() => comma = None,
            _ => {}
        }
        at += 1;
    }
    match raw.iter().all(u8::is_ascii_whitespace) {
        true => Some(serde_json::json!({})),
        false => serde_json::from_slice(&raw).ok(),
    }
}

/// What the person writes by hand, one change at a time, keeping the file readable.
fn edits(text: &str) -> Vec<String> {
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut all = Vec::new();
    let with = |nth: usize, now: String| {
        let mut said: Vec<String> = lines.iter().map(|one| (*one).to_owned()).collect();
        said[nth] = now;
        said.concat()
    };
    for (nth, line) in lines.iter().enumerate() {
        let body = line.trim_end_matches(['\r', '\n']);
        let ends = &line[body.len()..];
        let pad = &body[..body.len() - body.trim_start().len()];
        for note in ["// p", "/* p */"] {
            all.push(with(nth, format!("{pad}{note}{end}{line}")));
        }
        all.push(with(nth, format!("{body} /* q */{ends}")));
        all.push(with(nth, format!("{body} // s{ends}")));
        all.push(with(
            nth,
            format!("{pad}/* r */ {}{ends}", body.trim_start()),
        ));
        if body.ends_with('{') {
            all.push(with(nth, format!("{line}{pad}  \"mine\": 1,{end}")));
        }
        if body.ends_with('[') {
            all.push(with(nth, format!("{line}{pad}  \"mine\",{end}")));
        }
        let shut = body.trim_start().chars().next();
        if let (Some(shut @ ('}' | ']')), true) = (shut, nth > 0) {
            let added = match shut {
                '}' => "\"tail\": 1",
                _ => "\"tail\"",
            };
            let before = lines[nth - 1].trim_end_matches(['\r', '\n']);
            let comma = match before.ends_with([',', '{', '[']) {
                true => "",
                false => ",",
            };
            let mut said: Vec<String> = lines.iter().map(|one| (*one).to_owned()).collect();
            said[nth - 1] = format!("{before}{comma}{end}{pad}  {added}{end}");
            all.push(said.concat());
        }
    }
    all.push(format!("// p{end}{text}"));
    all.push(format!("{text}/* p */{end}"));
    all.push(text.replacen('{', "{\"mine\": 1, ", 1));
    all.push(text.replacen('[', "[\"mine\", ", 1));
    all.push(text.replace("\n  ", "\n      "));
    all.push(text.replace("\n  ", "\n\t"));
    all.retain(|one| one != text && meant(one).is_some());
    all
}

/// What the person has in `edited` and lost in `back`, when the piece was taken from it.
fn lost(one: &Piece, words: &str, was: &str, edited: &str, back: &str) -> Option<String> {
    if blanked(edited).1 != blanked(back).1 {
        return Some("comments".to_owned());
    }
    let steps = one.steps().ok()?;
    let (holder, name) = match one.kind {
        Kind::Key => steps.split_at(steps.len() - 1),
        _ => steps.split_at(steps.len()),
    };
    let before = meant(was)?;
    let mut wanted = meant(edited)?;
    let way = |steps: &[String]| -> String {
        steps
            .iter()
            .map(|one| format!("/{}", one.replace('~', "~0").replace('/', "~1")))
            .collect()
    };
    match (wanted.pointer_mut(&way(holder))?, name.first()) {
        (serde_json::Value::Object(all), Some(name)) => drop(all.remove(name)),
        (serde_json::Value::Array(all), None) => {
            let said = meant_value(words)?;
            let at = all.iter().position(|one| *one == said)?;
            all.remove(at);
        }
        _ => return Some("the piece is not where it was put".to_owned()),
    }
    // Something of the person inside an empty one keeps it there, and all above it.
    let noted = blanked(edited).1.len() > blanked(was).1.len();
    let mut may = vec![wanted.clone()];
    for deep in (1..=holder.len()).rev() {
        let bare = wanted.pointer(&way(&holder[..deep])).is_some_and(|one| {
            one.as_object().is_some_and(serde_json::Map::is_empty)
                || one.as_array().is_some_and(Vec::is_empty)
        });
        if bare && before.pointer(&way(&holder[..deep])).is_none() {
            let above = wanted.pointer_mut(&way(&holder[..deep - 1]))?;
            above.as_object_mut()?.remove(&holder[deep - 1]);
            may.push(wanted.clone());
        }
    }
    let got = meant(back)?;
    if got != wanted && !(noted && may.contains(&got)) {
        return Some(format!("meaning, wanted {wanted}"));
    }
    // Taking only removes: every byte left, blanks too, was already there in that order.
    let mut from = edited.bytes();
    if !back.bytes().all(|one| from.any(|other| other == one)) {
        return Some("something is there that was not".to_owned());
    }
    // What the person wrote in lines of its own keeps its indentation, wherever it ends up.
    let alone = [
        "\"mine\"",
        "\"mine\": 1",
        "\"tail\"",
        "\"tail\": 1",
        "// p",
        "/* p */",
    ];
    edited
        .lines()
        .map(|line| line.trim_end().trim_end_matches(','))
        .find(|line| alone.contains(&line.trim()) && !back.contains(line))
        .map(|line| format!("a line of theirs: {line:?}"))
}

fn meant_value(words: &str) -> Option<serde_json::Value> {
    meant(&format!("[{words}]"))?.as_array()?.first().cloned()
}

/// Puts them in their order, takes them in the one given, and says what did not come back to mean the same.
fn gone_in(text: &str, pieces: &[(Kind, &str, &str)], order: &[usize]) -> Option<String> {
    let path = Path::new("a.json");
    let mut now = text.to_owned();
    let mut all = Vec::new();
    for (kind, at, words) in pieces {
        let one = piece(*kind, at);
        match one.put(path, &now, None, words) {
            Ok((then, left)) => {
                now = then;
                all.push((one, left));
            }
            Err(why) => return Some(format!("put {kind:?} {at}: {why:?}")),
        }
    }
    let full = now.clone();
    let mut there: Vec<usize> = (0..all.len()).collect();
    for nth in order {
        let (one, was) = all[*nth].clone();
        if was.made.is_none() {
            continue;
        }
        now = match one.take(path, &now, &was) {
            Ok(back) => back,
            Err(why) => return Some(format!("take {one:?} from {now:?}: {why:?}")),
        };
        there.retain(|other| other != nth);
        for other in &there {
            let (heir, left) = &mut all[*other];
            heir.inherits(left, &one, &was);
        }
    }
    (meant(&now) != meant(text)).then(|| format!("{full:?} left {now:?}"))
}

fn orders(many: usize) -> Vec<Vec<usize>> {
    match many {
        0 => vec![Vec::new()],
        _ => orders(many - 1)
            .into_iter()
            .flat_map(|one| {
                (0..many).map(move |at| {
                    let mut with = one.clone();
                    with.insert(at, many - 1);
                    with
                })
            })
            .collect(),
    }
}
