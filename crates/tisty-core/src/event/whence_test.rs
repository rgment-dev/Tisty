use super::*;

fn read(said: &str) -> Whence {
    serde_json::from_str(said).unwrap()
}

#[test]
fn every_way_reads_back_as_it_was_told() {
    let ways = [
        Whence::default(),
        Whence::by(Way::Typed),
        Whence::by(Way::Approved),
        Whence::by(Way::Sheet("kanban".into())),
        Whence::by(Way::Mirror("01MB1".into())).talking(true),
        Whence::by(Way::Approved).penned(&DeviceId("dev_a".into()), Some("plugin:scribe")),
        Whence::by(Way::Approved).penned(&DeviceId("dev_robot".into()), None),
        Whence::default().outside(),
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

#[test]
fn a_writer_that_cannot_be_read_is_told_of_as_none() {
    for said in [
        r#"{"from":"approved","worded":"scribe"}"#,
        r#"{"from":"approved","worded":{"by":{"via":"plugin:scribe"}}}"#,
        r#"{"from":"approved","worded":null}"#,
    ] {
        assert_eq!(read(said), Whence::by(Way::Approved), "{said}");
    }
}
