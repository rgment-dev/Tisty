use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;
use crate::pieces::json;
use crate::veiled::{Hides, Seal, holds_a_mark, veiled};

const FILE: &str = "settings.json";
const NOTES: &str = "notes.md";
const TOKEN: &str = "ghp_FAKEsecretTOKEN1234567890abcdefgh";
const OTHER_TOKEN: &str = "ghp_FAKEotherTOKEN0987654321zyxwvuts";

fn piece(kind: Kind, at: &str) -> Piece {
    Piece {
        kind,
        at: at.to_owned(),
    }
}

fn list() -> Piece {
    piece(Kind::Item, "list")
}

fn exports() -> Piece {
    piece(Kind::Line, "export")
}

fn path(one: &Piece) -> &'static Path {
    Path::new(match one.kind {
        Kind::Line | Kind::Section => NOTES,
        Kind::Key | Kind::Item => FILE,
    })
}

fn apart(one: &Piece, text: &str, says: &str) -> Result<Apart, Refused> {
    one.apart(path(one), text, text, says)
}

fn taken(one: &Piece, text: &str, says: &str) -> Apart {
    apart(one, text, says).unwrap_or_else(|why| panic!("{why:?}: {says:?} from {text:?}"))
}

fn back(one: &Piece, text: &str, out: &Apart, was: &str) -> Result<Back, Refused> {
    one.back(path(one), text, &out.said, (was, &out.now))
}

fn bare(text: &str) -> String {
    text.chars()
        .filter(|one| !one.is_whitespace() && *one != ',')
        .collect()
}

fn only_it_left(was: &str, out: &Apart) {
    let (before, said) = (bare(was), bare(&out.said));
    let now = bare(&out.now);
    let fits = before
        .match_indices(&said)
        .any(|(at, _)| format!("{}{}", &before[..at], &before[at + said.len()..]) == now);
    assert!(fits, "{was:?} gave {:?} without {:?}", out.now, out.said);
    let commas = |text: &str| text.matches(',').count();
    let gone = commas(was) - commas(&out.said);
    assert!(
        gone.saturating_sub(commas(&out.now)) <= 1 && commas(&out.now) <= gone,
        "{was:?} gave {:?}",
        out.now
    );
    assert_eq!(
        was.starts_with('\u{feff}'),
        out.now.starts_with('\u{feff}'),
        "{was:?}"
    );
    if was.contains("\r\n") {
        let lone = out.now.replace("\r\n", "");
        assert!(!lone.contains(['\r', '\n']), "{:?}", out.now);
    }
}

fn out_and_back(one: &Piece, was: &str, says: &str) -> Apart {
    let out = taken(one, was, says);
    only_it_left(was, &out);
    assert_eq!(
        back(one, &out.now, &out, was),
        Ok(Back::There(was.to_owned())),
        "{was:?}"
    );
    out
}

fn shapes(items: &[&str]) -> Vec<String> {
    let inline = items.join(", ");
    let tight = items.join(",");
    let lines = items.join(",\n    ");
    let tabbed = items.join(",\n\t\t");
    let before = items.join(",\n    // before\n    ");
    let after = items.join(", // after\n    ");
    let beside = items.join(" /* beside */, ");
    let plain = vec![
        format!("{{\"list\": [{inline}]}}"),
        format!("{{\"list\":[{tight}],\"z\":1}}\n"),
        format!("{{\"list\": [ {inline}, ]}}\n"),
        format!("{{\n  \"list\": [\n    {lines}\n  ]\n}}\n"),
        format!("{{\n  \"list\": [\n    {lines},\n  ]\n}}"),
        format!("{{\n\t\"list\": [\n\t\t{tabbed}\n\t]\n}}\n"),
        format!("{{\n  \"list\": [\n    // before\n    {before}\n  ]\n}}\n"),
        format!("{{\n  \"list\": [\n    {after} // after\n  ]\n}}\n"),
        format!("{{\n  \"list\": [\n    {after}, // after\n  ]\n}}\n"),
        format!("{{\"list\": [/* lead */ {beside} /* beside */]}}"),
        format!("{{\"list\": [\n  {lines}], \"kept\": [{inline}]}}\n"),
    ];
    let crlf = plain.iter().map(|one| one.replace('\n', "\r\n"));
    let marked = plain.iter().map(|one| format!("\u{feff}{one}"));
    plain.iter().cloned().chain(crlf).chain(marked).collect()
}

#[test]
fn an_item_in_any_place_of_any_shape_leaves_alone_and_returns_to_the_byte() {
    let all: [&[&str]; 3] = [
        &["\"only é\""],
        &["\"first\"", "\"middle 漢\"", "\"last\""],
        &["{\"a\": [1, 2]}", "[[\"x\"], []]", "{\"b\": \"// no, [\"}"],
    ];
    let mut wrong = Vec::new();
    for items in all {
        for was in shapes(items) {
            for says in items {
                let tried = catch_unwind(AssertUnwindSafe(|| {
                    let out = out_and_back(&list(), &was, says);
                    assert_eq!(out.said, *says);
                    assert_eq!(json::comments(&out.now), json::comments(&was), "{was:?}");
                }));
                if tried.is_err() {
                    wrong.push(format!("{says} from {was:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} failed: {wrong:#?}", wrong.len());
}

#[test]
fn the_file_left_after_an_item_reads_as_expected() {
    for (was, says, now) in [
        ("{\"list\": [1, 2, 3]}", "1", "{\"list\": [2, 3]}"),
        ("{\"list\": [1, 2, 3]}", "2", "{\"list\": [1, 3]}"),
        ("{\"list\": [1, 2, 3]}", "3", "{\"list\": [1, 2]}"),
        ("{\"list\": [1]}", "1", "{\"list\": []}"),
        (
            "{\n  \"list\": [\n    1, // one\n    2 // two\n  ]\n}\n",
            "2",
            "{\n  \"list\": [\n    1 // one\n     // two\n  ]\n}\n",
        ),
    ] {
        assert_eq!(taken(&list(), was, says).now, now, "{says} from {was:?}");
    }
}

#[test]
fn words_with_other_blanks_than_the_file_find_the_item_and_keep_its_own_words() {
    let was = "{\"list\": [1, {\"a\":  [1,\n 2]}]}";
    let out = out_and_back(&list(), was, "{ \"a\" : [ 1 , 2 ] }");
    assert_eq!(out.said, "{\"a\":  [1,\n 2]}");
}

#[test]
fn a_nested_list_under_names_written_with_escapes_is_reached() {
    let one = piece(Kind::Item, "\"a.b\".list");
    let was = "{\"a\\u002eb\": {\"l\\u0069st\": [[1], [2, [3]]]}, \"list\": [[1]]}";
    let out = out_and_back(&one, was, "[2,[3]]");
    assert_eq!(out.now, was.replace(", [2, [3]]", ""));
}

#[test]
fn items_that_read_the_same_but_for_blanks_are_refused() {
    let was = "{\"list\": [{\"a\": 1}, {\"a\":1}]}";
    assert_eq!(
        apart(&list(), was, "{\"a\": 1}"),
        Err(Refused::Against(Against::Repeated))
    );
}

#[test]
fn an_item_that_means_the_same_as_another_written_with_escapes_is_refused() {
    let was = "{\"list\": [\"a\", \"\\u0061\"]}";
    let out = apart(&list(), was, "\"a\"");
    assert!(out.is_err(), "{out:?}");
}

#[test]
fn an_item_that_means_the_same_as_another_with_its_names_reordered_is_refused() {
    let was = "{\"list\": [{\"a\": 1, \"b\": 2}, {\"b\": 2, \"a\": 1}]}";
    let out = apart(&list(), was, "{\"a\": 1, \"b\": 2}");
    assert!(out.is_err(), "{out:?}");
}

#[test]
fn what_is_not_there_and_what_is_a_key_are_refused() {
    let was = "{\"list\": [1], \"theme\": \"dark\"}";
    assert_eq!(apart(&list(), was, "2"), Err(Refused::Gone));
    assert_eq!(
        apart(&piece(Kind::Key, "theme"), was, "\"dark\""),
        Err(Refused::Unfit(Unfit::Format))
    );
    assert_eq!(apart(&list(), "{}", "1"), Err(Refused::Gone));
}

#[test]
fn an_item_that_connects_a_server_and_a_list_of_servers_are_not_taken() {
    let was = "{\"list\": [{\"mcpServers\": {}}], \"mcpServers\": [1]}";
    let connects = Err(Refused::Unfit(Unfit::Connects));
    assert_eq!(apart(&list(), was, "{\"mcpServers\": {}}"), connects);
    let servers = piece(Kind::Item, "mcpServers");
    assert_eq!(apart(&servers, was, "1"), connects);
    let done = servers.back(Path::new(FILE), "{}", "1", (was, "{}"));
    assert_eq!(done, Err(Refused::Unfit(Unfit::Connects)));
}

#[test]
fn an_item_that_connects_a_server_is_not_put_back_in_a_changed_file() {
    let said = "{\"mcpServers\": {}}";
    let was = "{\"list\": [{\"mcpServers\": {}}]}";
    let done = list().back(Path::new(FILE), "{\"z\": 1}", said, (was, "{\"list\": []}"));
    assert_eq!(done, Err(Refused::Unfit(Unfit::Connects)));
}

#[test]
fn an_item_that_connects_a_server_is_not_put_back_in_an_untouched_file() {
    let said = "{\"mcpServers\": {}}";
    let was = "{\"list\": [{\"mcpServers\": {}}]}";
    let after = "{\"list\": []}";
    let done = list().back(Path::new(FILE), after, said, (was, after));
    assert_eq!(done, Err(Refused::Unfit(Unfit::Connects)));
}

fn covered(text: &str) -> String {
    let seal = Seal::new([0; 32], "x");
    let shown = veiled(text, Hides::Known, &seal).text;
    assert!(shown != text && holds_a_mark(&shown), "{shown}");
    shown
}

fn secrets() -> String {
    format!(
        "{{\"list\": [\n  {{\"API_TOKEN\": \"{TOKEN}\"}},\n  {{\"API_TOKEN\": \"{OTHER_TOKEN}\"}},\n  \"plain\"\n]}}\n"
    )
}

#[test]
fn covered_words_take_the_item_they_were_read_from_and_keep_the_real_ones() {
    let was = secrets();
    let shown = covered(&was);
    let way = (vec!["list".to_owned()], None);
    let seen = Sheet::read(&shown, &way).unwrap();
    for (nth, token) in [(0, TOKEN), (1, OTHER_TOKEN)] {
        let says = seen.said(nth).unwrap();
        assert!(holds_a_mark(says), "{says}");
        let out = list().apart(Path::new(FILE), &was, &shown, says).unwrap();
        assert_eq!(out.said, format!("{{\"API_TOKEN\": \"{token}\"}}"));
        assert!(!out.now.contains(token), "{}", out.now);
        only_it_left(&was, &out);
    }
}

#[test]
fn two_items_that_read_the_same_once_covered_are_refused() {
    let was = secrets();
    let way = (vec!["list".to_owned()], None);
    let shown = covered(&was);
    let seen = Sheet::read(&shown, &way).unwrap();
    let (first, second) = (seen.said(0).unwrap(), seen.said(1).unwrap());
    let alike = shown.replace(second, first);
    let out = list().apart(Path::new(FILE), &was, &alike, first);
    assert_eq!(out, Err(Refused::Against(Against::Repeated)));
}

#[test]
fn a_covered_text_that_holds_fewer_items_is_refused() {
    let was = secrets();
    let shown = covered(&was).replace(",\n  \"plain\"", "");
    let way = (vec!["list".to_owned()], None);
    let says = Sheet::read(&shown, &way).unwrap().said(0).unwrap();
    let out = list().apart(Path::new(FILE), &was, &shown, says);
    assert_eq!(out, Err(Refused::Against(Against::Repeated)));
}

#[test]
fn covered_lines_take_the_right_one_and_fewer_of_them_are_refused() {
    let was = format!("export API_TOKEN={TOKEN}\nexport B=2\n");
    let shown = covered(&was);
    let says = shown.lines().next().unwrap();
    let out = exports()
        .apart(Path::new(NOTES), &was, &shown, says)
        .unwrap();
    assert_eq!(out.said, format!("export API_TOKEN={TOKEN}"));
    assert_eq!(out.now, "export B=2\n");
    let fewer = shown.replace("export B=2\n", "");
    let out = exports().apart(Path::new(NOTES), &was, &fewer, says);
    assert_eq!(out, Err(Refused::Against(Against::Repeated)));
}

#[test]
fn a_line_leaves_from_any_place_and_returns_to_the_byte() {
    for (was, now) in [
        ("export A=1\ntail\n", "tail\n"),
        ("head\nexport A=1\ntail\n", "head\ntail\n"),
        ("head\n  export A=1\t\ntail\n", "head\ntail\n"),
        ("head\nexport A=1\n", "head\n"),
        ("head\nexport A=1", "head\n"),
        ("export A=1", ""),
        ("export A=1\n", ""),
        ("head\r\nexport A=1\r\ntail\r\n", "head\r\ntail\r\n"),
        ("\u{feff}export A=1\r\ntail", "\u{feff}tail"),
        (
            "---\nt: 1\n---\nexport A=1\ntail\n",
            "---\nt: 1\n---\ntail\n",
        ),
        (
            "```\nexport A=1\n```\nexport A=1\n",
            "```\nexport A=1\n```\n",
        ),
    ] {
        let out = out_and_back(&exports(), was, "export A=1");
        assert_eq!(out.now, now, "{was:?}");
    }
}

#[test]
fn a_line_in_a_fence_or_a_header_or_said_twice_is_not_taken() {
    let fenced = "```\nexport A=1\n```\n";
    assert_eq!(apart(&exports(), fenced, "export A=1"), Err(Refused::Gone));
    for header in [
        "---\nexport A=1\n---\nwords\n",
        "---\nexport A=1\nnever closed\n",
    ] {
        assert_eq!(
            apart(&exports(), header, "export A=1"),
            Err(Refused::Unfit(Unfit::Place)),
            "{header:?}"
        );
    }
    let twice = "export A=1\n  export A=1\n";
    assert_eq!(
        apart(&exports(), twice, "export A=1"),
        Err(Refused::Against(Against::Repeated))
    );
}

const LIST: &str = "{\n  \"list\": [\n    \"a\",\n    \"mine\",\n    \"c\"\n  ],\n  \"z\": 1\n}\n";

fn there(one: &Piece, text: &str, out: &Apart, was: &str) -> String {
    match back(one, text, out, was) {
        Ok(Back::There(now) | Back::Elsewhere(now)) => now,
        other => panic!("{other:?} over {text:?}"),
    }
}

#[test]
fn what_others_wrote_around_an_item_stays_and_it_returns_between_them() {
    let out = taken(&list(), LIST, "\"mine\"");
    for (from, to) in [
        ("\"a\"", "\"first\",\n    \"a\""),
        ("\"c\"", "\"c\",\n    \"new\""),
        ("\"c\"", "\"changed\""),
        ("\"a\"", "\"changed\""),
        ("\"a\"", "// noted\n    \"a\""),
        ("\"z\": 1", "\"z\": 2,\n  \"y\": [3]"),
        ("{\n", "// top\n{\n"),
    ] {
        let edited = out.now.replace(from, to);
        assert_eq!(
            back(&list(), &edited, &out, LIST),
            Ok(Back::There(LIST.replace(from, to))),
            "{from:?} to {to:?}"
        );
    }
}

#[test]
fn an_item_whose_place_is_gone_goes_where_a_new_one_would() {
    let out = taken(&list(), LIST, "\"mine\"");
    for edited in [
        "{\n  \"list\": [\n    \"x\",\n    \"y\"\n  ]\n}\n",
        "{\n  \"z\": 2 // kept\n}\n",
        "{}",
        "",
    ] {
        let now = there(&list(), edited, &out, LIST);
        let again = taken(&list(), &now, "\"mine\"");
        for word in ["\"x\"", "\"y\"", "// kept", "\"z\": 2"] {
            assert_eq!(now.contains(word), edited.contains(word), "{now:?}");
        }
        assert_eq!(back(&list(), &now, &out, LIST), Ok(Back::Already));
        if edited.contains("\"x\"") {
            assert_eq!(again.now, edited, "{now:?}");
        }
    }
}

#[test]
fn a_piece_that_is_there_again_is_never_put_twice() {
    let out = taken(&list(), LIST, "\"mine\"");
    for text in [
        LIST.to_owned(),
        out.now.replace("\"c\"", "\"c\", \"mine\""),
        LIST.replace("\"c\"", "\"mine\""),
    ] {
        assert_eq!(
            back(&list(), &text, &out, LIST),
            Ok(Back::Already),
            "{text:?}"
        );
    }
    let was = "export A=1\nexport B=2\n";
    let line = taken(&exports(), was, "export A=1");
    for text in [was, "export B=2\n  export A=1\nexport A=1\n"] {
        assert_eq!(back(&exports(), text, &line, was), Ok(Back::Already));
    }
}

#[test]
fn an_item_written_back_with_escapes_is_not_put_a_second_time() {
    let out = taken(&list(), LIST, "\"mine\"");
    let theirs = out.now.replace("\"c\"", "\"c\", \"m\\u0069ne\"");
    let done = back(&list(), &theirs, &out, LIST);
    assert!(
        !matches!(done, Ok(Back::There(_) | Back::Elsewhere(_))),
        "{done:?}"
    );
}

#[test]
fn a_line_returns_between_what_others_wrote_far_from_it() {
    let was = "# T\nexport A=1\nwords\n";
    let out = taken(&exports(), was, "export A=1");
    for (from, to) in [("# T", "# Title"), ("words\n", "words\nmore\n")] {
        let edited = out.now.replace(from, to);
        assert_eq!(
            back(&exports(), &edited, &out, was),
            Ok(Back::There(was.replace(from, to)))
        );
    }
    assert_eq!(
        back(&exports(), "other\n", &out, was),
        Ok(Back::Elsewhere("other\nexport A=1\n".to_owned()))
    );
}

fn goes_elsewhere(was: &str, says: &str, edited: &str) {
    let out = taken(&exports(), was, says);
    let done = back(&exports(), edited, &out, was);
    let kept = |now: &String| now.starts_with(edited) && now.contains(says);
    assert!(
        matches!(&done, Ok(Back::There(now) | Back::Elsewhere(now)) if kept(now)),
        "{done:?}"
    );
}

#[test]
fn a_line_returns_to_a_changed_file_that_has_one_other_line_starting_the_same() {
    goes_elsewhere(
        "a\nexport A=1\nb\nexport B=2\n",
        "export A=1",
        "c\nd\nexport B=2\n",
    );
}

#[test]
fn a_line_returns_to_a_changed_file_that_has_many_lines_starting_the_same() {
    goes_elsewhere(
        "a\nexport A=1\nb\nexport B=2\nexport C=3\n",
        "export A=1",
        "c\nd\nexport B=2\nexport C=3\n",
    );
}

#[test]
fn a_line_with_a_hidden_note_returns_to_a_changed_file() {
    goes_elsewhere(
        "a\nexport A=1 <!-- why -->\nb\n",
        "export A=1 <!-- why -->",
        "c\nd\n",
    );
}

#[test]
fn a_file_that_cannot_be_read_takes_nothing_back() {
    let out = taken(&list(), LIST, "\"mine\"");
    assert_eq!(
        back(&list(), "{ broken", &out, LIST),
        Err(Refused::Unfit(Unfit::Unreadable))
    );
    assert_eq!(
        back(&list(), "{\"list\": 3}", &out, LIST),
        Err(Refused::Unfit(Unfit::Place))
    );
}

#[test]
fn the_first_bytes_return_after_something_of_a_mirror_came_and_left() {
    let mut wrong = Vec::new();
    for was in shapes(&["\"a\"", "\"mine\"", "\"c\""]) {
        let out = taken(&list(), &was, "\"mine\"");
        let tried = list().put(Path::new(FILE), &out.now, None, "\"theirs\"");
        let done = tried.and_then(|(put, left)| list().take(Path::new(FILE), &put, &left));
        let done = done.and_then(|left| back(&list(), &left, &out, &was));
        if done != Ok(Back::There(was.clone())) {
            wrong.push(format!("{was:?} gave {done:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} failed: {wrong:#?}", wrong.len());
    let was = "a\nexport A=1\nb";
    let out = taken(&exports(), was, "export A=1");
    let theirs = piece(Kind::Line, "set");
    let (put, left) = theirs
        .put(Path::new(NOTES), &out.now, None, "set x")
        .unwrap();
    let left = theirs.take(Path::new(NOTES), &put, &left).unwrap();
    assert_eq!(
        back(&exports(), &left, &out, was),
        Ok(Back::There(was.to_owned()))
    );
}

struct Dice(u64);

impl Dice {
    fn below(&mut self, many: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % many as u64) as usize
    }

    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.below(all.len())]
    }
}

fn item(dice: &mut Dice, nth: usize) -> String {
    match dice.below(4) {
        0 => format!("\"v{nth} é,]\""),
        1 => format!("{}", nth + 10),
        2 => format!("{{\"n{nth}\": [1, \"//\"]}}"),
        _ => format!("[\"n{nth}\", []]"),
    }
}

fn settings(dice: &mut Dice) -> (String, Vec<String>) {
    let items: Vec<String> = (0..1 + dice.below(4)).map(|nth| item(dice, nth)).collect();
    let flat = dice.below(3) == 0;
    let mut text = String::from("{\"list\": [");
    for (nth, one) in items.iter().enumerate() {
        match flat {
            true => text.push_str(dice.of(&["", " ", " /* c, ] */ "])),
            false => text.push_str(dice.of(&["\n    ", "\n\t", "\n  // c, ]\n    "])),
        }
        text.push_str(one);
        let last = nth + 1 == items.len();
        if !last || dice.below(3) == 0 {
            text.push(',');
        }
        if !flat && dice.below(4) == 0 {
            text.push_str(" // beside");
        }
    }
    if !flat {
        text.push_str("\n  ");
    }
    text.push_str("], \"other\": \"kept\"}");
    text.push_str(dice.of(&["", "\n"]));
    if dice.below(3) == 0 {
        text = text.replace('\n', "\r\n");
    }
    if dice.below(5) == 0 {
        text = format!("\u{feff}{text}");
    }
    (text, items)
}

fn words(dice: &mut Dice) -> (String, String) {
    let end = dice.of(&["\n", "\r\n"]);
    let many = 1 + dice.below(5);
    let mine = dice.below(many);
    let says = "export MINE=é".to_owned();
    let lines: Vec<String> = (0..many)
        .map(|nth| match nth == mine {
            true => format!("{}{says}", dice.of(&["", "  ", "\t"])),
            false => dice.of(&["", "words", "# title", "漢 text"]).to_owned(),
        })
        .collect();
    let mut text = lines.join(end);
    text.push_str(dice.of(&["", end]));
    if dice.below(5) == 0 {
        text = format!("\u{feff}{text}");
    }
    (text, says)
}

fn elsewhere_written(one: &Piece, was: &str, says: &str, edit: impl Fn(&str) -> String) {
    let out = out_and_back(one, was, says);
    let edited = edit(&out.now);
    let now = there(one, &edited, &out, was);
    let again = taken(one, &now, says);
    assert_eq!(again.said, out.said, "{now:?}");
    let kept = match one.kind {
        Kind::Line | Kind::Section => again.now.trim_end() == edited.trim_end(),
        Kind::Key | Kind::Item => bare(&again.now) == bare(&edited),
    };
    assert!(kept, "{edited:?} became {now:?}");
    assert_eq!(back(one, &now, &out, was), Ok(Back::Already), "{now:?}");
}

#[test]
fn random_files_lose_only_the_piece_and_get_it_back_among_later_words() {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let mut wrong = Vec::new();
    for round in 0..300 {
        let (was, items) = settings(&mut dice);
        let says = items[dice.below(items.len())].clone();
        let edit = dice.below(4);
        let edited = |now: &str| match edit {
            0 => now.replace("\"kept\"", "\"changed by others\""),
            1 => now.replacen("\"list\": [", "\"list\": [\"new\", ", 1),
            2 => now.replace("\"other\"", "\"added\": true, \"other\""),
            _ => now.to_owned(),
        };
        let tried = catch_unwind(AssertUnwindSafe(|| {
            elsewhere_written(&list(), &was, &says, edited);
        }));
        if tried.is_err() {
            wrong.push(format!("{round}: {says} edit {edit} from {was:?}"));
        }
        let (was, says) = words(&mut dice);
        let edit = dice.below(3);
        let edited = |now: &str| match edit {
            0 => format!("{now}\nadded at the end\n"),
            1 => match now.strip_prefix('\u{feff}') {
                Some(rest) => format!("\u{feff}added on top\n{rest}"),
                None => format!("added on top\n{now}"),
            },
            _ => now.to_owned(),
        };
        let tried = catch_unwind(AssertUnwindSafe(|| {
            elsewhere_written(&exports(), &was, &says, edited);
        }));
        if tried.is_err() {
            wrong.push(format!("{round}: line edit {edit} from {was:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} failed: {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(8)]
    );
}

#[test]
fn a_section_is_never_set_aside() {
    let one = piece(Kind::Section, "Rules");
    let text = "## Rules\n\nbe kind\n";
    let refusal = Refused::Unfit(Unfit::Format);
    assert_eq!(apart(&one, text, "be kind"), Err(refusal));
    let got = one.back(Path::new(NOTES), "# T\n", "be kind", (text, "# T\n"));
    assert_eq!(got, Err(refusal));
}

fn under_notes(text: &str) -> String {
    let seal = Seal::new([0; 32], "x");
    veiled(text, Hides::of(NOTES), &seal).text
}

#[test]
fn a_line_with_several_secrets_is_said_as_the_covered_file_says_it() {
    let was = format!(
        "export A_TOKEN={TOKEN} B_TOKEN={OTHER_TOKEN}\nexport C_TOKEN={OTHER_TOKEN}\nexport D=4\n"
    );
    let shown = under_notes(&was);
    let raw = was.lines().next().unwrap();
    let says = exports().covered(&was, &shown, raw).unwrap();
    assert_eq!(says, shown.lines().next().unwrap());
    assert!(
        !says.contains(TOKEN) && !says.contains(OTHER_TOKEN),
        "{says}"
    );
    let out = exports()
        .apart(Path::new(NOTES), &was, &shown, &says)
        .unwrap();
    assert_eq!(out.said, raw);
}

#[test]
fn a_covered_line_is_not_found_by_guessing_the_secret_it_covers() {
    let was = format!("export API_TOKEN={TOKEN}\n");
    let shown = under_notes(&was);
    assert!(!shown.contains(TOKEN), "{shown}");
    let guess = was.trim();
    let out = exports().apart(Path::new(NOTES), &was, &shown, guess);
    assert_eq!(out, Err(Refused::Gone));
}

#[test]
fn a_secret_told_only_by_the_line_above_stays_covered_when_its_line_is_said_alone() {
    let was = "env:\n  - name: DB_PASSWORD\n    value: Tr0ub4dor3xK\n";
    let one = piece(Kind::Line, "value");
    let shown = under_notes(was);
    let says = one.covered(was, &shown, "value: Tr0ub4dor3xK").unwrap();
    assert!(!says.contains("Tr0ub4dor3xK"), "{says}");
    let out = one.apart(Path::new(NOTES), was, &shown, &says).unwrap();
    assert_eq!(out.said, "value: Tr0ub4dor3xK");
    assert_eq!(out.now, "env:\n  - name: DB_PASSWORD\n");
}

#[test]
fn a_line_that_is_not_there_once_has_nothing_to_be_said_as() {
    let was = "export A=1\n export A=1\nexport B=2\n";
    assert_eq!(exports().covered(was, was, "export A=1"), None);
    assert_eq!(exports().covered(was, was, "export C=3"), None);
    assert_eq!(
        exports().covered(was, "export B=2\n", "export B=2"),
        None,
        "covered, it holds fewer"
    );
    assert_eq!(
        piece(Kind::Section, "Rules").covered("## Rules\n\nx\n", "## Rules\n\nx\n", "x"),
        None
    );
    assert_eq!(
        piece(Kind::Key, "a").covered("{\"a\": 1}", "{\"a\": 1}", "1"),
        None
    );
}

#[test]
fn an_item_is_said_as_the_covered_file_says_it_whatever_its_blanks() {
    let was = secrets();
    let shown = covered(&was);
    for token in [TOKEN, OTHER_TOKEN] {
        let raw = format!("{{ \"API_TOKEN\" : \"{token}\" }}");
        let says = list().covered(&was, &shown, &raw).unwrap();
        assert!(holds_a_mark(&says) && !says.contains(token), "{says}");
    }
    assert_eq!(list().covered(&was, &shown, "\"absent\""), None);
    let twice = "{\"list\": [\"a\", \"a\"]}";
    assert_eq!(list().covered(twice, twice, "\"a\""), None);
}

#[test]
fn one_line_of_a_secret_written_over_several_is_never_said_as_it_is() {
    let was = "password: |\n  Tr0ub4dor3xK\n  Sec0ndL1neOfIt99\ntail\n";
    let shown = under_notes(was);
    for raw in ["Tr0ub4dor3xK", "Sec0ndL1neOfIt99"] {
        assert!(!shown.contains(raw), "{shown}");
        let one = piece(Kind::Line, raw);
        assert_eq!(one.covered(was, &shown, raw), None);
        let out = one.apart(Path::new(NOTES), was, &shown, raw);
        assert!(
            matches!(out, Err(Refused::Against(Against::Repeated))),
            "{out:?}"
        );
    }
}
