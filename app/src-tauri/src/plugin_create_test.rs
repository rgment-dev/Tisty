use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;
use tisty_markdown::diagrams::{self, Seek};
use tisty_plugin::manifest::Reach;
use tisty_plugin::package::Package;
use tisty_plugin::record::{Grant, Installed, PACKAGES};
use tisty_plugin::trust::Provenance;

use super::*;

const SOURCE: &str = "a\nb\n";

fn grant(id: &str) -> Grant {
    Grant {
        id: id.to_owned(),
        required: true,
        reach: Reach::Everything,
        within: None,
    }
}

fn installed(cache: &Path, language: &str, granted: &[&str]) -> Installed {
    installed_with(cache, Some(language), granted)
}

fn installed_with(cache: &Path, language: Option<&str>, granted: &[&str]) -> Installed {
    let api = match language {
        None | Some("csv") => "1.1.0",
        Some(_) => "1.0.0",
    };
    let mut manifest = json!({
        "id": "demo", "name": "Demo", "version": "1.0.0", "api": api,
        "description": "Draws.", "author": {"name": "Ana", "url": "https://example.com"},
        "repository": "https://example.com/demo", "license": "MIT", "tisty": ">=1.0.0",
        "platforms": ["windows", "macos", "linux"],
        "permissions": [
            {"id": "ui.blocks", "why": "It draws.", "required": true},
            {"id": "ui.commands", "why": "It starts.", "required": true}
        ],
        "contributes": {
            "blocks": [{"language": language.unwrap_or("demo:a"), "title": "T", "entry": "block.html"}],
            "create": [{
                "id": "chart", "title": "Chart", "language": language,
                "starts": [{"id": "blank", "title": "Blank", "source": "starts/x.mmd"}]
            }]
        }
    });
    if language.is_none() {
        let create = manifest["contributes"]["create"][0].as_object_mut();
        create.unwrap().remove("language");
    }
    let files = BTreeMap::from([
        (
            "manifest.json".to_owned(),
            manifest.to_string().into_bytes(),
        ),
        ("block.html".to_owned(), b"<p>block</p>".to_vec()),
        ("starts/x.mmd".to_owned(), b"a\r\nb".to_vec()),
        ("starts/x.es.mmd".to_owned(), b"uno\n".to_vec()),
    ]);
    let folder = cache.join(PACKAGES).join("demo");
    for (name, bytes) in &files {
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    let granted: Vec<Grant> = granted.iter().map(|one| grant(one)).collect();
    Installed {
        id: "demo".to_owned(),
        name: "Demo".to_owned(),
        version: "1.0.0".to_owned(),
        api: api.to_owned(),
        print: Package::from_contents(files).unwrap().print(),
        provenance: Provenance::Loose,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

#[test]
fn a_start_is_given_as_its_source_and_as_the_block_that_holds_it() {
    let cache = tempfile::tempdir().unwrap();
    let record = installed(cache.path(), "demo:a", &[BLOCKS]);

    let said = started(cache.path(), &record, |_| false, ("chart", "blank"), "en");
    let spoken = started(cache.path(), &record, |_| false, ("chart", "blank"), "es");

    assert_eq!(
        said,
        Some(Started {
            source: SOURCE.to_owned(),
            fence: format!("```demo:a\n{SOURCE}```"),
            header: None,
        })
    );
    assert_eq!(spoken.unwrap().source, "uno\n");
}

#[test]
fn nothing_starts_without_ui_blocks_or_for_what_the_plugin_does_not_offer() {
    let cache = tempfile::tempdir().unwrap();
    let record = installed(cache.path(), "demo:a", &[BLOCKS]);

    for asked in [("other", "blank"), ("chart", "other")] {
        assert_eq!(
            started(cache.path(), &record, |_| false, asked, "en"),
            None,
            "{asked:?}"
        );
    }
    let without = installed(cache.path(), "demo:a", &["docs.read"]);
    assert_eq!(
        started(cache.path(), &without, |_| false, ("chart", "blank"), "en"),
        None
    );
}

#[test]
fn a_package_that_changed_since_it_was_approved_starts_nothing() {
    let cache = tempfile::tempdir().unwrap();
    let record = installed(cache.path(), "demo:a", &[BLOCKS]);
    std::fs::write(cache.path().join(PACKAGES).join("demo/starts/x.mmd"), "z\n").unwrap();

    assert_eq!(
        started(cache.path(), &record, |_| false, ("chart", "blank"), "en"),
        None
    );
}

#[test]
fn a_whole_document_is_given_as_its_header_and_the_rest_of_it() {
    let said = whole("---\nkind: demo/card\n---\n\nHi\n", "demo").unwrap();

    assert_eq!(said.header.as_deref(), Some("---\nkind: demo/card\n---\n"));
    assert_eq!((said.source.as_str(), said.fence.as_str()), ("Hi", "Hi"));
    assert_eq!(whole("Hi\n", "demo").unwrap().header.as_deref(), Some(""));

    let bare = whole("---\nkind: demo/card\n---", "demo").unwrap();
    assert_eq!(bare.header.as_deref(), Some("---\nkind: demo/card\n---\n"));
}

#[test]
fn a_whole_document_that_says_it_is_what_the_plugin_may_not_make_is_not_given() {
    for said in [
        "kind: other/card",
        "diary: on",
        "brainstorm: on",
        "agent: me",
    ] {
        let text = format!("---\n{said}\n---\nHi\n");
        assert_eq!(whole(&text, "demo"), None, "{said}");
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_whole_document_starts_with_ui_commands_and_not_with_ui_blocks() {
    let start = |granted: &[&str]| {
        let cache = tempfile::tempdir().unwrap();
        let record = installed_with(cache.path(), None, granted);
        started(cache.path(), &record, |_| false, ("chart", "blank"), "es")
    };

    assert_eq!(start(&["ui.commands"]).unwrap().fence, "uno");
    assert_eq!(start(&[BLOCKS]), None);
}

#[test]
fn mermaid_starts_only_for_the_plugin_that_draws_it() {
    let cache = tempfile::tempdir().unwrap();
    let record = installed(cache.path(), "mermaid", &[BLOCKS]);

    assert_eq!(
        started(cache.path(), &record, |_| false, ("chart", "blank"), "en"),
        None
    );
    let drawn = started(cache.path(), &record, |_| true, ("chart", "blank"), "en");
    assert_eq!(drawn.unwrap().fence, format!("```mermaid\n{SOURCE}```"));
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_language_that_is_nobodys_starts_only_for_the_plugin_that_draws_it() {
    let cache = tempfile::tempdir().unwrap();
    let record = installed(cache.path(), "csv", &[BLOCKS]);
    let of = |draws: &str| {
        let drawn = |one: &str| one == draws;
        started(cache.path(), &record, drawn, ("chart", "blank"), "en").map(|one| one.fence)
    };

    assert_eq!(of("dot"), None);
    assert_eq!(of("csv"), Some(format!("```csv\n{SOURCE}```")));
}

#[test]
fn a_source_that_holds_backticks_is_read_back_as_one_block_with_exactly_that_source() {
    for source in [
        "a\n",
        "```\n",
        "```\nstill inside\n```\n",
        "```demo\nnested\n```\n",
        "a ``` b\n",
        "`````\n```\n",
        "\n\na\n",
    ] {
        let body = format!("# T\n\n{}\n\nafter\n", create::fenced("demo", source));

        let found = diagrams::sought_in(&body, Seek::Fence("demo"));

        let said: Vec<&str> = found.iter().map(|one| one.source.as_str()).collect();
        assert_eq!(said, [source], "{body}");
        assert_eq!(tisty_markdown::read(&body).blocks().len(), 3, "{body}");
    }
}
