use serde_json::json;

use super::*;

const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";

fn seals(nth: usize) -> Seal {
    Seal::new([3; 32], nth.to_string())
}

fn rows_of(text: &str, name: &str) -> Vec<Vec<String>> {
    table(text, name, &seals).unwrap().given
}

fn value_of(text: &str, name: &str) -> Shaped<Value> {
    data(text, name, &seals).unwrap()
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
    assert!(table("a,\"b\n", "a.csv", &seals).is_none());
}

#[test]
fn a_secret_in_a_cell_is_covered_however_it_is_written() {
    let said = format!("who,password\nana,Zr7kPq2m\nbea,{TOKEN}\n");
    let read = table(&said, "a.csv", &seals).unwrap();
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
        assert!(data(bad, name, &seals).is_none(), "{name}");
    }
}

#[test]
fn an_xml_that_grows_or_reaches_out_is_not_read() {
    let grows = "<!DOCTYPE a [<!ENTITY b \"bbbb\">]><a>&b;</a>";
    let out = "<!DOCTYPE a [<!ENTITY b SYSTEM \"file:///etc/passwd\">]><a>&b;</a>";
    let deep = format!("{}{}", "<a>".repeat(200), "</a>".repeat(200));
    for one in [grows, out, &deep] {
        assert!(data(one, "a.xml", &seals).is_none());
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
    let read = events(&said, "a.ics", &seals, &now).unwrap();
    assert_eq!((read.veiled, read.given[0].title.as_str()), (1, "Call"));
    assert!(!read.given[0].text.contains(two), "{}", read.given[0].text);
    assert!(events("hello", "a.ics", &seals, &now).is_err());
}
