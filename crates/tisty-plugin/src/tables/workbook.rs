//! Writes a table as a workbook. Its parts and how one leads to another are always these, and what the plugin says goes
//! only where `Written::said` puts it.

use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::Hash;
use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

use crate::manifest::hidden_or_reordering;

use super::{Address, Align, Cell, Counts, Format, Hue, Number, Sheet, Table, Value};

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const LEADS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKED: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const KIND: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";
/// A day and a time, as each computer writes them.
const DAY: usize = 14;
const DAY_AND_TIME: usize = 22;
/// Those before are the program's own.
const FIRST_OF_OURS: usize = 164;
const LINKED: Hue = Hue::LINKED;

/// The bytes of it. None when they could not be put together.
pub fn written(table: &Table) -> Option<Vec<u8>> {
    let mut looks = Looks::default();
    let mut parts = vec![
        ("[Content_Types].xml".to_owned(), types(table.sheets.len())),
        ("_rels/.rels".to_owned(), root()),
        ("xl/workbook.xml".to_owned(), book(table)),
        (
            "xl/_rels/workbook.xml.rels".to_owned(),
            book_leads(table.sheets.len()),
        ),
    ];
    for (at, sheet) in table.sheets.iter().enumerate() {
        let nth = at + 1;
        let (body, links) = sheet_of(sheet, &mut looks);
        parts.push((format!("xl/worksheets/sheet{nth}.xml"), body));
        if !links.is_empty() {
            parts.push((
                format!("xl/worksheets/_rels/sheet{nth}.xml.rels"),
                links_of(&links),
            ));
        }
    }
    parts.push(("xl/styles.xml".to_owned(), looks.written()));

    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default());
    let mut packed = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, part) in parts {
        packed.start_file(name, options).ok()?;
        packed.write_all(part.text.as_bytes()).ok()?;
    }
    Some(packed.finish().ok()?.into_inner())
}

type Said<'a> = (&'static str, &'a str);

/// The text of a part, where each name is one of Tisty's and all the rest is escaped.
struct Written {
    text: String,
    /// Whether a program reads `_x0041_` in it as a letter.
    by_number: bool,
}

impl Written {
    /// One of the workbook.
    fn new() -> Self {
        Self {
            text: "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n".to_owned(),
            by_number: true,
        }
    }

    /// One of what packs it, where an address is only an address.
    fn around() -> Self {
        Self {
            by_number: false,
            ..Self::new()
        }
    }

    fn begun(&mut self, name: &'static str, said: &[Said<'_>], ends: &'static str) {
        self.text.push('<');
        self.text.push_str(name);
        for (name, value) in said {
            self.text.push(' ');
            self.text.push_str(name);
            self.text.push_str("=\"");
            self.said(value);
            self.text.push('"');
        }
        self.text.push_str(ends);
    }

    fn open(&mut self, name: &'static str, said: &[Said<'_>]) {
        self.begun(name, said, ">");
    }

    fn whole(&mut self, name: &'static str, said: &[Said<'_>]) {
        self.begun(name, said, "/>");
    }

    fn shut(&mut self, name: &'static str) {
        self.text.push_str("</");
        self.text.push_str(name);
        self.text.push('>');
    }

    fn held(&mut self, name: &'static str, said: &[Said<'_>], words: &str) {
        self.open(name, said);
        self.said(words);
        self.shut(name);
    }

    /// The only way in for what is not written here.
    fn said(&mut self, words: &str) {
        for (at, one) in words.char_indices() {
            match one {
                '&' => self.text.push_str("&amp;"),
                '<' => self.text.push_str("&lt;"),
                '>' => self.text.push_str("&gt;"),
                '"' => self.text.push_str("&quot;"),
                '\'' => self.text.push_str("&apos;"),
                '\n' => self.text.push_str("&#10;"),
                '\t' => self.text.push_str("&#9;"),
                // A program would read it as the letter of that number.
                '_' if self.by_number && is_a_letter_by_its_number(&words[at..]) => {
                    self.text.push_str("_x005F_")
                }
                one => self.text.push(one),
            }
        }
    }
}

fn is_a_letter_by_its_number(words: &str) -> bool {
    let bytes = words.as_bytes();
    bytes.len() >= 7
        && bytes[1] == b'x'
        && bytes[2..6].iter().all(u8::is_ascii_hexdigit)
        && bytes[6] == b'_'
}

fn types(sheets: usize) -> Written {
    let mut to = Written::around();
    to.open("Types", &[("xmlns", TYPES)]);
    to.whole(
        "Default",
        &[
            ("Extension", "rels"),
            (
                "ContentType",
                "application/vnd.openxmlformats-package.relationships+xml",
            ),
        ],
    );
    to.whole(
        "Default",
        &[("Extension", "xml"), ("ContentType", "application/xml")],
    );
    let mut part = |name: &str, kind: &str| {
        let kind = format!("{KIND}.{kind}+xml");
        to.whole("Override", &[("PartName", name), ("ContentType", &kind)]);
    };
    part("/xl/workbook.xml", "sheet.main");
    part("/xl/styles.xml", "styles");
    for nth in 1..=sheets {
        part(&format!("/xl/worksheets/sheet{nth}.xml"), "worksheet");
    }
    to.shut("Types");
    to
}

fn leads<'a>(all: impl Iterator<Item = (&'static str, Cow<'a, str>, bool)>) -> Written {
    let mut to = Written::around();
    to.open("Relationships", &[("xmlns", PACKED)]);
    for (at, (kind, target, outside)) in all.enumerate() {
        let id = format!("rId{}", at + 1);
        let kind = format!("{LEADS}/{kind}");
        let said = [
            ("Id", id.as_str()),
            ("Type", &kind),
            ("Target", &target),
            ("TargetMode", "External"),
        ];
        to.whole("Relationship", &said[..if outside { 4 } else { 3 }]);
    }
    to.shut("Relationships");
    to
}

fn root() -> Written {
    leads([("officeDocument", "xl/workbook.xml".into(), false)].into_iter())
}

fn book_leads(sheets: usize) -> Written {
    let each = (1..=sheets).map(|nth| {
        let to = format!("worksheets/sheet{nth}.xml");
        ("worksheet", to.into(), false)
    });
    leads(each.chain([("styles", "styles.xml".into(), false)]))
}

fn links_of(all: &[&Address]) -> Written {
    leads(
        all.iter()
            .map(|one| ("hyperlink", one.as_str().into(), true)),
    )
}

fn book(table: &Table) -> Written {
    let mut to = Written::new();
    to.open("workbook", &[("xmlns", MAIN), ("xmlns:r", LEADS)]);
    to.open("sheets", &[]);
    for (at, sheet) in table.sheets.iter().enumerate() {
        let nth = (at + 1).to_string();
        let lead = format!("rId{nth}");
        let name = sheet.name.as_str();
        to.whole(
            "sheet",
            &[("name", name), ("sheetId", &nth), ("r:id", &lead)],
        );
    }
    to.shut("sheets");
    to.shut("workbook");
    to
}

fn column(mut at: usize) -> String {
    let mut letters = Vec::new();
    loop {
        letters.push(char::from(b'A' + (at % 26) as u8));
        if at < 26 {
            break;
        }
        at = at / 26 - 1;
    }
    letters.iter().rev().collect()
}

fn place(row: usize, at: usize) -> String {
    format!("{}{}", column(at), row + 1)
}

fn sheet_of<'a>(sheet: &'a Sheet, looks: &mut Looks) -> (Written, Vec<&'a Address>) {
    let mut to = Written::new();
    to.open("worksheet", &[("xmlns", MAIN), ("xmlns:r", LEADS)]);
    frozen(&mut to, sheet);
    if sheet.columns.iter().any(|one| one.width.is_some()) {
        to.open("cols", &[]);
        for (at, one) in sheet.columns.iter().enumerate() {
            let Some(width) = one.width else { continue };
            let nth = (at + 1).to_string();
            to.whole(
                "col",
                &[
                    ("min", &nth),
                    ("max", &nth),
                    ("width", &width.to_string()),
                    ("customWidth", "1"),
                ],
            );
        }
        to.shut("cols");
    }
    let mut links: Vec<(String, &Address)> = Vec::new();
    to.open("sheetData", &[]);
    for (row, cells) in sheet.rows.iter().enumerate() {
        if cells.iter().all(is_nothing) {
            continue;
        }
        to.open("row", &[("r", &(row + 1).to_string())]);
        for (at, one) in cells.iter().enumerate().filter(|(_, one)| !is_nothing(one)) {
            let place = place(row, at);
            cell(&mut to, &place, one, looks);
            if let Some(link) = &one.link {
                links.push((place, link));
            }
        }
        to.shut("row");
    }
    to.shut("sheetData");
    if !sheet.merged.is_empty() {
        to.open("mergeCells", &[("count", &sheet.merged.len().to_string())]);
        for one in &sheet.merged {
            let last = place(one.row + one.rows - 1, one.column + one.columns - 1);
            let all = format!("{}:{last}", place(one.row, one.column));
            to.whole("mergeCell", &[("ref", &all)]);
        }
        to.shut("mergeCells");
    }
    if !links.is_empty() {
        to.open("hyperlinks", &[]);
        for (at, (place, link)) in links.iter().enumerate() {
            let lead = format!("rId{}", at + 1);
            to.whole(
                "hyperlink",
                &[("ref", place), ("r:id", &lead), ("tooltip", link.shown())],
            );
        }
        to.shut("hyperlinks");
    }
    to.shut("worksheet");
    (to, links.into_iter().map(|(_, link)| link).collect())
}

fn is_nothing(cell: &Cell) -> bool {
    cell.is_bare() && cell.format == Format::default()
}

fn frozen(to: &mut Written, sheet: &Sheet) {
    let (rows, columns) = (sheet.frozen.rows, sheet.frozen.columns);
    let part = match (rows, columns) {
        (0, 0) => return,
        (_, 0) => "bottomLeft",
        (0, _) => "topRight",
        _ => "bottomRight",
    };
    let (down, across) = (rows.to_string(), columns.to_string());
    let first = place(rows, columns);
    let all = [
        ("xSplit", across.as_str()),
        ("ySplit", &down),
        ("topLeftCell", &first),
        ("activePane", part),
        ("state", "frozen"),
    ];
    let said: Vec<_> = all.into_iter().filter(|(_, said)| *said != "0").collect();
    to.open("sheetViews", &[]);
    to.open("sheetView", &[("workbookViewId", "0")]);
    to.whole("pane", &said);
    to.shut("sheetView");
    to.shut("sheetViews");
}

fn cell(to: &mut Written, place: &str, cell: &Cell, looks: &mut Looks) {
    let words = cell.words();
    let kept = words.is_some_and(begins_as_a_formula);
    let look = looks.of(cell, kept).to_string();
    let said = [("r", place), ("s", look.as_str())];
    let held = |to: &mut Written, kind: &str, value: &str| {
        let [place, look] = said;
        to.open("c", &[place, look, ("t", kind)]);
        to.held("v", &[], value);
        to.shut("c");
    };
    match &cell.value {
        Some(Value::Number(number)) => held(to, "n", &figures(*number)),
        Some(Value::At(when)) => held(to, "n", &figures(when.counted())),
        Some(Value::Is(yes)) => held(to, "b", if *yes { "1" } else { "0" }),
        Some(Value::Words(_)) | None => match words.filter(|one| !one.is_empty()) {
            None => to.whole("c", &said),
            Some(words) => {
                let [place, look] = said;
                to.open("c", &[place, look, ("t", "inlineStr")]);
                to.open("is", &[]);
                to.held("t", &[("xml:space", "preserve")], words);
                to.shut("is");
                to.shut("c");
            }
        },
    }
}

/// Where the person writes, a program looks past what is blank, and takes the wide signs too.
fn begins_as_a_formula(words: &str) -> bool {
    let first = words
        .chars()
        .find(|one| !one.is_whitespace() && !one.is_control() && !hidden_or_reordering(*one));
    first.is_some_and(|one| "=+-@\u{ff1d}\u{ff0b}\u{ff0d}\u{ff20}".contains(one))
}

fn figures(number: f64) -> String {
    let size = number.abs();
    if number == 0.0 || (1e-5..1e15).contains(&size) {
        number.to_string()
    } else {
        format!("{number:E}")
    }
}

/// Each different one once, by the order it came in.
struct Each<T> {
    all: Vec<T>,
    known: HashMap<T, usize>,
}

impl<T> Default for Each<T> {
    fn default() -> Self {
        Self {
            all: Vec::new(),
            known: HashMap::new(),
        }
    }
}

impl<T: Copy + Eq + Hash> Each<T> {
    fn of(&mut self, one: T) -> usize {
        *self.known.entry(one).or_insert_with(|| {
            self.all.push(one);
            self.all.len() - 1
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shown {
    Any,
    Own(Number),
    Day,
    DayAndTime,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Look {
    font: Font,
    background: Option<Hue>,
    border: bool,
    align: Option<Align>,
    wrap: bool,
    shown: Shown,
    /// It stays words when the person goes into the cell and out of it.
    kept: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Font {
    bold: bool,
    italic: bool,
    linked: bool,
    color: Option<Hue>,
}

#[derive(Default)]
struct Looks {
    all: Each<Look>,
}

impl Looks {
    fn of(&mut self, cell: &Cell, kept: bool) -> usize {
        let Format {
            bold,
            italic,
            align,
            wrap,
            color,
            background,
            border,
            number,
        } = cell.format;
        let number = number.map(|one| one.of(cell.value.as_ref()));
        let shown = match (&cell.value, number) {
            (Some(Value::At(when)), _) if when.minutes.is_some() => Shown::DayAndTime,
            (Some(Value::At(_)), _) => Shown::Day,
            (_, Some(number)) if number.code().is_some() => Shown::Own(number),
            _ => Shown::Any,
        };
        let linked = cell.link.is_some();
        // The first is how a cell with nothing said looks.
        self.all.of(Look::plain());
        self.all.of(Look {
            font: Font {
                bold,
                italic,
                linked,
                color: color.or(linked.then_some(LINKED)),
            },
            background,
            border,
            align,
            wrap,
            shown,
            kept,
        })
    }

    fn written(mut self) -> Written {
        self.all.of(Look::plain());
        let (mut fonts, mut fills, mut numbers) =
            (Each::default(), Each::default(), Each::default());
        let looks: Vec<_> = self
            .all
            .all
            .iter()
            .map(|look| {
                let number = match look.shown {
                    Shown::Any => 0,
                    Shown::Day => DAY,
                    Shown::DayAndTime => DAY_AND_TIME,
                    Shown::Own(number) => FIRST_OF_OURS + numbers.of(number),
                };
                // The first two fills are the program's own.
                let fill = look.background.map_or(0, |one| 2 + fills.of(one));
                (look, number, fonts.of(look.font), fill)
            })
            .collect();

        let mut to = Written::new();
        to.open("styleSheet", &[("xmlns", MAIN)]);
        if !numbers.all.is_empty() {
            to.open("numFmts", &[("count", &numbers.all.len().to_string())]);
            for (at, one) in numbers.all.iter().enumerate() {
                let id = (FIRST_OF_OURS + at).to_string();
                let code = one.code().unwrap_or_default();
                to.whole("numFmt", &[("numFmtId", &id), ("formatCode", &code)]);
            }
            to.shut("numFmts");
        }
        to.open("fonts", &[("count", &fonts.all.len().to_string())]);
        fonts.all.iter().for_each(|one| one.written(&mut to));
        to.shut("fonts");
        fills_of(&mut to, &fills.all);
        borders(&mut to);
        to.open("cellStyleXfs", &[("count", "1")]);
        to.whole(
            "xf",
            &[
                ("numFmtId", "0"),
                ("fontId", "0"),
                ("fillId", "0"),
                ("borderId", "0"),
            ],
        );
        to.shut("cellStyleXfs");
        to.open("cellXfs", &[("count", &looks.len().to_string())]);
        for (look, number, font, fill) in looks {
            look.written(&mut to, number, font, fill);
        }
        to.shut("cellXfs");
        to.shut("styleSheet");
        to
    }
}

impl Look {
    fn plain() -> Self {
        Self {
            font: Font {
                bold: false,
                italic: false,
                linked: false,
                color: None,
            },
            background: None,
            border: false,
            align: None,
            wrap: false,
            shown: Shown::Any,
            kept: false,
        }
    }

    fn written(&self, to: &mut Written, number: usize, font: usize, fill: usize) {
        let (number, font, fill) = (number.to_string(), font.to_string(), fill.to_string());
        let mut said = vec![
            ("numFmtId", number.as_str()),
            ("fontId", &font),
            ("fillId", &fill),
            ("borderId", if self.border { "1" } else { "0" }),
            ("xfId", "0"),
            ("applyNumberFormat", "1"),
            ("applyFont", "1"),
            ("applyFill", "1"),
            ("applyBorder", "1"),
        ];
        if self.kept {
            said.push(("quotePrefix", "1"));
        }
        let mut stands = Vec::new();
        if let Some(align) = self.align {
            let side = match align {
                Align::Start => "left",
                Align::Center => "center",
                Align::End => "right",
            };
            stands.push(("horizontal", side));
        }
        if self.wrap {
            stands.push(("wrapText", "1"));
        }
        if stands.is_empty() {
            return to.whole("xf", &said);
        }
        said.push(("applyAlignment", "1"));
        to.open("xf", &said);
        to.whole("alignment", &stands);
        to.shut("xf");
    }
}

impl Font {
    fn written(&self, to: &mut Written) {
        to.open("font", &[]);
        if self.bold {
            to.whole("b", &[]);
        }
        if self.italic {
            to.whole("i", &[]);
        }
        if self.linked {
            to.whole("u", &[]);
        }
        to.whole("sz", &[("val", "11")]);
        if let Some(color) = self.color {
            to.whole("color", &[("rgb", &seen(color))]);
        }
        to.whole("name", &[("val", "Calibri")]);
        to.shut("font");
    }
}

/// With nothing seen through it.
fn seen(hue: Hue) -> String {
    format!("FF{}", hue.figures())
}

fn fills_of(to: &mut Written, all: &[Hue]) {
    to.open("fills", &[("count", &(all.len() + 2).to_string())]);
    for kind in ["none", "gray125"] {
        to.open("fill", &[]);
        to.whole("patternFill", &[("patternType", kind)]);
        to.shut("fill");
    }
    for one in all {
        to.open("fill", &[]);
        to.open("patternFill", &[("patternType", "solid")]);
        to.whole("fgColor", &[("rgb", &seen(*one))]);
        to.shut("patternFill");
        to.shut("fill");
    }
    to.shut("fills");
}

fn borders(to: &mut Written) {
    const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];
    to.open("borders", &[("count", "2")]);
    to.open("border", &[]);
    SIDES.into_iter().for_each(|side| to.whole(side, &[]));
    to.shut("border");
    to.open("border", &[]);
    for side in SIDES {
        to.open(side, &[("style", "thin")]);
        to.whole("color", &[("auto", "1")]);
        to.shut(side);
    }
    to.shut("border");
    to.shut("borders");
}

impl Number {
    /// None for one that is written as it is.
    fn code(&self) -> Option<String> {
        let (grouped, decimals) = match self.counts {
            Counts::Plain if !self.grouped && self.decimals.is_none() => return None,
            Counts::Plain | Counts::Percent => (self.grouped, self.decimals.unwrap_or(0)),
            Counts::Money => (true, self.decimals.unwrap_or(2)),
        };
        let mut code = if grouped { "#,##0" } else { "0" }.to_owned();
        if decimals > 0 {
            code.push('.');
            code.push_str(&"0".repeat(decimals.into()));
        }
        match (self.counts, self.currency) {
            (Counts::Percent, _) => code.push('%'),
            (Counts::Money, Some(money)) => {
                code = format!("\"{}\" {code}", money.letters());
            }
            _ => {}
        }
        Some(code)
    }
}
