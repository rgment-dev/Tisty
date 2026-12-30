use super::*;

fn is_too_much(svg: &str) -> bool {
    draws_too_much(svg.as_bytes(), &|held| Some(held.len() as u64 * 1_000_000))
}

fn svg(inside: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{inside}</svg>")
}

/// Pieces one inside another, each used so many times by the next: `of` says how it uses it.
fn nested(tag: &str, levels: usize, of: impl Fn(&str) -> String) -> String {
    let mut out = format!("<{tag} id=\"l0\"><path d=\"M0 0\"/></{tag}>");
    for one in 1..levels {
        let used = of(&format!("l{}", one - 1)).repeat(8);
        out.push_str(&format!("<{tag} id=\"l{one}\">{used}</{tag}>"));
    }
    out + &of(&format!("l{}", levels - 1))
}

#[test]
fn what_people_draw_is_drawn() {
    let shapes = "<path class=\"b\" d=\"M0 0L1 1\"/>".repeat(3000);
    let sheet = "<style>/* it */ .a,.b{fill:url(#g);stroke:#fff} @media print{.b{fill:none}}
        @font-face{src:url(data:font/woff2;base64,AAAA)}</style>";
    let gradient = "<linearGradient id=\"g\"><stop/><stop/></linearGradient>";
    let masks = "<mask id=\"m\"><rect/></mask>".to_owned() + &"<g mask=\"url(#m)\"/>".repeat(100);
    let clips = "<clipPath id=\"c\"><rect/></clipPath>".to_owned()
        + &"<g clip-path=\"url(#c)\"/>".repeat(2000);
    let entity =
        "<!DOCTYPE svg [<!ENTITY ns \"http://www.w3.org/2000/svg\">]><svg xmlns=\"&ns;\"/>";
    for one in [
        svg("<defs><path id=\"a\" d=\"M0 0\"/></defs><use href=\"#a\"/><use href=\"#a\"/>"),
        svg(&format!("{sheet}{gradient}{shapes}")),
        svg(&masks),
        svg(&clips),
        svg("<a href=\"#top\"><g id=\"top\"/></a><image href=\"data:image/png;base64,AAAA\"/>"),
        svg("<path fill=\"url(#none)\" transform=\"rotate(3)\"/>"),
        entity.to_owned(),
    ] {
        assert!(!is_too_much(&one), "{}", &one[..one.len().min(200)]);
    }
}

#[test]
fn a_piece_used_by_another_used_in_turn_is_counted_whichever_way_it_is_said() {
    let by = |said: &str| said.to_owned();
    let ways: [(&str, &str, String); 8] = [
        ("g", "<use href=\"#ID\"/>", by("")),
        ("mask", "<path mask=\"url(#ID)\"/>", by("")),
        (
            "mask",
            "<path style=\"fill:red;mask:URL( '#ID' )\"/>",
            by(""),
        ),
        (
            "filter",
            "<path filter=\"blur(1px) url(#none) url(#ID)\"/>",
            by(""),
        ),
        ("pattern", "<path fill=\"url(#ID)\"/>", by("")),
        ("mask", "<path mask=\"url(#&#10;ID)\"/>", by("")),
        ("mask", "<path class=\"ID\"/>", by(".ID{mask:url(#ID)}")),
        (
            "mask",
            "<path class=\"ID\"/>",
            by("@media all{svg > .ID:not(.x){mask:url(\"#ID\")}}"),
        ),
    ];
    for (tag, used, rule) in ways {
        let levels = match tag {
            "g" => 7,
            "pattern" => 5,
            _ => 4,
        };
        let rules: String = (0..levels)
            .map(|one| rule.replace("ID", &format!("l{one}")))
            .collect();
        let drawn = nested(tag, levels, |id| used.replace("ID", id));
        let whole = svg(&format!("<style>{rules}</style>{drawn}"));
        assert!(is_too_much(&whole), "{used} {rule}");
    }
}

#[test]
fn what_an_element_takes_from_above_is_counted_in_each_thing_inside_it() {
    let pattern = format!("<pattern id=\"p\">{}</pattern>", "<path/>".repeat(100));
    let marker = "<marker id=\"m\"><path/></marker>";
    let inside = "<path/>".repeat(1000);

    assert!(is_too_much(&svg(&format!(
        "{pattern}<g fill=\"url(#p)\">{inside}</g>"
    ))));
    assert!(!is_too_much(&svg(&format!(
        "{pattern}<g fill=\"url(#p)\"/>{inside}"
    ))));
    let line = "0 0 ".repeat(60_000);
    let line = format!("{marker}<polyline marker-mid=\"url(#m)\" points=\"{line}\"/>");
    assert!(is_too_much(&svg(&line)));
}

#[test]
fn a_long_line_drawn_many_times_is_too_much() {
    let long = format!("<path id=\"a\" d=\"M0 0{}\"/>", "L1 1".repeat(20_000));

    assert!(!is_too_much(&svg(&long)));
    assert!(is_too_much(&svg(
        &(long + &"<use href=\"#a\"/>".repeat(1000))
    )));
}

#[test]
fn what_cannot_be_told_is_too_much() {
    let mask = "<mask id=\"a\"><rect/></mask>";
    for one in [
        "<g id=\"b\"><use href=\"#c\"/></g><g id=\"c\"><use href=\"#b\"/></g>",
        "<path mask=\"u\\72l(#a)\"/>",
        "<style>.x{mask:u\\72l(#a)}</style>",
        "<style>:root{--m:url(#a)} path{mask:var(--m)}</style>",
        "<style>@keyframes x{to{mask:url(#a)}}</style>",
        "<style>.x{mask:url(#a)} /* </style>",
        "<path><set attributeName=\"mask\" to=\"url(#a)\"/></path>",
        "<path><set attributeName=\"class\" to=\"x\"/></path>",
        "<path mask=\"url(#%61)\"/>",
        "<image href=\"data:image/svg+xml;base64,AAAA\"/>",
        "<image href=\"data:image/svg+xml,%3Csvg/%3E\"/>",
        "<style>@import url(data:text/css,.x%7B%7D);</style>",
    ] {
        assert!(is_too_much(&svg(&format!("{mask}{one}"))), "{one}");
    }
    for whole in [
        "<svg",
        "<!DOCTYPE svg [<!ATTLIST g mask CDATA \"url(#a)\">]><svg/>",
        "<!DOCTYPE svg [<!ENTITY a \"<g/>\">]><svg>&a;</svg>",
        "<?xml-stylesheet href=\"data:text/css,\"?><svg/>",
    ] {
        assert!(is_too_much(whole), "{whole}");
    }
    assert!(draws_too_much(&[0xff, 0xfe], &|_| None));
    let long = format!(
        "<!DOCTYPE svg [<!ENTITY a \"{}\">]><svg>",
        "x".repeat(100_000)
    );
    assert!(is_too_much(&(long + &"&a;".repeat(100) + "</svg>")));
}

#[test]
fn the_first_of_two_with_one_name_is_the_one_used() {
    let heavy = format!("<g id=\"a\">{}</g>", "<path/>".repeat(500));
    let used = "<use href=\"#a\"/>".repeat(500);

    assert!(is_too_much(&svg(&format!("{heavy}<g id=\"a\"/>{used}"))));
    assert!(!is_too_much(&svg(&format!("<g id=\"a\"/>{heavy}{used}"))));
}

#[test]
fn pictures_inside_of_it_are_counted_together() {
    let held = |bytes: usize| {
        format!(
            "<image href=\"data:image/png;base64,{}\"/>",
            "A".repeat(bytes)
        )
    };

    assert!(!is_too_much(&svg(&held(30))));
    assert!(is_too_much(&svg(&held(30).repeat(2))));
}
