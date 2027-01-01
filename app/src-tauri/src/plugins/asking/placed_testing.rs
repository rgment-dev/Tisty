use std::path::PathBuf;

use serde_json::{Value, json};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::files::PlacesAsk;
use tisty_plugin::placed::{Placed, Places};
use tisty_plugin::record::Installed;

use super::{Mirrored, Shown, WSL, sheet};
use crate::plugins::door::pass::testing::passing;
use crate::plugins::kept::placed::asked::Sheet;
use crate::plugins::kept::placed::kept;
use crate::plugins::kept::placed::led::Called;
use crate::plugins::kept::placed::standing::{self, Here};
use crate::wiring::places::Registered;

pub fn holding(granted: &[&str]) -> Installed {
    let held: Vec<Value> = granted
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = json!({
        "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "loose", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

pub fn asking(args: Value) -> PlacesAsk {
    serde_json::from_value(args).unwrap()
}

pub fn none(_: &str) -> Option<PathBuf> {
    None
}

pub const CALLED: Called<'static> = ("Home", "Drive");

pub struct Lab {
    pub home: tempfile::TempDir,
    pub kept: Places,
    /// The places that mirrors of the plugin go to.
    pub mirrored: Vec<&'static str>,
    pub distros: Vec<(Registered, bool)>,
}

impl Lab {
    pub fn new() -> Self {
        Self {
            home: tempfile::tempdir().unwrap(),
            kept: Places::default(),
            mirrored: Vec::new(),
            distros: Vec::new(),
        }
    }

    pub fn folder(&self, name: &str) -> PathBuf {
        let at = self.home.path().join(name);
        std::fs::create_dir_all(&at).unwrap();
        at
    }

    pub fn here<T>(&self, look: impl FnOnce(&Here<'_>) -> T) -> T {
        let registered = || self.distros.iter().map(|(one, _)| one.clone()).collect();
        let running = || {
            let up = self.distros.iter().filter(|(_, up)| *up);
            up.map(|(one, _)| one.name.clone()).collect()
        };
        let inside = |one: &Registered| Some(self.home.path().join("wsl").join(&one.name));
        look(&Here::with(
            self.home.path().to_owned(),
            &none,
            &|at| at.ends_with("tisty"),
            standing::Linux {
                registered: &registered,
                running: &running,
                inside: &inside,
            },
        ))
    }

    pub fn ask(&self, record: &Installed, args: Value) -> Result<(Sheet, Shown), Refused> {
        let mirrored = |name: &str| self.mirrored.contains(&name);
        let from = (&self.kept, &mirrored as Mirrored<'_>, CALLED);
        self.here(|here| sheet(here, &passing(record), "main", asking(args), from))
    }

    pub fn has_all(&self, record: &Installed, args: Value) -> bool {
        self.ask(record, args).unwrap().1.whole
    }

    pub fn say_yes(&mut self, sheet: Sheet) -> Vec<Placed> {
        let chosen = sheet.offers.into_values().collect();
        kept(&mut self.kept, chosen, sheet.name.as_deref()).unwrap()
    }
}

pub fn notes(uses: &[&str]) -> Value {
    json!({ "kind": "folder", "uses": uses, "suggest": [{ "place": "notes", "at": "{home}/notes" }] })
}

/// Only Windows has distributions, so elsewhere asking for them is refused, whatever the plugin holds.
pub fn refused_where_there_is_none(lab: &Lab, record: &Installed, args: &Value) -> bool {
    let none = !holds(record, WSL);
    if none {
        let said = lab.ask(record, args.clone()).map(|_| ());
        assert!(matches!(said, Err(Refused::Lacks(one)) if one.permission == WSL));
    }
    none
}

pub fn distro(name: &str) -> Registered {
    Registered {
        name: name.to_owned(),
        uid: 1000,
        id: format!("{{{name}}}"),
    }
}
