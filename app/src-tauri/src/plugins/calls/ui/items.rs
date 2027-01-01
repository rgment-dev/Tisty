//! What a plugin changes of its own entries: whether they show, how they look and the number beside them.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use serde_json::Value;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::fault::InvalidData;
use tisty_plugin::calls::items::{HIGHEST_COUNT, ItemKind, LONGEST_COUNT_LABEL, UiSetItems};
use tisty_plugin::calls::trees::line;
use tisty_plugin::calls::{Change, Fault, Refused, read};
use tisty_plugin::contributes::{Bar, Contributes};
use tisty_plugin::record::Installed;
use tisty_plugin::sheets::{may_show, permission_for};

use crate::plugin_bridge::lacks;
use crate::plugins::kept::approved::approved_manifest;
use crate::plugins::kept::items::{At, Changed, Items};
use crate::to_window::ToWindow;
use crate::viewing::{Shown, Views, shown_in};
use crate::{Session, held};

fn invalid() -> Fault {
    let field = "items".to_owned();
    match serde_json::to_value(InvalidData { field }) {
        Ok(data) => Fault::with(Refused::Invalid, data),
        Err(_) => Refused::Invalid.into(),
    }
}

fn judged(
    record: &Installed,
    adds: &Contributes,
    asked: UiSetItems,
    at: At,
) -> Result<Vec<Changed>, Fault> {
    let mut seen = BTreeSet::new();
    let mut all = Vec::new();
    for one in asked.items {
        let named = (one.kind, one.id.as_str().to_owned());
        let marks = one.disabled.0.is_some() || one.active.0.is_some();
        let bar = (one.kind == ItemKind::Bar)
            .then(|| adds.bars.iter().find(|bar| bar.id == named.1))
            .flatten();
        let in_block = bar.is_some_and(|bar| bar.at == Bar::Block);
        let needs: &[&'static str] = match one.kind {
            ItemKind::View => &["ui.views"],
            ItemKind::Bar if in_block => &["ui.bars", "ui.blocks"],
            ItemKind::Bar => &["ui.bars", "ui.commands"],
            ItemKind::Row => &[permission_for(&record.id, &named.1)],
        };
        if let Some(lacking) = needs.iter().find(|permission| !holds(record, permission)) {
            return Err(lacks::of(record, lacking).into());
        }
        let fits = match one.kind {
            ItemKind::View => {
                let view = adds.views.iter().find(|view| view.id == named.1);
                view.ok_or(Refused::Missing)?;
                !marks
            }
            ItemKind::Row => {
                let sheet = adds.sheets.iter().find(|sheet| sheet.kind == named.1);
                sheet
                    .filter(|sheet| sheet.row.is_some() && may_show(record, &sheet.kind))
                    .ok_or(Refused::Missing)?;
                !marks
            }
            ItemKind::Bar => {
                let bar = bar.ok_or(Refused::Missing)?;
                let words = bar.command.is_none();
                let only_active = one.hidden.0.is_none()
                    && one.disabled.0.is_none()
                    && matches!(one.count, Change::Keep);
                (one.disabled.0 != Some(true) || bar.reason.is_some())
                    && (!words || only_active)
                    && (!in_block || at.is_some())
            }
        };
        let high = matches!(one.count, Change::Set(count) if count > HIGHEST_COUNT);
        let labelled = match &one.count_label {
            Change::Set(label) => {
                one.kind != ItemKind::Bar && line(label.as_str(), LONGEST_COUNT_LABEL)
            }
            Change::Clear => one.kind != ItemKind::Bar,
            Change::Keep => true,
        };
        if !fits || high || !labelled || !seen.insert(named.clone()) {
            return Err(invalid());
        }
        all.push(Changed {
            named,
            change: one,
            in_block,
        });
    }
    Ok(all)
}

fn set(
    items: &Items,
    cache: &Path,
    record: &Installed,
    args: &Value,
    at: At,
    now: Instant,
    stopped: &dyn Fn() -> bool,
) -> Result<bool, Fault> {
    let asked = read::<UiSetItems>(args)?;
    items.paced(&record.id, at, now)?;
    let manifest = approved_manifest(cache, record).ok_or(Refused::Failed)?;
    let changes = judged(record, &manifest.contributes, asked, at)?;
    items.change((&record.id, &record.print), &changes, at, stopped)?;
    Ok(changes.iter().any(|one| !one.in_block))
}

fn block_window(app: &tauri::AppHandle, label: &str, plugin: &str) -> bool {
    use tauri::Manager;
    let views = app.state::<Views>();
    matches!(shown_in(&views, label), Ok(Shown::Block(one)) if one.plugin == plugin)
}

pub fn call(
    app: &tauri::AppHandle,
    window: &str,
    record: &Installed,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    use tauri::Manager;
    let at = block_window(app, window, &record.id).then_some(window);
    let cache = held(&app.state::<Mutex<Session>>()).paths.plugins();
    let in_main = set(
        &app.state::<Items>(),
        &cache,
        record,
        args,
        at,
        Instant::now(),
        stopped,
    )?;
    for label in at.into_iter().chain(in_main.then_some("main")) {
        let _ = ToWindow::PluginItems.to(app, label);
    }
    Ok(Value::Null)
}

#[cfg(test)]
#[path = "items_test.rs"]
pub mod tests;
