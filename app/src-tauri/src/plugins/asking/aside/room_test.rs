//! A computer of its own for the tests: where Tisty keeps its things, and the folders of the person apart.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tisty_core::Paths;
use tisty_core::api::syncing::mirror::{
    Book, Desk, Thing, Ways, Why, named as mirror_of, round, signed,
};
use tisty_plugin::record::Installed;

use crate::plugins::kept::placed::standing::{Here, Linux, shown};
use crate::plugins::kept::synced::whose;

pub const HERE: &str = "one.example";

pub struct Room {
    paths: Paths,
    away: tempfile::TempDir,
    pub book: Book,
    _own: tempfile::TempDir,
}

struct Lets;

impl Desk for Lets {
    fn bring(&mut self, _: &str, _: &str, _: &str) -> Result<(), Why> {
        Err(Why::Failed)
    }
}

pub fn holding(all: &[&str]) -> Installed {
    let one = |id: &&str| json!({ "id": id, "required": false, "reach": "everything" });
    let granted: Vec<Value> = all.iter().map(one).collect();
    let record = json!({
        "id": HERE, "name": "One", "version": "1.0.0", "api": "1.1.0", "print": "abc",
        "provenance": "reviewed", "declared": granted, "granted": granted,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

impl Room {
    pub fn new() -> Self {
        let own = tempfile::tempdir().unwrap();
        // With no dot in front: agents take what is under one as orders.
        let away = tempfile::Builder::new().prefix("away").tempdir().unwrap();
        Self {
            paths: Paths::new(own.path().join("data"), own.path().join("config")),
            away,
            book: Book::fresh(&tisty_core::machine::here().unwrap()),
            _own: own,
        }
    }

    pub fn paths(&self) -> Paths {
        self.paths.clone()
    }

    pub fn folder(&self, name: &str) -> PathBuf {
        let at = self.away.path().join(name);
        std::fs::create_dir_all(&at).unwrap();
        at
    }

    /// As the person gave it, for those uses.
    pub fn gives(&self, place: &str, at: &Path, uses: &[&str]) {
        let real = at.canonicalize().unwrap();
        let all = json!([{
            "id": place, "title": "Notes", "kind": "folder", "uses": uses, "at": at, "real": real,
        }]);
        let kept = self.paths.plugin_places();
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join(format!("{HERE}.json")), all.to_string()).unwrap();
    }

    /// A mirror of the plugin writes that file whole.
    pub fn mirrors(&mut self, record: &Installed, root: &Path, name: &str, words: &str) {
        let root = &PathBuf::from(shown(&root.canonicalize().unwrap()));
        let from = signed(&mirror_of(&whose(record), "notes"), "notes");
        let thing = Thing {
            from: &from,
            doc: "0001",
            words,
            root,
            at: root.join(name),
            form: &Default::default(),
            ways: Ways {
                out: true,
                back: false,
            },
            short: Ways::default(),
            asks: Ways::default(),
            others: false,
            elsewhere: false,
            first: false,
            paused: false,
            partly: false,
            keys: None,
            calling: None,
            born: Default::default(),
            plain: false,
            part: None,
            comes: None,
            shaped: None,
        };
        let home = self.paths.mirrors();
        self.book.keep(&home).unwrap();
        round(&home, &mut self.book, &[thing], &mut Lets);
        assert_eq!(std::fs::read_to_string(root.join(name)).unwrap(), words);
    }

    pub fn on<T>(&self, look: impl FnOnce(&Here<'_>) -> T) -> T {
        let none = |_: &str| None;
        let own = |at: &Path| at.ends_with("own");
        let linux = Linux {
            registered: &Vec::new,
            running: &Vec::new,
            inside: &|_| None,
        };
        look(&Here::with(self.away.path().to_owned(), &none, &own, linux))
    }
}
