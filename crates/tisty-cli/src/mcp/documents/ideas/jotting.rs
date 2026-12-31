use serde_json::{Value, json};
use tisty_core::api::documents::{attach, docs, history};
use tisty_core::api::links::brainstorm;
use tisty_core::model::Kept;
use tisty_core::{Op, Paths, Pen, State, Store};

use super::ideas_sent::ideas_in;
use super::sheet;
use super::the_sheet::may_be_made;
use crate::mcp::documents::named::{link_for_the_person, written_title};
use crate::mcp::documents::told::{UNSETTLED, retold, wrote};
use crate::mcp::kept::asked::text;
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::sights::RESERVED;
use crate::mcp::kept::store_opened;
use crate::mcp::kept::store_opened::{opened, writing};
use crate::mcp::kept::telling::told;

/// The first idea makes the sheet, as the window's quick capture does: at the top of the Library, in no folder.
pub(in crate::mcp) fn jotted_on_a_new_sheet(
    paths: &Paths,
    args: &Value,
    said: &str,
) -> Result<Value, Refused> {
    if text(args, "under").is_some() {
        return Err(Refused::Tool(
            "Ideas is a sheet where every idea goes at the end, dated as it comes. Send them \
             without `under`. Nothing was written."
                .into(),
        ));
    }
    ideas_in(said)?;
    let (state, mut store) = opened(paths)?;
    if sheet(paths, &state).is_none() {
        may_be_made(&state)?;
        sheet_made(paths, &state, &mut store)?;
    }
    let (state, mut store) = opened(paths)?;
    let Some((kept, _)) = sheet(paths, &state) else {
        return Err(Refused::Tool(
            "the Ideas sheet could not be made. Nothing was jotted.".into(),
        ));
    };
    let kept = kept.clone();
    let jotted = jotted_on(paths, &state, &mut store, &kept, said, args)?;
    let text = jotted["content"][0]["text"].as_str().unwrap_or_default();
    let mut kept = jotted["structuredContent"].clone();
    if let Some(fields) = kept.as_object_mut() {
        fields.remove("said");
        fields.insert("made".into(), json!(true));
    }
    Ok(told(
        format!("Made the person's Ideas sheet, pinned at the top of the Library. {text}"),
        kept,
    ))
}

fn sheet_made(paths: &Paths, state: &State, store: &mut Store) -> Result<(), Refused> {
    let body = brainstorm::opening(RESERVED);
    let by = writing(paths);
    let made = docs::create_by(&paths.docs(), &by, store.device(), &body).map_err(hitch)?;
    let order = tisty_core::order::last_of(
        state
            .docs
            .values()
            .filter(|one| one.page_of.is_none() && one.folder.is_none())
            .map(|one| one.order.as_str()),
    );
    let id = ulid::Ulid::generate();
    let add = Op::DocAdd {
        id,
        d: tisty_core::event::DocAdd {
            step_of: None,
            wrote: None,
            guest: false,
            sown: false,
            made: None,
            by: state.signed.alias.clone(),
            file: made.id.clone(),
            order,
            said: Some(tisty_core::event::Said::of(&body)),
            folder: None,
            page_of: None,
            task_of: None,
            edited: None,
            born_open: false,
        },
    };
    if let Err(e) = store.write_one(add)
        && !wrote(store, id)
    {
        let _ = docs::remove(&paths.docs(), &made.id);
        history::forget(paths.data(), &made.id);
        return Err(hitch(e));
    }
    Ok(())
}

pub(in crate::mcp) fn jotted_on(
    paths: &Paths,
    state: &State,
    store: &mut Store,
    kept: &Kept,
    said: &str,
    args: &Value,
) -> Result<Value, Refused> {
    let named = doc_named(state, &kept.file);
    if text(args, "under").is_some() {
        return Err(Refused::Tool(format!(
            "{named} is Ideas, where every idea goes at the end, dated as it comes. Send \
             them without `under`."
        )));
    }
    let each = ideas_in(said)?;
    let before = docs::read(&paths.docs(), &kept.file).map_err(hitch)?;
    let at = jiff::ZonedDateTime::now().datetime();
    let used = brainstorm::proposed_from(state, &kept.file);
    let added = brainstorm::jotted_all(&before, &used, &each, at, brainstorm::roll);
    let whole = docs::append(
        &paths.docs(),
        &store_opened::writing(paths),
        &kept.file,
        &added,
    )
    .map_err(hitch)?;
    // The ideas are already on the sheet: refusing here would have a dutiful retry add them twice.
    let settled = retold(state, store, &kept.file, &whole).is_ok();
    let title = written_title(state, &kept.file, &whole);
    Ok(told(
        format!(
            "Jotted {} idea(s) on {named}, dated from {} on, each headed by a minute and colour \
             no other idea there shares. Nothing that was there changed.{}",
            each.len(),
            at.strftime("%Y-%m-%d %H:%M"),
            if settled { "" } else { UNSETTLED }
        ),
        json!({
            "doc": kept.file,
            "title": title,
            "link_for_the_person": link_for_the_person(state, &kept.file, &title),
            "jotted": each.len(),
            "ideas": brainstorm::ideas(&whole),
            "print": attach::printed(whole.as_bytes()),
        }),
    ))
}
