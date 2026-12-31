use serde_json::json;
use tisty_plugin::package::Package;
use tisty_plugin::record::{PACKAGES, RECORDS};

use super::*;
use crate::plugins::kept::drawers::forget;

const TRUSTED: Backs<'static> = &|_, _| true;

struct Desk {
    room: tempfile::TempDir,
}

impl Desk {
    fn new() -> Self {
        Self {
            room: tempfile::tempdir().unwrap(),
        }
    }

    fn cache(&self) -> std::path::PathBuf {
        self.room.path().join("plugins")
    }

    fn private(&self) -> std::path::PathBuf {
        self.room.path().join("private")
    }

    fn install(&self, id: &str, languages: &[&str], granted: bool) -> Installed {
        let blocks: Vec<_> = languages
            .iter()
            .map(|one| json!({ "language": one, "title": "T", "entry": "block.html" }))
            .collect();
        let manifest = json!({
            "id": id, "name": id, "version": "1.0.0", "api": "1.1.0",
            "description": "Draws.", "author": { "name": "Ana", "url": "https://example.com" },
            "repository": "https://example.com/demo", "license": "MIT", "tisty": ">=1.0.0",
            "platforms": ["windows", "macos", "linux"],
            "permissions": [{ "id": "ui.blocks", "why": "It draws.", "required": false }],
            "contributes": { "blocks": blocks },
        });
        let files = BTreeMap::from([
            (
                "manifest.json".to_owned(),
                manifest.to_string().into_bytes(),
            ),
            ("block.html".to_owned(), b"<p>block</p>".to_vec()),
        ]);
        let folder = self.cache().join(PACKAGES).join(id);
        std::fs::create_dir_all(&folder).unwrap();
        for (name, bytes) in &files {
            std::fs::write(folder.join(name), bytes).unwrap();
        }
        let held = json!([{ "id": "ui.blocks", "required": false, "reach": "everything" }]);
        let record = json!({
            "id": id, "name": id, "version": "1.0.0", "api": "1.1.0",
            "print": Package::from_contents(files).unwrap().print(), "provenance": "loose",
            "declared": held, "granted": if granted { held.clone() } else { json!([]) },
        });
        let records = self.cache().join(RECORDS);
        std::fs::create_dir_all(&records).unwrap();
        std::fs::write(records.join(format!("{id}.json")), record.to_string()).unwrap();
        Installed::read(record.to_string().as_bytes()).unwrap()
    }

    fn choose(&self, language: &str, plugin: Option<&str>) -> Answer<()> {
        let at = (&*self.cache(), &*self.private());
        choose(at, language.to_owned(), plugin.map(str::to_owned), TRUSTED)
    }

    fn ways(&self, open: &[Installed]) -> Vec<(String, Option<String>, Vec<String>)> {
        ways(&self.cache(), &self.private(), open, TRUSTED)
            .into_iter()
            .map(|one| (one.language, one.plugin, one.offered))
            .collect()
    }

    fn drawn(&self, plugin: &Installed) -> Vec<String> {
        let package = approved::package(&self.cache(), plugin);
        let mut contributes = package.unwrap().0.contributes;
        Chosen::read(&self.private()).kept_to(&plugin.id, &mut contributes);
        contributes
            .blocks
            .into_iter()
            .map(|one| one.language)
            .collect()
    }
}

fn way(
    language: &str,
    plugin: Option<&str>,
    offered: &[&str],
) -> (String, Option<String>, Vec<String>) {
    let offered = offered.iter().map(|one| (*one).to_owned()).collect();
    (language.to_owned(), plugin.map(str::to_owned), offered)
}

#[test]
fn nobody_draws_a_language_until_the_person_says_who() {
    let desk = Desk::new();
    let tables = desk.install("tables", &["csv", "tables:own"], true);
    let graphs = desk.install("graphs", &["csv", "dot"], true);
    let both = [tables.clone(), graphs.clone()];

    assert_eq!(desk.drawn(&tables), ["tables:own"]);
    assert_eq!(
        desk.ways(&both),
        [
            way("csv", None, &["tables", "graphs"]),
            way("dot", None, &["graphs"])
        ]
    );

    desk.choose("csv", Some("graphs")).unwrap();
    assert_eq!(desk.drawn(&graphs), ["csv"]);
    assert_eq!(desk.drawn(&tables), ["tables:own"]);
    assert_eq!(desk.ways(&both)[0].1.as_deref(), Some("graphs"));

    desk.choose("csv", Some("tables")).unwrap();
    assert!(desk.drawn(&graphs).is_empty());
    assert_eq!(desk.drawn(&tables), ["csv", "tables:own"]);

    desk.choose("csv", None).unwrap();
    assert_eq!(desk.drawn(&tables), ["tables:own"]);
}

#[test]
fn one_turned_off_leaves_its_blocks_to_nobody_and_finds_them_again() {
    let desk = Desk::new();
    let tables = desk.install("tables", &["csv"], true);
    let graphs = desk.install("graphs", &["csv"], true);
    desk.choose("csv", Some("tables")).unwrap();

    assert_eq!(
        desk.ways(std::slice::from_ref(&graphs)),
        [way("csv", None, &["graphs"])]
    );
    assert!(desk.drawn(&graphs).is_empty());
    assert_eq!(desk.drawn(&tables), ["csv"]);

    forget(&desk.private(), "tables").unwrap();
    assert!(desk.drawn(&tables).is_empty());
}

#[test]
fn only_one_that_offers_a_language_and_may_draw_is_chosen_for_it() {
    let desk = Desk::new();
    desk.install("tables", &["csv", "tables:own"], true);
    let shut = desk.install("shut", &["csv"], false);
    assert!(desk.ways(&[shut]).is_empty());

    for (language, plugin) in [
        ("dot", "tables"),
        ("tables:own", "tables"),
        ("mermaid", "tables"),
        ("csv", "shut"),
        ("csv", "nobody"),
    ] {
        let refusal = desk.choose(language, Some(plugin)).unwrap_err();
        assert_eq!(refusal.code, "gone", "{language} {plugin}");
    }
    let doubted = choose(
        (&desk.cache(), &desk.private()),
        "csv".to_owned(),
        Some("tables".to_owned()),
        &|_, _| false,
    );
    assert_eq!(doubted.unwrap_err().code, "gone");
    assert_eq!(Chosen::read(&desk.private()), Chosen::default());
}
