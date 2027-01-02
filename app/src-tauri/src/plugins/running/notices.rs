//! What a mirror tells by itself, and what a press on a notice does.

use std::sync::Mutex;
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tisty_core::api::syncing::linked::printed;
use tisty_plugin::calls::Refused;
use tisty_plugin::record::Installed;

use crate::platform::{Current, Notice, Notices};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::mirrors::waking::Heard;
use crate::plugins::kept::notices::{
    self as kept, APART, Leads, Opens, heading, lacking_now, leads, noted, unasked, unnoted, whose,
};
use crate::to_window::ToWindow;
use crate::{Session, held, native};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pressed {
    pub plugin: String,
    pub open: Option<Opens>,
}

/// One notice of Tisty's about what a mirror did by itself, held to the same measure as those of a plugin.
pub fn of_a_mirror(
    app: &AppHandle,
    plugin: &str,
    mirror: &str,
    text: impl FnOnce(&str) -> String,
) -> Heard {
    if let Some(lacks) = lacking_now(app) {
        if !unasked(lacks) {
            return Heard::Done;
        }
        Current.ask();
        return Heard::Later(None);
    }
    let Some(record) = app.state::<Approved>().record(plugin) else {
        return Heard::Done;
    };
    let lang = native::lang(
        held(&app.state::<Mutex<Session>>())
            .config
            .locale
            .as_deref(),
    );
    told_of(&record, mirror, Instant::now(), (lang, text), |notice| {
        Current.show(notice)
    })
}

fn told_of(
    record: &Installed,
    mirror: &str,
    now: Instant,
    (lang, text): (&str, impl FnOnce(&str) -> String),
    show: impl FnOnce(&Notice) -> bool,
) -> Heard {
    let key = key_of(&record.id, mirror);
    let leads = Leads::Mirror {
        plugin: record.id.clone(),
        mirror: mirror.to_owned(),
    };
    let (id, before) = match noted(&key, leads, now, crate::today()) {
        Ok(one) => one,
        Err(Refused::Busy) => return Heard::Later(Some(APART)),
        Err(_) => return Heard::Later(None),
    };
    let notice = Notice {
        id: id.to_string(),
        plugin: key,
        heading: heading(lang, &record.name),
        text: text(lang),
    };
    if !show(&notice) {
        unnoted(&notice.plugin, before);
        return Heard::Later(None);
    }
    Heard::Done
}

// Windows takes no more than 64 characters to tell one notice from another, and no plugin has a colon in its name.
fn key_of(plugin: &str, mirror: &str) -> String {
    let print = printed(format!("{plugin}/{mirror}").as_bytes());
    format!("mirror:{}", &print[..32])
}

pub fn pressed(app: &AppHandle, plugin: &str) {
    let open = match leads(plugin) {
        Some(Leads::Plugin(open)) => open,
        None => None,
        Some(Leads::Mirror { plugin, mirror }) => {
            return super::setup::at_mirror(app, plugin, mirror);
        }
    };
    crate::tray::surface(app);
    let pressed = Pressed {
        plugin: plugin.to_owned(),
        open,
    };
    let _ = ToWindow::PluginNotice(pressed).to(app, "main");
}

pub fn told(app: &AppHandle, argv: &[String]) -> bool {
    let Some(plugin) = argv.iter().skip(1).find_map(|one| whose(one)) else {
        return false;
    };
    pressed(app, &plugin);
    true
}

pub fn gone() {
    let plugins = kept::told();
    if !plugins.is_empty() {
        Current.withdraw(&plugins);
    }
}

#[cfg(test)]
#[path = "notices_test.rs"]
mod tests;
