use std::sync::Mutex;

use serde_json::{Value, json};
use tauri::Manager;
use tisty_core::Paths;
use tisty_core::api::sharing::veiled::VeilKey;
use tisty_core::api::syncing::aside::Aside;
use tisty_core::api::syncing::pieces::{Kind, Piece};
use tisty_core::event::Whose;
use tisty_plugin::calls::mirror::aside::{
    AsideCard, AsideKind, AsidePart, FilesForgetAside, FilesListAside, FilesPutBack, FilesSetAside,
};
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Listed, Refused, json as said, read};
use tisty_plugin::watching::FILES;

use crate::Session;
use crate::plugins::asking::aside::{Shown, Wish, asks};
use crate::plugins::asking::called::Called;
use crate::plugins::kept::placed;
use crate::plugins::kept::placed::reading::covered_as_read;
use crate::plugins::kept::set_aside::{Now, all_of, inside_of, one_of, thing};
use crate::plugins::kept::watches::moved;

/// How many letters one page of what is set aside says, so that the window can take it.
const PAGE: usize = 1_000_000;
const MOST_ON_A_PAGE: usize = 50;

pub fn answer(asked: &Called<'_>) -> Result<Value, Fault> {
    let session = asked.app.state::<Mutex<Session>>();
    let now = Now::of(&session);
    match asked.door.name {
        "files.setAside" => {
            let args = read::<FilesSetAside>(asked.args)?;
            let (place, inside) = place_of(&args.of)?;
            let wish = Wish::Out {
                piece: piece_of(&args.part),
                says: args.says.as_str().to_owned(),
            };
            Ok(said(&asks(asked, &now, wish, (place, inside))?)?)
        }
        "files.putBack" => {
            let args = read::<FilesPutBack>(asked.args)?;
            let wish = |id| Wish::Back { id };
            let shown = of_one(asked, &now, args.aside.as_str(), wish)?;
            if shown.done.is_some() {
                moved(asked.app, FILES, Some(asked.pass.id()));
            }
            Ok(said(&shown)?)
        }
        "files.forgetAside" => {
            let args = read::<FilesForgetAside>(asked.args)?;
            let wish = |id| Wish::Forget { id };
            Ok(said(&of_one(asked, &now, args.aside.as_str(), wish)?)?)
        }
        "files.listAside" => {
            let args = read::<FilesListAside>(asked.args)?;
            let after = args.after.0.as_ref().map(|one| one.as_str());
            let reads = |place: &str| {
                let needs = |id| asked.pass.needs(id);
                let whose = (asked.pass.id(), &needs as placed::Needs<'_>);
                placed::to_read(asked.app, asked.label, whose, place).is_ok()
            };
            Ok(said(&list(
                &now.paths,
                &asked.pass.whose(),
                after,
                &reads,
            )?)?)
        }
        _ => Err(Refused::Unknown.into()),
    }
}

fn of_one(
    asked: &Called<'_>,
    now: &Now,
    id: &str,
    wish: impl FnOnce(String) -> Wish,
) -> Result<Shown, Fault> {
    let one = one_of(&now.paths, &asked.pass.whose(), id)?;
    let inside = inside_of(&one).ok_or(Refused::Missing)?;
    asks(asked, now, wish(one.id), (&one.place, &inside))
}

fn place_of(of: &Thing) -> Result<(&str, &str), Refused> {
    match of {
        Thing::Place {
            place,
            file: Some(file),
            version: None,
        } => Ok((place.as_str(), file.as_str())),
        _ => Err(Refused::Unfit),
    }
}

fn piece_of(part: &AsidePart) -> Piece {
    Piece {
        kind: match part.kind {
            AsideKind::Line => Kind::Line,
            AsideKind::Item => Kind::Item,
        },
        at: part.at.as_str().to_owned(),
    }
}

fn list(
    paths: &Paths,
    by: &Whose,
    after: Option<&str>,
    reads: &dyn Fn(&str) -> bool,
) -> Result<Listed<AsideCard>, Refused> {
    let mut left = all_of(&paths.asides(), by)?;
    // By the name and not by the place in the list: some may have gone back meanwhile.
    left.retain(|one| after.is_none_or(|after| one.id.as_str() > after));
    let key = VeilKey::here(&paths.private()).map_err(|_| Refused::Failed)?;
    let (mut items, mut long) = (Vec::new(), 0);
    let mut last: Option<String> = None;
    for one in left {
        let Some(card) = card(&key, &one, reads) else {
            continue;
        };
        let more = card.says.as_ref().map_or(0, String::len);
        if !items.is_empty() && (long + more > PAGE || items.len() >= MOST_ON_A_PAGE) {
            return Ok(Listed { items, next: last });
        }
        long += more;
        last = Some(one.id);
        items.push(card);
    }
    Ok(Listed { items, next: None })
}

fn card(key: &VeilKey, one: &Aside, reads: &dyn Fn(&str) -> bool) -> Option<AsideCard> {
    let inside = inside_of(one)?;
    let of = thing(&one.place, &inside).ok()?;
    let says = reads(&one.place).then(|| {
        one.covered(|text| covered_as_read(key, (&one.whose.plugin, &one.place, &inside), text))
    });
    let kind = match one.piece.kind {
        Kind::Line => "line",
        _ => "item",
    };
    Some(AsideCard {
        aside: one.id.clone(),
        of,
        part: serde_json::from_value(json!({ "kind": kind, "at": one.piece.at })).ok()?,
        says: says.flatten(),
        aside_at: one.when.to_string(),
        // The window says it, in the person's language.
        aside_said: String::new(),
    })
}

#[cfg(test)]
#[path = "aside_test.rs"]
mod tests;
