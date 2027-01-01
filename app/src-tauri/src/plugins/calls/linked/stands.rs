use std::path::Path;

use tisty_core::api::syncing::linked::{self, Fault, Stand};
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::linked::{
    LinkedBackup as Backup, LinkedState as Said, LinkedStatus as Status, LinkedWhy as Why,
};
use tisty_plugin::targets::{self, Bases};

use crate::plugins::Pass;
use crate::plugins::asking::changed::ended_alike;
use crate::plugins::asking::words::Words;
use crate::plugins::kept::bases::{linked_on_the_way, with_bases_here};
use crate::plugins::kept::linked_book::{Book, Led, folder};
use crate::plugins::kept::os_folders::Doors;

pub struct Asked<'a> {
    pub approved: &'a [String],
    pub said: Option<&'a str>,
    /// What its document would be written as there now, when that can be told.
    pub want: &'a dyn Fn(&str, &Path) -> Option<Vec<u8>>,
    pub doors: &'a Doors,
}

/// Where the files a plugin wrote stand, or the one it names: never a word, a size or a print of what the disk holds.
pub fn status(
    folder: &Path,
    book: &Book,
    asked: &Asked<'_>,
    bases: &Bases<'_>,
    stopped: &dyn Fn() -> bool,
) -> Result<Vec<Status>, Refused> {
    let files = match asked.said {
        Some(said) => {
            let (_, at) = targets::unspelled(said, bases).ok_or(Refused::Invalid)?;
            if !targets::allows(asked.approved, &at, bases) {
                return Err(Refused::Unapproved);
            }
            vec![at]
        }
        None => book.files.keys().cloned().collect(),
    };
    let mut told: Vec<Status> = files
        .iter()
        .take_while(|_| !stopped())
        .filter_map(|at| one(folder, book, asked, at, bases))
        .collect();
    told.sort_by(|one, other| one.path.cmp(&other.path));
    Ok(told)
}

/// The same of the files a plugin wrote from this computer.
pub fn status_here(
    private: &Path,
    pass: &Pass,
    said: Option<&str>,
    words: &Words<'_>,
    stopped: &dyn Fn() -> bool,
) -> Result<Vec<Status>, Refused> {
    let folder = folder(private, pass.id());
    let here = tisty_core::machine::here().unwrap_or_default();
    let book = Book::open(&folder, &here);
    let asked = Asked {
        approved: &pass.linked(),
        said,
        want: &|doc, at| words.wanted(doc, at).ok(),
        doors: &Doors::here(private),
    };
    with_bases_here(|bases| status(&folder, &book, &asked, bases, stopped))
}

// A name the person no longer approves is left out, as any other the plugin may not reach.
fn one(
    folder: &Path,
    book: &Book,
    asked: &Asked<'_>,
    at: &Path,
    bases: &Bases<'_>,
) -> Option<Status> {
    let path = targets::spelled(asked.approved, at, bases)?;
    let led = book.led(at);
    let copies = match led {
        Some((written, _)) => linked::kept(folder, written)
            .into_iter()
            .map(backup)
            .collect(),
        None => Vec::new(),
    };
    Some(Status {
        state: led.map_or(Said::Unwritten, |(_, led)| {
            weighed(led, &path, asked, bases)
        }),
        doc: led.map(|(_, led)| led.doc.clone()),
        path,
        copies,
    })
}

// Read from the base as it is spelled today: one spelled with another case in the book is no link.
fn weighed(led: &Led, path: &str, asked: &Asked<'_>, bases: &Bases<'_>) -> Said {
    let Some((root, at)) = targets::unspelled(path, bases) else {
        return Said::Unreadable {
            why: Why::Unreadable,
        };
    };
    let barred = Said::Unreadable { why: Why::Barred };
    if asked.doors.lacking(bases.home, &at).is_some() {
        return barred;
    }
    if linked_on_the_way(&root, &at, bases) {
        return Said::Linked;
    }
    let now = match linked::on_disk(&at) {
        Ok(now) => now,
        Err(Fault::TooBig) => return Said::Unreadable { why: Why::TooBig },
        Err(_) if asked.doors.shut(bases.home, &at) => return barred,
        Err(_) => {
            return Said::Unreadable {
                why: Why::Unreadable,
            };
        }
    };
    let wanted = (asked.want)(&led.doc, &at);
    let here = wanted
        .as_deref()
        .map_or_else(|| led.print.clone(), linked::printed);
    // One whose words were taken keeps its own line endings and mark: that alone leaves nothing to write.
    let alike = wanted
        .zip(now.as_deref())
        .is_some_and(|(wanted, now)| plain_words(&wanted) == plain_words(now));
    match linked::weigh(Some(&led.print), &here, now) {
        Stand::UpToDate => Said::Synced,
        Stand::Write if alike => Said::Synced,
        Stand::Write => Said::Pending,
        // Told as a file that moved on both sides: that both now say the same is for the person to see, not the plugin.
        Stand::Agreed | Stand::Both { .. } => Said::Both,
        Stand::Gone => Said::Outside {
            mine: false,
            gone: true,
        },
        Stand::Outside { .. } => Said::Outside {
            mine: true,
            gone: false,
        },
    }
}

fn plain_words(bytes: &[u8]) -> Vec<u8> {
    ended_alike(bytes.strip_prefix("\u{feff}".as_bytes()).unwrap_or(bytes))
}

fn backup(one: linked::Kept) -> Backup {
    Backup {
        copy: one.n,
        bytes: one.bytes,
        pinned: one.pinned,
        saved_at: one.at.map(|when| when.to_string()),
    }
}

#[cfg(test)]
#[path = "stands_test.rs"]
mod tests;
