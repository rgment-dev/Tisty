use std::path::Path;

use tisty_core::api::documents::docs;
use tisty_core::api::documents::entries::{self, By};
use tisty_core::event::Op;
use tisty_core::model::Kept;
use tisty_core::witness::{self, Fact, channel};

use super::Session;

// Only of a document whose entries somebody asked for: any other pays one look for a file that is not there.
pub(super) fn moved(
    data: &Path,
    kept: &Kept,
    body: &str,
    known: Option<&entries::Known>,
) -> Option<entries::Reading> {
    let seen = entries::seen(data, &kept.file).filter(|one| !one.is_of(body))?;
    let log = &kept.entries_led;
    let read = entries::telling_known(body, seen.by(), log, Some(&seen), known);
    Some(read)
}

pub(super) fn told_of(kept: &Kept, read: Option<&entries::Reading>) -> Option<Op> {
    let d = read?.news.clone()?;
    Some(Op::DocEntry { id: kept.id, d })
}

impl Session {
    // One not kept is only read again: the ids are told apart from the older one the next time.
    pub(super) fn entries_seen(&self, file: &str, read: Option<entries::Reading>) {
        self.entries_kept(file, read.and_then(|one| one.seen));
    }

    fn entries_kept(&self, file: &str, seen: Option<entries::Seen>) {
        if let Some(Err(e)) = seen.map(|seen| entries::keep(self.paths.data(), file, &seen)) {
            witness::warn(
                channel::WINDOW,
                "the entries of a document could not be kept as last seen",
                &[
                    ("file", Fact::Id(file.to_string())),
                    ("why", Fact::Why(e.to_string())),
                ],
            );
        }
    }

    /// The entries of those words by the ids they go by. What the log has to know for an id to go on leading to its
    /// entry is told as it is read. While it cannot be told nothing is kept, and the next one who reads tells it.
    pub fn entries_named(&mut self, file: &str, body: &str, by: By) -> Option<entries::Reading> {
        // Words another program wrote are told as any reading tells them, or the ids given of them would not last. They
        // were read before the session was held, so only while nobody has written over them since.
        let stands = || docs::read(&self.paths.docs(), file).is_ok_and(|now| now == body);
        if !self.behind && stands() {
            self.reread(file, body);
        }
        let kept = self.state.docs.values().find(|one| one.file == file)?;
        let id = kept.id;
        let before = entries::seen(self.paths.data(), file);
        let (log, latest) = (&kept.entries_led, kept.print.as_deref());
        let read = entries::named(body, by, log, latest, before.as_ref());
        let told = match read.news.clone() {
            Some(d) => !self.behind && self.commit(Op::DocEntry { id, d }).is_ok(),
            None => true,
        };
        if told && read.seen != before {
            self.entries_kept(file, read.seen.clone());
        }
        Some(read)
    }

    /// Tells the ids of words the document is about to go through on its way to others, so each step says what changed.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub fn entries_passing(&mut self, file: &str, body: &str) {
        let kept = self.state.docs.values().find(|one| one.file == file);
        let Some((id, read)) =
            kept.and_then(|kept| Some((kept.id, moved(self.paths.data(), kept, body, None)?)))
        else {
            return;
        };
        let told = match read.news.clone() {
            Some(d) => self.commit(Op::DocEntry { id, d }).is_ok(),
            None => true,
        };
        if told {
            self.entries_seen(file, Some(read));
        }
    }

    /// Writes knowing which entry each one was, so an id never has to be guessed.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub fn knowing<T>(&mut self, known: entries::Known, run: impl FnOnce(&mut Self) -> T) -> T {
        let was = self.known.replace(known);
        let done = run(self);
        self.known = was;
        done
    }

    /// Where an id leads in the words a document has now, with nothing told.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub fn entries_as_they_are(&self, kept: &Kept, body: &str, by: By) -> entries::Reading {
        let before = entries::seen(self.paths.data(), &kept.file);
        let (log, latest) = (&kept.entries_led, kept.print.as_deref());
        entries::named(body, by, log, latest, before.as_ref())
    }
}
