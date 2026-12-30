use super::*;

#[test]
fn what_people_write_is_read() {
    let depth = "<b>".repeat(100) + "x" + &"</b>".repeat(100);
    let pictures = "<p><a:pic xmlns:a=\"one\" xmlns:b='two' at=\"1 > 0\"/></p>".repeat(2000);
    for text in [
        "<a/>".to_owned(),
        "<?xml version=\"1.0\"?><!-- <b <c> --><a>&lt;<![CDATA[<b><c>]]></a>".to_owned(),
        format!("<a>{depth}{depth}</a>"),
        format!("<a xmlns=\"zero\">{pictures}</a>"),
    ] {
        assert!(parsed(&text).is_some(), "{}", &text[..40.min(text.len())]);
    }
}

#[test]
fn what_is_no_xml_is_not_read() {
    for text in [
        "",
        "a",
        "<",
        "<a",
        "<a b=\">",
        "<a>",
        "</a>",
        "<!-- ",
        "<a></a></a>",
    ] {
        assert!(parsed(text).is_none(), "{text}");
    }
}

#[test]
fn elements_one_inside_another_go_so_deep() {
    let deep = |times: usize| "<b>".repeat(times) + &"</b>".repeat(times);

    assert!(parsed(&deep(DEEPEST)).is_some());
    assert!(parsed(&deep(DEEPEST + 1)).is_none());
}

#[test]
fn an_element_holds_so_many_names() {
    let wide = |many: usize| {
        let names: String = (0..many).map(|nth| format!(" n{nth}=\"\"")).collect();
        format!("<a{names}/>")
    };

    assert!(parsed(&wide(NAMES_IN_ONE)).is_some());
    assert!(parsed(&wide(NAMES_IN_ONE + 1)).is_none());
}

#[test]
fn the_names_given_again_to_each_element_are_counted() {
    let names: String = (0..1000)
        .map(|nth| format!(" xmlns:n{nth}=\"{nth}\""))
        .collect();
    let many = |times: usize| format!("<a{names}>{}</a>", "<b xmlns:n=\"n\"/>".repeat(times));

    assert!(parsed(&many(1000)).is_some());
    assert!(parsed(&many(5000)).is_none());
}
