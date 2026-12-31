use serde_json::json;

use super::*;

const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";

fn seals(nth: usize) -> Seal {
    Seal::new([3; 32], nth.to_string())
}

fn rows_of(text: &str, name: &str) -> Vec<Vec<String>> {
    table(text, name, &seals, &|| false).unwrap().given
}

fn value_of(text: &str, name: &str) -> Shaped<Value> {
    data(text, name, &seals, &|| false).unwrap()
}

#[test]
fn rows_are_read_as_spreadsheets_write_them() {
    let said = "day,said\r\n1,\"one, \"\"two\"\"\nthree\"\r\n\r\n2,x\r\n";
    let read = rows_of(said, "a.csv");
    assert_eq!(
        read,
        [["day", "said"], ["1", "one, \"two\"\nthree"], ["2", "x"]]
    );
    assert_eq!(
        rows_of("a;b\n1,5;2,5\n", "a.csv"),
        [["a", "b"], ["1,5", "2,5"]]
    );
    assert_eq!(rows_of("a,b\tc\n", "a.tsv"), [["a,b", "c"]]);
    assert_eq!(rows_of("one\ntwo\n", "a.csv"), [["one"], ["two"]]);
    assert!(rows_of("", "a.csv").is_empty());
    assert!(table("a,\"b\n", "a.csv", &seals, &|| false).is_err());
}

#[test]
fn a_secret_in_a_cell_is_covered_however_it_is_written() {
    let said = format!("who,password\nana,Zr7kPq2m\nbea,{TOKEN}\n");
    let read = table(&said, "a.csv", &seals, &|| false).unwrap();
    assert!(read.veiled >= 2);
    let whole = format!("{:?}", read.given);
    assert!(crate::veiled::holds_a_mark(&read.given[1][1]));
    assert!(
        !whole.contains("Zr7kPq2m") && !whole.contains(TOKEN),
        "{whole}"
    );
    assert_eq!(read.given[1][0], "ana");
}

#[test]
fn values_come_from_each_way_to_write_them() {
    let same = json!({ "name": "Ana", "tags": ["a", "b"], "size": 3 });
    assert_eq!(value_of(&same.to_string(), "a.json").given, same);
    let toml = "name = \"Ana\"\ntags = [\"a\", \"b\"]\nsize = 3\n";
    assert_eq!(value_of(toml, "a.toml").given, same);
    let lines = value_of("{\"a\":1}\n\n{\"a\":2}\n", "a.jsonl").given;
    assert_eq!(lines, json!([{ "a": 1 }, { "a": 2 }]));
    let xml = value_of("<a x=\"1\">hi <b/></a>", "a.xml").given;
    let b = json!({ "tag": "b", "attributes": {}, "inside": [] });
    assert_eq!(
        xml,
        json!({ "tag": "a", "attributes": { "x": "1" }, "inside": ["hi ", b] })
    );
    for (bad, name) in [
        ("{", "a.json"),
        ("{}\nx", "a.jsonl"),
        ("=", "a.toml"),
        ("<a>", "a.xml"),
        ("x", "a.txt"),
    ] {
        assert!(data(bad, name, &seals, &|| false).is_err(), "{name}");
    }
}

#[test]
fn an_xml_that_grows_or_reaches_out_is_not_read() {
    let grows = "<!DOCTYPE a [<!ENTITY b \"bbbb\">]><a>&b;</a>";
    let out = "<!DOCTYPE a [<!ENTITY b SYSTEM \"file:///etc/passwd\">]><a>&b;</a>";
    let deep = format!("{}{}", "<a>".repeat(200), "</a>".repeat(200));
    for one in [grows, out, &deep] {
        assert!(data(one, "a.xml", &seals, &|| false).is_err());
    }
}

#[test]
fn what_is_hidden_behind_an_escape_or_told_by_its_name_is_covered() {
    let escaped: String = TOKEN
        .chars()
        .map(|one| format!("\\u{:04x}", one as u32))
        .collect();
    let said = format!(
        "{{\"note\":\"see {escaped} there\",\"password\":\"Zr7kPq2m\",\"plain\":\"hello\",\"pin\":[1,2]}}"
    );
    let read = value_of(&said, "a.json");
    let whole = read.given.to_string();
    assert!(
        !whole.contains(TOKEN) && !whole.contains("Zr7kPq2m"),
        "{whole}"
    );
    assert_eq!(read.given["plain"], "hello");
    assert_eq!(read.given["pin"], json!([1, 2]));
    let note = read.given["note"].as_str().unwrap();
    assert!(note.starts_with("see ") && note.ends_with(" there"));
    assert_eq!(read.veiled, 2);
}

#[test]
fn a_secret_below_many_values_covers_its_own_and_no_other() {
    let value = json!({ "a": { "b": [], "c": [1, { "d": {} }] }, "client_secret": "Zr7kPq2mX9", "z": "last" });
    let read = value_of(&value.to_string(), "a.json");
    assert_ne!(read.given["client_secret"], value["client_secret"]);
    assert_eq!(
        (read.given["a"].clone(), read.given["z"].clone()),
        (value["a"].clone(), value["z"].clone())
    );
}

#[test]
fn what_a_name_gives_away_is_covered_whole_even_with_a_known_key_inside() {
    let value =
        json!({ "password": format!("{TOKEN} and more"), "inside": { "password": 48_213_377 } });
    let read = value_of(&value.to_string(), "a.json");
    let whole = read.given.to_string();
    assert!(
        !whole.contains(TOKEN) && !whole.contains("48213377"),
        "{whole}"
    );
    assert!(read.veiled >= 2, "{whole}");
}

#[test]
fn a_key_of_many_lines_inside_a_value_is_covered() {
    let key = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        "MIIEvQIBADANBgkqhkiG9w0BAQEFAASC".repeat(6)
    );
    let read = value_of(&json!({ "note": key, "z": "last" }).to_string(), "a.json");
    let whole = read.given.to_string();
    assert!(
        !whole.contains("MIIEvQ") && read.given["z"] == "last",
        "{whole}"
    );
}

#[test]
fn a_key_folded_over_two_lines_of_a_calendar_is_covered() {
    let (one, two) = TOKEN.split_at(12);
    let said = format!(
        "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Call\r\nDESCRIPTION:Use {one}\r\n {two}\r\nDTSTART:20261228T150000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    );
    let now = jiff::civil::date(2026, 12, 30)
        .at(12, 0, 0, 0)
        .in_tz("UTC")
        .unwrap();
    let read = events(&said, "a.ics", &seals, &now, &|| false).unwrap();
    assert_eq!((read.veiled, read.given[0].title.as_str()), (1, "Call"));
    assert!(!read.given[0].text.contains(two), "{}", read.given[0].text);
    assert!(events("hello", "a.ics", &seals, &now, &|| false).is_err());
}

#[test]
fn what_only_the_way_it_was_written_gives_away_is_covered_too() {
    let secret = "Zr7kPq2mX9";
    let xml = [
        format!("<c><password>{secret}</password><user>ana</user></c>"),
        format!("<c><password><![CDATA[{secret}]]></password><user>ana</user></c>"),
        format!("<c><key>password</key><string>{secret}</string><user>ana</user></c>"),
    ];
    let toml = [
        format!("password.value = \"{secret}\"\nuser = \"ana\"\n"),
        format!("api_key.prod = \"{secret}\"\nuser = \"ana\"\n"),
    ];
    let json = [
        format!("{{\"variable\":\"DB_PASSWORD\",\"value\":\"{secret}\",\"user\":\"ana\"}}"),
        format!("{{\"name\":\"password\",\"default\":\"{secret}\",\"user\":\"ana\"}}"),
    ];
    let all = xml.iter().map(|one| (one, "a.xml"));
    let all = all.chain(toml.iter().map(|one| (one, "a.toml")));
    for (said, name) in all.chain(json.iter().map(|one| (one, "a.json"))) {
        // Only what the words of the file cover is asked of its values.
        assert!(
            !veiled(said, Hides::Known, &seals(0)).found.is_empty(),
            "{said}"
        );
        match data(said, name, &seals, &|| false) {
            Ok(read) => {
                let whole = read.given.to_string();
                assert!(
                    !whole.contains(secret) && whole.contains("ana"),
                    "{said}: {whole}"
                );
                assert!(read.veiled > 0, "{said}");
            }
            // What the mark took with it leaves no page that can be read.
            Err(why) => assert!(said.contains("CDATA"), "{said}: {why:?}"),
        }
    }
}

#[test]
fn what_opens_into_too_much_is_not_opened() {
    let deep: String = (0..40)
        .map(|_| format!("{}={{", vec!["a"; 78].join(".")))
        .collect();
    let deep = format!("{deep}{}", "}".repeat(40));
    for before in [
        "",
        "a = '''it's'''\n",
        "a = \"\"\"x\"\"\"\"\n",
        "a = \"open\n",
        "a = \"open\\\n",
        "# it's\n",
    ] {
        assert_eq!(
            data(&format!("{before}{deep}"), "a.toml", &seals, &|| false),
            Err(Unshaped::Unfit),
            "{before}"
        );
    }
    let plain = "a = '''it's''' # don't\nb.c = { d = [1.5, 2.5] }\n";
    let read = value_of(plain, "a.toml").given;
    assert_eq!(
        read,
        json!({ "a": "it's", "b": { "c": { "d": [1.5, 2.5] } } })
    );
    let wide = format!(
        "{}{}0{}",
        "[".repeat(100),
        "0,".repeat(400_000),
        "]".repeat(100)
    );
    assert_eq!(
        data(&wide, "a.json", &seals, &|| false),
        Err(Unshaped::TooMuch)
    );
    let cells = ",".repeat(1_100_000);
    assert_eq!(
        table(&cells, "a.csv", &seals, &|| false),
        Err(Unshaped::TooMuch)
    );
    let now = jiff::civil::date(2026, 12, 30)
        .at(12, 0, 0, 0)
        .in_tz("UTC")
        .unwrap();
    let note = "x".repeat(500_000);
    let says = format!(
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:a\nDESCRIPTION:{note}\nDTSTART:20260101T090000Z\nRRULE:FREQ=DAILY\nEND:VEVENT\nEND:VCALENDAR\n"
    );
    assert_eq!(
        events(&says, "a.ics", &seals, &now, &|| false),
        Err(Unshaped::TooMuch)
    );
}

#[test]
fn an_event_without_a_name_of_its_own_gives_no_hint_of_what_is_covered() {
    let id = |secret: &str| {
        let says = format!(
            "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Wifi pass\r\n word: {secret}\r\nDTSTART:20261228T150000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        );
        let now = jiff::civil::date(2026, 12, 30)
            .at(12, 0, 0, 0)
            .in_tz("UTC")
            .unwrap();
        let read = events(&says, "a.ics", &seals, &now, &|| false).unwrap();
        assert!(!read.given[0].title.contains(secret));
        read.given[0].id.clone()
    };
    assert_eq!(id("Zr7kPq2mX9"), id("Qx9fLm3nB7"));
}

#[test]
fn the_words_around_a_secret_stay_and_no_two_have_the_same_mark() {
    let other = TOKEN.replace("abc", "xyz");
    let said = format!(
        "{{\"z\":\"see {TOKEN} there\",\"variable\":\"DB_PASSWORD\",\"value\":\"Zr7kPq2mX9\",\"a\":\"{other}\"}}"
    );
    let read = value_of(&said, "a.json").given;
    let of = |name: &str| read[name].as_str().unwrap().to_owned();
    assert!(
        of("z").starts_with("see ") && of("z").ends_with(" there"),
        "{read}"
    );
    let marks = [
        of("z")[4..].trim_end_matches(" there").to_owned(),
        of("value"),
        of("a"),
    ];
    assert!(
        marks.iter().all(|one| crate::veiled::holds_a_mark(one)),
        "{read}"
    );
    assert!(
        marks[0] != marks[1] && marks[1] != marks[2] && marks[0] != marks[2],
        "{read}"
    );
}

#[test]
fn an_open_seal_hides_nothing_in_any_shape() {
    let open = |_: usize| Seal::open();
    assert!(!Seal::open().hides() && seals(0).hides());

    let said = format!("password = {TOKEN}\nPIN=4821\n");
    for hides in [Hides::Known, Hides::Every] {
        let one = veiled(&said, hides, &Seal::open());
        assert_eq!((one.text.as_str(), one.found.len()), (said.as_str(), 0));
    }
    let rows = table(
        &format!("who,password\nana,{TOKEN}\n"),
        "a.csv",
        &open,
        &|| false,
    )
    .unwrap();
    assert_eq!((rows.given[1][1].as_str(), rows.veiled), (TOKEN, 0));
    let value = data(
        &format!("password = \"{TOKEN}\"\n"),
        "a.toml",
        &open,
        &|| false,
    )
    .unwrap();
    assert_eq!(
        (value.given, value.veiled),
        (json!({ "password": TOKEN }), 0)
    );
}

#[test]
fn bare_values_are_those_of_data_when_there_is_nothing_to_cover() {
    for (text, ending) in [
        ("{\"name\":\"Ana\",\"tags\":[\"a\"],\"size\":3}", "json"),
        ("{\"a\":1}\n\n{\"a\":2}\n", "jsonl"),
        ("name = \"Ana\"\nsize = 3\n", "toml"),
        ("<a x=\"1\">hi <b/></a>", "xml"),
    ] {
        let covered = value_of(text, &format!("a.{ending}"));
        assert_eq!(covered.veiled, 0, "{ending}");
        assert_eq!(bare(text, ending), Ok(covered.given), "{ending}");
    }
}

#[test]
fn bare_values_cover_nothing() {
    let value = json!({ "password": "Zr7kPq2mX9", "note": TOKEN });
    assert_eq!(bare(&value.to_string(), "json"), Ok(value));
}

#[test]
fn what_is_no_text_of_values_is_unfit_bare_too() {
    let deep = format!("{}{}", "<a>".repeat(200), "</a>".repeat(200));
    for (bad, ending) in [
        ("{", "json"),
        ("{}\nx", "jsonl"),
        ("=", "toml"),
        ("<a>", "xml"),
        (deep.as_str(), "xml"),
        ("{}", "a.json"),
        ("x", "txt"),
        ("{}", ""),
    ] {
        assert_eq!(bare(bad, ending), Err(Unshaped::Unfit), "{ending}");
    }
}

#[test]
fn bare_values_past_the_most_are_too_much() {
    let of = |zeros: usize| format!("[{}0]", "0,".repeat(zeros - 1));
    assert!(bare(&of(MOST_VALUES - 1), "json").is_ok());
    assert_eq!(bare(&of(MOST_VALUES), "json"), Err(Unshaped::TooMuch));
}
