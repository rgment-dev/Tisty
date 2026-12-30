use super::*;

/// Here a picture is made of a million pixels for each of its bytes, and what is in base64 says itself.
const EYES: Eyes<'_> = Eyes {
    bytes: &|written| Some(written.to_vec()),
    pixels: &|held| Some(held.len() as u64 * 1_000_000),
};

fn is_too_much(svg: &str) -> bool {
    draws_too_much(svg.as_bytes(), EYES)
}

/// How long it takes to tell it, whatever it is told to be.
fn took(svg: &str) -> std::time::Duration {
    let from = std::time::Instant::now();
    is_too_much(svg);
    from.elapsed()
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
            "g" | "pattern" => 7,
            _ => 5,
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
    let pattern = format!("<pattern id=\"p\">{}</pattern>", "<path/>".repeat(200));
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
        "<path><set attributeName=\"mask\" to=\"url(#a)\"/></path>",
        "<path><set attributeName=\"class\" to=\"x\"/></path>",
        "<image href=\"data:image/svg+xml,%3Csvg\"/>",
        "<style>.x{mask:image-set(\"data:image/png;base64,AA\" 1x)}</style>",
        "<style>@import \"data:text/css,.x{}\";</style>",
        "<g mask=\"url(#a)\"><path mask=\"inherit\"/></g>",
        "<path><set attributeName=\"x:href\" to=\"#a\"/></path>",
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
    assert!(draws_too_much(&[0xff, 0xfe], EYES));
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

const LINKS: &str = "xmlns:xlink=\"http://www.w3.org/1999/xlink\"";

#[test]
fn what_the_programs_people_draw_with_write_is_drawn() {
    let pattern = "<pattern id=\"New_Pattern\"><rect/><path d=\"M0 0L9 9\"/></pattern>";
    let hatched = format!(
        "<style>.cls-1{{fill:url(#New_Pattern);}}.cls-2{{fill:#fff}}</style>{pattern}{}",
        "<polygon class=\"cls-1\" points=\"0 0 9 0 9 9\"/>".repeat(1000)
    );
    let curve = "M0,0 C1,1 2,2 3,3 ".repeat(40);
    let arrows = format!(
        "<marker id=\"a\"><path d=\"M0 0L5 5\"/></marker>{}",
        format!("<path style=\"marker-start:url(#a);marker-end:url(#a)\" d=\"{curve}\"/>")
            .repeat(50)
    );
    let filter = "<filter id=\"ID\"><feFlood/><feColorMatrix/><feOffset/><feGaussianBlur/>\
        <feComposite/><feBlend/><feBlend/></filter><g filter=\"url(#ID)\"><rect/></g>";
    let shadows: String = (0..240)
        .map(|nth| filter.replace("ID", &format!("f{nth}")))
        .collect();
    let icon = "<image xlink:href=\"data:image/svg+xml;base64,\
        &lt;svg xmlns='http://www.w3.org/2000/svg'&gt;&lt;path/&gt;&lt;/svg&gt;\"/>";
    let path = "<g inkscape:export-filename=\"C:\\Users\\ana\\logo (1).png\" \
        xmlns:inkscape=\"http://www.inkscape.org/namespaces/inkscape\"/>";
    let label = "<switch><foreignObject><div xmlns=\"http://www.w3.org/1999/xhtml\" \
        style=\"color: light-dark(#000, #fff); font-family: inherit\">Hello</div></foreignObject></switch>";
    for one in [
        svg(&hatched),
        svg(&arrows),
        svg(&shadows),
        svg(path),
        svg(&label.repeat(300)),
        format!(
            "<svg {LINKS} xmlns=\"http://www.w3.org/2000/svg\">{}</svg>",
            icon.repeat(100)
        ),
        "<svg xmlns=\"http://www.w3.org/2000/svg\" content=\"\\(x^2\\)\"><g/></svg>".to_owned(),
        svg("<style>.a::before{content:\"\\f101 url(#x\"}.b\\:c{fill:url(#none)}</style><g/>"),
    ] {
        assert!(!is_too_much(&one), "{}", &one[..one.len().min(300)]);
    }
}

#[test]
fn a_picture_made_of_lines_inside_of_another_is_weighed_with_it() {
    let inside = |many: usize| {
        let drawn = "%3Cpath/%3E".repeat(many);
        svg(&format!(
            "<image id=\"i\" href=\"data:image/svg+xml;charset=utf-8,%3Csvg%3E{drawn}%3C/svg%3E\"/>{}",
            "<use href=\"#i\"/>".repeat(200)
        ))
    };
    assert!(!is_too_much(&inside(10)));
    assert!(is_too_much(&inside(1000)));

    let masked =
        "data:image/svg+xml;font-;charset=utf-8,%3Csvg%3E".to_owned() + &"%3Cg/%3E".repeat(2000);
    let masked = format!("<style>path{{mask-image:url('{masked}%3C/svg%3E')}}</style>");
    assert!(is_too_much(&svg(&(masked + &"<path/>".repeat(100)))));
}

#[test]
fn a_picture_shown_by_what_is_written_in_a_page_is_weighed_too() {
    let shown = |name: &str| {
        svg(&format!(
            "<foreignObject><img xmlns=\"http://www.w3.org/1999/xhtml\" {name}=\"data:image/png;base64,{}\"/>\
             </foreignObject>",
            "A".repeat(50)
        ))
    };
    for name in ["src", "poster", "srcset"] {
        assert!(is_too_much(&shown(name)), "{name}");
    }
    let waits = "<defs xmlns=\"http://www.w3.org/1999/xhtml\">".to_owned();
    let drawn = "<b filter=\"blur(9px)\"/>".repeat(3000);
    let page = format!("<foreignObject>{waits}{drawn}</defs></foreignObject>");
    assert!(is_too_much(&svg(&page)));
}

#[test]
fn a_mark_of_a_line_is_counted_at_each_point_of_all_that_takes_it() {
    let line = "L1 1".repeat(5_000);
    let inside = format!("<g marker-mid=\"url(#n)\"><path d=\"M0 0{line}\"/></g>");
    let nested = format!(
        "<marker id=\"n\"><path/></marker><marker id=\"m\">{inside}</marker>\
         <g marker-mid=\"url(#m)\"><path d=\"M0 0{line}\"/></g>"
    );
    assert!(is_too_much(&svg(&nested)));
    let lent = format!(
        "<marker id=\"n\"><path/><path/><path/></marker><defs><path id=\"p\" d=\"M0 0{line}\"/></defs>\
         <g marker-mid=\"url(#n)\">{}</g>",
        "<use href=\"#p\"/>".repeat(3)
    );
    assert!(is_too_much(&svg(&lent)));
}

#[test]
fn a_piece_is_found_by_the_name_a_page_finds_it_by() {
    let heavy = "<path/>".repeat(1000);
    let used = |to: &str| format!("<use href=\"{to}\"/>").repeat(200);
    for whole in [
        format!(
            "<defs><g x:id=\"z\" xmlns:x=\"urn:x\" id=\"a\">{heavy}</g></defs>{}",
            used("#a")
        ),
        format!(
            "<defs><g id=\"l1\">{heavy}</g><g id=\"l%31\"/></defs>{}",
            used("#l%31")
        ),
        format!(
            "<defs><g id=\"\u{a0}a\">{heavy}</g><g id=\"a\"/></defs>{}",
            used("#\u{a0}a")
        ),
        format!("<defs><g id=\"a\">{heavy}</g></defs>{}", used(" \n#a ")),
    ] {
        assert!(is_too_much(&svg(&whole)), "{}", &whole[..80]);
    }
}

#[test]
fn what_is_written_between_quotes_opens_and_closes_nothing() {
    let mask = format!("<mask id=\"m\">{}</mask>", "<path/>".repeat(2000));
    let drawn = "<path/>".repeat(100);
    for sheet in [
        "path{x:\"a b{\";mask:url(#m)}",
        "path{x:\"/*\";mask:url(#m);y:\"*/\"}",
        "path{x:'}';mask:url(#m)}",
        "path{/* } */mask:url(#m)",
        "path{background:url(data:,;});mask:url(#m)}",
        "g{} } path{mask:url(#m)}",
        "@media all{path{mask:url( '#m' )}}",
        "svg{path{mask:url(#m)}}",
    ] {
        let whole = svg(&format!("<style>{sheet}</style>{mask}{drawn}"));
        assert!(is_too_much(&whole), "{sheet}");
    }
    let own = "<path style=\"} ;mask:url(#m)\"/>".repeat(100);
    assert!(is_too_much(&svg(&(mask + &own))));
}

#[test]
fn telling_it_takes_little_however_it_is_written() {
    let most = 1024 * 1024;
    let filled = |piece: &str| piece.repeat(most / piece.len());
    let half = |piece: &str| piece.repeat(most / 2 / piece.len());
    for whole in [
        svg(&format!("<path mask=\"{}\"/>", filled("url("))),
        svg(&format!("<style>a{{x:{}</style>", filled("url("))),
        svg(&format!(
            "<style>{}.b{{{}}}</style>",
            half(".a,"),
            half("x:url();")
        )),
        svg(&format!(
            "<style>*{{{}}}</style>{}",
            half("x:url(a);"),
            half("<g/>")
        )),
        svg(&format!(
            "<style>.a{{{}}}</style>{}",
            half("x:url(a);"),
            half("<g class=\"a\"/>")
        )),
        svg(&format!(
            "<style>*{{x:url(data:image/png;base64,{})}}</style>{}",
            "A".repeat(most / 2),
            half("<g/>")
        )),
        svg(&format!("<path d=\"{}\"/>", filled("1"))),
        svg(&format!("<style>{}</style>", filled("/*"))),
        svg(&format!("<style>{}</style>", filled("a{"))),
        svg(&format!("<style>{}</style>", filled("\""))),
        svg(&format!("<path style=\"{}\"/>", filled("a(url("))),
    ] {
        let took = took(&whole);
        assert!(took.as_secs() < 5, "{took:?} {}", &whole[..90]);
    }
}
