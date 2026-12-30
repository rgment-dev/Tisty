use super::*;

const FILE: &str = "settings.json";

#[test]
fn what_was_made_to_hold_a_key_goes_with_it_and_what_was_there_stays() {
    for (text, at) in [
        ("", "a.b.c"),
        ("  \n", "a"),
        ("\u{feff}", "a"),
        ("{}", "a.b"),
        ("{}\n", "a.b"),
        ("{\n}\n", "a"),
        ("{\"a\": {}}\n", "a.b"),
        ("{\r\n  \"a\": {\r\n  }\r\n}\r\n", "a.b.c"),
    ] {
        let one = piece(Kind::Key, at);
        let (now, left) = put(&one, FILE, text, "1");
        assert_eq!(take(&one, FILE, &now, &left), text, "{now:?}");
    }
}

#[test]
fn an_identical_key_that_was_there_is_adopted_and_left_alone() {
    let one = piece(Kind::Key, "theme");
    let path = Path::new(FILE);
    let text = "{ \"theme\": \"dark\" }\n";
    let (now, left) = put(&one, FILE, text, "\"dark\"");
    assert_eq!((now.as_str(), &left.made), (text, &None));
    assert_eq!(
        one.put(path, text, Some(&left), "\"light\""),
        Err(Refused::NotOurs)
    );
    assert_eq!(one.take(path, text, &left), Err(Refused::NotOurs));
    assert_eq!(
        one.put(path, text, None, "\"light\""),
        Err(Refused::Against(Against::Foreign))
    );
}

#[test]
fn a_key_edited_removed_or_said_twice_by_hand_waits() {
    let one = piece(Kind::Key, "name");
    let path = Path::new(FILE);
    let text = "{\n  \"x\": 1\n}\n";
    let (now, left) = put(&one, FILE, text, "\"ours\"");
    let edited = now.replace("ours", "theirs");
    assert_eq!(
        one.put(path, &edited, Some(&left), "\"new\""),
        Err(Refused::Edited)
    );
    assert_eq!(one.take(path, &edited, &left), Err(Refused::Edited));
    assert_eq!(
        one.put(path, text, Some(&left), "\"new\""),
        Err(Refused::Gone)
    );
    assert_eq!(one.take(path, text, &left), Err(Refused::Gone));
    let twice = "{\n  \"name\": \"ours\",\n  \"x\": 1,\n  \"name\": \"ours\"\n}\n";
    let repeated = Refused::Against(Against::Repeated);
    assert_eq!(one.put(path, twice, Some(&left), "\"new\""), Err(repeated));
    assert_eq!(one.take(path, twice, &left), Err(repeated));
}

#[test]
fn a_key_changed_keeps_its_place_among_those_of_the_person() {
    let one = piece(Kind::Key, "b");
    let (now, left) = put(&one, FILE, "{\n  \"a\": 1\n}\n", "2");
    let around = now.replace("\"a\": 1", "\"a\": 1,\n  \"c\": 3");
    let (changed, _) = again(&one, FILE, &around, &left, "\"é\"");
    assert_eq!(changed, around.replace("\"b\": 2", "\"b\": \"é\""));
}

#[test]
fn what_the_person_writes_around_a_key_stays_when_it_is_taken() {
    let one = piece(Kind::Key, "b");
    let (now, left) = put(&one, FILE, "{\n  \"a\": 1\n}\n", "2");
    assert_eq!(now, "{\n  \"b\": 2,\n  \"a\": 1\n}\n");
    let around = "{\n  // mine\n  \"b\": 2,\n  \"c\": 3,\n  \"a\": 1,\n  \"d\": 4\n}\n";
    assert_eq!(
        take(&one, FILE, around, &left),
        "{\n  // mine\n  \"c\": 3,\n  \"a\": 1,\n  \"d\": 4\n}\n"
    );
}

#[test]
fn an_object_made_for_a_key_stays_while_the_person_keeps_something_in_it() {
    let one = piece(Kind::Key, "made.ours");
    let (now, left) = put(&one, FILE, "{}\n", "1");
    for added in ["\"theirs\": 2", "// theirs"] {
        let around = match added.starts_with('/') {
            true => now.replace("\"ours\": 1", &format!("\"ours\": 1 {added}\n")),
            false => now.replace("\"ours\": 1", &format!("\"ours\": 1,\n    {added}")),
        };
        let back = take(&one, FILE, &around, &left);
        assert!(
            back.contains("\"made\"") && back.contains(added) && !back.contains("ours\""),
            "{around:?} gave {back:?}"
        );
    }
}

#[test]
fn something_else_where_the_way_goes_bad_files_and_bad_words_are_refused() {
    let one = piece(Kind::Key, "a.b");
    let path = Path::new(FILE);
    for (text, words, why) in [
        ("{\"a\": 1}", "1", Unfit::Place),
        ("{ /* open", "1", Unfit::Unreadable),
        ("[1]", "1", Unfit::Unreadable),
        ("", "", Unfit::Words),
        ("", "bare words", Unfit::Words),
        ("", "1, \"b\": 2", Unfit::Words),
        ("", "1 // c", Unfit::Words),
    ] {
        assert_eq!(
            one.put(path, text, None, words),
            Err(Refused::Unfit(why)),
            "{text:?} {words:?}"
        );
    }
}

#[test]
fn a_key_written_by_hand_where_ours_was_is_not_ours() {
    let one = piece(Kind::Key, "name");
    let (now, left) = put(&one, FILE, "{}\n", "\"ours\"");
    let theirs = now.replace("ours", "mine");
    let (same, kept) = again(&one, FILE, &theirs, &left, "\"mine\"");
    assert_eq!((same.as_str(), &kept.made), (theirs.as_str(), &None));
    assert_eq!(
        one.take(Path::new(FILE), &theirs, &kept),
        Err(Refused::NotOurs)
    );
}

#[test]
fn a_key_whose_comment_was_joined_with_the_next_line_is_not_taken_for_ours() {
    let one = piece(Kind::Key, "name");
    let path = Path::new(FILE);
    let (now, left) = put(&one, FILE, "// c\n{}\n", "[\n  1, // n\n  2\n]");
    let from = now.find("// n").map_or(0, |at| at + 4);
    let to = from + now[from..].find('2').unwrap_or(0);
    let joined = format!("{}{}", &now[..from], &now[to..]);
    assert_eq!(
        one.put(path, &joined, Some(&left), "3"),
        Err(Refused::Edited),
        "{joined:?}"
    );
    assert_eq!(one.take(path, &joined, &left), Err(Refused::Edited));
}

#[test]
fn a_version_put_in_an_empty_file_goes_with_it_beside_an_item_in_either_order() {
    let one = piece(Kind::Key, "version");
    let (now, left) = put(&one, FILE, "", "1");
    assert_eq!(now, "{\n  \"version\": 1\n}\n");
    assert_eq!(take(&one, FILE, &now, &left), "");
    let pieces = [(Kind::Key, "version", "1"), (Kind::Item, "hooks.stop", "2")];
    for text in ["", "{}\n"] {
        for order in orders(2) {
            assert_eq!(gone_in(text, &pieces, &order), None, "{text:?} {order:?}");
        }
    }
}
