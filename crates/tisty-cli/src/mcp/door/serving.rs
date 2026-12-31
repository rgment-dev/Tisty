use std::io::{BufRead, Write};
use std::process::ExitCode;

use serde_json::{Value, json};
use tisty_core::Paths;
use tisty_core::witness::{self, Fact};

use super::calling::{called, vetted};
use super::jsonrpc::{self, Tally, discovered, fault, introduced, legacy_greeting, reply, wrong};
use super::{handed, handing, lenient, masking, prompts, resources, witnessed};
use crate::mcp::documents::guards;
use crate::mcp::kept::call_ended::Ended;
use crate::mcp::kept::cause::CAUSE;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::{effects, prints, quoting, read_as, who_leads};
use crate::mcp::turns::open_task;
use crate::mcp::workspace::catalogue::tools;

pub(in crate::mcp) const VERSIONS: [&str; 3] = ["2026-07-28", "2025-11-25", "2025-06-18"];

pub(in crate::mcp) const TOOLS_STAY_FRESH: i64 = 3_600_000;

pub(in crate::mcp) fn served(paths: &Paths, tally: &mut Tally) -> anyhow::Result<ExitCode> {
    let mut stdin = std::io::stdin().lock();
    let mut born = handing::Born::now();
    let mut handed = handed::Handed::now();
    let mut greeting: Option<String> = None;
    let mut open = open_task::OpenTask::default();
    who_leads::seated(paths);

    // Bytes, not lines: one stray non-UTF-8 byte would end the session and every request behind.
    let mut raw = Vec::new();
    while stdin.read_until(b'\n', &mut raw)? > 0 {
        let line = String::from_utf8_lossy(&raw).into_owned();
        raw.clear();
        if line.trim().is_empty() {
            continue;
        }
        if let Some(ended) = born.hand_over(greeting.as_deref(), &line, &mut stdin) {
            return ended;
        }
        if handing::greets(&line) {
            greeting = Some(line.clone());
        }
        let notice = handed.heard(&line, handed::started_by_tisty);
        let said = answer(paths, &line, tally, &mut open)
            .map(|said| handed_answer(&mut handed, &line, said));
        if notice.is_none() && said.is_none() {
            continue;
        }
        let mut out = std::io::stdout().lock();
        for said in notice.into_iter().map(str::to_string).chain(said) {
            writeln!(out, "{said}")?;
        }
        out.flush()?;
    }
    Ok(ExitCode::SUCCESS)
}

fn handed_answer(handed: &mut handed::Handed, line: &str, said: String) -> String {
    if !handed.owes_word() {
        return said;
    }
    let method = serde_json::from_str::<Value>(line).ok().and_then(|asked| {
        asked
            .get("method")
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    let Some(method) = method else {
        return said;
    };
    let Ok(mut answer) = serde_json::from_str::<Value>(&said) else {
        return said;
    };
    handed.answered(&method, &mut answer);
    answer.to_string()
}

/// What the client called itself, kept for the session — one process serves one client — so
/// every event written from here says which hand spoke. Nothing decides on it.
fn answer(
    paths: &Paths,
    line: &str,
    tally: &mut Tally,
    open: &mut open_task::OpenTask,
) -> Option<String> {
    let asked: Value = match serde_json::from_str(line) {
        Ok(asked) => asked,
        Err(why) => {
            witness::standing(
                witness::channel::DOOR,
                "the door was sent a line it could not read",
                &[
                    ("code", Fact::Count(32700)),
                    ("kind", Fact::Code(witnessed::unreadable(&why))),
                ],
            );
            return Some(fault(Value::Null, -32700, &format!("parse error: {why}")));
        }
    };
    if asked.is_array() {
        witness::standing(
            witness::channel::DOOR,
            "the door was sent a batch",
            &[("code", Fact::Count(32600))],
        );
        return Some(fault(
            Value::Null,
            -32600,
            "one message per line, not a batch",
        ));
    }
    let id = asked.get("id").cloned();
    let method = asked.get("method").and_then(Value::as_str).unwrap_or("");

    // A notification has no id and takes no answer, whatever it says.
    let id = id?;
    let params = asked.get("params").cloned().unwrap_or(json!({}));

    if matches!(method, "server/discover" | "initialize") {
        introduced(&params);
    }

    guards::asking::afresh();
    let clock = witnessed::Clock::starts();
    Some(match method {
        "server/discover" => reply(id, discovered()),
        "initialize" => reply(id, legacy_greeting(&params)),
        "ping" => reply(id, json!({})),
        "prompts/list" => reply(id, prompts::listed()),
        "prompts/get" => aside(&clock, "prompts/get", id, prompts::got(paths, &params)),
        "resources/list" => aside(
            &clock,
            "resources/list",
            id,
            resources::listed(paths, &params),
        ),
        "resources/templates/list" => reply(id, resources::templates()),
        "resources/read" => aside(
            &clock,
            "resources/read",
            id,
            resources::read(paths, &params).map(|said| masking::answer_masked(paths, said)),
        ),
        "tools/list" => reply(
            id,
            json!({
                "resultType": "complete",
                "tools": tools(),
                "ttlMs": TOOLS_STAY_FRESH,
                "cacheScope": "public",
            }),
        ),
        "tools/call" => {
            CAUSE.take();
            read_as::afresh();
            tally.calls += 1;
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let (stage, check, done, aimed) = match vetted(name, &params) {
                Ok((args, taken)) => {
                    guards::asking::noted(paths, name, &args);
                    let args = lenient::as_meant(paths, name, args);
                    let args = prints::filled(paths, name, args);
                    let aimed = open_task::aimed(&args);
                    let asked = args.clone();
                    prints::before(paths, name, &asked);
                    let done = called(paths, name, args, taken.as_ref());
                    if let Ok(said) = &done {
                        prints::seen(paths, name, &asked, said);
                    }
                    ("tool", None, done, aimed)
                }
                Err((check, refused)) => ("arguments", Some(check), Err(refused), None),
            };
            let writes = !effects::only_reads(name, &params);
            if done.is_ok() && writes {
                tisty_core::api::syncing::stirring::stir(paths);
            }
            if done.is_err() {
                tally.refused += 1;
            }
            let cause = CAUSE.take();
            let done = done.map_err(|refused| quoting::refused(refused, &params));
            let (said, ended) = match done {
                Ok(said) => {
                    let said = jsonrpc::with_tail(said, name);
                    let said = read_as::onto(said);
                    let touch = open_task::touch(name, aimed, writes, &said);
                    if let open_task::Touch::Read(task) = touch {
                        who_leads::read(task);
                    }
                    let said = open.answered(paths, touch, said, jiff::Timestamp::now());
                    (reply(id, said), Ended::Ok)
                }
                Err(Refused::Protocol(code, why)) => (fault(id, code, &why), Ended::Protocol(code)),
                Err(Refused::Missing(why)) => (reply(id, wrong(&why)), Ended::Refused("notFound")),
                Err(Refused::Tool(why)) => (
                    reply(id, wrong(&why)),
                    Ended::Refused(check.unwrap_or("rule")),
                ),
                Err(Refused::Unable(why)) => (
                    reply(id, wrong(&why)),
                    cause.unwrap_or(Ended::Failed("unable")),
                ),
            };
            witnessed::tool(&clock, name, stage, check, &ended, &said);
            said
        }
        _ => {
            witness::standing(
                witness::channel::DOOR,
                "the door was asked for a method it does not know",
                &[(
                    "method",
                    Fact::Word(tisty_core::bug_report::method_named(method)),
                )],
            );
            fault(id, -32601, &format!("unknown method: {method}"))
        }
    })
}

fn aside(
    clock: &witnessed::Clock,
    method: &'static str,
    id: Value,
    said: Result<Value, (i32, String)>,
) -> String {
    CAUSE.take();
    let (said, code) = match said {
        Ok(said) => (reply(id, said), None),
        Err((code, why)) => (fault(id, code, &why), Some(code)),
    };
    witnessed::request(clock, method, code, &said);
    said
}
