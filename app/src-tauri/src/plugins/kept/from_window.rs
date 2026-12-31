use crate::{Answer, Refusal};

pub(crate) fn only(window: &tauri::WebviewWindow, label: &str) -> Answer<()> {
    match window.label() == label {
        true => Ok(()),
        false => Err(Refusal::of("notAllowed")),
    }
}
