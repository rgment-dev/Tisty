//! A piece the person wrote, taken out of its file with their yes, and put back where it was.

use std::path::Path;

use super::settings::Sheet;
use super::{Against, Kind, Made, Piece, Refused, Unfit, prose};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Apart {
    /// The file without it.
    pub now: String,
    /// Its very words.
    pub said: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Back {
    /// It is there again, whoever wrote it.
    Already,
    /// The file with it where it was, and all around it as it is now.
    There(String),
    /// Its place is not what it was, so it goes where a new one would.
    Elsewhere(String),
}

impl Piece {
    /// `says` are the words as whoever asks read them in `shown`, the same file with its secrets covered.
    pub fn apart(
        &self,
        file: &Path,
        text: &str,
        shown: &str,
        says: &str,
    ) -> Result<Apart, Refused> {
        self.fits(file)?;
        let (now, said) = match self.kind {
            Kind::Key | Kind::Section => return Err(Unfit::Format.into()),
            Kind::Item => {
                let way = self.way()?;
                let (sheet, seen) = (Sheet::read(text, &way)?, Sheet::read(shown, &way)?);
                let nth = one(&seen.like(says), sheet.many() == seen.many())?;
                let said = sheet.said(nth).ok_or(Unfit::Drifts)?;
                self.worded(said)?;
                (sheet.out(nth)?, said.to_owned())
            }
            Kind::Line => {
                let all = prose::told(text, &self.at);
                let seen = prose::told(shown, &self.at);
                let like = |(_, one): &(usize, &(usize, &str))| one.1 == says.trim();
                let like: Vec<usize> = (seen.iter().enumerate().filter(like))
                    .map(|(nth, _)| nth)
                    .collect();
                let nth = one(&like, all.len() == seen.len())?;
                let (line, said) = all[nth];
                let hit = super::Hit {
                    nth: line,
                    span: 0..0,
                    as_left: false,
                    as_words: false,
                };
                let now = prose::line_taken(text, &hit, &Made::default());
                (now, said.to_owned())
            }
        };
        self.sound(text, &now)?;
        Ok(Apart { now, said })
    }

    /// What `said`, taken out of `text`, reads as in `shown`, the same file with its secrets covered.
    pub fn covered(&self, text: &str, shown: &str, said: &str) -> Option<String> {
        match self.kind {
            Kind::Key | Kind::Section => None,
            Kind::Item => {
                let way = self.way().ok()?;
                let sheet = Sheet::read(text, &way).ok()?;
                let seen = Sheet::read(shown, &way).ok()?;
                let nth = one(&sheet.like(said), sheet.many() == seen.many()).ok()?;
                seen.said(nth).map(str::to_owned)
            }
            Kind::Line => {
                let all = prose::told(text, &self.at);
                let seen = prose::told(shown, &self.at);
                let like = all.iter().enumerate().filter(|(_, one)| one.1 == said);
                let like: Vec<usize> = like.map(|(nth, _)| nth).collect();
                let nth = one(&like, all.len() == seen.len()).ok()?;
                Some(seen[nth].1.to_owned())
            }
        }
    }

    /// `was` and `after` are the file before and after it was taken out.
    pub fn back(
        &self,
        file: &Path,
        text: &str,
        said: &str,
        (was, after): (&str, &str),
    ) -> Result<Back, Refused> {
        self.fits(file)?;
        if self.kind == Kind::Item {
            self.worded(said)?;
        }
        match self.apart(file, text, text, said) {
            Ok(_) | Err(Refused::Against(Against::Repeated)) => return Ok(Back::Already),
            Err(Refused::Gone | Refused::Unfit(Unfit::Place)) => {}
            Err(why) => return Err(why),
        }
        if text == after {
            return Ok(Back::There(was.to_owned()));
        }
        let right = |now: &String| {
            let again = self.apart(file, now, now, said);
            again.is_ok_and(|one| one.now == text && one.said == said)
        };
        if let Some(now) = spliced(text, was, after).into_iter().find(right) {
            return Ok(Back::There(now));
        }
        let now = match self.kind {
            // It is the person's, so it goes back beside any other that starts as it does.
            Kind::Line => prose::line_put(text, said).text,
            _ => self.put(file, text, None, said)?.0,
        };
        self.sound(text, &now)?;
        match self.apart(file, &now, &now, said) {
            Ok(_) => Ok(Back::Elsewhere(now)),
            Err(_) => Err(Unfit::Drifts.into()),
        }
    }
}

fn one(like: &[usize], told: bool) -> Result<usize, Refused> {
    match like {
        // Covered, the file does not say as many as it holds, so which one was meant cannot be told.
        _ if !told => Err(Refused::Against(Against::Repeated)),
        [] => Err(Refused::Gone),
        [one] => Ok(*one),
        _ => Err(Refused::Against(Against::Repeated)),
    }
}

// What was taken out, put again after what came before it, or before what came after it, whichever is still so.
fn spliced(text: &str, was: &str, after: &str) -> Vec<String> {
    let alike = was.chars().zip(after.chars()).take_while(|(a, b)| a == b);
    let head: usize = alike.map(|(one, _)| one.len_utf8()).sum();
    let (was, after) = ((&was[..head], &was[head..]), &after[head..]);
    let alike = (was.1.chars().rev().zip(after.chars().rev())).take_while(|(a, b)| a == b);
    let tail: usize = alike.map(|(one, _)| one.len_utf8()).sum();
    let (out, tail) = was.1.split_at(was.1.len() - tail);
    let made = &after[..after.len() - tail.len()];
    let first = text
        .strip_prefix(was.0)
        .and_then(|rest| rest.strip_prefix(made))
        .map(|rest| format!("{}{out}{rest}", was.0));
    let last = text
        .strip_suffix(tail)
        .and_then(|rest| rest.strip_suffix(made))
        .map(|rest| format!("{rest}{out}{tail}"));
    [first, last].into_iter().flatten().collect()
}

#[cfg(test)]
#[path = "apart_test.rs"]
mod tests;
