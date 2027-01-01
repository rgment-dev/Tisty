//! The rows a plugin puts in a tree of its own.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde_json::Value;
use tisty_core::State;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::trees::{MOST_IN_A_SECOND, TreeShow, fits};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::stands::Stands;

use crate::plugins::Pass;
use crate::plugins::kept::folders::Given;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::promised;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::trees::asked;
use crate::plugins::kept::trees::{Shown, Sight, Spot, Trees, keep};
use crate::to_window::ToWindow;
use crate::{Session, held};

const FOLDER: &str = "folder";

struct Here<'a> {
    cache: &'a Path,
    private: &'a Path,
    state: &'a State,
}

fn show(
    trees: &Trees,
    here: &Here<'_>,
    pass: &Pass,
    args: &Value,
    now: Instant,
    stopped: &dyn Fn() -> bool,
) -> Result<bool, Fault> {
    let given = Given::read(here.state, here.private, here.cache);
    // As many for each folder as for the one of the agents, or a plugin with several could not say them all at once.
    let places = given.all().filter(|(_, whose)| *whose == pass.id()).count();
    trees.paced(pass.id(), MOST_IN_A_SECOND * places.max(1), now)?;
    let asked = TreeShow::read(args)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    promised::taken(pass.speaks_next(), Method::TreeShow, args)?;
    let manifest = pass.package().manifest(here.cache).ok_or(Refused::Failed)?;
    let mut all = manifest.contributes.trees.iter();
    let tree = all
        .find(|one| one.id == asked.tree.as_str())
        .ok_or(Refused::Missing)?;
    fits(tree, &asked.rows)?;
    let spot = match (tree.root, asked.folder()) {
        (Stands::Agents, None) => Spot::Agents,
        // Whether it was given to another, is out of reach or is nowhere is all one to the plugin.
        (Stands::Chosen, Some(folder)) => given
            .is_of(folder, pass.id())
            .then_some(Spot::Given(folder, &given))
            .filter(|_| pass.sees_folder(here.state, folder))
            .ok_or(Refused::Missing)?,
        _ => return Err(Fault::invalid(FOLDER)),
    };
    let sight = Sight {
        state: here.state,
        plugin: pass.id(),
        spot,
        docs: &|kept| pass.reads(here.state, kept),
        folders: &|id| pass.sees_folder(here.state, id),
    };
    #[cfg(tisty_flag = "plugin_api_next")]
    asked::fits(&asked.rows)?;
    let rows = sight.within(asked.rows);
    let shown = Shown {
        root: tree.root,
        marks: sight.marks(&rows),
        #[cfg(tisty_flag = "plugin_api_next")]
        asked: asked::any(&rows).then(|| rows.clone()),
        #[cfg(tisty_flag = "plugin_api_next")]
        rows: asked::without(rows),
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        rows,
    };
    let place = (tree.id.as_str(), spot.folder());
    Ok(keep(
        here.private,
        (pass.id(), pass.print()),
        place,
        shown,
        stopped,
    )?)
}

pub fn call(
    app: &tauri::AppHandle,
    pass: &Pass,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    use tauri::Manager;
    let (state, paths) = {
        let session = app.state::<Mutex<Session>>();
        let now = held(&session);
        (Arc::clone(&now.state), now.paths.clone())
    };
    let here = Here {
        cache: &paths.plugins(),
        private: &paths.private(),
        state: &state,
    };
    let trees = app.state::<Trees>();
    if show(&trees, &here, pass, args, Instant::now(), stopped)? {
        let _ = ToWindow::PluginTrees.to(app, "main");
    }
    Ok(Value::Null)
}

#[cfg(test)]
#[path = "trees_test.rs"]
mod tests;
