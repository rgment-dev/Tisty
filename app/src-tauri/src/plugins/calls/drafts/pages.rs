use std::sync::Mutex;

use tauri::{AppHandle, Manager};
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::Refused;

use super::Blocks;
use super::answer::{at_desk, tell};
use crate::Session;
use crate::plugins::Pass;
use crate::plugins::kept::drafts::{AREA, Drafts, Keeping};
use crate::plugins::kept::watches::moved;

/// What a plugin held when Tisty was cut or closed goes where it was going, before any page of it asks.
pub fn before(
    app: &AppHandle,
    key: &str,
    id: &str,
    let_in: impl FnOnce(Method) -> Result<Pass, Refused>,
) {
    let drafts = app.state::<Drafts>();
    drafts.begins(key, || {
        let _asked = crate::UNFINISHED.after();
        let kept = Keeping {
            session: &app.state::<Mutex<Session>>(),
            drafts: &drafts.held,
            saves: &drafts.saves,
            key: key.to_owned(),
        };
        let Ok(left) = kept.left(id) else {
            return false;
        };
        saved_alone(app, let_in, left.iter().map(|one| one.id.as_str()));
        true
    });
}

/// What Tisty saves by itself. A plugin that may save nothing by now keeps it held.
pub fn saved_alone<'i>(
    app: &AppHandle,
    let_in: impl FnOnce(Method) -> Result<Pass, Refused>,
    left: impl Iterator<Item = &'i str>,
) {
    let save = Method::named("drafts.save");
    let Some(pass) = save.and_then(|save| let_in(save).ok()) else {
        return;
    };
    let did = at_desk(app, &pass, ("", None), Blocks::Any, &|| false, |desk| {
        desk.closed(left)
    });
    if did.is_empty() {
        return;
    }
    for one in did {
        tell(app, &pass, None, one);
    }
    moved(app, AREA, Some(pass.id()));
}
