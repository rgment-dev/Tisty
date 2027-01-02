//! What the person said of the passwords a plugin reads, for the sheets and reviews of Tisty's that come back to it.

use std::path::Path;

use tauri::Manager;

use crate::plugins::asking::passing::Passing;
pub(crate) use crate::plugins::asking::passing::{asked_in_a_review, kept_of};
use crate::plugins::kept::passing::Toward;

pub(crate) fn let_go(
    app: &tauri::AppHandle,
    private: &Path,
    of: (&str, &str),
    toward: Option<Toward>,
) -> std::io::Result<()> {
    app.state::<Passing>().let_go(private, of, toward)
}
