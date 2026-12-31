use serde_json::{Value, json};

use super::super::{compacting, task_pages, versions};
use super::replacing::over_again;
use super::task_page_notes::notes_put_back;
use crate::mcp::documents::echoed::by_how_much;
use crate::mcp::documents::ideas;
use crate::mcp::kept::asked::text;
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::when;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::{mistaken, out_of_bounds};
use tisty_core::api::documents::attach;
use tisty_core::api::documents::docs;
use tisty_core::api::documents::history;
use tisty_core::api::tasks::assistant_notes;
use tisty_core::api::tasks::task_docs;
use tisty_core::{Op, Paths, Pen, Store};

/// Every write keeps what the document said before it, and until now nothing could reach it.
/// Restoring keeps the body it replaces in turn, so this undoes itself when it was the wrong call.
pub(in crate::mcp) fn restore_doc(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let Some(which) = text(args, "doc") else {
        return Err(Refused::Tool(
            "going back needs the `doc` name of the document to put back.".into(),
        ));
    };
    let (which, a_task_s) = compacting::page_to_restore(paths, &which)?;
    let version = text(args, "version");
    if version.is_none()
        && a_task_s
        && let Some(slot) = docs::read_notes_before(paths.data(), &which)
        && let Ok(now) = docs::read(&paths.docs(), &which)
        && let Some(body) = assistant_notes::swapped(&now, &slot.after, &slot.before)
        && !versions::undoes_a_going_back(paths, &which, &now)
            .is_some_and(|back| compacting::only_the_notes(&now, &back.body).is_ok())
    {
        return notes_put_back(paths, &which, &slot, &now, &body);
    }
    let (state, mut store) = opened(paths)?;
    let kept = match a_task_s {
        true => state.docs.values().find(|one| one.file == which),
        false => mistaken::named_document(&state, &which),
    };
    let Some(kept) = kept else {
        return Err(Refused::Missing(mistaken::no_document_called(
            &state, &which,
        )));
    };
    out_of_bounds::left_out(paths, &state, kept)?;
    versions::past_in_reach(paths, &state, kept)?;
    let named = doc_named(&state, &which);
    let past = match &version {
        Some(asked) => Some(versions::kept_here(paths, &state, &store, kept, asked)?),
        None => None,
    };
    let (was, left) = match &past {
        Some(one) => (one.body.clone(), None),
        None => match history::back(paths.data(), &which) {
            Some(history::Before { body, left }) => (body, left),
            None => {
                return Err(Refused::Tool(format!(
                    "nothing is kept beside {named} to go back to. Only a write that replaced a \
                     body is held, and adding to the end — `doc_edit` (`mode: \"append\"`), or a \
                     file kept with `file_transfer` (`action: \"attach\"`) — replaces nothing."
                )));
            }
        },
    };
    let now = docs::read(&paths.docs(), &which).map_err(hitch)?;
    // Going back keeps the task the document goes with today.
    let was = match a_task_s {
        true => was,
        false => task_docs::with_task_kept(&now, &was),
    };
    let toggling = past.is_none() && versions::undoes_a_going_back(paths, &which, &now).is_some();
    if a_task_s {
        compacting::only_the_notes(&now, &was).map_err(|refused| match (&past, toggling) {
            (Some(_), _) => Refused::Tool(format!(
                "going back by a task's id reaches only the assistant's notes, and that \
                     version differs elsewhere too — its steps, or the person's words. Nothing \
                     was changed. To take the whole page back, steps and all, send its own name, \
                     `{which}`, as `doc`."
            )),
            (None, true) => Refused::Tool(format!(
                "the page was last moved between two of its versions whole, steps and all, by \
                     its own name, and a task's id reaches only the assistant's notes. Nothing \
                     was changed. Move it back and forth by that name: `doc_edit` (`mode: \
                     \"restore\"`) with `{which}` as `doc`."
            )),
            (None, false) => refused,
        })?;
    }
    if docs::unchanged(&now, &was) {
        return Err(Refused::Tool(match &past {
            Some(one) => format!(
                "{named} already says what version {} says, so there is nothing to go back to.",
                one.short()
            ),
            None => format!(
                "{named} already says what is kept beside it, so there is nothing to go back to."
            ),
        }));
    }
    if past.is_some() {
        compacting::not_while_awaiting(&state, kept)?;
    }
    // Adding to the end keeps nothing, and neither does the window's own save. Either one leaves
    // the kept body further back than one step, and putting it back would take their writing too.
    let print = attach::printed(now.as_bytes());
    let more = past.is_none() && left.as_deref() != Some(print.as_str());
    let asked = args
        .get("even_if_more")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if more && !asked {
        return Err(Refused::Tool(format!(
            "{named} has been written since the body kept beside it was set aside, so going \
             back would undo that writing as well and not only the one write. Nothing was \
             changed. Read it and edit the part that is wrong instead — or send \
             `even_if_more` to go back over all of it, which is itself kept and can be undone \
             the same way."
        )));
    }

    ideas::brings_back_no_idea(&state, &which, &now, &was)?;
    let mut said = over_again(
        paths,
        &json!({ "print": print }),
        &state,
        &mut store,
        &which,
        &was,
    )?;
    if let Some(one) = &past {
        let whole = docs::read(&paths.docs(), &which).unwrap_or_default();
        if now == whole {
            return Err(Refused::Tool(format!(
                "{named} already says what version {} says, with the lines naming its pages, so \
                 nothing was changed.",
                one.short()
            )));
        }
        if task_pages::page_named("doc_edit", args).is_none() {
            versions::went_back(paths, &which, &now, &whole);
        }
    }
    if kept
        .compacted
        .as_ref()
        .is_some_and(|one| one.undone_by(&now, &was))
        && let Err(e) = store.write_one(Op::DocUncompacted { id: kept.id })
    {
        tisty_core::witness::warn(
            tisty_core::witness::channel::DOOR,
            "a document went back past its compaction but the mark stayed",
            &[("code", tisty_core::witness::Fact::Code(e.coded()))],
        );
    }
    if past.is_none()
        && !toggling
        && kept.compacted.is_none()
        && let Some(mark) = compaction_put_back(&store, kept.id, &was)
        && let Err(e) = store.write_one(mark)
    {
        tisty_core::witness::warn(
            tisty_core::witness::channel::DOOR,
            "a compaction came back but its mark could not be kept",
            &[("code", tisty_core::witness::Fact::Code(e.coded()))],
        );
    }
    if more {
        if let Some(text) = said["content"][0]["text"].as_str() {
            said["content"][0]["text"] = json!(format!(
                "{text} That went back over writing done since, which was what `even_if_more` \
                 asked for: what it wrote over is kept in turn, so calling this again puts it \
                 back."
            ));
        }
        said["structuredContent"]["over_more_than_one_write"] = json!(true);
    }
    if let Some(one) = &past {
        let went = " It went back over everything written since: what it wrote over is kept in \
                    turn, so `doc_edit` (`mode: \"restore\"`) without `version` puts it back.";
        for at in ["/content/0/text", "/structuredContent/said"] {
            if let Some(Value::String(text)) = said.pointer_mut(at) {
                text.push_str(went);
            }
        }
        let mut back_to = serde_json::Map::new();
        one.row.told_into(&mut back_to);
        said["structuredContent"]["went_back_to"] = Value::Object(back_to);
    }
    let whole = docs::read(&paths.docs(), &which).unwrap_or_default();
    let undone = versions::writes_oldest_first(&state, &store, kept.id)
        .into_iter()
        .rev()
        .find(|one| one.print.as_deref() == Some(print.as_str()));
    let write = match &undone {
        Some(one) => format!(
            "{} of {}",
            match &one.by_another {
                Some(by) => format!("the write by {by}"),
                None => "your write".to_string(),
            },
            when(one.at)
        ),
        None => "its last write".to_string(),
    };
    let opening = match (&past, toggling) {
        (Some(one), _) => format!("Went back to version {} of {named}", one.short()),
        (None, true) => {
            format!("Went back to what {named} said before {write}, itself a going back")
        }
        (None, false) => format!("Went back to what {named} said before {write}"),
    };
    went_back_said(
        &mut said,
        &format!("{opening}, {}.", by_how_much(&now, &whole)),
    );
    if past.is_none() {
        said["structuredContent"]["undid"] = json!({
            "by": undone.as_ref().map(|one| one.by_another.clone().unwrap_or_else(|| "you".into())),
            "written": undone.as_ref().map(|one| when(one.at)),
        });
    }
    Ok(said)
}

// What over_again says first is that it wrote the body again, which tells nothing of where it went.
fn went_back_said(said: &mut Value, opening: &str) {
    for at in ["/content/0/text", "/structuredContent/said"] {
        if let Some(Value::String(text)) = said.pointer_mut(at)
            && let Some((_, rest)) = text.split_once(" again, whole.")
        {
            *text = format!("{opening}{rest}");
        }
    }
}

// Going back over an undone compaction brings it back to wait for the person, unless they kept it.
fn compaction_put_back(store: &Store, id: tisty_core::model::DocId, body: &str) -> Option<Op> {
    let print = attach::printed(body.as_bytes());
    let mut last = None;
    let mut written_since = false;
    let mut kept = false;
    for one in store.read_all().ok()? {
        match one.op {
            Op::DocCompacted {
                id: was,
                print,
                before,
            } if was == id => {
                last = Some((print, before));
                written_since = false;
                kept = false;
            }
            Op::DocSaid { id: was, d } if was == id => {
                written_since |= last.as_ref().is_some_and(|(at, _)| d.print != *at);
            }
            Op::DocUncompacted { id: was } if was == id => kept |= !written_since,
            _ => {}
        }
    }
    let (at, before) = last.filter(|_| !kept)?;
    (at.as_deref() == Some(print.as_str())).then_some(Op::DocCompacted {
        id,
        print: at,
        before,
    })
}
