use std::sync::Mutex;

use serde_json::Value;
use tisty_plugin::calls::mirror::{MirrorDrop, MirrorList, MirrorPause, MirrorRun, MirrorSet};
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::calls::{Fault, Refused, json, read};
use tisty_plugin::watching::MIRROR;

use super::Called;
use crate::Session;
use crate::answers::agents_switched::{self, LetGo};
use crate::plugins::kept::found::caught_up;

pub(crate) mod allowed;
pub mod answering;
mod asked;
pub mod clashes;
mod dropping;
pub(crate) mod foreseen;
pub mod forming;
pub mod found;
pub mod here;
pub mod in_settings;
pub mod kept;
pub mod keys;
pub mod leaving;
pub mod leeway;
pub(crate) mod list;
mod naming;
pub mod pausing;
pub mod placed_still;
pub mod placing;
pub mod removing;
mod running;
pub mod setting;
pub mod shape;
pub(crate) mod staying;
pub(crate) mod titled;
pub mod unborn;
pub mod undoing;
pub mod yeses;

pub(crate) use asked::needs;

pub fn answer(asked: &Called<'_>) -> Result<Value, Fault> {
    use tauri::Manager;
    let session = asked.app.state::<Mutex<Session>>();
    if crate::plugins::kept::mirrors::waking::goes_over_first(asked.app, asked.pass) {
        return Err(Refused::Busy.into());
    }
    match asked.door.name {
        // What the person is shown: the window asks them with it, and the plugin is told only what came of it.
        "mirror.set" => {
            let args = read::<MirrorSet>(asked.args)?;
            caught_up(&session)?;
            let setting = asked.app.state::<setting::Setting>();
            let (plugin, window) = (asked.pass, asked.label);
            let tries = &setting::on_this_one;
            let shown = setting::ask(&session, &setting, plugin, window, args, tries)?;
            Ok(json(&shown)?)
        }
        "mirror.list" => {
            let args = read::<MirrorList>(asked.args)?;
            caught_up(&session)?;
            Ok(json(&list::list(&session, asked.pass, args)?)?)
        }
        // Shown to the person too, and the plugin hears only how it ended.
        "mirror.drop" => {
            let args = read::<MirrorDrop>(asked.args)?;
            caught_up(&session)?;
            let undoing = asked.app.state::<undoing::Undoing>();
            let (plugin, window) = (asked.pass, asked.label);
            let looks = &undoing::on_this_one;
            let shown = undoing::ask(
                &session,
                &undoing,
                plugin,
                (window, pausing::Who::Plugin),
                &args,
                looks,
            )?;
            Ok(json(&shown)?)
        }
        "mirror.run" => {
            let args = read::<MirrorRun>(asked.args)?;
            caught_up(&session)?;
            let goes = || {
                crate::plugins::kept::mirrors::waking::now(
                    asked.app,
                    asked.pass.id(),
                    asked.stopped,
                )
            };
            Ok(json(&running::run(&session, asked.pass, &args, &goes)?)?)
        }
        "mirror.pause" => {
            let args = read::<MirrorPause>(asked.args)?;
            caught_up(&session)?;
            let mirror = args.mirror.0.as_ref().map(|one| one.as_str());
            let place = args.place.0.as_ref().map(|one| one.as_str());
            let (id, let_go) = (asked.pass.id(), LetGo { mirror, place });
            let off = !args.paused
                && agents_switched::off_by_switch(&session, id, &let_go)
                    .map_err(|_| Refused::Failed)?;
            if off {
                return Ok(json(&settled(Outcome::Waiting))?);
            }
            let answer = pausing::pause(&session, asked.pass, &args, pausing::Who::Plugin)?;
            super::live::moved(asked.app, MIRROR, Some(id));
            crate::plugins::kept::mirrors::waking::noted(asked.app);
            Ok(json(&settled(answer))?)
        }
        _ => Err(Refused::Unknown.into()),
    }
}

fn settled(answer: Outcome) -> Settled {
    Settled {
        answer,
        things: Vec::new(),
        print: None,
        review: None,
    }
}

#[cfg(test)]
#[path = "mirror_test.rs"]
mod tests;
