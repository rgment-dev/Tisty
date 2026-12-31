use std::io::Write;

const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#;

fn docx(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut out);
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, bytes) in parts {
        zip.start_file(*name, stored).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
    out.into_inner()
}

#[test]
fn a_word_document_comes_in_as_the_tisty_language() {
    let body = format!(
        r#"<w:document {W}><w:body>
<w:p><w:pPr><w:pStyle w:val="Ttulo1"/></w:pPr><w:r><w:t>Plan</w:t></w:r></w:p>
<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Dato</w:t></w:r><w:r><w:t xml:space="preserve"> y </w:t></w:r><w:r><w:rPr><w:i/><w:color w:val="DC2626"/></w:rPr><w:t>rojo</w:t></w:r><w:r><w:t xml:space="preserve"> y </w:t></w:r><w:r><w:rPr><w:highlight w:val="yellow"/></w:rPr><w:t>marcado</w:t></w:r><w:r><w:t xml:space="preserve"> y </w:t></w:r><w:hyperlink r:id="rId9"><w:r><w:t>enlace</w:t></w:r></w:hyperlink></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>uno</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>adentro</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="2"/></w:numPr></w:pPr><w:r><w:t>primero</w:t></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>b</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>1</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>2</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
<w:p><w:r><w:drawing><wp:inline><wp:docPr id="1" name="Imagen 1" descr="logo"/><a:graphic><a:graphicData><a:blip r:embed="rId7"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>
</w:body></w:document>"#
    );
    let styles = format!(
        r#"<w:styles {W}><w:style w:styleId="Ttulo1"><w:name w:val="heading 1"/></w:style></w:styles>"#
    );
    let numbering = format!(
        r#"<w:numbering {W}>
<w:abstractNum w:abstractNumId="10"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/></w:lvl><w:lvl w:ilvl="1"><w:numFmt w:val="bullet"/></w:lvl></w:abstractNum>
<w:abstractNum w:abstractNumId="20"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/></w:lvl></w:abstractNum>
<w:num w:numId="1"><w:abstractNumId w:val="10"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="20"/></w:num>
</w:numbering>"#
    );
    let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId9" Target="https://x.y"/><Relationship Id="rId7" Target="media/image1.png"/></Relationships>"#;
    let bytes = docx(&[
        ("word/document.xml", body.as_bytes()),
        ("word/styles.xml", styles.as_bytes()),
        ("word/numbering.xml", numbering.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
        ("word/media/image1.png", b"\x89PNG\r\n\x1a\n"),
    ]);

    let word = tisty_core::arriving::from_word(&bytes).unwrap();
    let said = tisty_core::arriving::tidied(&tisty_core::arriving::from_html(&word.html)).body;

    for piece in [
        "# Plan",
        "**Dato**",
        "*==rojo=={red}*",
        "==marcado==",
        "[enlace](https://x.y)",
        "- uno",
        "  - adentro",
        "1. primero",
        "| a | b |",
        "![logo](media/image1.png)",
    ] {
        assert!(said.contains(piece), "{piece:?} missing from {said}");
    }
    assert_eq!(word.pictures.len(), 1);
    assert_eq!(word.pictures[0].0, "image1.png");
}

#[test]
fn typewritten_lines_come_in_as_code_and_the_headings_colour_as_no_pen() {
    let mono = r#"<w:rPr><w:rFonts w:ascii="Courier New" w:hAnsi="Courier New"/><w:color w:val="1F4E79"/></w:rPr>"#;
    let body = format!(
        r#"<w:document {W}><w:body>
<w:p><w:pPr><w:pStyle w:val="H1"/></w:pPr><w:r><w:rPr><w:b/><w:color w:val="1F4E79"/></w:rPr><w:t>Contexto</w:t></w:r></w:p>
<w:p><w:r><w:rPr><w:b/><w:color w:val="1F4E79"/></w:rPr><w:t>Versión</w:t></w:r></w:p>
<w:p><w:r>{mono}<w:t>{{</w:t></w:r></w:p>
<w:p><w:r>{mono}<w:t xml:space="preserve">  "id": "1",</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve"></w:t></w:r></w:p>
<w:p><w:r>{mono}<w:t>}}</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve"></w:t></w:r></w:p>
<w:sdt><w:sdtContent><w:p><w:r><w:t>Después</w:t></w:r></w:p></w:sdtContent></w:sdt>
<w:p><w:r><w:drawing><a:blip r:embed="rId1"/></w:drawing></w:r><w:r><w:drawing><a:blip r:embed="rId2"/></w:drawing></w:r></w:p>
</w:body></w:document>"#
    );
    let styles = format!(
        r#"<w:styles {W}><w:style w:styleId="H1"><w:name w:val="heading 1"/></w:style></w:styles>"#
    );
    let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Target="../media/evil.png"/><Relationship Id="rId2" Target="/word/media/ok.png"/></Relationships>"#;
    let bytes = docx(&[
        ("word/document.xml", body.as_bytes()),
        ("word/styles.xml", styles.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
        ("word/media/ok.png", b"\x89PNG\r\n\x1a\n"),
    ]);

    let word = tisty_core::arriving::from_word(&bytes).unwrap();
    let said = tisty_core::arriving::tidied(&tisty_core::arriving::from_html(&word.html)).body;

    for piece in [
        "# Contexto\n",
        "**Versión**",
        "```\n{\n  \"id\": \"1\",\n\n}\n```",
        "Después",
        "![](media/ok.png)",
    ] {
        assert!(said.contains(piece), "{piece:?} missing from {said}");
    }
    assert!(!said.contains("=="), "{said}");
    assert!(!said.contains("evil"), "{said}");
    let names: Vec<&str> = word
        .pictures
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["ok.png"]);
}

#[test]
fn what_is_not_a_word_document_is_told_apart() {
    assert!(tisty_core::arriving::from_word(b"not a zip").is_none());
    assert!(tisty_core::arriving::from_word(&docx(&[("other.xml", b"<x/>")])).is_none());
}

#[test]
fn a_picture_named_what_windows_cannot_write_comes_in_under_a_name_it_can() {
    let body = format!(
        r#"<w:document {W}><w:body>
<w:p><w:r><w:drawing><wp:inline><a:graphic><a:graphicData><a:blip r:embed="rId1"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>
<w:p><w:r><w:drawing><wp:inline><a:graphic><a:graphicData><a:blip r:embed="rId2"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>
<w:p><w:r><w:drawing><wp:inline><a:graphic><a:graphicData><a:blip r:embed="rId3"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>
</w:body></w:document>"#
    );
    let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Target="media/a?b.png"/><Relationship Id="rId2" Target="media/CON.png"/><Relationship Id="rId3" Target="media/ok.png"/></Relationships>"#;
    let bytes = docx(&[
        ("word/document.xml", body.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
        ("word/media/a?b.png", b"\x89PNG\r\n\x1a\none"),
        ("word/media/CON.png", b"\x89PNG\r\n\x1a\ntwo"),
        ("word/media/ok.png", b"\x89PNG\r\n\x1a\nthree"),
    ]);

    let word = tisty_core::arriving::from_word(&bytes).unwrap();

    assert_eq!(word.pictures.len(), 3);
    for (name, _) in &word.pictures {
        let plain = name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
        assert!(plain && !tisty_core::attach::reserved(name), "{name}");
        assert!(
            word.html.contains(&format!("media/{name}")),
            "{}",
            word.html
        );
    }
    assert!(word.pictures.iter().any(|(name, _)| name == "ok.png"));
}

#[test]
fn words_past_eight_megabytes_are_refused_before_they_are_read() {
    let filler = "<w:p><w:r><w:t>palabra</w:t></w:r></w:p>".repeat(8 * 1024 * 1024 / 40 + 1);
    let body = format!(r#"<w:document {W}><w:body>{filler}</w:body></w:document>"#);

    assert!(
        tisty_core::arriving::from_word(&docx(&[("word/document.xml", body.as_bytes())])).is_none()
    );
}

fn said_by(body: &str, rels: &str) -> Option<String> {
    let body = format!(r#"<w:document {W}><w:body>{body}</w:body></w:document>"#);
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#
    );
    let bytes = docx(&[
        ("word/document.xml", body.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
    ]);
    Some(tisty_core::arriving::from_word(&bytes)?.html)
}

#[test]
fn one_long_address_in_many_links_keeps_the_words_of_all_of_them() {
    let mega = 1024 * 1024;
    let link = r#"<w:p><w:hyperlink r:id="a"><w:r><w:t>word</w:t></w:r></w:hyperlink></w:p>"#;
    let rels = format!(
        r#"<Relationship Id="a" Target="https://x.y/{}"/>"#,
        "a".repeat(mega)
    );

    let said = said_by(&link.repeat(40), &rels).unwrap();

    assert_eq!(said.matches("word").count(), 40);
    assert!(said.starts_with("<p><a href=\"https://x.y/a"));
    assert!(said.len() < 9 * mega, "{}", said.len());
}

#[test]
fn a_list_goes_as_deep_as_word_counts() {
    let item = |level: &str| {
        format!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#
        )
    };
    for (level, lists) in [("0", 1), ("8", 9), ("20000", 9), ("-1", 1)] {
        let said = said_by(&item(level), "").unwrap();
        assert_eq!(said.matches("<ul>").count(), lists, "{level}");
        assert_eq!(said.matches("</ul>").count(), lists, "{level}");
    }
}

#[test]
fn a_document_nested_past_what_word_writes_is_refused() {
    let nested = |times: usize| {
        let (open, shut) = ("<w:ins>".repeat(times), "</w:ins>".repeat(times));
        format!("<w:p>{open}<w:r><w:t>word</w:t></w:r>{shut}</w:p>")
    };

    assert!(said_by(&nested(200), "").unwrap().contains("word"));
    assert!(said_by(&nested(3000), "").is_none());
}

#[test]
fn a_page_of_nothing_but_openings_takes_no_longer_than_it_is_long() {
    let began = std::time::Instant::now();
    for one in ["<", "<a", "<div/>"] {
        tisty_core::arriving::from_html(&one.repeat(400_000));
    }
    assert!(began.elapsed().as_secs() < 20, "{:?}", began.elapsed());
}

fn with_pictures(names: &[&str]) -> Vec<(String, Vec<u8>)> {
    let drawn: String = (0..names.len())
        .map(|nth| {
            format!(r#"<w:p><w:r><w:drawing><a:blip r:embed="r{nth}"/></w:drawing></w:r></w:p>"#)
        })
        .collect();
    let linked: String = names
        .iter()
        .enumerate()
        .map(|(nth, name)| format!(r#"<Relationship Id="r{nth}" Target="media/{name}"/>"#))
        .collect();
    let body = format!(r#"<w:document {W}><w:body>{drawn}</w:body></w:document>"#);
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{linked}</Relationships>"#
    );
    vec![
        ("word/document.xml".to_owned(), body.into_bytes()),
        ("word/_rels/document.xml.rels".to_owned(), rels.into_bytes()),
    ]
}

/// The same zip with another sum written for that part, so it is read to its end and then refused.
fn torn(mut zip: Vec<u8>, name: &str) -> Vec<u8> {
    let named = |at: &usize| zip[at + 46..].starts_with(name.as_bytes());
    let at = (0..zip.len() - 46)
        .filter(|at| zip[*at..].starts_with(b"PK\x01\x02"))
        .find(named)
        .unwrap();
    zip[at + 16] ^= 0xff;
    zip
}

#[test]
fn a_picture_that_cannot_be_read_counts_with_the_others() {
    let names = ["a.png", "b.png", "c.png", "d.png", "e.png"];
    let mut parts = with_pictures(&names);
    let heavy = vec![0; 9 * 1024 * 1024];
    parts.extend(
        names[..4]
            .iter()
            .map(|one| (format!("word/media/{one}"), heavy.clone())),
    );
    parts.push(("word/media/e.png".to_owned(), b"\x89PNG".to_vec()));
    let parts: Vec<(&str, &[u8])> = parts
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();
    let whole = docx(&parts);
    let bytes = names[..4]
        .iter()
        .fold(whole, |zip, one| torn(zip, &format!("word/media/{one}")));

    let word = tisty_core::arriving::from_word(&bytes).unwrap();
    let got: Vec<&str> = word
        .pictures
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert!(!got.contains(&"e.png"), "{got:?}");
    let words = tisty_core::arriving::words_of_word(&bytes).unwrap();
    assert!(words == word.html && words.contains("media/a.png"));
}
