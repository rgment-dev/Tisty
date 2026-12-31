use std::io::{Cursor, Write};
use std::time::{Duration, Instant};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::*;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
const EXE: &[u8] = b"MZ\x90\0\x03\0\0\0\x04\0\0\0\xff\xff\0\0";
const ELF: &[u8] = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0";
const SCRIPT: &[u8] = b"#!/bin/sh\necho hello\n";

const EVERY_KIND: &[SaveKind] = &[
    SaveKind::Png,
    SaveKind::Jpg,
    SaveKind::Svg,
    SaveKind::Csv,
    SaveKind::Txt,
    SaveKind::Md,
    SaveKind::Gif,
    SaveKind::Webp,
    SaveKind::Json,
    SaveKind::Ics,
    SaveKind::Opml,
    SaveKind::Html,
    SaveKind::Zip,
];

#[test]
fn a_workbook_already_written_is_never_taken() {
    let book = zipped(&[
        ("[Content_Types].xml", b"<Types/>"),
        ("xl/workbook.xml", b"<workbook/>"),
    ]);
    for bytes in [book.as_slice(), b"", b"a"] {
        assert_eq!(judged(SaveKind::Xlsx, bytes), Err(Amiss::OtherKind));
    }
}

fn packed(entries: &[(&str, &[u8])], method: CompressionMethod) -> Vec<u8> {
    let options = SimpleFileOptions::default().compression_method(method);
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in entries {
        if name.ends_with('/') {
            writer.add_directory(*name, options).unwrap();
        } else {
            writer.start_file(*name, options).unwrap();
            writer.write_all(body).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

fn zipped(entries: &[(&str, &[u8])]) -> Vec<u8> {
    packed(entries, CompressionMethod::Deflated)
}

// The writer may tidy a name, so a hostile one is written over a stand-in of the same length.
fn renamed(stand_in: &str, name: &str, body: &[u8]) -> Vec<u8> {
    assert_eq!(stand_in.len(), name.len());
    let mut bytes = zipped(&[(stand_in, body)]);
    for at in 0..=bytes.len() - stand_in.len() {
        if &bytes[at..at + stand_in.len()] == stand_in.as_bytes() {
            bytes[at..at + name.len()].copy_from_slice(name.as_bytes());
        }
    }
    bytes
}

fn judged(kind: SaveKind, bytes: &[u8]) -> Result<(), Amiss> {
    settled(kind, bytes.to_vec()).map(|_| ())
}

fn kept_as_it_is(kind: SaveKind, bytes: &[u8]) {
    assert_eq!(
        settled(kind, bytes.to_vec()).as_deref(),
        Ok(bytes),
        "{kind:?}"
    );
}

fn holds(name: &str) -> Result<(), Amiss> {
    Err(Amiss::Holds(name.to_owned()))
}

#[test]
fn a_zip_of_notes_with_folders_accents_pictures_and_data_is_accepted() {
    let bytes = zipped(&[
        ("Notas/", b""),
        (
            "Notas/Año 2026/canción.md",
            "# Canción\n\n¿Qué tal?\n".as_bytes(),
        ),
        ("Notas/Año 2026/foto.PNG", PNG),
        ("Notas/index.json", br#"{"notes":["cancion"]}"#),
        ("README", b"Read me first\n"),
        ("1Password/token.json", b"{}"),
        (
            "stations.xml",
            b"<all><one online=\"true\" once=\"1\"/></all>",
        ),
        ("clip.mp4", b"\0\0\0\x18ftypisom"),
    ]);

    kept_as_it_is(SaveKind::Zip, &bytes);
}

#[test]
fn words_data_calendars_outlines_and_drawings_are_kept_as_written() {
    let cases: &[(SaveKind, &str)] = &[
        (SaveKind::Txt, "#!/bin/sh\nonly words under this ending\n"),
        (SaveKind::Md, "# A title\n\n<b>bold</b>\tand a tab\r\n"),
        (SaveKind::Csv, "a,b\r\n1,2\r\n"),
        (SaveKind::Json, r#"{"a":[1,2,{"b":null}],"c":"<script>"}"#),
        (
            SaveKind::Ics,
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nSUMMARY:A very long summary that is \r\n folded onto a second line about a PROCEDURE\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        ),
        (
            SaveKind::Opml,
            "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- feeds -->\n<opml version=\"2.0\"><head><title>Feeds</title></head><body><outline text=\"JavaScript: The Good Parts\" xmlUrl=\"https://example.com/feed\"/><outline text=\"a > b\" data-on=\"x\"></outline></body></opml>\n",
        ),
        (
            SaveKind::Svg,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 4 4\"><style>rect>g{fill:red}</style><a href=\"https://example.com\"><text>once = 5</text></a></svg>",
        ),
    ];

    for (kind, said) in cases {
        kept_as_it_is(*kind, said.as_bytes());
    }
}

#[test]
fn each_picture_is_known_by_its_first_bytes() {
    let cases: &[(SaveKind, &[u8])] = &[
        (SaveKind::Png, PNG),
        (SaveKind::Jpg, b"\xff\xd8\xff\xe0\0\x10JFIF\0"),
        (SaveKind::Gif, b"GIF89a\x01\0\x01\0"),
        (SaveKind::Webp, b"RIFF\x24\0\0\0WEBPVP8 "),
    ];

    assert_eq!(
        judged(SaveKind::Webp, b"MZ\x90\0\0\0\0\0WEBPVP8 "),
        Err(Amiss::OtherKind)
    );
    for (kind, bytes) in cases {
        kept_as_it_is(*kind, bytes);
        for (other, others) in cases {
            if other != kind {
                assert_eq!(judged(*kind, others), Err(Amiss::OtherKind), "{kind:?}");
            }
        }
    }
}

#[test]
fn a_program_under_another_name_is_not_of_any_kind() {
    for kind in EVERY_KIND {
        for bytes in [EXE, ELF] {
            assert_eq!(judged(*kind, bytes), Err(Amiss::OtherKind), "{kind:?}");
        }
        if matches!(kind, SaveKind::Txt | SaveKind::Md | SaveKind::Csv) {
            continue;
        }
        assert_eq!(judged(*kind, SCRIPT), Err(Amiss::OtherKind), "{kind:?}");
    }
}

#[test]
fn a_zip_is_refused_whole_for_one_entry_that_could_run_or_is_not_known() {
    let inner = zipped(&[("a.txt", b"a")]);
    let cases: &[(&str, &[u8])] = &[
        ("run.exe", EXE),
        ("app.js", b"alert(1)"),
        ("go.bat", b"@echo off"),
        ("link.lnk", b"L\0\0\0"),
        ("do.ps1", b"Get-Item ."),
        ("lib.jar", &inner),
        ("inner.zip", &inner),
        ("inner.xlsx", &inner),
        ("xl/vbaProject.bin", b"\xd0\xcf\x11\xe0"),
        ("data.unknownending", b"words"),
        ("picture.png", EXE),
        ("note.md.", b"a"),
        ("note.md ", b"a"),
        ("a:b.md", b"a"),
        ("gnp.\u{202e}dm.md", b"a"),
        ("con.txt", b"a"),
        ("tool", SCRIPT),
        ("binary", ELF),
        ("zeros.txt", b"a\0b"),
        ("page.html", b"<script>alert(1)</script>"),
        ("page.XHTML", b"<p>a</p>"),
        ("draw.svg", b"<svg/>"),
        ("book.opf", b"<package/>"),
        ("map.kml", b"<kml/>"),
        ("toc.ncx", b"<ncx/>"),
        ("a.smil", b"<smil/>"),
        ("book.epub", &inner),
        ("sheet.rels", b"<Relationships/>"),
        (
            "shown.xml",
            b"<a xmlns:h=\"http://www.w3.org/1999/xhtml\"><h:img/></a>",
        ),
        ("shown.gpx", b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"),
        ("page", b"\n <p>a</p>"),
        ("words.html", b"only words"),
        ("latin.html", b"<meta charset=latin1><p>a</p>"),
        ("latin.htm", b"<p>\xe9</p>"),
        ("look.css", b"@charset \"gbk\"; a {}"),
        (".vscode/tasks.json", b"{}"),
        ("clip.mp4", b"MZ\x90\0ftypisom"),
        ("clip.wav", b"MZ\x90\0\0\0\0\0WAVEfmt "),
        (
            "trip.ics",
            b"BEGIN:VCALENDAR\r\nPALARM:1;;;a.exe\r\nEND:VCALENDAR",
        ),
        (
            "trip.ics",
            b"BEGIN:VCALENDAR\nACTION:PROCE\n DURE\nEND:VCALENDAR",
        ),
    ];

    for &(name, body) in cases {
        let bytes = zipped(&[("fine.md", b"fine"), (name, body)]);
        assert_eq!(judged(SaveKind::Zip, &bytes), holds(name), "{name:?}");
    }
}

#[test]
fn a_zip_entry_that_climbs_or_is_cut_with_a_backslash_is_refused() {
    for (stand_in, name) in [("##/a.md", "../a.md"), ("a#b.md", "a\\b.md")] {
        let bytes = renamed(stand_in, name, b"a");
        assert_eq!(judged(SaveKind::Zip, &bytes), holds(name), "{name:?}");
    }
}

#[test]
fn a_folder_in_a_zip_is_named_as_plainly_as_a_file_and_holds_nothing_itself() {
    for (stand_in, name) in [
        ("##/out/", "../out/"),
        ("#out/", "/out/"),
        ("a#b/", "a\\b/"),
    ] {
        let bytes = renamed(stand_in, name, b"");
        assert_eq!(judged(SaveKind::Zip, &bytes), holds(name), "{name:?}");
    }
    for name in ["run.exe/", "run.exe\\"] {
        let bytes = renamed("run.exe#", name, EXE);
        assert_eq!(judged(SaveKind::Zip, &bytes), holds(name), "{name:?}");
    }
}

#[test]
fn a_container_that_is_not_what_it_says_is_of_another_kind() {
    let plain = zipped(&[("a.md", b"a")]);
    let mut behind = EXE.to_vec();
    behind.extend_from_slice(&plain);

    assert_eq!(judged(SaveKind::Zip, &behind), Err(Amiss::OtherKind));
    assert_eq!(
        judged(SaveKind::Zip, b"PK\x03\x04cut"),
        Err(Amiss::OtherKind)
    );
}

#[test]
fn what_is_not_well_formed_is_of_another_kind() {
    let cases: &[(SaveKind, &str)] = &[
        (SaveKind::Json, "{\"a\":1,}"),
        (SaveKind::Json, ""),
        (SaveKind::Ics, "SUMMARY:alone"),
        (SaveKind::Opml, "<rss version=\"2.0\"></rss>"),
        (SaveKind::Opml, "<opml><body></opml></body>"),
        (SaveKind::Opml, "<opml/><opml/>"),
        (SaveKind::Svg, "words <svg/>"),
        (SaveKind::Html, "only words"),
        (SaveKind::Txt, "a\u{1b}b"),
    ];

    for (kind, said) in cases {
        assert_eq!(
            judged(*kind, said.as_bytes()),
            Err(Amiss::OtherKind),
            "{said:?}"
        );
    }
    assert_eq!(judged(SaveKind::Txt, b"\xff\xfea"), Err(Amiss::OtherKind));
}

#[test]
fn an_alarm_that_opens_a_program_is_refused_however_it_is_folded() {
    for action in [
        "ACTION:PROCEDURE",
        "action:procedure",
        "ACTION;X-A=b:PROCEDURE",
        "ACTION:PROCE\r\n DURE",
        "ACT\r\n\tION:PROCEDURE",
    ] {
        let said = format!(
            "BEGIN:VCALENDAR\r\nBEGIN:VALARM\r\n{action}\r\nEND:VALARM\r\nEND:VCALENDAR\r\n"
        );
        assert_eq!(
            judged(SaveKind::Ics, said.as_bytes()),
            Err(Amiss::Runs),
            "{action:?}"
        );
    }
}

#[test]
fn a_zip_that_holds_more_than_it_may_is_too_big() {
    let swollen = vec![b' '; 8 << 20];
    let many: Vec<String> = (0..=INSIDE.files).map(|one| format!("{one}.md")).collect();
    let many: Vec<(&str, &[u8])> = many.iter().map(|one| (one.as_str(), &b"a"[..])).collect();

    for bytes in [zipped(&[("big.txt", &swollen)]), zipped(&many)] {
        assert_eq!(judged(SaveKind::Zip, &bytes), Err(Amiss::TooBig));
    }
}

#[test]
fn a_page_that_runs_something_is_refused_wherever_it_hides_it() {
    for said in [
        "<script>alert(1)</script>",
        "<ScRiPt src=a.js></sCrIpT>",
        "<x:script>alert(1)</x:script>",
        "<!-- <script>alert(1)</script> -->",
        "<style><!--</style><script>alert(1)</script>",
        "<p title=\"<script>alert(1)</script>\">a</p>",
        "<img/onerror=alert(1) src=data:,>",
        "<img src=\"data:,\"onerror=alert(1)>",
        "<img src=data:,\nonerror=alert(1)>",
        "<a href=\"java&#115;cript:alert(1)\">a</a>",
        "<a href=\"java\nscript:alert(1)\">a</a>",
        "<a href=\"&#x6A;avascript:alert(1)\">a</a>",
        "<a href=\"&#106avascript:alert(1)\">a</a>",
        "<a href=\"javascript&colon;alert(1)\">a</a>",
        "<a href=\"  VBScript:x\">a</a>",
        "<form action=javascript:alert(1)></form>",
        "<iframe src=\"data:text/html,a\"></iframe>",
        "<object data=a></object>",
        "<embed src=a>",
        "<meta http-equiv=refresh content=\"0;url=https://example.com\">",
        "<META HTTP-EQUIV=\"Re&#102;resh\">",
        "<link rel=preconnect href=https://example.com>",
        "<!DOCTYPE html [<!ENTITY a \"b\">]><p>a</p>",
        "<!ATTLIST p onclick CDATA \"a()\"><p>a</p>",
        "<svg><animate attributeName=\"href\" values=\"x;javascript:alert(1)\"/></svg>",
    ] {
        assert_eq!(
            judged(SaveKind::Html, said.as_bytes()),
            Err(Amiss::Runs),
            "{said:?}"
        );
        let bytes = zipped(&[("a.html", said.as_bytes())]);
        assert_eq!(judged(SaveKind::Zip, &bytes), holds("a.html"), "{said:?}");
    }
}

#[test]
fn a_drawing_or_an_outline_that_runs_something_is_refused() {
    for (kind, said) in [
        (SaveKind::Svg, "<svg><script>a()</script></svg>"),
        (SaveKind::Svg, "<svg onload=\"a()\"/>"),
        (
            SaveKind::Svg,
            "<svg><a xlink:href=\"javascript:a()\"/></svg>",
        ),
        (
            SaveKind::Svg,
            "<?xml-stylesheet href=\"a.xsl\"?><svg></svg>",
        ),
        (
            SaveKind::Opml,
            "<opml><body><outline xmlUrl=\"javascript:a()\"/></body></opml>",
        ),
    ] {
        assert_eq!(judged(kind, said.as_bytes()), Err(Amiss::Runs), "{said:?}");
    }
}

#[test]
fn a_page_that_only_speaks_of_running_is_accepted() {
    for said in [
        "<p>once = 5, only = on</p>",
        "<pre>&lt;script&gt;alert(1)&lt;/script&gt;</pre>",
        "<div data-on=\"x\">a</div>",
        "<img alt=\"javascript: basics\" src=\"data:image/png;base64,AAAA\">",
        "<p>if a < b and on = 1</p>",
        "<!doctype html><html><head><style>a > b { color: red }</style></head><body><svg viewBox=\"0 0 1 1\"><use href=\"#a\"/></svg><a href=\"https://example.com\">a</a><a href=\"notes.html#b\">b</a></body></html>",
    ] {
        assert_eq!(judged(SaveKind::Html, said.as_bytes()), Ok(()), "{said:?}");
    }
}

#[test]
fn a_page_alone_that_would_bring_something_from_outside_is_refused_with_its_address() {
    const AT: &str = "https://example.com/a.png";
    for (said, brought) in [
        (format!("<img src=\"{AT}\">"), AT),
        (format!("<IMG SRC={AT}>"), AT),
        (format!("<img src=\" {AT} \">"), AT),
        ("<img src=\"a.png\">".to_owned(), "a.png"),
        (
            "<img src=\"//example.com/a\">".to_owned(),
            "//example.com/a",
        ),
        (
            "<img src=\"&#104;ttps://example.com/a.png\">".to_owned(),
            AT,
        ),
        (format!("<img srcset=\"{AT}\">"), AT),
        (format!("<video poster=\"{AT}\"></video>"), AT),
        (format!("<link rel=stylesheet href=\"{AT}\">"), AT),
        (format!("<link rel=\"shortcut icon\" href=\"{AT}\">"), AT),
        (format!("<svg><image href=\"{AT}\"/></svg>"), AT),
        (format!("<svg><use xlink:href=\"{AT}\"/></svg>"), AT),
    ] {
        assert_eq!(
            judged(SaveKind::Html, said.as_bytes()),
            Err(Amiss::Brings(brought.to_owned())),
            "{said:?}"
        );
        let bytes = zipped(&[("a.html", said.as_bytes())]);
        assert_eq!(judged(SaveKind::Zip, &bytes), holds("a.html"), "{said:?}");
    }
}

#[test]
fn a_page_that_says_it_is_in_other_letters_is_of_another_kind() {
    for said in [
        "<p>a</p><meta charset=\"utf-7\">",
        "<meta charset=gbk>",
        "<meta charset=\"\">",
        "<meta http-equiv=content-type content=\"text/html; charset=latin1\">",
        "<META CONTENT='text/html;charset = \"shift_jis\"' HTTP-EQUIV=content-type>",
    ] {
        let judged = judged(SaveKind::Html, said.as_bytes());
        assert_eq!(judged, Err(Amiss::OtherKind), "{said}");
    }
}

#[test]
fn each_address_of_a_list_by_size_is_looked_at() {
    for said in [
        "data:, 1x, https://example.com/a.png 2x",
        "data:, https://example.com/a.png 2x",
        "data:,\t1x,https://example.com/a.png",
        ",https://example.com/a.png",
        "data:, 1x, a.png 2x",
        "&#104;ttps://example.com/a.png",
    ] {
        for page in [
            format!("<img srcset=\"{said}\">"),
            format!("<picture><source srcset='{said}'></picture>"),
            format!("<link rel=x imagesrcset=\"{said}\">"),
        ] {
            let judged = judged(SaveKind::Html, page.as_bytes());
            assert!(matches!(judged, Err(Amiss::Brings(_))), "{page} {judged:?}");
        }
    }
}

#[test]
fn a_link_that_may_be_asked_for_ahead_is_refused_and_one_that_only_tells_is_not() {
    for (rel, refused) in [
        ("next", true),
        ("prev", true),
        ("canonical next", true),
        ("", true),
        ("manifest", true),
        ("alternate stylesheet", true),
        ("alternate", false),
        ("Canonical", false),
    ] {
        for to in [
            "https://example.com/a",
            "//example.com/a",
            "\\\\example.com/a",
            "/\\example.com/a",
            "https:example.com/a",
            "&sol;&sol;example.com/a",
            "&#1; //example.com/a",
            "&#9;/&Tab;/example.com/a",
        ] {
            let page = format!("<link rel=\"{rel}\" href=\"{to}\">");
            let judged = judged(SaveKind::Html, page.as_bytes());
            assert_eq!(judged.is_err(), refused, "{page} {judged:?}");
        }
    }
}

#[test]
fn a_page_of_a_zip_leaves_with_the_policy_of_one_alone_and_the_rest_as_it_came() {
    let page = "\u{feff}<!doctype html><style>p { background: url(https://example.com/a.png) }</style><p>a</p>";
    let bytes = zipped(&[
        ("site/", b""),
        ("site/index.html", page.as_bytes()),
        ("site/OLD.HTM", b"<p>b</p>"),
        (
            "site/look.css",
            b"p { background: url(https://example.com/a.png) }",
        ),
        ("site/a.png", PNG),
    ]);
    let kept = settled(SaveKind::Zip, bytes.clone()).unwrap();
    let (before, after) = (
        archive::contents(&bytes, INSIDE).unwrap(),
        archive::contents(&kept, INSIDE).unwrap(),
    );

    assert_eq!(
        before.keys().collect::<Vec<_>>(),
        after.keys().collect::<Vec<_>>()
    );
    assert_eq!(bad_folder(&kept), Ok(None));
    for (name, body) in &before {
        let expected = match ending_of(name).as_deref() {
            Some("html" | "htm") => settled(SaveKind::Html, body.clone()).unwrap(),
            _ => body.clone(),
        };
        assert_eq!(after[name], expected, "{name}");
    }
    assert!(after["site/index.html"].starts_with(STILL.as_bytes()));
    assert!(!STILL.contains("'self'"));
    assert_eq!(settled(SaveKind::Zip, kept).map(|_| ()), Ok(()));
}

#[test]
fn what_a_page_holds_inside_or_only_links_to_is_not_brought() {
    for said in [
        "<img src=\"\">",
        "<img src=\"DATA:image/png;base64,AAAA\">",
        "<svg><use href=\"#a\"/><image href=\"data:image/png;base64,AAAA\"/></svg>",
        "<a href=\"https://example.com\">a</a>",
        "<link rel=canonical href=\"https://example.com\">",
        "<link rel=index href=\"all.html\"><link rel=next href=b.html>",
        "<link rel=stylesheet href=\"data:text/css,a{}\">",
        "<img srcset=\"data:image/png;base64,AAAA 1x, data:image/png;base64,BBBB 1.5x\">",
        "<meta charset=UTF-8><meta http-equiv=content-type content=\"text/html; charset=utf-8\">",
        "<meta http-equiv=content-security-policy content=\"img-src https: data:\">",
    ] {
        assert_eq!(judged(SaveKind::Html, said.as_bytes()), Ok(()), "{said:?}");
    }
}

#[test]
fn a_page_is_written_with_the_policy_before_all_it_says() {
    for said in [
        "<p>words</p>",
        "<!DOCTYPE html><html><head><title>t</title></head></html>",
        "\u{feff}<!doctype html><p>a</p>",
        "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src *\"><p>a</p>",
    ] {
        let written = settled(SaveKind::Html, said.as_bytes().to_vec()).unwrap();
        let written = String::from_utf8(written).unwrap();

        assert!(written.starts_with("<!doctype html><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none';"));
        assert_eq!(
            written,
            format!("{STILL}{}", said.trim_start_matches('\u{feff}'))
        );
    }
}

/// Eight times as long takes some eight times more, and one read over and over would take sixty-four.
#[test]
fn a_page_made_to_keep_its_reader_busy_is_judged_in_little_time() {
    let taken = |kind: SaveKind, piece: &str, long: usize| {
        let said = piece.repeat(long / piece.len()).into_bytes();
        let started = Instant::now();
        let _ = settled(kind, said);
        started.elapsed()
    };
    for piece in ["<a \"", "<", "<a b='"] {
        for kind in [SaveKind::Html, SaveKind::Svg, SaveKind::Opml] {
            // Whatever else the computer does only adds to it, so one good turn is enough.
            let grows_with_it = (0..3).any(|_| {
                let short = (0..3).map(|_| taken(kind, piece, 112_500)).min();
                let long = taken(kind, piece, 900_000);
                assert!(
                    long < Duration::from_secs(10),
                    "{piece:?} {kind:?} {long:?}"
                );
                short.is_some_and(|short| long < short * 24 + Duration::from_millis(20))
            });
            assert!(grows_with_it, "{piece:?} {kind:?}");
        }
    }
}
