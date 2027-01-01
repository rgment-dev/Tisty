use serde_json::{Value, json};
use tisty_plugin::record::Installed;

use super::*;

pub fn key(window: &str, plugin: &str, watch: &str) -> Key {
    Key {
        window: window.to_owned(),
        plugin: plugin.to_owned(),
        watch: watch.to_owned(),
    }
}

pub fn watch(grows: bool) -> Watch {
    Watch {
        method: Method::TasksList,
        args: json!({}),
        grows,
        heard: Mutex::default(),
    }
}

pub fn holding(granted: &[&str]) -> Installed {
    let held: Vec<Value> = granted
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = json!({
        "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.0.0",
        "print": "abc", "provenance": "loose", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}
