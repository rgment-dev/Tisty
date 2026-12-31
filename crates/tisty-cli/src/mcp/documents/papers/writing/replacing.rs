use serde_json::{Value, json};

use super::super::{compacting, named_anew, put_away, widened_print};
use super::passages::said_outline;
use crate::mcp::documents::loose::{named_twice, twice_words};
use crate::mcp::documents::named::{link_for_the_person, written_name, written_title};
use crate::mcp::documents::told::{UNSETTLED, retold};
use crate::mcp::documents::{guards, ideas};
use crate::mcp::kept::asked::text;
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::doc_placed::for_the_person;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::mistaken::no_document_called;
use crate::mcp::kept::parting::WHOLE_UP_TO;
use crate::mcp::kept::prints::same_print;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::telling::told;
use crate::mcp::kept::{mistaken, store_opened};
use tisty_core::api::documents::attach;
use tisty_core::api::documents::docs;
use tisty_core::api::links::refs;
use tisty_core::{Paths, State};

pub(in super::super) fn over_again(
    paths: &Paths,
    args: &Value,
    state: &tisty_core::State,
    store: &mut tisty_core::Store,
    which: &str,
    body: &str,
) -> Result<Value, Refused> {
    let Some(kept) = mistaken::named_document(state, which) else {
        return Err(Refused::Tool(no_document_called(state, which)));
    };
    let called = doc_named(state, which);
    if state.held_away(kept) {
        return Err(put_away(state, kept, &called));
    }
    if state.shut(kept.id) {
        return Err(Refused::Tool(format!(
            "{called} is locked. The person shut it so nothing writes in it — not the \
             window, not you. Ask them to unlock it if it truly has to change."
        )));
    }
    if text(args, "folder").is_some() || text(args, "page_of").is_some() {
        return Err(Refused::Tool(format!(
            "replacing the body of {called} does not move it. `doc_organize` (`action: \"file\"`) \
             puts a document in a folder and `action: \"add_page\"` makes it a page."
        )));
    }
    let Some(print) = text(args, "print") else {
        return Err(Refused::Tool(format!(
            "replacing the body of {called} needs the `print` you read it at, which `workspace_read` \
             hands back beside the text. Read it, then send that print with the new body."
        )));
    };
    let print = widened_print(paths, which, &print);

    let named = refs::papers(body);
    // A compaction leaves out on purpose the pages it marked; only unmarked ones keep a line.
    let compacting = compacting::compacting(args);
    let loose: Vec<&tisty_core::model::Kept> = state
        .pages_of(kept.id)
        .into_iter()
        .filter(|one| !named.contains(&one.file))
        .filter(|one| !(compacting && one.flagged.is_some()))
        .collect();
    let walled_off = docs::ends_fenced(body);
    let adrift: Vec<String> = match walled_off {
        true => loose.iter().map(|one| one.file.clone()).collect(),
        false => Vec::new(),
    };
    let loose: Vec<&tisty_core::model::Kept> = match walled_off {
        true => Vec::new(),
        false => loose,
    };
    let body = &match loose.is_empty() {
        true => body.to_string(),
        false => {
            let cards = loose
                .iter()
                .map(|one| {
                    let title = docs::read(&paths.docs(), &one.file)
                        .map(|body| docs::titled(&body))
                        .unwrap_or_default();
                    refs::card(&one.file, &title)
                })
                .collect::<Vec<_>>()
                .join(
                    "
",
                );
            format!(
                "{}

{cards}
",
                body.trim_end()
            )
        }
    };
    let kept_back: Vec<String> = loose.iter().map(|one| one.file.clone()).collect();
    let was = docs::read(&paths.docs(), which).unwrap_or_default();
    ideas::keeps_every_idea(state, which, &was, body)?;
    guards::body_kept(paths, &was, body)?;

    let made = docs::rewrite(
        &paths.docs(),
        &store_opened::writing(paths),
        which,
        body,
        &print,
    )
    .map_err(hitch)?;
    match made {
        docs::Rewrite::Moved => Err(Refused::Tool({
            let now = docs::read(&paths.docs(), which).unwrap_or_default();
            let shown = match now.chars().count() > WHOLE_UP_TO {
                true => format!(
                    "what is in it now:

{}",
                    said_outline(&now)
                ),
                false => format!(
                    "what it says now:

{now}"
                ),
            };
            format!(
                "{called} does not read as it did when you took that print — the person, or another agent, wrote in it since. Nothing was changed, and nothing of theirs was lost. Here is {shown}

print: {}",
                attach::printed(now.as_bytes())
            )
        })),
        docs::Rewrite::Made { whole, .. } => {
            let settled = retold(state, store, which, &whole).is_ok();
            let anew = named_anew(paths, state, store, which, &whole);
            let twice = named_twice(state, which, &whole);
            Ok(told(
                format!(
                    "Wrote {} again, whole. {}{}{}{}{}",
                    written_name(state, which, &whole),
                    "What it said before is kept in its history on this machine: \
                     `doc_edit` (`mode: \"restore\"`) puts it back.",
                    twice_words(state, &twice) + &anew,
                    match kept_back.is_empty() {
                        true => String::new(),
                        false => format!(
                            " The body you sent named none of {}, which are pages of it, so their lines were put back at the end rather than left with nothing pointing at them. Move them with `doc_edit` (`mode: \"patch\"`) if they belong somewhere else.",
                            kept_back.join(", ")
                        ),
                    },
                    match walled_off {
                        false => String::new(),
                        true => format!(
                            " It ends inside a fence, so a line naming a page would have been written as code rather than as a way in: {} are pages of it that nothing now names. Close the fence and write those lines where they belong.",
                            adrift.join(", ")
                        ),
                    },
                    if settled { "" } else { UNSETTLED }
                ),
                json!({
                "for_the_person": for_the_person(state, which, &written_title(state, which, &whole)),
                "link_for_the_person": link_for_the_person(state, which, &written_title(state, which, &whole)),
                "doc": which,
                "title": written_title(state, which, &whole),
                "chars": whole.chars().count(),
                "lines": whole.lines().count(),
                "print": attach::printed(whole.as_bytes()),
                "pages_kept_back": kept_back,
                }),
            ))
        }
    }
}

const SHORTER_BY_AT_LEAST: usize = 200;

// A rewrite keeps one step back, and a later write takes that too: dropping most of a body is compact's.
pub(super) fn keeps_enough(
    paths: &Paths,
    state: &State,
    which: &str,
    body: &str,
    args: &Value,
) -> Result<(), Refused> {
    if args.get("even_if_shorter").and_then(Value::as_bool) == Some(true) {
        return Ok(());
    }
    let Some(kept) = mistaken::named_document(state, which) else {
        return Ok(());
    };
    let Ok(was) = docs::read(&paths.docs(), &kept.file) else {
        return Ok(());
    };
    let now = attach::printed(was.as_bytes());
    if !text(args, "print").is_some_and(|said| same_print(&said, &now)) {
        return Ok(());
    }
    let (before, after) = (was.chars().count(), body.chars().count());
    let halved = after * 2 < before && before - after >= SHORTER_BY_AT_LEAST;
    let lost = compacting::links_lost(state, kept, &was, body);
    if !halved && lost.is_empty() {
        return Ok(());
    }
    let named = doc_named(state, which);
    Err(Refused::Tool(format!(
        "that rewrite would leave {named} with {after} of its {before} characters{}, so nothing \
         was written. Its history keeps only one step back, so a rewrite that drops more than half \
         the text or any link is refused. If the person asked to cut it down, send the same call \
         with `even_if_shorter: true`; to shorten it keeping every link, `mode: \"compact\"`; to \
         change one part, `mode: \"patch\"`.",
        match lost.is_empty() {
            true => String::new(),
            false => format!(" and without these links: {}", lost.join(", ")),
        }
    )))
}
