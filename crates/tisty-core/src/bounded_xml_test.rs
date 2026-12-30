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
fn a_comment_ends_where_the_parser_says() {
    let one = "<b><!--></b>-->";
    let deep = one.repeat(DEEPEST + 1) + &"</b>".repeat(DEEPEST + 1);
    assert!(Document::parse(&deep).is_ok() && parsed(&deep).is_none());
    let few = one.repeat(10) + &"</b>".repeat(10);
    assert!(parsed(&format!("<a>{few}</a>")).is_some());
    for text in ["<a><!--></a>", "<a><!---></a>", "<a><![CDATA[]]</a>"] {
        assert!(parsed(text).is_none(), "{text}");
    }
}

#[test]
fn the_quotes_of_a_comment_in_a_document_type_hide_nothing_after_it() {
    let deep = "<b>".repeat(DEEPEST + 1) + &"</b>".repeat(DEEPEST + 1);
    let text = format!("<!DOCTYPE a [<!-- \" -->]>{deep}<!-- \" -->");
    let options = || ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    assert!(Document::parse_with_options(&text, options()).is_ok());
    assert!(parsed_with(&text, options()).is_none());
}

#[test]
fn an_element_sees_so_many_namespaces() {
    let names = |many: usize, long: usize| -> String {
        let one = |nth| format!(" xmlns:n{nth}=\"{nth:0long$}\"");
        (0..many).map(one).collect()
    };
    let inside = "<b xmlns:n0=\"n\"/>".repeat(1000);
    let seen = |names: &str| format!("<a{names}>{inside}</a>");

    assert!(parsed(&seen(&names(100, 1))).is_some());
    assert!(parsed(&seen(&names(SPACES_IN_SIGHT, 1))).is_none());
    assert!(parsed(&seen(&names(4, BYTES_IN_SIGHT / 2))).is_none());
    let split = format!("<a{}><b{}/></a>", names(70, 1), names(70, 1));
    assert!(parsed(&split).is_none());
}
