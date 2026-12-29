use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use jiff::civil::Date;

use crate::event::{DeviceId, DocAdd, Said};
use crate::i18n;
use crate::model::{DocId, Kept};
use crate::policy::{self, asks};
use crate::{Error, Op, Result, State};

/// The first release that keeps the diary from agents; an older one hands it to them like any page.
pub const SINCE: &str = "1.48.0";

pub struct Words {
    pub diary: &'static str,
    pub book_title: &'static str,
    pub day_title: &'static str,
    pub months: [&'static str; 12],
    pub weekdays: [&'static str; 7],
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

const WEEKDAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

impl Words {
    fn in_language(lang: &str) -> Self {
        Self {
            diary: i18n::t(lang, "core.diary.title"),
            book_title: i18n::t(lang, "core.diary.bookTitle"),
            day_title: i18n::t(lang, "core.diary.dayTitle"),
            months: MONTHS.map(|one| i18n::t(lang, &format!("core.diary.months.{one}"))),
            weekdays: WEEKDAYS.map(|one| i18n::t(lang, &format!("core.diary.weekdays.{one}"))),
        }
    }
}

static SPOKEN: LazyLock<BTreeMap<&'static str, Words>> = LazyLock::new(|| {
    i18n::languages()
        .map(|lang| (lang, Words::in_language(lang)))
        .collect()
});

pub static ENGLISH: LazyLock<&'static Words> = LazyLock::new(|| words_for("en"));
pub static SPANISH: LazyLock<&'static Words> = LazyLock::new(|| words_for("es"));

pub fn words_for(locale: &str) -> &'static Words {
    let lang = i18n::lang_of(locale);
    static UNSPOKEN: LazyLock<Words> = LazyLock::new(|| Words::in_language(i18n::FALLBACK));
    SPOKEN.get(lang).unwrap_or(&UNSPOKEN)
}

pub fn book(year: i16, words: &Words) -> String {
    format!("---\ndiary: on\n---\n\n# {} {year}\n", words.diary)
}

pub fn page(month: i8, words: &Words) -> String {
    format!("# {}\n", words.months[month_index(month)])
}

fn month_index(month: i8) -> usize {
    usize::from(month.clamp(1, 12).unsigned_abs()) - 1
}

pub fn day_title(date: Date, words: &Words) -> String {
    let weekday = usize::from(date.weekday().to_monday_zero_offset().unsigned_abs());
    i18n::filled(
        words.day_title,
        &[
            ("weekday", words.weekdays[weekday]),
            ("day", &date.day().to_string()),
        ],
    )
}

// Titles are read in every language Tisty speaks, so a switch of language never starts a second month.
pub fn year_named(title: &str) -> Option<i16> {
    title
        .split(|one: char| !one.is_ascii_digit())
        .find(|one| one.len() == 4)
        .and_then(|one| one.parse().ok())
}

pub fn month_named(title: &str) -> Option<i8> {
    let lower = title.to_lowercase();
    let said: Vec<&str> = lower.split(|one: char| !one.is_alphabetic()).collect();
    SPOKEN.values().find_map(|words| {
        let at = words
            .months
            .iter()
            .position(|month| said.contains(&month.to_lowercase().as_str()))?;
        i8::try_from(at + 1).ok()
    })
}

/// Whether `said` is the diary's own name, in any language Tisty speaks.
pub fn reserved(said: &str) -> bool {
    let said = crate::text::folded(said.trim());
    SPOKEN
        .values()
        .any(|words| crate::text::folded(words.diary) == said)
}

/// The day a heading of that month names, weekday and all, in any language Tisty speaks.
pub fn day_headed(heading: &str, year: i16, month: i8) -> Option<Date> {
    let said = crate::text::folded(heading.trim_start_matches('#').trim());
    let date = Date::new(year, month, day_named(&said)?).ok()?;
    SPOKEN
        .values()
        .any(|words| crate::text::folded(&day_title(date, words)) == said)
        .then_some(date)
}

pub fn day_named(heading: &str) -> Option<i8> {
    heading
        .split(|one: char| !one.is_ascii_digit())
        .find(|one| !one.is_empty())
        .filter(|one| one.len() <= 2)
        .and_then(|one| one.parse().ok())
        .filter(|day| (1..=31).contains(day))
}

fn says_so(root: &Path, kept: &Kept) -> bool {
    crate::docs::read(root, &kept.file).is_ok_and(|body| tisty_markdown::front::diary(&body))
}

// Only a book read whole that no longer says so stops being one: a file not there yet keeps it shut.
fn still_one(root: &Path, kept: &Kept) -> bool {
    kept.diary
        && kept.page_of.is_none()
        && crate::docs::read(root, &kept.file)
            .map_or(true, |body| tisty_markdown::front::diary(&body))
}

pub fn books(root: &Path, state: &State) -> BTreeSet<DocId> {
    state
        .docs
        .values()
        .filter(|one| still_one(root, one))
        .map(|one| one.id)
        .collect()
}

pub fn within(books: &BTreeSet<DocId>, kept: &Kept) -> bool {
    books.contains(&kept.id) || kept.page_of.is_some_and(|up| books.contains(&up))
}

pub fn holds(root: &Path, state: &State, kept: &Kept) -> bool {
    let book = match kept.page_of {
        Some(up) => state.docs.get(&up),
        None => Some(kept),
    };
    book.is_some_and(|one| still_one(root, one))
}

/// The book a page came from, hung from it still or not, unless that book read whole no longer says it is one.
pub fn came_from(root: &Path, state: &State, kept: &Kept) -> Option<DocId> {
    let given_up = |id: &DocId| {
        let thrown = || state.trash.get(id).map(|row| &row.kept);
        let book = state.docs.get(id).or_else(thrown);
        book.and_then(|one| crate::docs::read(root, &one.file).ok())
            .is_some_and(|body| !tisty_markdown::front::diary(&body))
    };
    kept.hung_from
        .iter()
        .filter(|id| state.policies.books.contains(id))
        .find(|id| !given_up(id))
        .copied()
}

pub fn out_of_sight(root: &Path, state: &mut State) {
    crate::policy::out_of_sight(root, state);
}

fn year_of(kept: &Kept) -> Option<i16> {
    kept.title
        .as_deref()
        .and_then(year_named)
        .or_else(|| Some(kept.made?.to_zoned_datetime(jiff::tz::TimeZone::UTC).year()))
}

// The oldest wins, as with Brainstorm, so two machines that each began the year write in one book.
pub fn book_of<'a>(root: &Path, state: &'a State, year: i16) -> Option<&'a Kept> {
    books_of(state, year)
        .into_iter()
        .find(|one| says_so(root, one))
}

// Another program holds one that may be the year's: it cannot be told yet, and a second book would split the diary.
fn book_held(root: &Path, state: &State, year: i16) -> Option<Error> {
    books_of(state, year)
        .into_iter()
        .filter_map(|one| crate::docs::read(root, &one.file).err())
        .find(Error::held_open)
}

/// The year's book is told by the log and its text has not reached this computer.
pub fn book_on_its_way(root: &Path, state: &State, year: i16) -> bool {
    let not_here = |one: &&Kept| {
        matches!(
            crate::docs::read(root, &one.file),
            Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::NotFound
        )
    };
    book_of(root, state, year).is_none() && books_of(state, year).iter().any(not_here)
}

/// The year's book when the person archived it and none is at hand in its place.
pub fn book_put_away<'a>(root: &Path, state: &'a State, year: i16) -> Option<&'a Kept> {
    if book_of(root, state, year).is_some() {
        return None;
    }
    state
        .docs
        .values()
        .filter(|one| one.task_of.is_none() && state.held_away(one) && year_of(one) == Some(year))
        .find(|one| still_one(root, one))
}

/// The book the diary's name stands for: this year's, or the last one before it.
pub fn book_meant<'a>(root: &Path, state: &'a State, year: i16) -> Option<&'a Kept> {
    state
        .docs
        .values()
        .filter(|one| one.task_of.is_none() && still_one(root, one))
        .max_by_key(|one| {
            let of = year_of(one);
            (
                of == Some(year),
                !state.held_away(one),
                of,
                std::cmp::Reverse(one.id),
            )
        })
}

fn books_of(state: &State, year: i16) -> Vec<&Kept> {
    let mut books: Vec<&Kept> = state
        .docs
        .values()
        .filter(|one| {
            one.diary
                && one.page_of.is_none()
                && one.task_of.is_none()
                && !state.held_away(one)
                && year_of(one) == Some(year)
        })
        .collect();
    books.sort_by_key(|one| one.id);
    books
}

pub fn page_of(state: &State, book: DocId, month: i8) -> Option<&Kept> {
    let mut pages: Vec<&Kept> = state
        .docs
        .values()
        .filter(|one| {
            one.page_of == Some(book)
                && !state.held_away(one)
                && one.title.as_deref().and_then(month_named) == Some(month)
        })
        .collect();
    pages.sort_by_key(|one| one.id);
    pages.first().copied()
}

#[derive(Debug)]
pub struct Opening {
    pub ops: Vec<Op>,
    pub book: String,
    pub page: String,
    pub page_made: bool,
}

#[derive(Debug)]
pub enum Opened {
    Ready(Opening),
    Locked { book: String },
    Waiting { behind: Vec<DeviceId> },
}

pub fn begun(state: &State) -> bool {
    state.docs.values().any(|one| one.diary)
}

/// Whether the person ever said who reads it.
pub fn door_told(state: &State) -> bool {
    let said = state.policies.kinds.get(policy::DIARY);
    said.is_some_and(|one| one.agents.is_some())
}

/// Whether a book begun now is born open: nobody chose who reads the diary, and no book of it was ever begun shut.
pub fn born_open(state: &State) -> bool {
    !door_told(state) && state.policies.diary_books != policy::Books::SomeNot
}

/// Who reads the diary, or would read the first one where there was never any.
pub fn door(state: &State) -> policy::Agents {
    match born_open(state) {
        true => policy::Agents::Open,
        false => policy::of(state, policy::DIARY).agents,
    }
}

/// What writes who reads the diary, in words an older Tisty reads too.
pub fn chosen_as(state: &State, wanted: policy::Agents) -> Vec<Op> {
    if wanted != policy::Agents::Ask {
        return vec![Op::DiaryAgents {
            open: wanted == policy::Agents::Open,
        }];
    }
    let shut = state.diary_open.then_some(Op::DiaryAgents { open: false });
    let asks = Op::DocPolicy(policy::Declared {
        kind: policy::DIARY.into(),
        d: policy::Word::from(serde_json::json!({ "agents": "ask" })),
    });
    shut.into_iter().chain([asks]).collect()
}

/// What to say over a copy put back in the place of `before`, so the diary is never more open than it stood.
/// The person's own word is said again even where the copy agrees: an older opening may still arrive from elsewhere.
pub fn said_over_a_copy(before: &State, copy: &State) -> Vec<Op> {
    let was = door(before);
    let door = match was != policy::Agents::Open && (door_told(before) || door(copy) > was) {
        true => chosen_as(copy, was),
        false => Vec::new(),
    };
    // Whoever the copy lets in and no longer was let in is turned away again.
    let turned_away = copy.asks.asked.iter().filter(|(id, one)| {
        let stood = before.asks.asked.get(id);
        one.lets_in() && stood.is_some_and(|was| !was.lets_in())
    });
    let turned_away = turned_away.map(|(id, _)| {
        Op::DocAsk(asks::Asking {
            id: *id,
            d: asks::Step::Answer(asks::Answer {
                yes: false,
                reach: asks::Reach::Always,
            }),
        })
    });
    door.into_iter().chain(turned_away).collect()
}

// Once it has begun, the place each round raises stops an older machine, so nothing waits on it here.
pub fn held_by(state: &State, here: &DeviceId) -> Vec<DeviceId> {
    if begun(state) {
        return Vec::new();
    }
    state
        .not_yet_on(SINCE)
        .into_iter()
        .filter(|device| device != here)
        .collect()
}

pub struct Maker<'a> {
    pub root: &'a Path,
    pub device: &'a DeviceId,
    pub by: Option<String>,
    pub writer: &'a crate::history::Writer<'a>,
}

pub fn opened(maker: &Maker, state: &State, date: Date, words: &Words) -> Result<Opened> {
    let behind = held_by(state, maker.device);
    if !behind.is_empty() {
        return Ok(Opened::Waiting { behind });
    }
    let mut ops = Vec::new();
    let found = book_of(maker.root, state, date.year());
    let (book_id, book) = match found {
        Some(one) => (one.id, one.file.clone()),
        None => {
            if let Some(held) = book_held(maker.root, state, date.year()) {
                return Err(held);
            }
            let order = crate::order::last_of(
                state
                    .docs
                    .values()
                    .filter(|one| one.page_of.is_none() && one.folder.is_none())
                    .map(|one| one.order.as_str()),
            );
            let (id, file, op) = made(
                maker,
                &book(date.year(), words),
                order,
                None,
                born_open(state),
            )?;
            ops.push(op);
            (id, file)
        }
    };
    let month = date.month();
    let (page, page_made) = match found.and_then(|_| page_of(state, book_id, month)) {
        Some(one) => (one.file.clone(), false),
        None if state.shut(book_id) => return Ok(Opened::Locked { book }),
        None => {
            let order = crate::order::last_of(
                state
                    .docs
                    .values()
                    .filter(|one| one.page_of == Some(book_id))
                    .map(|one| one.order.as_str()),
            );
            let (_, file, op) = made(maker, &page(month, words), order, Some(book_id), false)?;
            ops.push(op);
            (file, true)
        }
    };
    Ok(Opened::Ready(Opening {
        ops,
        book,
        page,
        page_made,
    }))
}

fn made(
    maker: &Maker,
    body: &str,
    order: String,
    page_of: Option<DocId>,
    born_open: bool,
) -> Result<(DocId, String, Op)> {
    let file = crate::docs::create_by(maker.root, maker.writer, maker.device, body)?.id;
    let id = ulid::Ulid::generate();
    let op = Op::DocAdd {
        id,
        d: DocAdd {
            step_of: None,
            wrote: None,
            guest: false,
            sown: false,
            made: None,
            by: maker.by.clone(),
            file: file.clone(),
            order,
            said: Some(Said::of(body)),
            folder: None,
            page_of,
            task_of: None,
            edited: None,
            born_open,
        },
    };
    Ok((id, file, op))
}

pub fn named(
    door: &(impl crate::docs::Door + ?Sized),
    writer: &crate::history::Writer,
    opening: &Opening,
) -> Result<Option<String>> {
    if !opening.page_made {
        return Ok(None);
    }
    let naming = crate::docs::name_at_end(door, writer, &opening.book, &[opening.page.as_str()])?;
    Ok(match naming {
        crate::docs::Naming::Wrote { whole, .. } => Some(whole),
        _ => None,
    })
}

pub fn written_on(body: &str, date: Date, words: &Words, text: &str) -> String {
    let ending = if body.contains("\r\n") { "\r\n" } else { "\n" };
    let said = under_the_day(text.trim());
    let said: Vec<&str> = said.lines().collect();
    let lines: Vec<&str> = body.lines().collect();
    let days = crate::diary_day::cuts(body);
    let today = date.day();
    let heading = format!("## {}", day_title(date, words));
    let mut out: Vec<&str> = Vec::new();
    match days.iter().find(|one| one.day == today) {
        Some(cut) => {
            let last = cut.heading + 1 + trailed(&lines[cut.heading + 1..cut.end]).len();
            out.extend(&lines[..last]);
            out.push("");
            out.extend(&said);
            let rest = blank_free(&lines[last..]);
            if !rest.is_empty() {
                out.push("");
                out.extend(rest);
            }
        }
        None => {
            let older = days.iter().find(|one| one.day < today);
            let line = older.map_or(lines.len() + 1, |one| one.heading + 1);
            let head = trailed(&lines[..line - 1]);
            out.extend(head);
            if !head.is_empty() {
                out.push("");
            }
            out.push(&heading);
            out.push("");
            out.extend(&said);
            let rest = &lines[line - 1..];
            if !rest.is_empty() {
                out.push("");
                out.extend(rest);
            }
        }
    }
    format!("{}{ending}", out.join(ending))
}

pub(crate) fn trailed<'a, 'b>(lines: &'b [&'a str]) -> &'b [&'a str] {
    let keep = lines
        .iter()
        .rposition(|one| !one.trim().is_empty())
        .map_or(0, |at| at + 1);
    &lines[..keep]
}

pub(crate) fn blank_free<'a, 'b>(lines: &'b [&'a str]) -> &'b [&'a str] {
    let from = lines
        .iter()
        .position(|one| !one.trim().is_empty())
        .unwrap_or(lines.len());
    &lines[from..]
}

// A heading in what is written sits under the day, so it never starts a day of its own.
fn under_the_day(said: &str) -> String {
    let mut fenced = tisty_markdown::fences::fencing();
    said.lines()
        .map(|line| {
            if fenced(line) {
                return line.to_string();
            }
            let marks = line.chars().take_while(|one| *one == '#').count();
            match (1..=2).contains(&marks) && line[marks..].starts_with([' ', '\t']) {
                true => format!("###{}", &line[marks..]),
                false => line.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The month a page is of, by what the log says of its book, without opening it.
pub fn month_of(state: &State, kept: &Kept) -> Option<(i16, i8)> {
    let book = state.docs.get(&kept.page_of?).filter(|one| one.diary)?;
    Some((year_of(book)?, kept.title.as_deref().and_then(month_named)?))
}

#[cfg(test)]
#[path = "diary_test.rs"]
mod tests;
