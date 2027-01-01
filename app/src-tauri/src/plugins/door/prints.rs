use std::path::PathBuf;

use tisty_core::api::documents::docs;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_core::api::documents::entries::Named;
use tisty_core::api::sharing::veiled::VeilKey;
use tisty_plugin::calls::Fault;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::calls::docs::EntryNow;
use tisty_plugin::record::Installed;

use super::reach::doc_reached;
use crate::Session;
use crate::plugin_bridge::Refused;
use crate::plugins::kept::found::doc_named;

pub(crate) fn reads(now: &Session, record: &Installed, doc: &str) -> bool {
    doc_named(&now.state, doc).is_some_and(|kept| doc_reached(&now.state, record, kept))
}

/// The prints one plugin knows a document by: those of its words when it reads it, and its own when it only writes there.
pub(crate) struct Prints<'a> {
    plugin: &'a str,
    doc: String,
    /// Where the key of this computer is, for a plugin that does not read it.
    private: Option<PathBuf>,
}

impl<'a> Prints<'a> {
    pub(crate) fn of(now: &Session, record: &'a Installed, doc: &str) -> Self {
        Self {
            plugin: &record.id,
            doc: doc.to_owned(),
            private: (!reads(now, record, doc)).then(|| now.paths.private()),
        }
    }

    /// What it is told once its words are there, so with no key that can be read it is told none rather than refused.
    pub(crate) fn told(&self, whole: &str) -> String {
        self.named("", docs::print_of_text(whole))
            .unwrap_or_default()
    }

    /// Whether the print it gives back still names what the document says.
    pub(crate) fn stands(&self, given: &str, whole: &str) -> Result<(), Fault> {
        let print = self.named("", docs::print_of_text(whole))?;
        match print == given {
            true => Ok(()),
            false => Err(Fault::changed(print)),
        }
    }

    #[cfg(tisty_flag = "plugin_api_next")]
    pub(crate) fn entry(&self, one: &Named) -> EntryNow {
        EntryNow {
            entry: one.id.clone(),
            print: self.named(&one.id, one.print.clone()).unwrap_or_default(),
        }
    }

    /// The same for an entry, by its own print or by that of its document. It may be asked for by an id it had before.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub(crate) fn entry_stands(
        &self,
        given: &str,
        (asked, found): (&str, &Named),
        whole: &str,
    ) -> Result<(), Fault> {
        let print = self.named(asked, found.print.clone())?;
        let same = given == print
            || given == self.named(&found.id, found.print.clone())?
            || self.stands(given, whole).is_ok();
        match same {
            true => Ok(()),
            false => Err(Fault::changed(print)),
        }
    }

    fn named(&self, entry: &str, print: String) -> Result<String, Refused> {
        let Some(private) = &self.private else {
            return Ok(print);
        };
        let key = VeilKey::here(private).map_err(|_| Refused::Failed)?;
        let about = format!("{}\0{}\0{entry}\0doc", self.plugin, self.doc);
        Ok(key.print(&about, print.as_bytes()))
    }
}
