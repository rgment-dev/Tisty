use super::*;

#[cfg(tisty_flag = "plugin_api_next")]
pub fn pass(record: &Installed, call: &str) -> Pass {
    let_in(record.clone(), Method::named(call).unwrap()).unwrap()
}

/// Of a call already let in, whichever it was: for what is judged after the door.
pub fn passing(record: &Installed) -> Pass {
    Pass {
        record: record.clone(),
        method: Method::DocsGet,
        used: Mutex::default(),
        whole: AtomicBool::new(false),
    }
}
