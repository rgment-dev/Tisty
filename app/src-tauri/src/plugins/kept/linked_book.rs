//! What each plugin wrote outside Tisty with the yes of the person, as this computer remembers it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tisty_core::Paths;
use tisty_core::api::syncing::linked;

// Beside the plugin's own store, so it never travels with the data: what was written here says nothing elsewhere.
const FOLDER: &str = "addon-linked";
const BOOK: &str = "book.json";

/// What a plugin wrote outside Tisty with the person's yes: the print of the bytes, and the document they came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Led {
    pub print: String,
    pub doc: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    machine: String,
    #[serde(default)]
    pub(crate) files: BTreeMap<PathBuf, Led>,
}

pub fn folder(private: &Path, plugin: &str) -> PathBuf {
    private.join(FOLDER).join(plugin)
}

pub fn names(private: &Path, here: &str, doc: &str) -> bool {
    let Ok(plugins) = std::fs::read_dir(private.join(FOLDER)) else {
        return false;
    };
    plugins.flatten().any(|one| {
        let book = Book::open(&one.path(), here);
        book.files.values().any(|led| led.doc == doc)
    })
}

pub(crate) fn linked_to(paths: &Paths, doc: &str) -> bool {
    let here = tisty_core::machine::here().unwrap_or_default();
    names(&paths.private(), &here, doc)
}

pub fn disown(private: &Path, plugin: &str) {
    let _ = std::fs::remove_file(folder(private, plugin).join(BOOK));
}

impl Book {
    // The configuration may be copied to another computer, where nothing in this book was written.
    pub fn open(folder: &Path, here: &str) -> Self {
        std::fs::read(folder.join(BOOK))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .filter(|book| !here.is_empty() && book.machine == here)
            .unwrap_or_else(|| Self {
                machine: here.to_owned(),
                files: BTreeMap::new(),
            })
    }

    // With the path as it was written: its copies are kept under that spelling, whatever case a call names it in.
    pub fn led(&self, at: &Path) -> Option<(&Path, &Led)> {
        self.files
            .iter()
            .find(|(one, _)| linked::same_file(one, at))
            .map(|(one, led)| (one.as_path(), led))
    }

    pub fn spelled(&self, at: &Path) -> Option<&Path> {
        self.led(at).map(|(one, _)| one)
    }

    pub fn doc(&self, at: &Path) -> Option<&str> {
        self.led(at).map(|(_, led)| led.doc.as_str())
    }

    pub fn note(&mut self, at: &Path, bytes: &[u8], doc: &str) {
        self.drop(at);
        let led = Led {
            print: linked::printed(bytes),
            doc: doc.to_owned(),
        };
        self.files.insert(at.to_path_buf(), led);
    }

    pub fn drop(&mut self, at: &Path) {
        self.files.retain(|one, _| !linked::same_file(one, at));
    }

    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        let _ = tisty_core::paths::ours_alone(folder);
        let bytes = serde_json::to_vec_pretty(self)?;
        tisty_core::store::write_atomic(&folder.join(BOOK), &bytes)
            .map_err(|why| std::io::Error::other(why.to_string()))
    }
}

impl linked::Book for Book {
    fn written(&self, at: &Path) -> Option<&str> {
        self.led(at).map(|(_, led)| led.print.as_str())
    }

    fn settle(&mut self, at: &Path, bytes: &[u8]) {
        let doc = self.doc(at).unwrap_or_default().to_owned();
        self.note(at, bytes, &doc);
    }

    fn forget(&mut self, at: &Path) {
        self.drop(at);
    }
}

#[cfg(test)]
#[path = "linked_book_test.rs"]
mod tests;
