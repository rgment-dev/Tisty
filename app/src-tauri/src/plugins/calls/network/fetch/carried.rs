//! What a request carries besides loose words: a file by itself, or the parts of a form. A file of the person's is read
//! by the way every plugin reads one, so nothing leaves that this one could not have been given.

use reqwest::header::CONTENT_TYPE;
use tauri::Manager;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::Few;
use tisty_plugin::calls::Text;
use tisty_plugin::calls::computer::{LONGEST_BROUGHT, MOST_PARTS, SentPart};
use tisty_plugin::calls::files::LONGEST_BYTES;
use tisty_plugin::calls::things::Thing;
use tisty_plugin::family::{self, Door};
use tisty_plugin::media;
use ulid::Ulid;

use super::*;
use crate::plugins::asking::files::{Leaving, still_given, to_send};
use crate::plugins::kept::approved::Approved;

const READS: &str = "files.read";

#[derive(Debug, Clone)]
pub enum Brings {
    File(Box<Thing>),
    Parts(Vec<Part>),
}

#[derive(Debug, Clone)]
pub struct Part {
    name: String,
    called: Option<String>,
    holds: Holds,
}

#[derive(Debug, Clone)]
enum Holds {
    Text(String),
    Bytes(Vec<u8>),
    File(Box<Thing>),
}

impl Brings {
    /// The files of the person's in it.
    pub fn files(&self) -> Vec<Thing> {
        match self {
            Self::File(one) => vec![(**one).clone()],
            Self::Parts(all) => {
                let files = all.iter().filter_map(|one| match &one.holds {
                    Holds::File(one) => Some((**one).clone()),
                    _ => None,
                });
                files.collect()
            }
        }
    }
}

/// Everything a call may say it sends, of which only one is taken.
pub struct Said {
    /// Whether that method sends anything at all.
    pub sends: bool,
    pub body: Option<Load>,
    pub bytes: Option<Text<LONGEST_BYTES>>,
    pub file: Option<Thing>,
    pub parts: Option<Few<SentPart, MOST_PARTS>>,
}

pub struct Carried {
    pub body: Option<Load>,
    pub brings: Option<Brings>,
}

pub fn said(said: Said) -> Result<Carried, Fault> {
    let later = [
        ("bytes", said.bytes.is_some()),
        ("file", said.file.is_some()),
        ("parts", said.parts.is_some()),
    ];
    let mut later = later.iter().filter(|(_, said)| *said);
    let one_more = match (said.sends && said.body.is_none(), later.next()) {
        (true, Some(_)) => later.next(),
        (_, first) => first,
    };
    if let Some((name, _)) = one_more {
        return Err(Fault::invalid(name));
    }
    let brings = match (said.file, said.parts) {
        (Some(file), _) => Some(Brings::File(Box::new(file))),
        (_, Some(parts)) => Some(Brings::Parts(all(parts)?)),
        _ => None,
    };
    let body = match said.bytes {
        Some(bytes) => {
            let bytes = decoded(&bytes).ok_or_else(|| Fault::invalid("bytes"))?;
            Some(Load::of(What::File, String::new(), bytes.into()))
        }
        None => said.body,
    };
    Ok(Carried { body, brings })
}

fn decoded(said: &Text<LONGEST_BYTES>) -> Option<Vec<u8>> {
    BASE64_STANDARD.decode(said.as_str()).ok()
}

fn all(said: Few<SentPart, MOST_PARTS>) -> Result<Vec<Part>, Fault> {
    let parts = said.into_iter().map(part).collect::<Result<Vec<_>, _>>()?;
    match parts.is_empty() {
        true => Err(Fault::invalid("parts")),
        false => Ok(parts),
    }
}

fn part(said: SentPart) -> Result<Part, Fault> {
    let wrong = || Fault::invalid("parts");
    let holds = match (said.text.0, said.bytes.0, said.file.0) {
        (Some(text), None, None) if text.len() > LONGEST_SENT => {
            return Err(Refused::TooBig.into());
        }
        (Some(text), None, None) => Holds::Text(text),
        (None, Some(bytes), None) => Holds::Bytes(decoded(&bytes).ok_or_else(wrong)?),
        (None, None, Some(file)) => Holds::File(Box::new(file)),
        _ => return Err(wrong()),
    };
    let called = said.file_name.0;
    Ok(Part {
        name: said.name.into_string(),
        called: called.map(|one| one.as_str().to_owned()),
        holds,
    })
}

type Reads<'a> = &'a dyn Fn(&Thing) -> Result<Leaving, Fault>;

/// The request with what it brings in it, and how many secrets went covered. What the person is shown and what goes are
/// made here at once: a file that changes later changes neither.
pub fn brought(mut asked: Asked, reads: Reads<'_>) -> Result<(Asked, u32), Fault> {
    let mut veiled = 0;
    let (load, kind) = match asked.brings.take() {
        None => return Ok((asked, 0)),
        Some(Brings::File(file)) => {
            let one = reads(&file)?;
            fits(one.bytes.len())?;
            veiled += one.veiled;
            let kind = HeaderValue::from_static(media::of(&one.name));
            (Load::of(What::File, one.name, one.bytes.into()), kind)
        }
        Some(Brings::Parts(parts)) => form(parts, reads, &mut veiled)?,
    };
    asked.headers.entry(CONTENT_TYPE).or_insert(kind);
    asked.body = Some(load);
    Ok((asked, veiled))
}

fn fits(weighs: usize) -> Result<(), Refused> {
    match weighs <= LONGEST_BROUGHT {
        true => Ok(()),
        false => Err(Refused::TooBig),
    }
}

/// As a page sends a form with files.
fn form(
    parts: Vec<Part>,
    reads: Reads<'_>,
    veiled: &mut u32,
) -> Result<(Load, HeaderValue), Fault> {
    let between = format!("part-{}{}", Ulid::generate(), Ulid::generate());
    let kind = format!("multipart/form-data; boundary={between}");
    let kind = HeaderValue::from_str(&kind).map_err(|_| Refused::Failed)?;
    let mut shown = Vec::new();
    let mut out = Vec::new();
    for part in parts {
        let (what, bytes, own) = match part.holds {
            Holds::Text(text) => (What::Text, text.into_bytes(), None),
            Holds::Bytes(bytes) => (What::File, bytes, None),
            Holds::File(file) => {
                let one = reads(&file)?;
                *veiled = veiled.saturating_add(one.veiled);
                (What::File, one.bytes, Some(one.name))
            }
        };
        fits(out.len() + bytes.len())?;
        let mut head = format!(
            "--{between}\r\nContent-Disposition: form-data; name=\"{}\"",
            quoted(&part.name)
        );
        let mut name = format!("\"{}\"", quoted(&part.name));
        let what = match part.called.or(own) {
            Some(called) => {
                let media = media::of(&called);
                head += &format!(
                    "; filename=\"{}\"\r\nContent-Type: {media}",
                    quoted(&called)
                );
                // Between quotes, so no field passes for one with its file, and the ending still tells what that is.
                name = format!("{name}: {called}");
                What::File
            }
            None => what,
        };
        out.extend_from_slice(head.as_bytes());
        out.extend_from_slice(b"\r\n\r\n");
        out.extend_from_slice(&bytes);
        out.extend_from_slice(b"\r\n");
        shown.push(Item {
            what,
            name,
            bytes: bytes.into(),
        });
    }
    out.extend_from_slice(format!("--{between}--\r\n").as_bytes());
    let bytes = out.into();
    Ok((Load { shown, bytes }, kind))
}

/// As every browser writes it: a quote or the end of a line in a name would begin something else. And so would a
/// backslash, for whoever takes it to keep the quote after it.
fn quoted(name: &str) -> String {
    name.replace('"', "%22")
        .replace('\\', "%5C")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Who reads the files of the person's that a request names, for as long as it is on its way.
pub struct Reader<'a> {
    app: &'a tauri::AppHandle,
    label: &'a str,
    door: &'static Door,
    files: Vec<Thing>,
    /// What lets it read them, when there are any.
    pass: Option<Pass>,
}

impl<'a> Reader<'a> {
    pub(crate) fn of(
        app: &'a tauri::AppHandle,
        label: &'a str,
        pass: &Pass,
        asked: &Asked,
    ) -> Result<Self, Refused> {
        let door = family::door(READS).ok_or(Refused::Unknown)?;
        let files = asked.brings.as_ref().map(Brings::files).unwrap_or_default();
        let pass = match files.is_empty() {
            true => None,
            false => Some(pass.also(Method::Next(door))?),
        };
        Ok(Self {
            app,
            label,
            door,
            files,
            pass,
        })
    }

    /// Whether what let it read them is as it was. One that names none leans on nothing here.
    pub fn stands(&self) -> bool {
        let approved = self.app.state::<Approved>();
        self.pass.as_ref().is_none_or(|one| one.stands(&approved))
    }

    fn asked<'b>(
        &'b self,
        pass: &'b Pass,
        stopped: &'b dyn Fn() -> bool,
    ) -> crate::plugins::asking::called::Called<'b> {
        crate::plugins::asking::called::Called {
            app: self.app,
            label: self.label,
            pass,
            door: self.door,
            args: &Value::Null,
            page: None,
            hand: None,
            pressed: false,
            stopped,
            asking: &|_| (),
        }
    }

    pub fn read(&self, of: &Thing, stopped: &dyn Fn() -> bool) -> Result<Leaving, Fault> {
        let pass = self.pass.as_ref().ok_or(Refused::Failed)?;
        let one = to_send(&self.asked(pass, stopped), of)?;
        match stopped() {
            true => Err(Refused::Cancelled.into()),
            false => Ok(one),
        }
    }

    /// Looked at again once the person has answered: they may have taken a folder back meanwhile.
    pub fn still(&self, stopped: &dyn Fn() -> bool) -> Result<(), Fault> {
        let Some(pass) = &self.pass else {
            return Ok(());
        };
        let asked = self.asked(pass, stopped);
        self.files.iter().try_for_each(|of| still_given(&asked, of))
    }
}

#[cfg(test)]
#[path = "carried_test.rs"]
mod tests;
