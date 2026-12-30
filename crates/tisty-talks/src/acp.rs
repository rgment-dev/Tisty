//! What Tisty reads of the messages of version 1. What it does not know is passed over, never refused.

use serde_json::Value;

use crate::pieces::{About, Diff, Does, Planned, Step, TEXT_AT_MOST, Tool, names};

pub const VERSION: u64 = 1;

/// Few enough to draw, however many a tool says it touched.
const PATHS_AT_MOST: usize = 200;
const DIFFS_AT_MOST: usize = 200;
const STEPS_AT_MOST: usize = 200;
const OFFERED_AT_MOST: usize = 500;
const ANSWERS_AT_MOST: usize = 50;
const LONGEST_NAME: usize = 1024;
const LONGEST_TITLE: usize = 16 * 1024;
const LONGEST_PATH: usize = 4096;
/// Blank enough to push what comes after it out of sight.
const BLANK_AT_MOST: usize = 100;

fn text(of: &Value, key: &str) -> Option<String> {
    of[key].as_str().map(str::to_owned)
}

/// A name of the agent's, to be said back to it as it came. One this long is none.
fn name(of: &Value, key: &str) -> Option<String> {
    text(of, key).filter(|name| name.len() <= LONGEST_NAME)
}

fn title(of: &Value, key: &str) -> Option<String> {
    Some(fitting(text(of, key)?, LONGEST_TITLE).0)
}

fn all<'a>(of: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> + use<'a> {
    of[key].as_array().into_iter().flatten()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Greeted {
    pub version: Option<u64>,
    pub name: Option<String>,
    pub loads: bool,
    pub resumes: bool,
    pub closes: bool,
    pub tells_who: bool,
    pub images: bool,
}

pub fn greeted(said: &Value) -> Greeted {
    let can = &said["agentCapabilities"];
    let session = &can["sessionCapabilities"];
    Greeted {
        version: said["protocolVersion"].as_u64(),
        name: name(&said["agentInfo"], "name"),
        loads: can["loadSession"].as_bool().unwrap_or_default(),
        resumes: session["resume"].is_object(),
        closes: session["close"].is_object(),
        tells_who: can["auth"]["status"].is_object(),
        images: can["promptCapabilities"]["image"]
            .as_bool()
            .unwrap_or_default(),
    }
}

pub fn signed_out(status: &Value) -> bool {
    status["state"].as_str() == Some("unauthenticated")
}

/// Something the agent lets one choose, as its model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub title: String,
    pub value: String,
    pub values: Vec<Named>,
    /// Whether it is yes or no, which goes back as such and not as words.
    pub yes_or_no: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub value: String,
    pub title: String,
}

pub fn choices(said: &Value) -> Option<Vec<Choice>> {
    said["configOptions"].is_array().then(|| {
        let choices = all(said, "configOptions").filter_map(choice);
        choices.take(OFFERED_AT_MOST).collect()
    })
}

/// What that option is set to, where it is there once and says so.
pub fn only_value(said: &Value, option: &str) -> Option<String> {
    let mut named = all(said, "configOptions").filter(|one| one["id"] == option);
    let one = named.next().filter(|_| named.next().is_none())?;
    name(one, "currentValue")
}

fn choice(said: &Value) -> Option<Choice> {
    let id = name(said, "id")?;
    let called = title(said, "name").unwrap_or_else(|| id.clone());
    if let Some(on) = said["currentValue"].as_bool() {
        let named = |value: bool| Named {
            value: value.to_string(),
            title: value.to_string(),
        };
        return Some(Choice {
            id,
            title: called,
            value: on.to_string(),
            values: vec![named(true), named(false)],
            yes_or_no: true,
        });
    }
    let one = |said: &Value| {
        let value = name(said, "value")?;
        let title = title(said, "name").unwrap_or_else(|| value.clone());
        Some(Named { value, title })
    };
    let mut values = Vec::new();
    for said in all(said, "options").take(OFFERED_AT_MOST) {
        match said["options"].is_array() {
            true => values.extend(all(said, "options").filter_map(one)),
            false => values.extend(one(said)),
        }
    }
    values.truncate(OFFERED_AT_MOST);
    Some(Choice {
        id,
        title: called,
        value: name(said, "currentValue")?,
        values,
        yes_or_no: false,
    })
}

/// The mode it is in and those it offers, as an agent with no options of its own says them.
pub fn modes(said: &Value) -> (Option<String>, Vec<String>) {
    let said = &said["modes"];
    let offered = all(said, "availableModes").filter_map(|one| name(one, "id"));
    let offered = offered.take(OFFERED_AT_MOST).collect();
    (name(said, "currentModeId"), offered)
}

/// The mode it says it went into.
pub fn mode(said: &Value) -> Option<String> {
    name(said, "currentModeId")
}

/// What it calls a conversation.
pub fn session(said: &Value) -> Option<String> {
    name(said, "sessionId")
}

/// What it may be told by its name, and what each does.
pub fn commands(said: &Value) -> Vec<Command> {
    let one = |one: &Value| {
        Some(Command {
            name: name(one, "name")?,
            text: title(one, "description").unwrap_or_default(),
        })
    };
    let all = all(said, "availableCommands").filter_map(one);
    all.take(OFFERED_AT_MOST).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub name: String,
    pub text: String,
}

/// A word of the agent about itself, as long as a piece may be.
pub fn notice(said: &Value) -> String {
    let words = ["title", "description"].map(|key| said[key].as_str());
    let words: Vec<&str> = words.into_iter().flatten().collect();
    cut(words.join("\n")).0
}

pub fn words(content: &Value) -> Option<&str> {
    match content["type"].as_str()? {
        "text" => content["text"].as_str(),
        "resource" => content["resource"]["text"].as_str(),
        "resource_link" => content["name"].as_str(),
        _ => None,
    }
}

fn cut(said: String) -> (String, bool) {
    fitting(said, TEXT_AT_MOST)
}

/// As much of it as fits, by whole lines: half a password reads as any other word.
fn fitting(mut said: String, most: usize) -> (String, bool) {
    if said.len() <= most {
        return (said, false);
    }
    let fits = &said[..said.floor_char_boundary(most)];
    said.truncate(fits.rfind('\n').unwrap_or_default());
    (said, true)
}

fn does(kind: &str) -> Does {
    match kind {
        "read" | "fetch" => Does::Read,
        "edit" => Does::Change,
        "delete" => Does::Delete,
        "move" => Does::Move,
        "execute" => Does::Run,
        "search" => Does::Search,
        _ => Does::Other,
    }
}

fn step(said: &str) -> Step {
    match said {
        "in_progress" => Step::Running,
        "completed" => Step::Done,
        "failed" => Step::Failed,
        _ => Step::Pending,
    }
}

pub fn no_tool() -> Tool {
    Tool {
        title: String::new(),
        does: Does::Other,
        step: Step::Pending,
        paths: Vec::new(),
        diffs: Vec::new(),
        output: None,
        cut: false,
        unended: false,
        about: About::default(),
    }
}

/// Puts what a call says over what was known of it: what it leaves out stays as it was.
pub fn tool_told(tool: &mut Tool, said: &Value) {
    // What came in a shape Tisty does not read is not there to be shown.
    tool.cut |= odd(&said["title"], Value::is_string)
        || odd(&said["kind"], Value::is_string)
        || odd(&said["locations"], Value::is_array)
        || odd(&said["content"], Value::is_array);
    if let Some(title) = text(said, "title") {
        let (title, short) = cut(title);
        tool.title = title;
        tool.cut |= short;
    }
    if let Some(kind) = said["kind"].as_str() {
        tool.does = does(kind);
    }
    if let Some(status) = said["status"].as_str() {
        tool.step = step(status);
        // With no word of what it brought, that is still what it was as it was left.
        tool.unended &= !said["content"].is_array();
    }
    if said["locations"].is_array() {
        let paths = all(said, "locations").filter_map(path);
        tool.paths = paths.take(PATHS_AT_MOST).collect();
        tool.cut |= tool.paths.len() < all(said, "locations").count();
    }
    if said["content"].is_array() {
        content_told(tool, said);
    }
    named(tool, said);
}

/// Keeps what may name a file of variables in all that is said of a call. What was named once stays, whatever is said after.
fn named(tool: &mut Tool, said: &Value) {
    let mut all_of = |text: Option<&str>| {
        for one in text.into_iter().flat_map(names) {
            tool.about.note(one);
        }
    };
    all_of(said["title"].as_str());
    for one in all(said, "locations") {
        all_of(one["path"].as_str());
    }
    for one in all(said, "content") {
        all_of(one["path"].as_str());
        all_of(one["content"]["uri"].as_str());
        all_of(one["content"]["resource"]["uri"].as_str());
    }
    called_with(&said["rawInput"], &mut tool.about);
}

fn called_with(said: &Value, about: &mut About) {
    match said {
        Value::String(text) => {
            let (mut at, text) = (0, text.as_str());
            for one in names(text) {
                let from = at + text[at..].find(one).unwrap_or_default();
                at = from + one.len();
                // In code the variables of the program itself are read by a name that looks like a file.
                let bare = one.trim_start_matches('.');
                let of_code = matches!(bare, "process.env" | "import.meta.env")
                    && bare != text
                    && !text[..from].ends_with(['/', '\\']);
                if !of_code {
                    about.note(one);
                }
            }
        }
        Value::Array(each) => each.iter().for_each(|one| called_with(one, about)),
        Value::Object(each) => {
            for (name, one) in each {
                names(name).for_each(|name| about.note(name));
                called_with(one, about);
            }
        }
        _ => {}
    }
}

fn path(of: &Value) -> Option<String> {
    text(of, "path").filter(|path| path.len() <= LONGEST_PATH)
}

fn odd(said: &Value, right: fn(&Value) -> bool) -> bool {
    !said.is_null() && !right(said)
}

fn content_told(tool: &mut Tool, said: &Value) {
    let mut room = TEXT_AT_MOST;
    let mut keep = |said: String| {
        let (said, short) = fitting(said, room);
        room -= said.len();
        (said, short)
    };
    let mut output = String::new();
    tool.diffs.clear();
    for one in all(said, "content") {
        match one["type"].as_str() {
            Some("diff") if tool.diffs.len() < DIFFS_AT_MOST => {
                let at = path(one);
                tool.cut |= at.is_none()
                    || !one["newText"].is_string()
                    || odd(&one["oldText"], Value::is_string);
                let (now, short) = keep(text(one, "newText").unwrap_or_default());
                let was = text(one, "oldText").map(&mut keep);
                tool.cut |= short || was.as_ref().is_some_and(|(_, short)| *short);
                tool.diffs.push(Diff {
                    path: at.unwrap_or_default(),
                    was: was.map(|(was, _)| was),
                    now,
                });
            }
            Some("content") => {
                // A picture or a sound is not words, and whoever reads the rest is told that something is not there.
                let Some(said) = words(&one["content"]) else {
                    tool.cut = true;
                    continue;
                };
                let from = match one["content"]["type"].as_str() {
                    Some("resource_link") => &one["content"]["uri"],
                    _ => &one["content"]["resource"]["uri"],
                };
                tool.cut |= odd(from, Value::is_string);
                let from = from.as_str();
                let said = from.map_or_else(|| said.to_owned(), |from| format!("{from}\n{said}"));
                let (said, short) = keep(said);
                tool.cut |= short;
                if !output.is_empty() {
                    output.push('\n');
                }
                output.push_str(&said);
            }
            _ => tool.cut = true,
        }
    }
    tool.output = (!output.is_empty()).then_some(output);
}

pub fn plan(said: &Value) -> Vec<Planned> {
    let planned = |one: &Value| {
        Some(Planned {
            text: text(one, "content")?,
            step: step(one["status"].as_str().unwrap_or_default()),
        })
    };
    let mut room = TEXT_AT_MOST;
    let mut steps: Vec<Planned> = all(said, "entries").filter_map(planned).collect();
    steps.truncate(STEPS_AT_MOST);
    for one in &mut steps {
        one.text = fitting(std::mem::take(&mut one.text), room).0;
        room -= one.text.len();
    }
    steps
}

/// A call of a tool as the agent told it, every part of it, for what the person is shown is made from nothing else.
#[derive(Debug, Clone, Default)]
pub struct Call {
    said: serde_json::Map<String, Value>,
    pub weight: usize,
}

impl Call {
    /// Puts what is new over what was known.
    pub fn told(&mut self, said: &Value) {
        for (key, value) in said.as_object().into_iter().flatten() {
            if !value.is_null() && SHOWN.contains(&key.as_str()) {
                self.said.insert(key.clone(), value.clone());
            }
        }
        self.weight = self.said.values().map(held).sum();
    }

    /// Whether it ended, so nothing more is asked of it.
    pub fn is_over(&self) -> bool {
        let status = self.said.get("status").and_then(Value::as_str);
        matches!(status.map(step), Some(Step::Done | Step::Failed))
    }
}

/// What a call says that a person can read. The rest is between the agent and its own memory.
const SHOWN: [&str; 6] = [
    "title",
    "kind",
    "status",
    "locations",
    "content",
    "rawInput",
];

// Near enough to what it takes held: an empty list weighs nothing written down and a good deal in memory.
fn held(said: &Value) -> usize {
    const EACH: usize = 72;
    EACH + match said {
        Value::String(text) => text.len(),
        Value::Array(all) => all.iter().map(held).sum(),
        Value::Object(all) => all
            .iter()
            .map(|(key, one)| EACH + key.len() + held(one))
            .sum(),
        _ => 0,
    }
}

/// The answers the agent takes to what it asks leave for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Offered {
    /// The option of a yes, and what the agent calls it, which may promise more than this once.
    pub once: Option<(String, String)>,
    pub no: Option<String>,
}

/// The only yes is the one for this once: one for always would be the agent's to remember, where Tisty cannot take it back.
pub fn offered(options: &Value) -> Offered {
    let each = options.as_array().map(Vec::as_slice).unwrap_or_default();
    if each.len() > ANSWERS_AT_MOST {
        return Offered::default();
    }
    // The one of its kind, under an id no other has: two of either would leave to chance what the agent hears.
    let only = |kind: &str| {
        let mut of_it = each.iter().filter(|one| one["kind"] == kind);
        let one = of_it.next().filter(|_| of_it.next().is_none())?;
        let id = name(one, "optionId")?;
        let same = each.iter().filter(|other| other["optionId"] == id.as_str());
        let called = text(one, "name").unwrap_or_default();
        (same.count() == 1 && called.len() <= LONGEST_NAME).then_some((id, called))
    };
    Offered {
        once: only("allow_once"),
        no: only("reject_once").map(|(id, _)| id),
    }
}

/// What the agent wants to do, for the person to say yes or no to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wants {
    pub tool: Tool,
    /// The very arguments of it, as the agent sent them, in JSON.
    pub with: Option<String>,
    /// Whether some of it draws as nothing, or as something else than it is, which whoever shows it has to tell.
    pub hides: bool,
    pub offered: Offered,
}

impl Wants {
    /// Whether the person may say yes: only where all that is asked for is there to be read.
    pub fn may_be_granted(&self) -> bool {
        self.offered.once.is_some()
    }
}

pub fn wants(call: &Call, offered: &Offered, whole: bool) -> Wants {
    let said = Value::Object(call.said.clone());
    let mut tool = no_tool();
    tool_told(&mut tool, &said);
    let empty = |it: &Value| match it {
        Value::Null => true,
        Value::Object(all) => all.is_empty(),
        Value::Array(all) => all.is_empty(),
        Value::String(text) => text.is_empty(),
        _ => false,
    };
    let with = said
        .get("rawInput")
        .filter(|it| !empty(it))
        .map(Value::to_string);
    let short = with.as_ref().is_none_or(|with| with.len() <= TEXT_AT_MOST);
    let seen = |one: char| !one.is_whitespace() && !unseen(one);
    let told = tool.title.chars().any(seen)
        || with.is_some()
        || tool.output.is_some()
        || !tool.diffs.is_empty();
    let readable = whole && short && told && !tool.cut;
    let with = with.filter(|_| short);
    let diffs = tool.diffs.iter();
    let called = offered.once.as_ref().map(|(_, called)| called);
    let hides = std::iter::once(&tool.title)
        .chain(called)
        .chain(&with)
        .chain(&tool.output)
        .chain(&tool.paths)
        .chain(diffs.flat_map(|one| [&one.path, &one.now].into_iter().chain(&one.was)))
        .any(|text| hides(text));
    let mut offered = offered.clone();
    offered.once = offered.once.filter(|_| readable);
    Wants {
        tool,
        with,
        hides,
        offered,
    }
}

fn hides(text: &str) -> bool {
    let (mut before, mut blank) = (None, 0);
    text.chars().any(|one| {
        blank = if one.is_whitespace() { blank + 1 } else { 0 };
        // A file may begin with its mark, and emoji are joined by one that takes no room.
        let meant = match one {
            '\u{FEFF}' => before.is_none(),
            '\u{200D}' => before.is_some_and(|before| before > '\u{2100}'),
            _ => false,
        };
        before = Some(one);
        blank >= BLANK_AT_MOST || (unseen(one) && !meant)
    })
}

// Those that take no room, and those that turn around the ones after them.
fn unseen(one: char) -> bool {
    (one.is_control() && !matches!(one, '\n' | '\r' | '\t'))
        || matches!(one,
            '\u{AD}' | '\u{34F}' | '\u{61C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{E0000}'..='\u{E0FFF}' | '\u{115F}' | '\u{1160}' | '\u{2800}' | '\u{3164}' | '\u{FFA0}')
}

#[cfg(test)]
#[path = "acp_test.rs"]
mod tests;
