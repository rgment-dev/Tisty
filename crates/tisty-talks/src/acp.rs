//! What Tisty reads of the messages of version 1. What it does not know is passed over, never refused.

use serde_json::Value;

use crate::pieces::{Diff, Does, Planned, Step, TEXT_AT_MOST, Tool};

pub const VERSION: u64 = 1;

/// Few enough to draw, however many a tool says it touched.
const PATHS_AT_MOST: usize = 200;
const DIFFS_AT_MOST: usize = 200;

fn text(of: &Value, key: &str) -> Option<String> {
    of[key].as_str().map(str::to_owned)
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
        name: text(&said["agentInfo"], "name"),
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
    said["configOptions"]
        .is_array()
        .then(|| all(said, "configOptions").filter_map(choice).collect())
}

fn choice(said: &Value) -> Option<Choice> {
    let id = text(said, "id")?;
    let title = text(said, "name").unwrap_or_else(|| id.clone());
    if let Some(on) = said["currentValue"].as_bool() {
        let named = |value: bool| Named {
            value: value.to_string(),
            title: value.to_string(),
        };
        return Some(Choice {
            id,
            title,
            value: on.to_string(),
            values: vec![named(true), named(false)],
            yes_or_no: true,
        });
    }
    let one = |said: &Value| {
        let value = text(said, "value")?;
        let title = text(said, "name").unwrap_or_else(|| value.clone());
        Some(Named { value, title })
    };
    let mut values = Vec::new();
    for said in all(said, "options") {
        match said["options"].is_array() {
            true => values.extend(all(said, "options").filter_map(one)),
            false => values.extend(one(said)),
        }
    }
    Some(Choice {
        id,
        title,
        value: text(said, "currentValue")?,
        values,
        yes_or_no: false,
    })
}

/// The mode it is in and those it offers, as an agent with no options of its own says them.
pub fn modes(said: &Value) -> (Option<String>, Vec<String>) {
    let said = &said["modes"];
    let offered = all(said, "availableModes").filter_map(|one| text(one, "id"));
    (text(said, "currentModeId"), offered.collect())
}

pub fn words(content: &Value) -> Option<&str> {
    match content["type"].as_str()? {
        "text" => content["text"].as_str(),
        "resource" => content["resource"]["text"].as_str(),
        _ => None,
    }
}

fn cut(mut said: String) -> (String, bool) {
    if said.len() <= TEXT_AT_MOST {
        return (said, false);
    }
    said.truncate(said.floor_char_boundary(TEXT_AT_MOST));
    (said, true)
}

fn does(kind: &str) -> Does {
    match kind {
        "read" | "fetch" => Does::Read,
        "edit" | "delete" | "move" => Does::Change,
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
    }
}

/// Puts what a call says over what was known of it: what it leaves out stays as it was.
pub fn tool_told(tool: &mut Tool, said: &Value) {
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
    }
    if said["locations"].is_array() {
        let paths = all(said, "locations").filter_map(|one| text(one, "path"));
        tool.paths = paths.collect();
        tool.cut |= tool.paths.len() > PATHS_AT_MOST;
        tool.paths.truncate(PATHS_AT_MOST);
    }
    if said["content"].is_array() {
        content_told(tool, said);
    }
}

fn content_told(tool: &mut Tool, said: &Value) {
    let mut room = TEXT_AT_MOST;
    let mut keep = |said: String| {
        let (mut said, mut short) = cut(said);
        if said.len() > room {
            said.truncate(said.floor_char_boundary(room));
            short = true;
        }
        room -= said.len();
        (said, short)
    };
    let mut output = String::new();
    tool.diffs.clear();
    for one in all(said, "content") {
        match one["type"].as_str() {
            Some("diff") if tool.diffs.len() < DIFFS_AT_MOST => {
                let (now, short) = keep(text(one, "newText").unwrap_or_default());
                let was = text(one, "oldText").map(&mut keep);
                tool.cut |= short || was.as_ref().is_some_and(|(_, short)| *short);
                tool.diffs.push(Diff {
                    path: text(one, "path").unwrap_or_default(),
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
                let (said, short) = keep(said.to_owned());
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
    all(said, "entries").filter_map(planned).collect()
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

/// What the agent wants to do, for the person to say yes or no to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wants {
    pub tool: Tool,
    /// The very arguments of it, as the agent sent them, in JSON.
    pub with: Option<String>,
    /// The option of a yes, and what the agent calls it, which may promise more than this once.
    pub once: Option<(String, String)>,
    pub no: Option<String>,
}

impl Wants {
    /// Whether the person may say yes: only where all that is asked for is there to be read.
    pub fn may_be_granted(&self) -> bool {
        self.once.is_some()
    }
}

/// The only yes is the one for this once: one for always would be the agent's to remember, where Tisty cannot take it back.
pub fn wants(call: &Call, options: &Value, whole: bool) -> Wants {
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
    let told =
        !tool.title.is_empty() || with.is_some() || tool.output.is_some() || !tool.diffs.is_empty();
    let readable = whole && short && told && !tool.cut;
    let each: Vec<(&str, &str, &str)> = options
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| {
            let name = one["name"].as_str().unwrap_or_default();
            Some((one["kind"].as_str()?, one["optionId"].as_str()?, name))
        })
        .collect();
    // The one of its kind, under an id no other has: two of either would leave to chance what the agent hears.
    let only = |kind: &str| {
        let mut of_it = each.iter().filter(|one| one.0 == kind);
        let one = of_it.next().filter(|_| of_it.next().is_none())?;
        let same = each.iter().filter(|other| other.1 == one.1).count();
        (same == 1).then(|| (one.1.to_owned(), one.2.to_owned()))
    };
    Wants {
        tool,
        with: with.filter(|_| short),
        once: only("allow_once").filter(|_| readable),
        no: only("reject_once").map(|(id, _)| id),
    }
}

#[cfg(test)]
#[path = "acp_test.rs"]
mod tests;
