//! Which bytes a document becomes in a file, and which words the file gives back.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tisty_markdown::front;

const BOM: char = '\u{feff}';

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    #[default]
    Whole,
    /// Without the front matter Tisty reads.
    Body,
    /// What its only block of code holds.
    Code,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Endings {
    #[default]
    Lf,
    Crlf,
    AsIs,
}

/// What a file is like beyond its words. It is the file's own, so each computer remembers its own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finish {
    #[serde(default)]
    pub endings: Endings,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bom: bool,
    /// It ends without a last newline.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open_end: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Form {
    #[serde(default, rename = "as")]
    pub part: Part,
    /// Fixed words above the document's own, taken off again on the way back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfit {
    /// It has front matter of its own where the fixed words would go.
    Fronted,
    /// It is not one block of code.
    Fence,
    NotText,
    /// The fixed words are not at its top any more.
    Headless,
    /// Written back out, it would not be the same file.
    Drifts,
}

impl Finish {
    /// Read from a text whose byte order mark was already taken off.
    pub fn of(text: &str, bom: bool) -> Self {
        Self {
            endings: Endings::of(text),
            bom,
            open_end: !text.is_empty() && !text.ends_with('\n'),
        }
    }

    /// `crlf_is_ours`: a last `\r` came from the document being saved with CRLF, and is no word of the file.
    pub fn on(self, inner: &str, crlf_is_ours: bool) -> String {
        let inner = match self.open_end {
            true => unended(inner, crlf_is_ours),
            false => inner,
        };
        let mut text = match self.endings {
            Endings::Lf => inner.replace("\r\n", "\n"),
            Endings::Crlf => inner.replace("\r\n", "\n").replace('\n', "\r\n"),
            Endings::AsIs => inner.to_string(),
        };
        if !self.open_end && !text.is_empty() && !text.ends_with('\n') {
            text.push_str(match self.endings {
                Endings::Crlf => "\r\n",
                _ => "\n",
            });
        }
        if self.bom {
            text.insert(0, BOM);
        }
        text
    }
}

impl Endings {
    pub fn of(text: &str) -> Self {
        let lines = text.matches('\n').count();
        let crlf = text.matches("\r\n").count();
        let lone_cr = text.matches('\r').count() != crlf;
        match (crlf, lone_cr) {
            (_, true) => Self::AsIs,
            (0, false) => Self::Lf,
            (n, false) if n == lines => Self::Crlf,
            _ => Self::AsIs,
        }
    }
}

impl Form {
    pub fn written(&self, doc: &str, finish: Finish) -> Result<Vec<u8>, Unfit> {
        let start = self.begins(doc);
        let inner = match self.part {
            Part::Whole | Part::Body => &doc[start..],
            Part::Code => unfenced(&doc[start..]).ok_or(Unfit::Fence)?,
        };
        let ends_crlf = match front::span(doc).filter(|_| self.part != Part::Whole) {
            Some(span) => doc[..span.end].ends_with("\r\n"),
            None => Endings::of(doc) == Endings::Crlf,
        };
        let saved_crlf = finish.endings != Endings::AsIs || ends_crlf;
        let text = finish.on(inner, saved_crlf);
        let Some(head) = self.head.as_deref().filter(|_| !blank(&text)) else {
            return Ok(text.into_bytes());
        };
        let bare = text.strip_prefix(BOM).unwrap_or(&text);
        if head.starts_with("---") && bare.starts_with("---") {
            return Err(Unfit::Fronted);
        }
        let mark = &text[..text.len() - bare.len()];
        Ok(format!("{mark}{}{bare}", ended_like(head, bare)).into_bytes())
    }

    /// The document with the words the file holds, and what the file is like. Refused unless the same file comes out
    /// of it again, so nothing read here is ever lost on the next write.
    pub fn brought(&self, doc: &str, file: &[u8]) -> Result<(String, Finish), Unfit> {
        // A disk cut halfway through a write leaves zeros, which are UTF-8 and nobody's words.
        let text = std::str::from_utf8(file)
            .ok()
            .filter(|text| !text.contains('\0'))
            .ok_or(Unfit::NotText)?;
        let bare = text.strip_prefix(BOM).unwrap_or(text);
        let words = match self.head.as_deref().filter(|_| !blank(bare)) {
            Some(head) => bare
                .strip_prefix(ended_like(head, bare).as_str())
                .ok_or(Unfit::Headless)?,
            None => bare,
        };
        let finish = Finish::of(words, bare.len() != text.len());
        let inner = match finish.endings {
            Endings::Crlf => words.replace("\r\n", "\n"),
            _ => words.to_string(),
        };
        let kept = &doc[..self.begins(doc)];
        let whole = crate::docs::settled(&match self.part {
            Part::Whole => inner,
            Part::Body => format!("{kept}{inner}"),
            Part::Code => format!("{kept}{}", fenced(&inner, &language(&doc[kept.len()..]))),
        });
        match self.written(&whole, finish) {
            Ok(again) if again == file => Ok((whole, finish)),
            _ => Err(Unfit::Drifts),
        }
    }

    /// What the document would say with the words of the file, to be looked at and never written: a file that could not
    /// be brought is read all the same. Without the document, only what the file says under the fixed words.
    pub fn read(&self, doc: Option<&str>, file: &str) -> String {
        let brought = doc.and_then(|doc| self.brought(doc, file.as_bytes()).ok());
        if let Some((whole, _)) = brought {
            return whole;
        }
        let file = file.replace("\r\n", "\n");
        let words = self.beheaded(&file).to_owned();
        let Some(doc) = doc.filter(|_| self.part != Part::Whole) else {
            return words;
        };
        let kept = &doc[..self.begins(doc)];
        match self.part {
            Part::Code => format!("{kept}{}", fenced(&words, &language(&doc[kept.len()..]))),
            _ if front::span(&words).is_some() => words,
            _ => format!("{kept}{words}"),
        }
    }

    fn beheaded<'a>(&self, file: &'a str) -> &'a str {
        let bare = file.strip_prefix(BOM).unwrap_or(file);
        let head = self.head.as_deref().map(|head| ended_like(head, bare));
        head.and_then(|head| bare.strip_prefix(head.as_str()))
            .unwrap_or(bare)
    }

    // Where the words that go to the file begin.
    fn begins(&self, doc: &str) -> usize {
        let front = match self.part {
            Part::Whole => return 0,
            _ => front::span(doc).map_or(0, |span| span.end),
        };
        match self.part {
            Part::Code => doc.len() - doc[front..].trim_start_matches(['\n', '\r']).len(),
            _ => front,
        }
    }
}

/// Which part goes to a file, said once for files of several kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Taken {
    /// Markdown takes the body, and any other file the code.
    ByExtension,
    #[serde(untagged)]
    Always(Part),
}

impl Default for Taken {
    fn default() -> Self {
        Self::Always(Part::default())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    #[serde(default, rename = "as")]
    pub taken: Taken,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
}

impl Shape {
    pub fn of(&self, at: &Path) -> Form {
        let part = match self.taken {
            Taken::Always(part) => part,
            Taken::ByExtension if markdown(at) => Part::Body,
            Taken::ByExtension => Part::Code,
        };
        Form {
            part,
            head: self.head.clone(),
        }
    }
}

pub(super) fn markdown(at: &Path) -> bool {
    at.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ["md", "markdown", "mdc"].contains(&ext.to_ascii_lowercase().as_str()))
}

/// How a document says what its file is like when there is none yet: words among the values of one of its fields.
/// What it does not say is as everywhere, `\n` at every end and no byte order mark.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Born {
    pub field: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crlf: Option<String>,
    /// Its lines end as the document's do, one by one.
    #[serde(default, rename = "as-is", skip_serializing_if = "Option::is_none")]
    pub as_is: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bom: Option<String>,
    #[serde(default, rename = "open-end", skip_serializing_if = "Option::is_none")]
    pub open_end: Option<String>,
}

impl Born {
    pub fn fits(&self) -> bool {
        let words = [&self.crlf, &self.as_is, &self.bom, &self.open_end];
        let said: Vec<&String> = words.into_iter().flatten().collect();
        let own = said.iter().collect::<BTreeSet<_>>().len() == said.len();
        !self.field.is_empty() && !said.is_empty() && own && said.iter().all(|one| !one.is_empty())
    }

    pub fn finish(&self, doc: &str) -> Finish {
        let fields = front::fields(doc);
        let said = |word: &Option<String>| {
            word.as_ref().is_some_and(|word| {
                fields
                    .iter()
                    .filter(|one| one.key.eq_ignore_ascii_case(&self.field))
                    .any(|one| one.values.contains(word))
            })
        };
        Finish {
            endings: match (said(&self.as_is), said(&self.crlf)) {
                (true, _) => Endings::AsIs,
                (false, true) => Endings::Crlf,
                (false, false) => Endings::Lf,
            },
            bom: said(&self.bom),
            open_end: said(&self.open_end),
        }
    }
}

/// What the file is like, for one Tisty has not written yet.
pub(super) fn found(form: &Form, file: &[u8]) -> Finish {
    let Ok(text) = std::str::from_utf8(file) else {
        return Finish::default();
    };
    Finish::of(form.beheaded(text), text.starts_with(BOM))
}

fn ended_like(head: &str, words: &str) -> String {
    match words.contains("\r\n") {
        true => head.replace('\n', "\r\n"),
        false => head.to_string(),
    }
}

pub(super) fn blank(text: &str) -> bool {
    text.chars().all(|one| one.is_whitespace() || one == BOM)
}

fn unended(text: &str, crlf_is_ours: bool) -> &str {
    let whole = crlf_is_ours.then(|| text.strip_suffix("\r\n")).flatten();
    whole.or_else(|| text.strip_suffix('\n')).unwrap_or(text)
}

fn language(block: &str) -> String {
    let first = block.lines().next().unwrap_or_default();
    match first.trim_start_matches('`').trim() {
        "" => "text".to_string(),
        said => said.to_string(),
    }
}

/// A block longer than any fence inside it, so nothing in the text closes it.
pub(crate) fn fenced(text: &str, language: &str) -> String {
    let ticks = |line: &str| {
        line.trim_start()
            .chars()
            .take_while(|one| *one == '`')
            .count()
    };
    let longest = text.lines().map(ticks).max().unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    let closing = match text.is_empty() || text.ends_with('\n') {
        true => "",
        false => "\n",
    };
    format!("{fence}{language}\n{text}{closing}{fence}\n")
}

pub(crate) fn unfenced(after: &str) -> Option<&str> {
    let (first, rest) = after.split_once('\n')?;
    let fence: String = first.chars().take_while(|one| *one == '`').collect();
    if fence.len() < 3 {
        return None;
    }
    let trimmed = rest.trim_end_matches(['\n', '\r', ' ', '\t']);
    let inner = trimmed.strip_suffix(fence.as_str())?;
    if !(inner.is_empty() || inner.ends_with('\n')) {
        return None;
    }
    Some(inner)
}

#[cfg(test)]
#[path = "form_test.rs"]
mod tests;
