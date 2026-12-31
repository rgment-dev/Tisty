use jiff::civil::Date;
use serde_json::{Value, json};
use tisty_core::Pen;
use tisty_core::api::documents::diary::Opening;
use tisty_core::model::Kept;
use tisty_core::{Paths, State, Store, api::documents::diary};

use super::super::jsonrpc::told;
use super::super::{Refused, UNSETTLED, doc_named, hitch, retold};
use tisty_core::api::documents::attach;
use tisty_core::api::documents::docs;
use tisty_core::api::documents::policy::{self, Sight};
use tisty_core::api::tasks::assistant_notes;

pub(in crate::mcp) fn may_start(body: &str) -> Result<(), Refused> {
    super::super::guards::kinds::may_start(body)
}

pub(in crate::mcp) fn left_alone(paths: &Paths, name: &str, args: &Value) -> Result<(), Refused> {
    super::super::guards::kinds::left_alone(paths, name, args)
}

pub(in crate::mcp) fn in_the_diary(paths: &Paths, state: &State, file: &str) -> bool {
    state
        .docs
        .values()
        .find(|one| one.file == file)
        .is_some_and(|kept| diary::holds(&paths.docs(), state, kept))
}

const NONE_IN_REACH: &str = "No diary is within your reach: the person has not begun one, or it is \
    not open to agents. Tell them so: they begin it from Diary, in Tisty's Library, and open it to \
    agents there or in Settings › Agents › Door.";

const OPEN_NOT_BEGUN: &str = "The person's diary is open to agents, but they have not begun it, and \
    only they do: tell them to open Diary, in Tisty's Library, once.";

/// The same answer for a diary kept from agents as for none, so neither is given away.
pub(in crate::mcp) fn none_in_sight(state: &State) -> &'static str {
    match policy::agents_see(state, policy::DIARY) {
        Sight::Shown => OPEN_NOT_BEGUN,
        Sight::Asks | Sight::Hidden => NONE_IN_REACH,
    }
}

/// The book the diary's own name stands for; a document titled so is that document.
pub(in crate::mcp) fn named_so<'a>(
    paths: &Paths,
    state: &'a State,
    said: &str,
) -> Option<&'a Kept> {
    if !diary::reserved(said) || !super::super::mistaken::docs_titled(state, said).is_empty() {
        return None;
    }
    diary::book_meant(&paths.docs(), state, jiff::ZonedDateTime::now().year())
}

/// What the person shut or put away, and that only they open again.
pub(in crate::mcp) fn shut_by_the_person(named: &str) -> Refused {
    Refused::Tool(format!(
        "{named} is locked or put away: the person shut it so nothing writes in it. Tell them: they \
         unlock it, or bring it back from the archive, in Tisty's window. Nothing was written."
    ))
}

pub(in crate::mcp) fn glance(paths: &Paths, state: &State) -> Option<(String, Value)> {
    let book = diary::book_meant(&paths.docs(), state, jiff::ZonedDateTime::now().year())
        .filter(|one| !state.held_away(one) && !state.shut(one.id))?;
    Some((
        format!(
            "The person's diary, {}, is open to you: read it, and when they ask you to write in \
             it, `doc_edit` (`mode: \"append\"`, `doc: \"{}\"`) adds at the end of today, or of a \
             day gone by that `under` names.",
            doc_named(state, &book.file),
            book.file
        ),
        json!({ "doc": book.file, "title": book.title }),
    ))
}

// The day as the agent read it on the page: «Monday 28», with no month of its own.
fn day_read(state: &State, kept: &Kept, asked: &str, today: Date) -> Option<Date> {
    let (year, month) = diary::month_of(state, kept).unwrap_or((today.year(), today.month()));
    diary::day_headed(asked, year, month)
}

/// Refused where the year has a book that cannot be written in from here, or may have one out of sight: a second
/// one would split the diary.
fn takes_words(paths: &Paths, state: &State, year: i16) -> Result<(), Refused> {
    let root = paths.docs();
    if diary::book_on_its_way(&root, state, year) {
        return Err(Refused::Tool(format!(
            "The person's diary of {year} has not reached this computer whole yet, and adding now \
             would start a second one. Tell them to let Tisty finish syncing, then try again. \
             Nothing was written."
        )));
    }
    if let Some(book) = diary::book_put_away(&root, state, year) {
        return Err(shut_by_the_person(&doc_named(state, &book.file)));
    }
    let open = policy::agents_see(state, policy::DIARY) == Sight::Shown;
    if !open && diary::book_of(&root, state, year).is_none() {
        return Err(Refused::Tool(format!(
            "The person's diary of {year} is not within your reach: they have not begun it, or you \
             were not let into it. Tell them to open Diary, in Tisty's Library. Nothing was written."
        )));
    }
    Ok(())
}

// `under` names the day to add to, today or one gone by; without it, today.
fn day_asked(
    paths: &Paths,
    state: &State,
    kept: &Kept,
    under: Option<&str>,
    today: Date,
) -> Result<Date, Refused> {
    let named = doc_named(state, &kept.file);
    let Some(asked) = under else {
        takes_words(paths, state, today.year())?;
        return Ok(today);
    };
    let Some(day) = asked
        .parse::<Date>()
        .ok()
        .or_else(|| day_read(state, kept, asked, today))
    else {
        return Err(Refused::Tool(format!(
            "{named} is the person's diary, where you only ever add at the end of a day, signed. \
             `under` takes only that day, as YYYY-MM-DD, today or one gone by; leave it out for \
             today. {asked:?} is not a day. Nothing was written."
        )));
    };
    if day > today {
        return Err(Refused::Tool(format!(
            "{day} has not come yet: the diary takes today or a day gone by. Nothing was written."
        )));
    }
    takes_words(paths, state, day.year())?;
    let this_month = (day.year(), day.month()) == (today.year(), today.month());
    let paged = diary::book_of(&paths.docs(), state, day.year())
        .and_then(|book| diary::page_of(state, book.id, day.month()))
        .is_some();
    if !this_month && !paged {
        return Err(Refused::Tool(format!(
            "{named} has no page for the month of {day}, and only the person adds one for a month \
             gone by. Add it to today instead, saying which day it tells of. Nothing was written."
        )));
    }
    Ok(day)
}

pub(in crate::mcp) fn written_on_day(
    paths: &Paths,
    state: &State,
    store: &mut Store,
    kept: &Kept,
    said: &str,
    args: &Value,
) -> Result<Value, Refused> {
    let now = jiff::ZonedDateTime::now();
    // An empty `under` is a day left out by mistake, not a wish for today.
    let under = args.get("under").and_then(Value::as_str).map(str::trim);
    let on = day_asked(paths, state, kept, under, now.date())?;
    let said = said.trim();
    if said.is_empty() {
        return Err(Refused::Tool("adding needs words in `content`.".into()));
    }
    super::super::papers::writing::keeps(said)?;
    let config = tisty_core::Config::load_or_init(paths).map_err(hitch)?;
    let words = diary::words_for(&tisty_core::model::spoken(config.locale.as_deref()));
    let who = super::super::task_notes::assistant();
    let signed = assistant_notes::signed_by(&who, &now, said);

    let root = paths.docs();
    let device = store.device().clone();
    let writer = super::super::writing(paths);
    let maker = diary::Maker {
        root: &root,
        device: &device,
        by: None,
        writer: &writer,
    };
    let opening = match diary::opened(&maker, state, on, words).map_err(hitch)? {
        diary::Opened::Ready(opening) if !state.bolted(&opening.page) => opening,
        diary::Opened::Ready(Opening { book, .. }) | diary::Opened::Locked { book } => {
            return Err(shut_by_the_person(&doc_named(state, &book)));
        }
        diary::Opened::Waiting { behind } => {
            let named: Vec<String> = behind
                .iter()
                .map(|one| format!("{:?}", state.called(one)))
                .collect();
            return Err(Refused::Tool(format!(
                "The person's diary waits until every one of their computers runs Tisty {} or \
                 later. Tell them which do not: {}. They update them, or remove from Tisty the \
                 ones they no longer use. Nothing was written.",
                diary::SINCE,
                named.join(", ")
            )));
        }
    };
    if !opening.ops.is_empty() {
        store.write_batch(opening.ops.clone()).map_err(hitch)?;
    }
    let state = State::replay(&store.read_all().map_err(hitch)?);
    let mut settled = true;
    if let Some(whole) =
        diary::named(&root, &crate::mcp::writing(paths), &opening).map_err(hitch)?
    {
        settled &= retold(&state, store, &opening.book, &whole).is_ok();
    }
    let whole = docs::amend(&root, &crate::mcp::writing(paths), &opening.page, |was| {
        Some(diary::written_on(was, on, words, &signed))
    })
    .map_err(hitch)?
    .unwrap_or_default();
    settled &= retold(&state, store, &opening.page, &whole).is_ok();
    let day = diary::day_title(on, words);
    Ok(told(
        format!(
            "Added to the end of «{day}» in {}, signed as {who}. Nothing the person wrote \
             changed.{}",
            doc_named(&state, &opening.page),
            if settled { "" } else { UNSETTLED }
        ),
        json!({
            "doc": opening.page,
            "day": day,
            "print": attach::printed(whole.as_bytes()),
        }),
    ))
}
