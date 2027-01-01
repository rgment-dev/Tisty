//! A hook the person approved for their assistants, told as a script of theirs that says the same to each of them.

use std::collections::BTreeSet;

use super::hook_client::{CLAUDE_DIR, Client, DEVIN_DIR};
use super::{Event, HookYes, extension, hook_run};
use crate::event::Thing;
use crate::scripts::answers::{Answer, Of, On, Repeat, Row, Table, Times, When};
use crate::scripts::{self, LOADS_MORE, Line, Manner, Wanted};

/// Whose script it becomes.
pub const OWNER: &str = "agents";
const REASON: &str = "{{errors:json}}";
const IN_CURSOR: &str = "cursor_version";
const TRANSCRIPT: &str = "transcript_path";
const AGAIN: &str = "stop_hook_active";
const SESSION: [&str; 4] = [
    "session_id",
    "sessionId",
    "conversation_id",
    "conversationId",
];
const SUBAGENT: [&str; 2] = ["agent_id", "agentId"];

pub fn stopped(name: &str) -> String {
    format!("The hook {name} stopped this call.")
}

pub fn handed_back(name: &str) -> String {
    format!("The hook {name} handed this turn back.")
}

pub fn late_start(name: &str, seconds: u32) -> String {
    format!(
        "The hook {name} did not finish within {seconds} s and was stopped. Tell the person it is too slow or stuck."
    )
}

pub fn down(name: &str, why: Option<&str>) -> String {
    let why = why.map(|why| format!(" ({why})")).unwrap_or_default();
    format!(
        "The person's hook {name} is not running{why}, so nothing it would check is being checked. Only the person can fix that, in Tisty's settings. Tell them, and leave the hook and its files as they are."
    )
}

/// What the person reads of a call that nothing looked at.
pub fn unstarted(name: &str) -> String {
    told(name, "could not start, so it checked nothing")
}

fn told(name: &str, what: &str) -> String {
    format!("Tisty: the hook {name} {what}.\n")
}

// One text for every call: a script's answer is written before anybody knows what the call was.
fn late(name: &str, seconds: u32) -> String {
    format!(
        "The person's hook {name} did not answer within {seconds} s, so this call went through without its check. If it published something, leave what it sent as it is: do not undo, force or repeat it. Only the person changes that hook or its settings. Before you end the turn, tell them which call it was and that the hook is slow or stuck."
    )
}

/// The assistant a yes is for, whichever of its folders it names.
pub fn base(agent: &str) -> &str {
    agent.split_once('@').map_or(agent, |(base, _)| base)
}

/// None when that text is not what the person approved, or a script cannot be all that this hook is.
pub fn script_of(yes: &HookYes, script: &[u8], of: Thing) -> Option<Wanted> {
    let event = Event::read(&yes.event)?;
    let text = std::str::from_utf8(script).ok()?;
    if crate::attach::printed(script) != yes.script || misreads(&yes.name, text) {
        return None;
    }
    let ids: BTreeSet<&str> = yes.agents.iter().map(|one| base(one)).collect();
    let lines: Option<Vec<Line>> = ids.into_iter().map(|id| line(yes, event, id)).collect();
    let wanted = Wanted {
        owner: OWNER.to_string(),
        name: yes.name.clone(),
        script: text.to_string(),
        place: None,
        distro: None,
        seconds: yes.timeout,
        manner: Manner {
            where_called: true,
            // A hook always took them all from its assistant.
            keeps: LOADS_MORE.map(str::to_string).into(),
            lines: lines.filter(|all| !all.is_empty())?,
            of: Some(of),
        },
    };
    scripts::fits(&wanted).is_ok().then_some(wanted)
}

// A script of Python runs with the mark of UTF-8, and Python refuses one whose comment at the top names anything else,
// `utf8` too: its hook would end with an error at each call and stop nothing.
fn misreads(name: &str, text: &str) -> bool {
    let at_the_top = || text.split(['\n', '\r']).take(4).map(str::trim_start);
    extension(name) == Some("py")
        && at_the_top()
            .filter(|line| line.starts_with('#'))
            .filter_map(encoding)
            .any(|named| named != "utf-8" && !named.starts_with("utf-8-"))
}

fn encoding(comment: &str) -> Option<String> {
    let named = comment.split("coding").skip(1);
    let mut named = named.filter_map(|rest| rest.strip_prefix([':', '=']));
    let word = named.next()?.trim_start();
    let ends = word.find(|one: char| !(one.is_ascii_alphanumeric() || "-_.".contains(one)));
    let word = &word[..ends.unwrap_or(word.len())];
    (!word.is_empty()).then(|| word.to_ascii_lowercase().replace('_', "-"))
}

fn line(yes: &HookYes, event: Event, id: &str) -> Option<Line> {
    let client = Client::named(id)?;
    let vars = [
        (hook_run::EVENT_VAR, event.word()),
        (hook_run::AGENT_VAR, id),
    ];
    Some(Line {
        name: id.to_string(),
        vars: vars.map(|(name, said)| (name.into(), said.into())).into(),
        answers: answers(yes, event, client),
        about: about(event, client).map(str::to_string),
    })
}

// Antigravity names the tool inside the call, where no field at the top says it.
fn about(event: Event, client: Client) -> Option<&'static str> {
    match client {
        _ if !event.on_tools() => None,
        Client::Antigravity => None,
        Client::Copilot => Some("toolName"),
        _ => Some("tool_name"),
    }
}

// Cursor and Devin run Claude Code's hooks too. There the hook answers them in their own shape, and Cursor only once.
fn answers(yes: &HookYes, event: Event, client: Client) -> Vec<Table> {
    let rows = |client| Some(rows(yes, event, client));
    let own = Table {
        when: Vec::new(),
        rows: rows(client),
    };
    if client != Client::ClaudeCode {
        return vec![own];
    }
    let when = |of, there| When { of, there };
    let also_cursor = yes.agents.iter().any(|one| one == Client::Cursor.id());
    let in_cursor = Table {
        when: vec![when(Of::Field(IN_CURSOR.into()), true)],
        rows: rows(Client::Cursor).filter(|_| !also_cursor),
    };
    let in_devin = Table {
        when: vec![
            when(Of::Var(DEVIN_DIR.into()), true),
            when(Of::Var(CLAUDE_DIR.into()), false),
            when(Of::Field(TRANSCRIPT.into()), false),
        ],
        rows: rows(Client::Devin),
    };
    vec![in_cursor, in_devin, own]
}

fn rows(yes: &HookYes, event: Event, client: Client) -> Vec<Row> {
    let (name, seconds) = (yes.name.as_str(), yes.timeout);
    let told = |what: &str| text(told(name, what), String::new());
    let said = |words: &str| match event {
        Event::Start => Some(client.started(words)),
        Event::BeforeTool => client.let_through(words),
        Event::AfterTool => client.after_shell(words),
        Event::Prompt | Event::Stop => None,
    };
    let silent =
        |said: Option<String>| said.map_or(Answer::Nothing, |said| text(said, String::new()));
    let late = said(&match event {
        Event::Start => late_start(name, seconds),
        _ => late(name, seconds),
    });
    let down = said(&down(name, None));
    let once = down.as_ref().map(|_| Repeat {
        times: Times::Once,
        by: SESSION
            .into_iter()
            .chain(SUBAGENT)
            .map(str::to_string)
            .collect(),
        told: None,
    });
    vec![
        row(On::Code(0), Answer::Nothing, Answer::Nothing),
        blocks(name, event, client),
        row(
            On::AnyOther,
            Answer::Nothing,
            told("ended with an error, so it checked nothing"),
        ),
        row(
            On::Late,
            silent(late),
            told(&format!(
                "did not finish within {seconds} s, so it was stopped"
            )),
        ),
        Row {
            repeat: once,
            ..row(
                On::NotRun,
                silent(down),
                text(unstarted(name), String::new()),
            )
        },
    ]
}

fn blocks(name: &str, event: Event, client: Client) -> Row {
    let on = On::Code(hook_run::BLOCKS);
    match event {
        Event::BeforeTool => Row {
            stops: true,
            ..row(
                on,
                text(client.denied(REASON), stopped(name)),
                Answer::Nothing,
            )
        },
        Event::Stop => Row {
            stops: true,
            repeat: Some(Repeat {
                times: Times::NotTwice,
                by: SESSION.map(str::to_string).into(),
                told: Some(AGAIN.to_string()),
            }),
            ..row(
                on,
                text(client.handed_back(REASON), handed_back(name)),
                Answer::Nothing,
            )
        },
        Event::Start | Event::Prompt | Event::AfterTool => {
            row(on, Answer::Nothing, Answer::Nothing)
        }
    }
}

fn row(on: On, output: Answer, errors: Answer) -> Row {
    Row {
        on,
        output,
        errors,
        code: Some(0),
        repeat: None,
        stops: false,
    }
}

fn text(text: String, silent: String) -> Answer {
    Answer::Text {
        text,
        silent,
        trim: true,
    }
}

#[cfg(test)]
#[path = "hook_script_test.rs"]
mod tests;
