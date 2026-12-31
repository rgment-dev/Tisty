use serde_json::{Value, json};
use ulid::Ulid;

use super::super::{compacting, put_away, tongues};
use super::own_words::keeps;
use super::replacing::{keeps_enough, over_again};
use super::secret_warning::{warned, warned_into};
use crate::mcp::documents::named::up_named;
use crate::mcp::documents::told::{retold, wrote};
use crate::mcp::documents::{diary, guards, ideas, placed};
use crate::mcp::kept::asked::text;
use crate::mcp::kept::doc_names::{doc_named, doc_titled, named_doc};
use crate::mcp::kept::folders::{folder_named, trail};
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::mistaken::no_document_called;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::told;
use crate::mcp::kept::{mistaken, out_of_bounds, placing, sights, store_opened};
use tisty_core::api::documents::address;
use tisty_core::api::documents::attach;
use tisty_core::api::documents::docs;
use tisty_core::api::documents::history;
use tisty_core::api::documents::places;
use tisty_core::api::syncing::agents;
use tisty_core::{Op, Paths, Pen, State};

// What the answer carries is what a reading back would bring, so it says so and saves the call.
const READ_BACK_NOT_NEEDED: &str = " Its title, place and print are here: no need to read it back.";

pub(in crate::mcp) fn write_doc(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    match text(args, "translation_of") {
        Some(of) if text(args, "doc").is_none() => tongues::translation_written(paths, args, &of),
        _ => written_doc(paths, args, None),
    }
}

/// An import has judged the subject already, and the files it copied are told with the document.
pub(in super::super) fn written_doc(
    paths: &Paths,
    args: &Value,
    imported: Option<Vec<Op>>,
) -> Result<Value, Refused> {
    let Some(body) = text(args, "body") else {
        return Err(Refused::Tool("a document needs a `body`.".into()));
    };
    let body = tisty_core::speaking::turned(&body);
    let (state, mut store) = opened(paths)?;

    keeps(&body)?;
    // Written new, no shape of the key may come with it; over a document, only adding one is refused, by the guard.
    if agents::Card::of(&body).is_some() || text(args, "doc").is_none() && agents::claimed(&body) {
        return Err(Refused::Tool(
            "a body with an `agent:` line is an assistant's own file, which only the person makes, \
             in AGENTS. Write it without that line, or tell the person what the file should say."
                .into(),
        ));
    }

    let body = match warned(paths, &body).and_then(|notice| warned_into("", &body, &notice)) {
        Some(made) => made,
        None => body,
    };

    if let Some(which) = text(args, "doc") {
        if !compacting::compacting(args) {
            keeps_enough(paths, &state, &which, &body, args)?;
        }
        let mut first = None;
        if let Some(kept) = mistaken::named_document(&state, &which) {
            out_of_bounds::left_out(paths, &state, kept)?;
            first = compacting::correcting(paths, kept, args);
            if first.is_none() {
                compacting::released(&state, kept, args, &mut store)?;
            }
        }
        if compacting::compacting(args) {
            return compacting::compacted(paths, args, &state, &mut store, &which, &body, first);
        }
        return over_again(paths, args, &state, &mut store, &which, &body);
    }
    compacting::not_alone(args)?;
    if text(args, "print").is_some() {
        return Err(Refused::Tool(
            "`print` says which body you mean to replace, so it needs the `doc` it belongs to. Without one, `doc_create` writes a new document."
                .into(),
        ));
    }

    let moved = docs::tags_on_their_line(&body);
    let tags_moved = match moved.is_some() {
        true => {
            " Its tags went to their own line under the title, so they tag it without naming it."
        }
        false => "",
    };
    let body = moved.unwrap_or(body);
    let (folder, page_of) = where_it_lands(paths, &state, args)?;
    diary::may_start(&body)?;
    guards::plugin_kinds::marker_kept(paths, "", &body)?;
    if sights::is_sheet(&body) {
        let placed = folder.is_some() || page_of.is_some();
        ideas::sheet_may_start(paths, &state, placed)?;
    }
    if imported.is_none() {
        compacting::subject_free(&state, args, &body)?;
    }
    let by = store_opened::writing(paths);
    let made = docs::create_by(&paths.docs(), &by, store.device(), &body).map_err(|e| match e {
        tisty_core::Error::DocumentTooBig { limit, .. } => Refused::Tool(format!(
            "that body is past the {limit} bytes Tisty can open. Send a shorter document, or split it into pages."
        )),
        other => hitch(other),
    })?;
    let order = tisty_core::order::last_of(
        state
            .docs
            .values()
            .filter(|one| one.page_of == page_of && (page_of.is_some() || one.folder == folder))
            .map(|one| one.order.as_str()),
    );
    let id = Ulid::generate();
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
            folder,
            page_of,
            task_of: None,
            edited: None,
            born_open: false,
        },
    };
    let added = match imported {
        Some(mut ops) => {
            ops.push(add);
            store.write_batch(ops).map(|_| ())
        }
        None => store.write_one(add).map(|_| ()),
    };
    if let Err(e) = added
        && !wrote(&mut store, id)
    {
        let _ = docs::remove(&paths.docs(), &made.id);
        history::forget(paths.data(), &made.id);
        return Err(hitch(e));
    }

    let mut named_there = None;
    if let Some(up) = page_of
        .and_then(|up| state.docs.get(&up))
        .map(|up| up.file.clone())
    {
        let said = docs::name_at_end(
            &paths.docs(),
            &store_opened::writing(paths),
            &up,
            &[made.id.as_str()],
        );
        if let Ok(docs::Naming::Wrote { whole, .. }) = &said {
            // The page and its card are already written; refusing now would have a retry write
            // both a second time, and where they sit settles by itself on the next write or open.
            if let Ok(events) = store.read_all() {
                let _ = retold(&tisty_core::State::replay(&events), &mut store, &up, whole);
            }
        }
        named_there = said.ok();
    }
    let named_there = named_there.unwrap_or(docs::Naming::Nothing);

    let where_at = folder.map(|at| trail(&state, at));
    let under = page_of.and_then(|up| named_doc(&state, up));
    let held_by = page_of.and_then(|up| up_named(&state, up));
    Ok(told(
        format!(
            "{}{tags_moved}{READ_BACK_NOT_NEEDED}",
            match (&held_by, &where_at) {
                (Some(named), _) if matches!(named_there, docs::Naming::Wrote { .. }) => {
                    format!(
                        "Wrote the document {:?}, a page of {named}, and named it at the end of that \
                     document. Where a page is named is where it sits. [{}]",
                        made.title, made.id
                    )
                }
                (Some(named), _) => format!(
                    "Wrote the document {:?} [{}], a page of {named}, but no line naming it was \
                 written, so it is loose: {}. Name it with `doc_organize` (`action: \"add_page\"`) once that is dealt with.",
                    made.title,
                    made.id,
                    match named_there {
                        docs::Naming::Fenced =>
                            "that document ends inside a fence, and a line in code is not a way in",
                        docs::Naming::WouldRename =>
                            "that document says nothing a title could come from yet, so the line \
                         would have become its title",
                        _ => "that document could not be read back",
                    }
                ),
                (None, Some(named)) => format!(
                    "Wrote the document {:?} in the folder {named}. [{}]",
                    made.title, made.id
                ),
                (None, None) => format!(
                    "Wrote the document {:?}.{} [{}]",
                    made.title,
                    match sights::is_sheet(&body) {
                        true => String::new(),
                        false => placing::loose_doc(&state, &made.title, &body),
                    },
                    made.id
                ),
            }
        ),
        json!({
            "for_the_person": match (under.as_deref(), &where_at) {
                (Some(up), _) => format!(
                    "the document {:?}, a page of {}",
                    made.title,
                    doc_titled(&state, up)
                ),
                (None, Some(named)) => format!("the document {:?}, in the folder {named}", made.title),
                (None, None) => format!("the document {:?}, outside any folder", made.title),
            },
            "link_for_the_person": address::linked(
                &made.title,
                &address::of_placed(&state, folder, page_of, Some(&made.title), &made.id),
            ),
            "doc": made.id,
            "title": made.title,
            "folder": where_at,
            "page_of": under,
            "print": docs::read(&paths.docs(), &made.id)
                .map(|one| attach::printed(one.as_bytes()))
                .unwrap_or_default(),
        }),
    ))
}

/// Every reason a new document is turned away, worked out before anything is written or copied:
/// a folder that does not exist must not be paid for with an orphan on disk.
pub(in super::super) fn where_it_lands(
    paths: &Paths,
    state: &State,
    args: &Value,
) -> Result<
    (
        Option<tisty_core::model::FolderId>,
        Option<tisty_core::model::DocId>,
    ),
    Refused,
> {
    let folder = match text(args, "folder") {
        Some(said) => Some(folder_named(state, &said)?),
        None => None,
    };
    let page_of = match text(args, "page_of") {
        None => None,
        Some(said) => {
            let Some(up) = mistaken::named_document(state, &said) else {
                return Err(Refused::Tool(no_document_called(state, &said)));
            };
            out_of_bounds::nothing_brought(paths, state, up)?;
            let named = doc_named(state, &said);
            if up.page_of.is_some() {
                return Err(Refused::Tool(format!(
                    "{named} is a page itself, and a page holds no pages. Name the document it \
                     belongs to."
                )));
            }
            let places = places::Places::read(&paths.docs(), state);
            if let Err(ruled) = places.of_doc(state, up).takes_pages() {
                return Err(placed::refused(state, &said, ruled));
            }
            if state.held_away(up) {
                return Err(put_away(state, up, &named));
            }
            compacting::awaiting(state, up)?;
            if state.shut(up.id) {
                return Err(Refused::Tool(format!(
                    "{named} is locked, and hanging a page off it writes the line that names \
                     it in its body. Ask the person to unlock it first."
                )));
            }
            guards::plugin_kinds::not_shut(paths, state, &up.file)?;
            Some(up.id)
        }
    };
    Ok(match page_of.and_then(|up| state.docs.get(&up)) {
        Some(up) => (up.folder, page_of),
        None => (folder, page_of),
    })
}
