use std::sync::Mutex;

use tisty_plugin::backing::Backs;

use crate::plugins::running::bundled::backs_at;
use crate::{Answer, Refusal, Session, held};

/// Or another package that comes later under the same name would draw what the person never gave it.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn mermaid_forgotten(session: &Mutex<Session>, id: &str) -> Answer<()> {
    if held(session).config.plugins_mermaid.as_deref() == Some(id) {
        held(session).keep(|config| config.plugins_mermaid = None)?;
    }
    Ok(())
}

/// The person picks which of their plugins draws the mermaid fences, or none to leave them to Diagrams.
#[tauri::command(async)]
pub fn plugin_draws_mermaid(
    id: Option<String>,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    let cache = held(&session).paths.plugins();
    mermaid_chosen(&session, id, &backs_at(&cache))
}

pub(crate) fn mermaid_chosen(
    session: &Mutex<Session>,
    id: Option<String>,
    backs: Backs<'_>,
) -> Answer<()> {
    let cache = held(session).paths.plugins();
    let may = |id: &String| crate::plugins::running::open::may_draw_mermaid(&cache, id, backs);
    if !id.as_ref().is_none_or(may) {
        return Err(Refusal::of("gone"));
    }
    held(session).keep(|config| config.plugins_mermaid = id)
}
