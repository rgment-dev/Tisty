use super::*;

fn read(said: &str) -> Provenance {
    serde_json::from_str(said).unwrap()
}

#[test]
fn every_way_reads_back_as_it_was_told() {
    let ways = [
        Provenance::default(),
        Provenance::by(Way::Typed),
        Provenance::by(Way::Approved),
        Provenance::by(Way::Sheet("kanban".into())),
        Provenance::by(Way::Mirror("01MB1".into())).talking(true),
    ];
    for one in ways {
        let said = serde_json::to_string(&one).unwrap();
        assert_eq!(read(&said), one, "{said}");
    }
}

#[test]
fn a_shape_from_a_later_build_never_refuses_the_store_nor_passes_for_the_person() {
    for said in [
        r#""typed""#,
        "7",
        "[]",
        r#"{"from":"spoken"}"#,
        r#"{"from":["typed"]}"#,
        r#"{"from":"sheet"}"#,
        r#"{"from":"mirror","of":3}"#,
    ] {
        assert_eq!(read(said).way, None, "{said}");
    }
}

#[test]
fn a_word_on_talking_that_cannot_be_read_counts_as_talking() {
    assert!(read(r#"{"talks":{"with":"codex"}}"#).talks);
    assert!(!read(r#"{"talks":false}"#).talks);
    assert!(!read("{}").talks);
}
