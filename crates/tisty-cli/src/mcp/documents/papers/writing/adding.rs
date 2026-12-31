use serde_json::{Value, json};

use super::super::{compacting, named_anew, put_away};
use super::own_words::{keeps, not_spoken};
use super::passages::under_a_heading;
use super::secret_warning::{warned, warned_into};
use crate::mcp::documents::echoed::{by_how_much, with_echo};
use crate::mcp::documents::loose::{named_twice, twice_words};
use crate::mcp::documents::named::{link_for_the_person, written_name, written_title};
use crate::mcp::documents::told::{UNSETTLED, retold};
use crate::mcp::documents::wrapped::wrapped;
use crate::mcp::documents::{diary, guards, ideas};
use crate::mcp::kept::asked::text;
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::doc_placed::for_the_person;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::mistaken::no_document_called;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::grew;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use crate::mcp::kept::{
    asked, mistaken, naming_tasks, out_of_bounds, page_notes, sights, store_opened,
};
use tisty_core::Paths;
use tisty_core::api::documents::attach;
use tisty_core::api::documents::docs;

pub(in crate::mcp) fn append_doc(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let Some(which) = text(args, "doc") else {
        return Err(Refused::Tool(
            "adding to a document needs its `doc` name.".into(),
        ));
    };
    let Some(body) = asked::body(args, "body") else {
        return Err(Refused::Tool("adding needs `content` to add.".into()));
    };
    let said = body;
    let body = tisty_core::speaking::turned(&said);
    let (state, mut store) = opened(paths)?;
    if let Some(task) = naming_tasks::task_named(&state, &which) {
        keeps(&body)?;
        let under = text(args, "under");
        let replace = args
            .get("replace")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let noted = page_notes::noted_on_page(
            paths,
            &state,
            &mut store,
            task,
            &body,
            under.as_deref(),
            (replace, text(args, "print").as_deref()),
        )?;
        let filed = ideas::filed_off(paths, &state, &mut store, &said, &which);
        return Ok(ideas::filed_too(noted, filed));
    }
    if args.get("replace").and_then(Value::as_bool) == Some(true) {
        return Err(Refused::Tool(
            "`digest_task_notes` writes the assistant's notes on a task's page again, so it needs \
             a task's id in `doc`. A document's passage is changed with `doc_edit` (`mode: \"patch\"`)."
                .into(),
        ));
    }
    if sights::reserved(&which)
        && mistaken::named_document(&state, &which).is_none()
        && ideas::sheet(paths, &state).is_none()
    {
        drop(store);
        return ideas::jotted_on_a_new_sheet(paths, args, &said);
    }
    let Some(kept) = mistaken::named_document(&state, &which) else {
        return Err(Refused::Tool(no_document_called(&state, &which)));
    };
    out_of_bounds::left_out(paths, &state, kept)?;
    let named = doc_named(&state, &which);
    if (state.held_away(kept) || state.shut(kept.id)) && diary::in_the_diary(paths, &state, &which)
    {
        return Err(diary::shut_by_the_person(&named));
    }
    if state.held_away(kept) {
        return Err(put_away(&state, kept, &named));
    }
    compacting::released(&state, kept, args, &mut store)?;
    if state.shut(kept.id) {
        return Err(Refused::Tool(format!(
            "{named} is locked. The person shut it so nothing writes in it — not the \
             window, not you. Ask them to unlock it if it truly has to change."
        )));
    }
    let before = docs::read(&paths.docs(), &which).unwrap_or_default();
    if sights::is_sheet(&before) {
        return ideas::jotted_on(paths, &state, &mut store, kept, &said, args);
    }
    if diary::in_the_diary(paths, &state, &which) {
        return diary::written_on_day(paths, &state, &mut store, kept, &body, args);
    }
    keeps(&body)?;

    let body = match warned(paths, &body).and_then(|notice| warned_into(&before, &body, &notice)) {
        Some(made) => made,
        None => body,
    };

    let under = text(args, "under");
    let mut why = None;
    let (root, by) = (paths.docs(), store_opened::writing(paths));
    // Text added can close front matter left open, so the marks are looked for in the whole.
    let marks_kept = |was: &str, whole: &str| {
        ideas::keeps_every_idea(&state, &which, was, whole)?;
        guards::body_kept(paths, was, whole)
    };
    let whole = match &under {
        None => docs::amend_unkept(&root, &by, &which, |was| {
            let whole = docs::appended(was, &body);
            why = marks_kept(was, &whole).err();
            why.is_none().then_some(whole)
        }),
        Some(under) => docs::amend(&root, &by, &which, |was| {
            let made = under_a_heading(was, under, &body)
                .map_err(Refused::Tool)
                .and_then(|whole| {
                    if docs::speaks(was).is_ok()
                        && let Err(unsaid) = docs::speaks(&whole)
                    {
                        return Err(Refused::Tool(not_spoken(unsaid, &whole)));
                    }
                    marks_kept(was, &whole).map(|()| whole)
                });
            made.map_err(|said| why = Some(said)).ok()
        }),
    }
    .map(Option::unwrap_or_default)
    .map_err(|e| match e {
        tisty_core::Error::DocumentTooBig { limit, .. } => Refused::Tool(format!(
            "that would take the document past the {limit} bytes Tisty can open. Write a new \
             document instead of growing this one."
        )),
        other => hitch(other),
    })?;
    if let Some(said) = why {
        return Err(said);
    }

    // The text is already written: refusing here would have a dutiful retry add it twice.
    let settled = retold(&state, &mut store, &which, &whole).is_ok();
    let anew = named_anew(paths, &state, &mut store, &which, &whole);
    let twice = named_twice(&state, &which, &whole);
    let filed = ideas::filed_off(paths, &state, &mut store, &said, &which);

    Ok(told(
        format!(
            "Added {} {}, {}. Nothing that was there changed.{}{}{}{}",
            match &under {
                Some(under) => format!("under {under:?} in"),
                None => "to the end of".into(),
            },
            written_name(&state, &which, &whole),
            by_how_much(&before, &whole),
            twice_words(&state, &twice) + &anew,
            filed.as_ref().map_or("", |one| one.said.as_str()),
            if settled { "" } else { UNSETTLED },
            wrapped(&body)
        ),
        with_echo(
            {
                let mut kept = json!({
                    "for_the_person": for_the_person(&state, &which, &written_title(&state, &which, &whole)),
                    "link_for_the_person": link_for_the_person(&state, &which, &written_title(&state, &which, &whole)),
                    "doc": which,
                    "title": written_title(&state, &which, &whole),
                    "chars": whole.chars().count(),
                    "lines": whole.lines().count(),
                    "grew": grew(&before, &whole),
                    "print": attach::printed(whole.as_bytes()),
                });
                if let Some(one) = &filed {
                    kept["idea_filed"] = json!(one.off);
                }
                kept
            },
            args,
            &before,
            &whole,
        ),
    ))
}
