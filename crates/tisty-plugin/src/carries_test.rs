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
    SaveKind::Epub,
    SaveKind::Xlsx,
];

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

fn workbook(extra: &[(&str, &[u8])]) -> Vec<u8> {
    let types: &[u8] = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#;
    let root: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
    let book: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Notes" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
    let links: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#;
    let sheet: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheetData><row r="1"><c r="A1" t="s" s="1"><v>0</v></c><c r="B1"><f>SUM(1,2)</f><v>3</v></c></row></sheetData><hyperlinks><hyperlink ref="A1" r:id="rId1"/></hyperlinks></worksheet>"#;
    let out: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://example.com/a?b=1&amp;c=2" TargetMode="External"/></Relationships>"#;
    let styles: &[u8] = br#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts><cellXfs count="1"><xf numFmtId="0" fontId="0"/></cellXfs></styleSheet>"#;
    let strings: &[u8] = br#"<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="1" uniqueCount="1"><si><t xml:space="preserve">on = 1 &lt;script&gt; </t></si></sst>"#;
    let mut all: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", types),
        ("_rels/.rels", root),
        ("xl/workbook.xml", book),
        ("xl/_rels/workbook.xml.rels", links),
        ("xl/worksheets/sheet1.xml", sheet),
        ("xl/worksheets/_rels/sheet1.xml.rels", out),
        ("xl/styles.xml", styles),
        ("xl/sharedStrings.xml", strings),
    ];
    for (name, body) in extra {
        all.retain(|(held, _)| held != name);
        all.push((*name, *body));
    }
    zipped(&all)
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
fn a_workbook_with_notes_on_its_cells_is_accepted() {
    let shape: &[u8] = br##"<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><v:shapetype id="_x0000_t202" o:spt="202" path="m,l,21600r21600,xe"/><v:shape id="_x0000_s1025" type="#_x0000_t202" fillcolor="#ffffe1"><v:textbox><div style="text-align:left"></div></v:textbox></v:shape></xml>"##;
    let notes: &[u8] =
        br#"<comments><authors><author/></authors><commentList><comment ref="A1" authorId="0"><text><t>Why?</t></text></comment></commentList></comments>"#;

    kept_as_it_is(
        SaveKind::Xlsx,
        &workbook(&[
            ("xl/drawings/vmlDrawing1.vml", shape),
            ("xl/comments1.xml", notes),
        ]),
    );
}

#[test]
fn a_workbook_with_a_link_the_person_follows_is_accepted() {
    kept_as_it_is(SaveKind::Xlsx, &workbook(&[]));
}

#[test]
fn a_book_as_its_makers_write_it_is_accepted() {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let entries: &[(&str, &[u8])] = &[
        ("mimetype", b"application/epub+zip"),
        (
            "META-INF/container.xml",
            br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
        ),
        (
            "OEBPS/content.opf",
            br#"<?xml version="1.0" encoding="utf-8"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:uuid:1</dc:identifier><dc:title>JavaScript: The Good Parts</dc:title></metadata><manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="one" href="one.xhtml" media-type="application/xhtml+xml" properties="svg"/></manifest><spine toc="ncx"><itemref idref="one"/></spine></package>"#,
        ),
        (
            "OEBPS/nav.xhtml",
            br#"<?xml version="1.0"?><!DOCTYPE html><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>Contents</title></head><body><nav epub:type="toc"><ol><li><a href="one.xhtml#a">One</a></li></ol></nav></body></html>"#,
        ),
        (
            "OEBPS/one.xhtml",
            br##"<?xml version="1.0"?><!DOCTYPE html><html xmlns="http://www.w3.org/1999/xhtml"><head><title>One</title><link rel="stylesheet" type="text/css" href="style.css"/></head><body><h1 id="a">One</h1><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><path d="M0 0L4 4" stroke="#000"/></svg><p>&lt;script&gt; once = 5</p></body></html>"##,
        ),
        ("OEBPS/style.css", b"body > p { margin: 0 }\n"),
        (
            "OEBPS/toc.ncx",
            br#"<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE ncx PUBLIC "-//NISO//DTD ncx 2005-1//EN" "http://www.daisy.org/z3986/2005/ncx-2005-1.dtd"><ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1"><navMap><navPoint id="n1" playOrder="1"><navLabel><text>One</text></navLabel><content src="one.xhtml"/></navPoint></navMap></ncx>"#,
        ),
    ];
    for (name, body) in entries {
        writer.start_file(*name, stored).unwrap();
        writer.write_all(body).unwrap();
    }

    kept_as_it_is(SaveKind::Epub, &writer.finish().unwrap().into_inner());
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
        ("page.XHTML", b"<x:script>alert(1)</x:script>"),
        ("draw.svg", b"<svg onload=\"a()\"/>"),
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
    let without_mimetype = zipped(&[("META-INF/container.xml", b"<container/>")]);
    let other_mimetype = zipped(&[
        ("mimetype", b"application/zip"),
        ("META-INF/container.xml", b"<container/>"),
    ]);

    assert_eq!(judged(SaveKind::Zip, &behind), Err(Amiss::OtherKind));
    assert_eq!(
        judged(SaveKind::Zip, b"PK\x03\x04cut"),
        Err(Amiss::OtherKind)
    );
    assert_eq!(judged(SaveKind::Xlsx, &plain), Err(Amiss::OtherKind));
    assert_eq!(
        judged(SaveKind::Epub, &without_mimetype),
        Err(Amiss::OtherKind)
    );
    assert_eq!(
        judged(SaveKind::Epub, &other_mimetype),
        Err(Amiss::OtherKind)
    );
}

#[test]
fn a_workbook_with_macros_or_that_brings_from_outside_is_refused() {
    let cases: &[(&str, &[u8])] = &[
        (
            "[Content_Types].xml",
            br#"<Types><Override PartName="/xl/workbook.xml" ContentType="application/vnd.ms-excel.sheet.macroEnabled.main+xml"/></Types>"#,
        ),
        (
            "xl/drawings/_rels/drawing1.xml.rels",
            br#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="https://example.com/a.png" TargetMode="External"/></Relationships>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            br#"<Relationships><Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/attachedTemplate" Target="https://example.com/t.xltm" TargetMode="&#69;xternal"/></Relationships>"#,
        ),
        (
            "xl/externalLinks/externalLink1.xml",
            br#"<externalLink><ddeLink ddeService="cmd" ddeTopic="/c calc"/></externalLink>"#,
        ),
        (
            "xl/connections.xml",
            br#"<connections><connection id="1" refreshOnLoad="1"><webPr url="https://example.com"/></connection></connections>"#,
        ),
        (
            "xl/webextensions/webextension1.xml",
            br#"<we:webextension id="{a}"><we:reference id="b"/></we:webextension>"#,
        ),
    ];

    for &(name, body) in cases {
        let bytes = workbook(&[(name, body)]);
        assert_eq!(judged(SaveKind::Xlsx, &bytes), holds(name), "{name}");
    }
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
        assert_eq!(judged(SaveKind::Zip, &bytes), Ok(()), "{said:?}");
    }
}

#[test]
fn what_a_page_holds_inside_or_only_links_to_is_not_brought() {
    for said in [
        "<img src=\"\">",
        "<img src=\"DATA:image/png;base64,AAAA\">",
        "<svg><use href=\"#a\"/><image href=\"data:image/png;base64,AAAA\"/></svg>",
        "<a href=\"https://example.com\">a</a>",
        "<link rel=canonical href=\"https://example.com\">",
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
        "<p>a</p><meta charset=\"utf-7\">",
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

#[test]
fn a_page_made_to_keep_its_reader_busy_is_judged_in_little_time() {
    for piece in ["<a \"", "<", "<a b='"] {
        let said = piece.repeat(900_000 / piece.len()).into_bytes();
        for kind in [SaveKind::Html, SaveKind::Svg, SaveKind::Opml] {
            let started = Instant::now();
            let _ = settled(kind, said.clone());
            assert!(started.elapsed() < Duration::from_secs(2), "{piece:?}");
        }
    }
}
