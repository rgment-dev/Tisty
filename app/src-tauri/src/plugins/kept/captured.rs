use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;

/// By plugin, the last words the person captured for it and not seen written yet.
#[derive(Clone, Default)]
pub struct Captured(Arc<Mutex<HashMap<String, String>>>);

impl Captured {
    fn now(&self) -> MutexGuard<'_, HashMap<String, String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn handed(&self, plugin: &str, text: &str) {
        self.now().insert(plugin.to_owned(), text.to_owned());
    }

    pub fn last(&self, plugin: &str) -> Option<String> {
        self.now().get(plugin).cloned()
    }

    /// Those words count once: with them written, the same ones again are the plugin's.
    pub fn written(&self, plugin: &str, args: &Value) {
        let mut last = self.now();
        let said = args.get("text").and_then(Value::as_str);
        if last.get(plugin).map(|one| one.trim()) == said.map(str::trim) {
            last.remove(plugin);
        }
    }
}
