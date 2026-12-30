use serde_json::{Value, json};

use super::*;
use crate::Refusal;
use crate::brought::BY;
use crate::manifest::{self, Manifest};

const LEAF: &str = "path:M12 3c4 3 6 6.5 6 10a6 6 0 0 1-12 0C6 9.5 8 6 12 3zM12 21v-8";

fn read(api: &str, icon: Option<&str>, permission: &str, adds: Value) -> Result<Manifest, Refusal> {
    let asked = |id: &str| json!({"id": id, "why": "It needs it.", "required": false});
    let mut said = json!({
        "id": "helpers", "name": "Helpers", "version": "1.0.0", "api": api,
        "description": "Rows.",
        "author": {"name": "Ana", "url": "https://example.com"},
        "repository": "https://example.com/helpers", "license": "MIT", "tisty": ">=1.62.0",
        "platforms": ["windows"], "contributes": adds,
        "permissions": [asked(permission), asked("ui.commands")],
    });
    if let Some(icon) = icon {
        said["icon"] = json!(icon);
    }
    manifest::read(said.to_string().as_bytes())
}

#[test]
fn a_drawing_of_its_own_is_the_line_of_one_path_and_nothing_else() {
    for icon in [
        LEAF,
        "path:m3 3h18v18h-18z",
        "path:M3,3 L21,21",
        "path:M3 3 21 21",
        "path:M18 12a6 6 0 01-12 0",
        "path:M.5.5l-1-1",
        "leaf",
    ] {
        assert!(fits(icon), "{icon}");
    }
    let long = format!("path:M0 0{}", "h1".repeat(LONGEST_DRAWN / 2));
    for icon in [
        "path:",
        "path:M3 3",
        "path:M3 3z",
        "path:h18",
        "path:Mh",
        "path:M3 3h",
        "path:M3 3l5",
        "path:M3,,3h1",
        "path:M3.h1",
        "path:M-h1",
        "path:M3 3h1,",
        "path:M3 3a6 6 0 2 1 4 4",
        "path:M99 99h1",
        "path:M0 0h99999",
        "path: M3 3h18",
        "path:M3 3h1e9",
        "path:M3 3h18\"/><script>",
        "path:M3 3h18\nh2",
        "path:M3 3h١",
        "path:url(#a)",
        "PATH:M3 3h18",
        "M3 3h18",
        "icons/leaf.svg",
        &long,
    ] {
        assert!(!fits(icon), "{icon}");
    }
}

#[test]
fn everything_with_an_icon_takes_a_drawing_and_asks_for_the_minor_that_brought_it() {
    let command = json!([{"id": "go", "title": "Go"}]);
    for (permission, adds) in [
        (
            "ui.bars",
            json!({"commands": command, "bars": [
                {"id": "go", "title": "Go", "where": "doc", "command": "go", "icon": LEAF}
            ]}),
        ),
        (
            "ui.views",
            json!({"views": [{"id": "all", "title": "All", "icon": LEAF, "entry": "all.html"}]}),
        ),
        (
            "ui.trees",
            json!({"trees": [{"id": "rows", "root": "chosen", "sections": [
                {"id": "all", "title": "All", "icon": LEAF}
            ]}]}),
        ),
        (
            "ui.capture",
            json!({"captures": [{
                "id": "note", "title": "Note", "icon": LEAF, "hint": "Write it", "to": "Notes"
            }]}),
        ),
    ] {
        let next = read("1.1.0", None, permission, adds.clone()).unwrap();
        assert_eq!(
            of(&next.contributes).collect::<Vec<_>>(),
            [LEAF],
            "{permission}"
        );
        let first = read("1.0.0", None, permission, adds);
        assert!(
            matches!(first, Err(Refusal::ApiBehind { api, .. }) if api == BY),
            "{permission}"
        );
    }
}

#[test]
fn the_plugin_itself_takes_a_drawing_too() {
    let own = |api: &str, icon: &str| read(api, Some(icon), "ui.views", json!({}));

    assert_eq!(own("1.1.0", LEAF).unwrap().icon.as_deref(), Some(LEAF));
    assert!(own("1.0.0", "leaf").is_ok());
    assert!(matches!(
        own("1.0.0", LEAF),
        Err(Refusal::ApiBehind { api, .. }) if api == BY
    ));
    assert!(matches!(
        own("1.1.0", "path:M3 3"),
        Err(Refusal::BadField("icon"))
    ));
}
