use std::collections::BTreeSet;

use ulid::Ulid;

use crate::event::{Event, Look, Op};
use crate::model::a_first_list_named;
use crate::state::State;
use crate::untouched::{GUIDE_HUE, GUIDE_ICON, guide_folders};

fn worn(icon: &str, hue: &str) -> Look {
    Look {
        icon: Some(Some(icon.to_string())),
        color: Some(Some(hue.to_string())),
    }
}

fn looked_at(events: &[Event]) -> BTreeSet<Ulid> {
    events
        .iter()
        .filter_map(|event| match &event.op {
            Op::ListLook { id, d } if d.color.is_some() => Some(*id),
            Op::FolderLook { id, .. } => Some(*id),
            _ => None,
        })
        .collect()
}

pub fn dressed(state: &State, events: &[Event]) -> Vec<Op> {
    let looked = looked_at(events);
    let lists = state
        .lists
        .values()
        .filter(|one| one.color.is_none() && !looked.contains(&one.id))
        .filter_map(|one| {
            a_first_list_named(&one.name)
                .filter(|(icon, _)| one.icon.as_deref() == Some(*icon))
                .map(|(icon, hue)| Op::ListLook {
                    id: one.id,
                    d: worn(icon, hue),
                })
        });
    let folders = state
        .folders
        .values()
        .filter(|one| {
            one.parent.is_none()
                && one.icon.is_none()
                && one.color.is_none()
                && !looked.contains(&one.id)
                && guide_folders().contains(&one.name.as_str())
        })
        .map(|one| Op::FolderLook {
            id: one.id,
            d: worn(GUIDE_ICON, GUIDE_HUE),
        });
    lists.chain(folders).collect()
}

#[cfg(test)]
#[path = "dressing_test.rs"]
mod tests;
