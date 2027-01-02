use std::collections::BTreeSet;
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;
use tauri::Manager;
use tisty_core::api::syncing::mirror::Ways;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::mirror::{
    LONGEST_SHAPED, LONGEST_SHAPED_KEY, MOST_SHAPED, MirrorShape, SHAPED_WITHIN_MS, ShapeInto,
    Shaped, ShapedOne,
};
use tisty_plugin::calls::plain;
use tisty_plugin::calls::things::Fields;
use tisty_plugin::capture::reason;
use tisty_plugin::record::Installed;

use crate::Answer;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::fields_put::with_fields;
use crate::plugins::kept::mirrors::asked::needs;
use crate::plugins::kept::turns::{Turns, Unanswered};
use crate::to_window::{ToShape, ToWindow};

const TO: &str = "main";
// Past what the window gives the page to open and to answer, so its own word on it comes first.
const WITHIN: Duration = Duration::from_secs(60);

/// Why a piece came back with no shape. Its file waits, and the others go on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unshaped {
    /// The plugin is not there, is off, lacks the permission to go that way, or its page closed.
    Shut,
    /// That one is no longer the plugin's to see, and nothing was handed over.
    Withdrawn,
    Late,
    /// The piece, or what came back.
    TooLong,
    /// The plugin does not know what to do with it, and says why.
    Refused(String),
    Failed,
    Empty,
    /// What came back is not what the contract says, and in what.
    Wrong(&'static str),
}

/// How it ended, as the window that runs the page tells it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", tag = "how", content = "said")]
pub enum Ended {
    Shaped(Value),
    Refused(String),
    TooLong,
    Off,
    Slow,
    Failed,
}

#[derive(Default)]
pub struct Shapes(Turns<Ended>);

impl Shapes {
    fn deliver(
        &self,
        may: impl Fn() -> bool,
        plugin: &str,
        veiled: &MirrorShape,
        within: Duration,
        hand: impl FnOnce(ToShape) -> bool,
    ) -> Result<Shaped, Unshaped> {
        if !may() {
            return Err(Unshaped::Shut);
        }
        if veiled.text.chars().count() > LONGEST_SHAPED {
            return Err(Unshaped::TooLong);
        }
        let piece = serde_json::to_value(veiled).map_err(|_| Unshaped::Failed)?;
        let said = self.0.wait(plugin, within, |ticket| {
            hand(ToShape {
                ticket,
                plugin: plugin.to_owned(),
                within: SHAPED_WITHIN_MS,
                piece,
            })
        });
        // Taken back while its page was at it, what it says counts for nothing.
        if !may() {
            return Err(Unshaped::Shut);
        }
        match said {
            Ok(Ended::Shaped(said)) => checked(said, veiled.into),
            Ok(Ended::Refused(why)) => Err(match reason(&why) {
                Some(why) => Unshaped::Refused(why.to_owned()),
                None => Unshaped::Failed,
            }),
            Ok(Ended::TooLong) => Err(Unshaped::TooLong),
            Ok(Ended::Failed) => Err(Unshaped::Failed),
            Ok(Ended::Off) | Err(Unanswered::Away) => Err(Unshaped::Shut),
            Ok(Ended::Slow) | Err(Unanswered::Late) => Err(Unshaped::Late),
        }
    }
}

/// Asks the page of that one plugin for the shape of a piece, whose passwords and keys whoever calls has veiled already.
/// It waits for the page: never on the window's thread, nor with the session in hand, which the page may need to answer.
pub fn ask(
    app: &tauri::AppHandle,
    record: &Installed,
    veiled: &MirrorShape,
) -> Result<Shaped, Unshaped> {
    let approved = app.state::<Approved>();
    let may = || stands(&approved, record, veiled.into);
    let shapes = app.state::<Shapes>();
    shapes.deliver(may, &record.id, veiled, WITHIN, |piece| {
        app.get_webview_window(TO).is_some() && ToWindow::PluginShape(piece).to(app, TO).is_ok()
    })
}

/// Whether it is still open as it was, with what a mirror takes to go that way.
fn stands(approved: &Approved, record: &Installed, into: ShapeInto) -> bool {
    let ways = Ways {
        out: into == ShapeInto::File,
        back: into == ShapeInto::Markdown,
    };
    approved
        .record(&record.id)
        .is_some_and(|now| now.print == record.print && needs(ways).all(|one| holds(&now, one)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Said {
    items: Vec<SaidOne>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaidOne {
    key: SaidKey,
    text: String,
    fields: Fields,
}

// Not an option by itself: left out, it would pass for null.
#[derive(Deserialize)]
struct SaidKey(Option<String>);

fn checked(said: Value, into: ShapeInto) -> Result<Shaped, Unshaped> {
    // A page that forgot to answer is not one with nothing to bring, or that piece would be lost with nobody told.
    if said.is_null() {
        return Err(Unshaped::Wrong("shape"));
    }
    if characters(&said) > LONGEST_SHAPED {
        return Err(Unshaped::TooLong);
    }
    let Said { mut items } = serde_json::from_value(said).map_err(|_| Unshaped::Wrong("shape"))?;
    let blank = |one: &SaidOne| one.text.trim().is_empty() && one.fields.0.is_empty();
    if items.iter().all(blank) {
        return Err(Unshaped::Empty);
    }
    if items.len() > MOST_SHAPED {
        return Err(Unshaped::Wrong("items"));
    }
    // A plugin that cuts by lines gives back the end of each as the file had it.
    let whole = |one: &SaidOne| plain(&one.text.replace("\r\n", "\n"));
    if !items.iter().all(whole) {
        return Err(Unshaped::Wrong("text"));
    }
    match into {
        ShapeInto::Markdown => {
            for one in &mut items {
                one.text = one.text.replace("\r\n", "\n");
            }
            in_markdown(&items)?;
        }
        ShapeInto::File => in_a_file(&items)?,
    }
    let items = items.into_iter().map(|one| ShapedOne {
        key: one.key.0,
        text: one.text,
        fields: one.fields,
    });
    Ok(Shaped {
        items: items.collect(),
    })
}

fn in_markdown(items: &[SaidOne]) -> Result<(), Unshaped> {
    let keys: BTreeSet<Option<&str>> = items.iter().map(|one| one.key.0.as_deref()).collect();
    // With no key the file is only one, so none goes beside it.
    let mixed = keys.contains(&None) && keys.len() > 1;
    if mixed || !keys.into_iter().flatten().all(tells_apart) {
        return Err(Unshaped::Wrong("key"));
    }
    match items
        .iter()
        .all(|one| with_fields(&one.text, &one.fields).is_some())
    {
        true => Ok(()),
        false => Err(Unshaped::Wrong("fields")),
    }
}

fn in_a_file(items: &[SaidOne]) -> Result<(), Unshaped> {
    match items {
        [one] if one.key.0.is_some() => Err(Unshaped::Wrong("key")),
        [one] if !one.fields.0.is_empty() => Err(Unshaped::Wrong("fields")),
        [_] => Ok(()),
        _ => Err(Unshaped::Wrong("items")),
    }
}

// One that had to be mended to be kept could be taken for another.
fn tells_apart(key: &str) -> bool {
    (1..=LONGEST_SHAPED_KEY).contains(&key.chars().count())
        && key.trim() == key
        && !key.contains(char::is_control)
}

fn characters(said: &Value) -> usize {
    match said {
        Value::String(said) => said.chars().count(),
        Value::Array(all) => all.iter().map(characters).sum(),
        Value::Object(all) => all.values().map(characters).sum(),
        _ => 0,
    }
}

#[tauri::command(async)]
pub fn plugin_shaped(
    window: tauri::WebviewWindow,
    shapes: tauri::State<'_, Shapes>,
    plugin: String,
    ticket: String,
    ended: Ended,
) -> Answer<()> {
    crate::plugins::kept::from_window::only(&window, TO)?;
    shapes.0.answered(Some(&plugin), &ticket, ended);
    Ok(())
}

#[cfg(test)]
#[path = "shape_test.rs"]
mod tests;
