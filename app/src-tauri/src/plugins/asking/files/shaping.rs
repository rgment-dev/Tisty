//! What a file says in the form it is asked in. Every word that leaves here goes through the veil first.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tisty_core::api::sharing::shaped::{self, Seals, Unshaped};
use tisty_core::api::sharing::veiled::{Found, Hides, Stopped, Veiled, says_more, text_of};
use tisty_core::api::tasks::ics;
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::files::{FileContent, FileEvent, FileForm};

use super::{picture, wording};

pub const BYTES_AT_MOST: u64 = 20 * 1024 * 1024;

/// How long one part of a text is. The window takes 32 million characters, and one of these may be written as six.
const PART: usize = 5_000_000;

pub struct Given {
    pub content: FileContent,
    pub veiled: usize,
    /// Those of them that have a name and a line.
    pub found: Vec<Found>,
    pub unchecked: bool,
    pub next: Option<String>,
}

/// What a file says in that form. The whole of it goes through the veil each time, and is cut only then: a secret
/// that lies over the cut would show on both sides of it.
pub fn given(
    name: &str,
    bytes: &[u8],
    form: FileForm,
    after: Option<&str>,
    print: &str,
    seals: Seals<'_>,
    stopped: Stopped<'_>,
) -> Result<Given, Refused> {
    let whole = |content, veiled, unchecked| {
        Ok(Given {
            content,
            veiled,
            found: Vec::new(),
            unchecked,
            next: None,
        })
    };
    if after.is_some() && !matches!(form, FileForm::Text | FileForm::Markdown) {
        return Err(Refused::Invalid);
    }
    if form == FileForm::Preview {
        return whole(picture::of(name, bytes)?, 0, true);
    }
    let hides = Hides::of(name);
    let text = text_of(bytes);
    let shown = text
        .as_ref()
        .map(|text| wording::covered(text, hides, &seals(0), stopped))
        .transpose()?;
    // Better no file at all than one whose other half says what this one covers.
    let covered = shown.as_ref().map(|one| one.text.as_str());
    let more = seals(0).hides() && says_more(bytes, covered, stopped).ok_or(Refused::Cancelled)?;
    if more || (covered.is_none() && hides == Hides::Every) {
        return Err(Refused::Unfit);
    }
    let veiled = shown.as_ref().map_or(0, |one| one.found.len());
    let found = shown.as_ref().map(|one| one.found.clone());
    let raw = text.as_deref().ok_or(Refused::Unfit);
    let made = match (form, shown) {
        (FileForm::Table, _) => {
            let one = shaped::table(raw?, name, seals, stopped).map_err(unshaped)?;
            whole(FileContent::Table { rows: one.given }, one.veiled, false)
        }
        (FileForm::Data, _) => {
            let one = shaped::data(raw?, name, seals, stopped).map_err(unshaped)?;
            whole(FileContent::Data { value: one.given }, one.veiled, false)
        }
        (FileForm::Events, _) => {
            let now = jiff::ZonedDateTime::now();
            let one = shaped::events(raw?, name, seals, &now, stopped).map_err(unshaped)?;
            let items = one.given.into_iter().map(event).collect();
            whole(FileContent::Events { items }, one.veiled, false)
        }
        (FileForm::Markdown, shown) => {
            let shown = wording::markdown(name, bytes, shown, seals, stopped)?;
            in_parts(&shown, after, print, |text| FileContent::Markdown { text })
        }
        (FileForm::Text, Some(shown)) => {
            in_parts(&shown, after, print, |text| FileContent::Text { text })
        }
        (FileForm::Text, None) => Err(Refused::Unfit),
        (FileForm::Bytes, shown) => {
            // With nothing to hide it goes as it is, to the last byte.
            let given = match &shown {
                Some(shown) if veiled > 0 => shown.text.as_bytes(),
                _ => bytes,
            };
            // Covered, it may be longer than it was.
            if given.len() as u64 > BYTES_AT_MOST {
                return Err(Refused::TooBig);
            }
            let content = FileContent::Bytes {
                bytes: STANDARD.encode(given),
            };
            whole(content, veiled, shown.is_none())
        }
        (FileForm::Preview, _) => Err(Refused::Unfit),
    }?;
    Ok(Given {
        found: found.unwrap_or_default(),
        ..made
    })
}

fn unshaped(why: Unshaped) -> Refused {
    match why {
        Unshaped::Unfit => Refused::Unfit,
        Unshaped::TooMuch => Refused::TooBig,
        Unshaped::Stopped => Refused::Cancelled,
    }
}

pub fn event(day: ics::Day) -> FileEvent {
    let some = |said: String| (!said.is_empty()).then_some(said);
    FileEvent {
        id: day.id,
        title: day.title,
        starts_at: day.starts,
        ends_at: day.ends,
        location: some(day.place),
        text: some(day.text),
    }
}

fn in_parts(
    shown: &Veiled,
    after: Option<&str>,
    print: &str,
    content: impl Fn(String) -> FileContent,
) -> Result<Given, Refused> {
    let from = match after {
        Some(after) => went_on(after, print)?,
        None => 0,
    };
    let (part, next) = part(&shown.text, from)?;
    Ok(Given {
        content: content(part.to_owned()),
        veiled: shown.found.len(),
        found: Vec::new(),
        unchecked: false,
        next: next.map(|at| format!("{at}.{print}")),
    })
}

fn went_on(after: &str, print: &str) -> Result<usize, Refused> {
    let (at, then) = after.split_once('.').ok_or(Refused::Invalid)?;
    let at = at.parse().map_err(|_| Refused::Invalid)?;
    match then == print {
        true => Ok(at),
        false => Err(Refused::Changed),
    }
}

/// From there on, cut at the end of a line when there is one.
fn part(text: &str, from: usize) -> Result<(&str, Option<usize>), Refused> {
    let rest = text.get(from..).ok_or(Refused::Invalid)?;
    if rest.len() <= PART {
        return Ok((rest, None));
    }
    let most = rest.floor_char_boundary(PART);
    let cut = rest[..most].rfind('\n').map_or(most, |at| at + 1);
    Ok((&rest[..cut], Some(from + cut)))
}

#[cfg(test)]
#[path = "shaping_test.rs"]
mod tests;
