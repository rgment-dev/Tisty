use serde_json::{Value, json};
use tisty_core::Paths;
use tisty_core::Pen;
use tisty_core::event::{Filed, Name, Op};
use tisty_core::model::{DEEPEST, FOLDER_NAME_AT_MOST, FolderId};

use crate::mcp::kept::asked::text;
use crate::mcp::kept::folders::{folder_named, trail};
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::out_of_bounds;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;

pub(in crate::mcp) fn rename_folder(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let (Some(which), Some(name)) = (text(args, "folder"), text(args, "name")) else {
        return Err(Refused::Tool(
            "`rename_folder` takes the `folder` to rename and its new `name`. Nothing changed."
                .into(),
        ));
    };
    let name = tisty_core::text::plainly(name.trim());
    if name.is_empty() || name.contains('/') || name.chars().count() > FOLDER_NAME_AT_MOST {
        return Err(Refused::Tool(format!(
            "a folder's name is a word or two, without `/`, at most {FOLDER_NAME_AT_MOST} \
             characters. Nothing changed."
        )));
    }
    let (state, mut store) = opened(paths)?;
    let id = folder_named(&state, &which)?;
    let was = state.folders[&id].name.clone();
    out_of_bounds::folder_left_out(paths, &state, Some(id), &was)?;
    out_of_bounds::folder_left_out(paths, &state, None, &name)?;
    let parent = state.folders[&id].parent;
    let wanted = tisty_core::text::folded(&name);
    if let Some(twin) = state
        .under(parent)
        .into_iter()
        .filter(|one| one.id != id && state.shows_folder(one.id))
        .find(|one| tisty_core::text::folded(&one.name) == wanted)
    {
        return Err(Refused::Tool(format!(
            "{:?} already names a folder beside it, at {}. Nothing changed.",
            twin.name,
            trail(&state, twin.id)
        )));
    }
    if was == name {
        return Ok(told(
            format!("{was:?} is already called that; nothing changed."),
            json!({ "folder": id.to_string(), "renamed": false }),
        ));
    }
    store
        .write_batch(state.as_seen_here(vec![Op::FolderRename {
            id,
            d: Name { name: name.clone() },
        }]))
        .map_err(hitch)?;
    Ok(told(
        format!("Renamed the folder {was:?} to {name:?}; what it holds stays in it."),
        json!({ "folder": id.to_string(), "was": was, "name": name, "renamed": true }),
    ))
}

pub(in crate::mcp) fn move_folder(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let (Some(which), Some(into)) = (text(args, "name"), args.get("folder")) else {
        return Err(Refused::Tool(
            "`move_folder` takes `name`, the folder to move, and `folder`, the one to put it in \
             (\"\" for the top). Nothing changed."
                .into(),
        ));
    };
    let into = into.as_str().unwrap_or_default().trim().to_string();
    let (state, mut store) = opened(paths)?;
    let id = folder_named(&state, &which)?;
    let name = state.folders[&id].name.clone();
    out_of_bounds::folder_left_out(paths, &state, Some(id), &name)?;
    let under: Option<FolderId> = match into.is_empty() {
        true => None,
        false => Some(folder_named(&state, &into)?),
    };
    out_of_bounds::folder_left_out(paths, &state, under, &name)?;
    if state.folders[&id].parent == under {
        return Ok(told(
            format!("{name:?} is there already; nothing changed."),
            json!({ "folder": id.to_string(), "moved": false }),
        ));
    }
    if let Some(at) = under
        && state.would_swallow(id, at)
    {
        return Err(Refused::Tool(format!(
            "{name:?} cannot go inside itself or a folder within it. Nothing changed."
        )));
    }
    if state.depth(under) + state.tall_under(id) > DEEPEST {
        return Err(Refused::Tool(format!(
            "folders only nest {DEEPEST} deep, and {name:?} with what it holds would go deeper \
             there. Nothing changed."
        )));
    }
    let order = tisty_core::order::last_of(state.under(under).iter().map(|one| one.order.as_str()));
    store
        .write_batch(state.as_seen_here(vec![Op::FolderMove {
            id,
            d: Filed {
                folder: Some(under),
                page_of: None,
                order: Some(order),
            },
        }]))
        .map_err(hitch)?;
    let landed = match under {
        Some(at) => format!("inside {}", trail(&state, at)),
        None => "at the top".to_string(),
    };
    Ok(told(
        format!("Moved the folder {name:?} {landed}, with all it holds."),
        json!({ "folder": id.to_string(), "into": into, "moved": true }),
    ))
}
