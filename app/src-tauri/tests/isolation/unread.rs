// What Tisty lends a plugin's page to show: the page must not get at it by any road that reads the plugin's own files.

use std::path::Path;

use serde_json::{Value, json};

use crate::plugins::running::frame::Live;
use crate::plugins::running::media::Shown;

const SEEN: &[u8] = include_bytes!("page/seen.png");
const FILM: &[u8] = include_bytes!("page/seen.webm");
const WORDS: &[u8] = include_bytes!("page/words.js");
const SHEET: &[u8] = include_bytes!("page/sheet.css");

/// The same bytes twice: in the package of `plugin`, and lent to it from outside. `films` where a page plays them itself.
pub fn lay(live: &Live, plugin: &str, at: &Path, films: bool) {
    let own = at.join(plugin);
    for (name, bytes) in [
        ("seen.png", SEEN),
        ("seen.webm", FILM),
        ("words.js", WORDS),
        ("sheet.css", SHEET),
    ] {
        std::fs::write(own.join(name), bytes).unwrap();
    }
    let lent = |name: &str, bytes: &[u8]| {
        let file = at.join(name);
        std::fs::write(&file, bytes).unwrap();
        let ticket = live.plays(plugin, Shown::new(file, at)).unwrap();
        format!("/@media/{plugin}/{ticket}")
    };
    let told = json!({
        "picture": lent("photo.png", SEEN),
        "words": lent("words.png", WORDS),
        "sheet": lent("sheet.png", SHEET),
        "film": films.then(|| lent("walk.webm", FILM)),
    });
    std::fs::write(own.join("unread.json"), told.to_string()).unwrap();
}

/// Each road reads what is the plugin's own, or its silence before what is lent would prove nothing.
pub fn held(report: &Value, films: bool) {
    let seen = &report["frames"]["plugin-packaged"]["unread"];
    let mut shown = vec!["picture"];
    let mut roads = vec![
        "canvas", "bitmap", "webgl", "fetch", "request", "script", "module", "imported", "sheet",
        "nested",
    ];
    if films {
        shown.push("film");
        roads.extend(["filmCanvas", "filmStream"]);
    }
    for one in shown {
        assert_eq!(
            seen["shown"][one], "ok \"shown\"",
            "the page never showed the {one} it was lent, so not reading it proves nothing: {seen}"
        );
    }
    let said = |whose: &str, road: &str| {
        seen[whose][road]
            .as_str()
            .unwrap_or("never tried")
            .to_owned()
    };
    for road in roads {
        let own = said("own", road);
        assert!(
            own.starts_with("ok ") || (road == "webgl" && own == "refused absent"),
            "{road} no longer reads even the plugin's own file: {seen}"
        );
        assert!(
            said("lent", road).starts_with("refused"),
            "a plugin's page read by {road} what it was only lent to show: {seen}"
        );
    }
    for road in ["asked", "opaque"] {
        assert!(
            said("lent", road).starts_with("refused"),
            "a plugin's page read by {road} what it was only lent to show: {seen}"
        );
    }
}
