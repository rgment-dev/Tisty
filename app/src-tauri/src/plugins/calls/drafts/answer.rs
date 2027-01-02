use std::sync::Mutex;

use serde_json::Value;
use tauri::{AppHandle, Manager};
use tisty_plugin::calls::Fault;

use super::{Blocks, Desk, Did, pages};
use crate::Session;
use crate::plugins::Pass;
use crate::plugins::asking::called::Called;
use crate::plugins::asking::writing::{self, HandAt};
use crate::plugins::kept::blocks::fenced_of;
use crate::plugins::kept::drafts::{AREA, Drafts, Keeping, key_of, writer};
use crate::plugins::kept::watches::moved;
use crate::viewing::Views;

pub fn answer(called: &Called<'_>) -> Result<Value, Fault> {
    let (app, pass) = (called.app, called.pass);
    pages::before(app, &key_of(&pass.whose()), pass.id(), |save| {
        pass.also(save)
    });
    let open = fenced_of(&app.state::<Views>(), called.label);
    let blocks = open
        .filter(|one| one.plugin == pass.id())
        .map_or(Blocks::None, |one| Blocks::Open(Box::new(one)));
    let from = writer(called.label, called.page);
    let from = (from.as_str(), called.hand);
    let (value, did) = at_desk(app, pass, from, blocks, called.stopped, |desk| {
        desk.answered(called.door.name, called.args)
    })?;
    if let Some(did) = did {
        tell(app, pass, Some(called.label), did);
    }
    if called.door.name != "drafts.get" {
        moved(app, AREA, Some(pass.id()));
    }
    // A window that went meanwhile was told gone before this was held.
    if app.get_webview_window(called.label).is_none() {
        app.state::<Drafts>().window_gone(called.label);
    }
    Ok(value)
}

pub(super) fn at_desk<T>(
    app: &AppHandle,
    pass: &Pass,
    (writer, hand): (&str, Option<&HandAt>),
    blocks: Blocks,
    stopped: &dyn Fn() -> bool,
    run: impl FnOnce(&Desk<'_>) -> T,
) -> T {
    let drafts = app.state::<Drafts>();
    run(&Desk {
        kept: Keeping {
            session: &app.state::<Mutex<Session>>(),
            drafts: &drafts.held,
            saves: &drafts.saves,
            key: key_of(&pass.whose()),
        },
        pass,
        writer,
        hand,
        chosen: &|at| writing::handed(app, pass, Some(at)).chosen,
        stopped,
        blocks,
    })
}

pub(super) fn tell(app: &AppHandle, pass: &Pass, label: Option<&str>, did: Did) {
    match did {
        Did::Written(written) => drop(writing::said(app, pass, written)),
        Did::Put(put) => put.shown(app, label, &app.state::<Views>()),
    }
}
