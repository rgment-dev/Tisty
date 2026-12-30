use super::lines::{Line, line, unescaped, unfolded};

pub const BYTES_AT_MOST: usize = 5 * 1024 * 1024;
pub const ITEMS_AT_MOST: usize = 2000;
/// Taken out of all the repeats of a calendar, or put in them.
const LISTED_AT_MOST: usize = 50_000;
const ZONE_AT_MOST: usize = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Event,
    Todo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    pub value: String,
    pub tz: Option<String>,
    pub date_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alarm {
    pub minutes: i64,
    pub from_end: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub kind: Kind,
    pub uid: Option<String>,
    pub summary: String,
    pub start: Option<Stamp>,
    pub due: Option<Stamp>,
    pub end: Option<Stamp>,
    pub duration: Option<i64>,
    pub location: String,
    pub description: String,
    pub rule: Option<String>,
    pub irregular: bool,
    /// The days taken out of its repeat, and those put in.
    pub without: Vec<Stamp>,
    pub also: Vec<Stamp>,
    pub moved: bool,
    /// The turn of a repeat it takes the place of.
    pub replaces: Option<Stamp>,
    pub alarm: Option<Alarm>,
    pub priority: Option<u8>,
    pub done: bool,
    pub cancelled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calendar {
    pub method: Option<String>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unread {
    #[error("this is not a calendar file")]
    NotACalendar,
    #[error("the calendar file is too big")]
    TooBig,
    #[error("the calendar file holds too many entries")]
    TooMany,
}

fn stamp(line: &Line) -> Stamp {
    Written::of(line).stamp(&line.value)
}

fn short(zone: &str) -> &str {
    let cut = zone.char_indices().nth(ZONE_AT_MOST);
    cut.map_or(zone, |(at, _)| &zone[..at])
}

/// How a line writes each of its dates.
struct Written<'a> {
    tz: Option<&'a str>,
    date_only: bool,
}

impl<'a> Written<'a> {
    fn of(line: &'a Line) -> Self {
        Self {
            tz: line.param("TZID").map(short),
            date_only: line
                .param("VALUE")
                .is_some_and(|one| one.eq_ignore_ascii_case("DATE")),
        }
    }

    fn stamp(&self, value: &str) -> Stamp {
        let value = value.trim();
        let bare = value.len() == 8 && value.bytes().all(|one| one.is_ascii_digit());
        Stamp {
            value: value.to_owned(),
            tz: self.tz.map(str::to_owned),
            date_only: self.date_only || bare,
        }
    }
}

/// Several may come in one line, and one of a period says when it ends after its start. None past how many are left.
fn stamps(line: &Line, left: &mut usize) -> Option<Vec<Stamp>> {
    let all = line.value.split(',').count();
    let rest = left.checked_sub(all);
    *left = rest.unwrap_or(0);
    rest?;
    let written = Written::of(line);
    let starts = |one: &str| written.stamp(one.split('/').next().unwrap_or(one));
    Some(line.value.split(',').map(starts).collect())
}

fn blank(kind: Kind) -> Item {
    Item {
        kind,
        uid: None,
        summary: String::new(),
        start: None,
        due: None,
        end: None,
        duration: None,
        location: String::new(),
        description: String::new(),
        rule: None,
        irregular: false,
        without: Vec::new(),
        also: Vec::new(),
        replaces: None,
        moved: false,
        alarm: None,
        priority: None,
        done: false,
        cancelled: false,
    }
}

/// The rule of a repeat told by several, or by too much: nobody follows it, so it is not followed wrongly.
const UNFOLLOWED: &str = "FREQ=SEVERAL";

fn took(item: &mut Item, line: &Line, left: &mut usize) {
    match line.name.as_str() {
        "UID" => item.uid = Some(line.value.trim().to_string()).filter(|one| !one.is_empty()),
        "SUMMARY" => item.summary = unescaped(&line.value).trim().to_string(),
        "LOCATION" => item.location = unescaped(&line.value).trim().to_string(),
        "DESCRIPTION" => item.description = unescaped(&line.value).trim().to_string(),
        "DTSTART" => item.start = Some(stamp(line)),
        "DTEND" => item.end = Some(stamp(line)),
        "DURATION" => item.duration = seconds_in(line.value.trim().trim_start_matches('+')),
        "DUE" => item.due = Some(stamp(line)),
        "RRULE" if item.rule.is_none() => {
            item.rule = Some(line.value.trim().to_ascii_uppercase());
        }
        "RRULE" | "EXRULE" => item.rule = Some(UNFOLLOWED.to_owned()),
        "EXDATE" | "RDATE" => {
            item.irregular = true;
            let Some(listed) = stamps(line, left) else {
                item.rule = Some(UNFOLLOWED.to_owned());
                (item.without, item.also) = (Vec::new(), Vec::new());
                return;
            };
            match line.name.as_str() {
                "EXDATE" => item.without.extend(listed),
                _ => item.also.extend(listed),
            }
        }
        "RECURRENCE-ID" => {
            item.moved = true;
            item.replaces = Some(stamp(line));
        }
        "PRIORITY" => item.priority = line.value.trim().parse().ok(),
        "STATUS" => {
            let said = line.value.trim();
            item.done |= said.eq_ignore_ascii_case("COMPLETED");
            item.cancelled |= said.eq_ignore_ascii_case("CANCELLED");
        }
        "COMPLETED" => item.done = true,
        _ => {}
    }
}

// No alarm rings earlier than a year ahead of what it is for.
const ALARM_AT_MOST: i64 = 366 * 86_400;

/// Only an alarm counted back is kept; one set at a clock time or after its moment is not a reminder.
pub fn before(trigger: &Line) -> Option<Alarm> {
    if trigger
        .param("VALUE")
        .is_some_and(|one| one.eq_ignore_ascii_case("DATE-TIME"))
    {
        return None;
    }
    let from_end = trigger
        .param("RELATED")
        .is_some_and(|one| one.eq_ignore_ascii_case("END"));
    let said = trigger.value.trim();
    let (back, span) = match said.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, said.strip_prefix('+').unwrap_or(said)),
    };
    let seconds = seconds_in(span).filter(|one| *one <= ALARM_AT_MOST)?;
    match (back, seconds) {
        (true, seconds) => Some(Alarm {
            minutes: seconds / 60,
            from_end,
        }),
        (false, 0) => Some(Alarm {
            minutes: 0,
            from_end,
        }),
        _ => None,
    }
}

pub(super) fn seconds_in(span: &str) -> Option<i64> {
    let span = span.strip_prefix('P')?;
    let (days, time) = span.split_once('T').unwrap_or((span, ""));
    let mut seconds = 0i64;
    for (part, units) in [
        (days, [('W', 7 * 86_400), ('D', 86_400)].as_slice()),
        (time, [('H', 3600), ('M', 60), ('S', 1)].as_slice()),
    ] {
        let mut number = String::new();
        for one in part.chars() {
            match units.iter().find(|(unit, _)| *unit == one) {
                Some((_, size)) => {
                    let more = number.parse::<i64>().ok()?.checked_mul(*size)?;
                    seconds = seconds.checked_add(more)?;
                    number.clear();
                }
                None if one.is_ascii_digit() => number.push(one),
                None => return None,
            }
        }
    }
    Some(seconds)
}

pub fn read(text: &str) -> Result<Calendar, Unread> {
    if text.len() > BYTES_AT_MOST {
        return Err(Unread::TooBig);
    }
    let lines: Vec<Line> = unfolded(text.trim_start_matches('\u{feff}'))
        .iter()
        .filter_map(|raw| line(raw))
        .collect();
    let calendar = lines.first().is_some_and(|one| {
        one.name == "BEGIN" && one.value.trim().eq_ignore_ascii_case("VCALENDAR")
    });
    if !calendar {
        return Err(Unread::NotACalendar);
    }
    let mut method = None;
    let mut items = Vec::new();
    let mut open: Option<Item> = None;
    let mut alarmed = false;
    let mut left = LISTED_AT_MOST;
    for one in &lines {
        let block = one.value.trim().to_ascii_uppercase();
        match (one.name.as_str(), block.as_str()) {
            ("BEGIN", "VEVENT") => open = Some(blank(Kind::Event)),
            ("BEGIN", "VTODO") => open = Some(blank(Kind::Todo)),
            ("BEGIN", "VALARM") => alarmed = true,
            ("END", "VALARM") => alarmed = false,
            ("END", "VEVENT" | "VTODO") => {
                items.extend(open.take());
                if items.len() > ITEMS_AT_MOST {
                    return Err(Unread::TooMany);
                }
            }
            ("METHOD", _) if open.is_none() => method = Some(block),
            ("TRIGGER", _) if alarmed => {
                if let Some(item) = open.as_mut()
                    && item.alarm.is_none()
                {
                    item.alarm = before(one);
                }
            }
            _ if alarmed => {}
            _ => {
                if let Some(item) = open.as_mut() {
                    took(item, one, &mut left);
                }
            }
        }
    }
    if method.as_deref() == Some("CANCEL") {
        for item in &mut items {
            item.cancelled = true;
        }
    }
    Ok(Calendar { method, items })
}

// A fold may split a character in two, so lines are joined as bytes before they are read as text.
pub fn read_bytes(bytes: &[u8]) -> Result<Calendar, Unread> {
    if bytes.len() > BYTES_AT_MOST {
        return Err(Unread::TooBig);
    }
    let mut joined = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let fold = match &bytes[at..] {
            [b'\r', b'\n', b' ' | b'\t', ..] => 3,
            [b'\n', b' ' | b'\t', ..] => 2,
            _ => 0,
        };
        if fold > 0 {
            at += fold;
            continue;
        }
        joined.push(bytes[at]);
        at += 1;
    }
    read(&String::from_utf8_lossy(&joined))
}
