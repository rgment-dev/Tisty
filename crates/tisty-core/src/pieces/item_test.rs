use super::*;

const FILE: &str = "settings.json";
const LIST: &str = "{\n  \"list\": [\n    \"a\",\n    \"b\"\n  ]\n}\n";

#[test]
fn a_list_made_for_an_item_goes_with_it_and_one_of_the_person_stays_empty() {
    for (file, text, at) in [
        (FILE, "", "a.list"),
        (FILE, "{}\n", "a.list"),
        (FILE, "{\"a\": {\"list\": []}}\n", "a.list"),
        (FILE, "{\n  \"list\": [\n  ]\n}\n", "list"),
        (FILE, "{\"list\": [ /* none */ ]}", "list"),
    ] {
        let one = piece(Kind::Item, at);
        let (now, left) = put(&one, file, text, "\"x\"");
        assert_eq!(take(&one, file, &now, &left), text, "{now:?}");
    }
}

#[test]
fn an_identical_item_that_was_there_is_adopted_and_left_alone() {
    let one = piece(Kind::Item, "list");
    let path = Path::new(FILE);
    let (now, left) = put(&one, FILE, LIST, "\"a\"");
    assert_eq!((now.as_str(), &left.made), (LIST, &None));
    assert_eq!(
        one.put(path, LIST, Some(&left), "\"z\""),
        Err(Refused::NotOurs)
    );
    assert_eq!(one.take(path, LIST, &left), Err(Refused::NotOurs));
}

#[test]
fn an_item_that_only_moved_is_known_by_its_value_and_stays_where_it_is() {
    let one = piece(Kind::Item, "list");
    let (_, left) = put(&one, FILE, LIST, "\"z\"");
    let moved = "{\n  \"list\": [\n    \"b\",\n    \"z\",\n    \"a\"\n  ]\n}\n";
    let (now, _) = again(&one, FILE, moved, &left, "\"z\"");
    assert_eq!(now, moved);
    let (changed, _) = again(&one, FILE, moved, &left, "\"w\"");
    assert_eq!(changed, moved.replace("\"z\"", "\"w\""));
    assert_eq!(
        take(&one, FILE, moved, &left),
        "{\n  \"list\": [\n    \"b\",\n    \"a\"\n  ]\n}\n"
    );
}

#[test]
fn an_item_changed_keeps_its_place_before_what_the_person_added() {
    let one = piece(Kind::Item, "list");
    let (now, left) = put(&one, FILE, LIST, "\"z\"");
    let around = now.replace("\"z\"", "\"z\",\n    \"mine\"");
    let (changed, kept) = again(&one, FILE, &around, &left, "\"w\"");
    assert_eq!(changed, around.replace("\"z\"", "\"w\""));
    assert_eq!(
        take(&one, FILE, &changed, &kept),
        LIST.replace("\"b\"", "\"b\",\n    \"mine\"")
    );
}

#[test]
fn what_the_person_writes_around_an_item_stays_when_it_is_taken() {
    let one = piece(Kind::Item, "list");
    let (now, left) = put(&one, FILE, LIST, "\"z\"");
    let before = now.replace("\"a\"", "\"first\",\n    \"a\"");
    assert_eq!(
        take(&one, FILE, &before, &left),
        LIST.replace("\"a\"", "\"first\",\n    \"a\"")
    );
    let noted = now.replace("\"z\"", "\"z\", // mine");
    let back = take(&one, FILE, &noted, &left);
    assert!(
        back.contains("// mine") && !back.contains("\"z\""),
        "{noted:?} gave {back:?}"
    );
}

#[test]
fn a_list_made_for_an_item_stays_while_the_person_keeps_something_in_it() {
    let one = piece(Kind::Item, "made.list");
    let (now, left) = put(&one, FILE, "{}\n", "\"z\"");
    for added in ["\"mine\"", "// mine"] {
        let around = match added.starts_with('/') {
            true => now.replace("\"z\"", &format!("\"z\" {added}\n")),
            false => now.replace("\"z\"", &format!("\"z\",\n      {added}")),
        };
        let back = take(&one, FILE, &around, &left);
        assert!(
            back.contains(added) && back.contains("\"list\"") && !back.contains("\"z\""),
            "{around:?} gave {back:?}"
        );
    }
}

#[test]
fn an_item_edited_removed_or_doubled_by_hand_waits() {
    let one = piece(Kind::Item, "list");
    let path = Path::new(FILE);
    let (now, left) = put(&one, FILE, LIST, "\"z\"");
    for text in [now.replace("\"z\"", "\"zz\""), LIST.to_owned()] {
        assert_eq!(
            one.put(path, &text, Some(&left), "\"w\""),
            Err(Refused::Gone)
        );
        assert_eq!(one.take(path, &text, &left), Err(Refused::Gone));
    }
    let rewritten = now.replace("\"z\"", "\"\\u007a\"");
    assert_eq!(one.take(path, &rewritten, &left), Err(Refused::Edited));
    let twice = now.replace("\"z\"", "\"z\",\n    \"z\"");
    assert_eq!(
        one.put(path, &twice, Some(&left), "\"w\""),
        Err(Refused::Against(Against::Repeated))
    );
    assert_eq!(
        one.take(path, &twice, &left),
        Err(Refused::Against(Against::Repeated))
    );
}

#[test]
fn only_a_list_that_is_there_with_nothing_in_it_is_said_to_be_bare() {
    for (kind, at, file, text, words, bare) in [
        (Kind::Item, "list", FILE, "{\"list\": []}", "1", true),
        (
            Kind::Item,
            "a.list",
            FILE,
            "{\"a\": {\"list\": [ // none\n]}}",
            "1",
            true,
        ),
        (Kind::Item, "list", FILE, "{\"list\": [2]}", "1", false),
        (Kind::Item, "list", FILE, "{\"list\": [1]}", "1", false),
        (Kind::Item, "list", FILE, "{}", "1", false),
        (Kind::Item, "list", FILE, "", "1", false),
        (Kind::Key, "a", FILE, "{\"a\": []}", "1", false),
        (Kind::Key, "a.b", FILE, "{\"a\": {}}", "1", false),
        (Kind::Line, "a", "a.md", "", "a", false),
    ] {
        let found = piece(kind, at).find(Path::new(file), text, None, words);
        assert_eq!(found.map(|one| one.bare), Ok(bare), "{kind:?} {text:?}");
    }
}

#[test]
fn an_item_written_by_hand_where_ours_was_is_not_ours() {
    let one = piece(Kind::Item, "list");
    let path = Path::new(FILE);
    let (now, left) = put(&one, FILE, LIST, "\"z\"");
    let theirs = now.replace("\"z\"", "\"mine\"");
    let (same, kept) = again(&one, FILE, &theirs, &left, "\"mine\"");
    assert_eq!((same.as_str(), &kept.made), (theirs.as_str(), &None));
    assert_eq!(one.take(path, &theirs, &kept), Err(Refused::NotOurs));
}

#[test]
fn a_value_whose_comment_was_joined_with_the_next_line_is_not_taken_for_ours() {
    let one = piece(Kind::Item, "list");
    let path = Path::new(FILE);
    let words = "{\n  \"a\": 1, // n\n  \"b\": 2\n}";
    let (now, left) = put(&one, FILE, "// c\n{\n  \"list\": []\n}\n", words);
    let from = now.find("// n").map_or(0, |at| at + 4);
    let to = from + now[from..].find('"').unwrap_or(0);
    let joined = format!("{}{}", &now[..from], &now[to..]);
    assert_eq!(
        one.put(path, &joined, Some(&left), "3"),
        Err(Refused::Gone),
        "{joined:?}"
    );
    assert_eq!(one.take(path, &joined, &left), Err(Refused::Gone));
}

fn both_gone(file: &str, text: &str, first: usize, mine: bool) -> String {
    let one = piece(Kind::Item, "hooks.Stop");
    let (now, a) = put(&one, file, text, "\"a\"");
    let (now, b) = put(&one, file, &now, "\"b\"");
    let now = match mine {
        true => now.replacen("\"b\"", "\"b\", \"mine\"", 1),
        false => now,
    };
    let mut lefts = [a, b];
    let second = 1 - first;
    let now = take(&one, file, &now, &lefts[first]);
    let was = lefts[first].clone();
    one.inherits(&mut lefts[second], &one, &was);
    take(&one, file, &now, &lefts[second])
}

#[test]
fn a_list_made_for_two_items_goes_with_the_last_one_and_what_was_the_persons_stays() {
    let mut wrong = Vec::new();
    for text in [
        "{}",
        "{}\n",
        "{\"hooks\": {}}\n",
        "{\"hooks\": {\"Stop\": []}}\n",
    ] {
        for first in [0, 1] {
            let back = both_gone(FILE, text, first, false);
            let meant = |one: &str| serde_json::from_str::<serde_json::Value>(one).ok();
            if meant(&back) != meant(text) {
                wrong.push(format!("{first} first on {text:?} left {back:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    for first in [0, 1] {
        let back = both_gone(FILE, "{}\n", first, true);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&back).ok(),
            Some(serde_json::json!({"hooks": {"Stop": ["mine"]}})),
            "{back:?}"
        );
    }
}

#[test]
fn a_list_made_in_a_file_with_a_mark_is_taken_to_the_byte() {
    for text in [
        "\u{feff}",
        "\u{feff}{}",
        "\u{feff}// c\n{\n  \"x\": 1\n}\n",
        "\u{feff}{\r\n  \"list\": []\r\n}\r\n",
    ] {
        let one = piece(Kind::Item, "list");
        let (now, left) = put(&one, FILE, text, "1");
        assert!(now.starts_with('\u{feff}'), "{now:?}");
        assert_eq!(take(&one, FILE, &now, &left), text, "{now:?}");
    }
}

fn two_gone(text: &str, ats: [&str; 2], first: usize, mine: bool) -> String {
    let pieces = ats.map(|at| piece(Kind::Item, at));
    let (now, a) = put(&pieces[0], FILE, text, "1");
    let (now, b) = put(&pieces[1], FILE, &now, "2");
    let now = match mine {
        true => now.replacen('{', "{\"kept\": 0, ", 1),
        false => now,
    };
    let mut lefts = [a, b];
    let second = 1 - first;
    let now = take(&pieces[first], FILE, &now, &lefts[first]);
    let was = lefts[first].clone();
    pieces[second].inherits(&mut lefts[second], &pieces[first], &was);
    take(&pieces[second], FILE, &now, &lefts[second])
}

fn meant(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap_or(serde_json::Value::Null)
}

#[test]
fn what_was_made_for_two_lists_goes_with_the_last_one_and_the_empty_names_of_the_person_stay() {
    let mut wrong = Vec::new();
    for text in [
        "{}\n",
        "{\"x\": {}}\n",
        "{\"x\": {\"y\": {}}}\n",
        "{\"x\": {\"y\": {\"a\": []}}}\n",
        "{\"t\": {}}\n",
    ] {
        for ats in [["x.y.a", "x.b"], ["x.y.a", "x.y.b"], ["t.a", "t.b"]] {
            for first in [0, 1] {
                let back = two_gone(text, ats, first, false);
                if meant(&back) != meant(text) {
                    wrong.push(format!("{ats:?} {first} first on {text:?} left {back:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    for first in [0, 1] {
        let back = two_gone("{}\n", ["x.y.a", "x.b"], first, true);
        assert_eq!(meant(&back), serde_json::json!({"kept": 0}), "{back:?}");
    }
}

#[test]
fn a_strict_json_takes_no_comment_and_one_that_has_them_already_does() {
    let one = piece(Kind::Item, "list");
    let path = Path::new(FILE);
    for words in ["{\"b\": 1,}", "[1, // c\n2]", "{/* c */ \"b\": 1}"] {
        for text in ["", "{}\n", "{\"list\": [1]}"] {
            assert_eq!(
                one.put(path, text, None, words),
                Err(Refused::Unfit(Unfit::Words)),
                "{words:?} in {text:?}"
            );
        }
        for text in ["// mine\n{}\n", "{\"x\": 1,}"] {
            let (now, left) = put(&one, FILE, text, words);
            assert_eq!(take(&one, FILE, &now, &left), text, "{now:?}");
        }
    }
}

#[test]
fn something_else_where_the_way_goes_bad_files_and_bad_words_are_refused() {
    let one = piece(Kind::Item, "a.b");
    let path = Path::new(FILE);
    for (text, words, why) in [
        ("{\"a\": 1}", "1", Unfit::Place),
        ("{\"a\": {\"b\": 1}}", "1", Unfit::Place),
        ("{ /* open", "1", Unfit::Unreadable),
        ("[1]", "1", Unfit::Unreadable),
        ("", "", Unfit::Words),
        ("", "bare words", Unfit::Words),
        ("", "1, 2", Unfit::Words),
        ("", "1 // c", Unfit::Words),
    ] {
        assert_eq!(
            one.put(path, text, None, words),
            Err(Refused::Unfit(why)),
            "{text:?} {words:?}"
        );
    }
}

const EDITED: &[&str] = &[
    "",
    "{}\n",
    "{\n  \"a\": 1\n}\n",
    "{\n  \"x\": {},\n  \"list\": []\n}\n",
    "{\n  // mine\n  \"list\": [\n    \"a\", // why\n    \"b\"\n  ]\n}\n",
    "{\r\n  \"list\": [\r\n    \"a\"\r\n  ]\r\n}\r\n",
    "{\"list\": [\"a\"], \"x\": {\"w\": 1}}",
];

#[test]
fn whatever_the_person_writes_between_putting_and_taking_is_kept_or_the_take_is_refused() {
    let path = Path::new(FILE);
    let (mut taken, mut refused, mut wrong) = (0, 0, Vec::new());
    for text in EDITED {
        for (kind, at, words) in [
            (Kind::Key, "k", "1"),
            (Kind::Key, "x.y.k", "{\n  \"z\": 2\n}"),
            (Kind::Item, "list", "\"z\""),
            (Kind::Item, "list", "{\n  \"z\": 3\n}"),
            (Kind::Item, "x.fresh", "7"),
        ] {
            let one = piece(kind, at);
            let (now, left) = put(&one, FILE, text, words);
            for edited in edits(&now) {
                match one.take(path, &edited, &left) {
                    Ok(back) => {
                        taken += 1;
                        if let Some(why) = lost(&one, words, text, &edited, &back) {
                            wrong.push(format!("{kind:?} {at}: {why}\n  {edited:?}\n  {back:?}"));
                        }
                    }
                    Err(_) => refused += 1,
                }
            }
        }
    }
    wrong.sort_by_key(String::len);
    assert!(
        wrong.is_empty(),
        "{} wrong of {taken}:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(6)].join("\n")
    );
    assert!(taken > refused * 3, "{taken} taken, {refused} refused");
}

#[test]
fn two_or_three_pieces_taken_in_any_order_leave_what_the_file_meant() {
    let all = [
        (Kind::Key, "x.y.a", "1"),
        (Kind::Item, "x.y.list", "2"),
        (Kind::Key, "x.b", "3"),
        (Kind::Item, "x.list", "4"),
        (Kind::Key, "c", "5"),
        (Kind::Item, "t", "6"),
        (Kind::Item, "x.y.list", "7"),
    ];
    let mut wrong = Vec::new();
    for text in [
        "",
        "{}\n",
        "{\"x\": {}}\n",
        "{\n  \"x\": {\n    \"y\": {}\n  }\n}\n",
        "{\"x\": {\"y\": {\"list\": []}}, \"t\": []}\n",
        "// c\n{\n  \"x\": {\n    \"list\": [] // none\n  }\n}\n",
        "\u{feff}{\r\n  \"mine\": 0\r\n}\r\n",
    ] {
        for first in 0..all.len() {
            for second in 0..all.len() {
                for third in 0..=all.len() {
                    let mut chosen = vec![first, second];
                    chosen.extend((third < all.len()).then_some(third));
                    let apart = chosen
                        .iter()
                        .enumerate()
                        .all(|(nth, one)| !chosen[..nth].contains(one));
                    if !apart {
                        continue;
                    }
                    let pieces: Vec<_> = chosen.iter().map(|one| all[*one]).collect();
                    for order in orders(pieces.len()) {
                        if let Some(why) = gone_in(text, &pieces, &order) {
                            wrong.push(format!("{chosen:?} {order:?} on {text:?}: {why}"));
                        }
                    }
                }
            }
        }
    }
    wrong.sort_by_key(String::len);
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(6)].join("\n")
    );
}
