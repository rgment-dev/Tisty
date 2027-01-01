use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;
use tisty_core::Paths;
use tisty_core::api::documents::attach::reserved;
use tisty_core::api::mcp::agent::secret_in;
use tisty_core::api::syncing::agents::{hook_name, hook_run};
use tisty_core::api::syncing::linked::printed;
use tisty_core::processes::{self, Held, Started};
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::asks::{
    LONGEST_RUN_MS, ProcessesRun, RUN_MS, SCRIPT_AT_MOST, SHORTEST_RUN_MS,
};
use tisty_plugin::calls::docs::Body;
use tisty_plugin::calls::{Cause, Fault, Refused, read};
use tisty_plugin::record::Installed;

use crate::platform::{Current, Tether};
use crate::plugin_bridge::{Calls, Ticket, admitted};
use crate::plugin_letting::Letting;
use crate::plugin_sends::{Item, Leaves, Leaving, To, What, Works};
use crate::plugins::asking::agents::trying::{self, Ended};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::plain::{ends_a_line_unseen, plain_to_see};
use crate::plugins::kept::run_rooms::{Away, swept};
use crate::plugins::kept::runs::{Runs, TOLD_IN, Tell};
use crate::to_window::ToWindow;
use crate::{Session, held};

#[cfg(tisty_flag = "plugin_api_next")]
mod more;

const NAME_VAR: &str = "TISTY_PLUGIN";

/// A script a plugin asks to run once on this computer, whole, as the person reads it before saying yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub(crate) name: String,
    pub(crate) script: String,
    pub(crate) seconds: u64,
    #[cfg(tisty_flag = "plugin_api_next")]
    pub(crate) more: more::More,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Looked {
    ticket: String,
    /// The same for the same script, so the window knows one the person already said no to.
    print: String,
    name: String,
    /// The program that would run it here.
    with: String,
    script: String,
    lines: usize,
    seconds: u64,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(flatten)]
    more: more::Shown,
}

/// A script as the window of what leaves shows it, for a plugin that talked with an agent.
pub struct Script {
    pub name: String,
    pub with: String,
    pub said: String,
    pub seconds: u64,
    pub works: Works,
    #[cfg_attr(not(tisty_flag = "plugin_api_next"), allow(dead_code))]
    pub input: Option<String>,
}

impl Leaves for Script {
    fn leaving(&self) -> Leaving {
        let script = Item {
            what: What::Script,
            name: self.name.clone(),
            bytes: self.said.as_bytes().into(),
        };
        #[cfg(tisty_flag = "plugin_api_next")]
        let input = self.input.as_ref().map(|input| Item {
            what: What::Input,
            name: String::new(),
            bytes: input.as_bytes().into(),
        });
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        let input = None;
        Leaving {
            to: To::Script {
                name: self.name.clone(),
                with: self.with.clone(),
                seconds: self.seconds,
                works: self.works.clone(),
            },
            items: std::iter::once(script).chain(input).collect(),
            with_key: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ran {
    pub(crate) code: Option<i32>,
    pub(crate) error: Body,
    pub(crate) timed_out: bool,
    pub(crate) took_ms: u64,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(flatten)]
    pub(crate) wrote: Option<more::Wrote>,
}

// One script of each plugin waits at most, and a newer one of its own takes its place.
static WAITING: Mutex<BTreeMap<String, (String, Asked)>> = Mutex::new(BTreeMap::new());

pub fn asked(args: &Value) -> Result<Asked, Fault> {
    let ProcessesRun {
        name,
        script,
        timeout_ms,
        #[cfg(tisty_flag = "plugin_api_next")]
        input,
        #[cfg(tisty_flag = "plugin_api_next")]
        output,
        #[cfg(tisty_flag = "plugin_api_next")]
        place,
        #[cfg(tisty_flag = "plugin_api_next")]
        vars,
    } = read(args)?;
    let within = timeout_ms.0.unwrap_or(RUN_MS);
    // The name is a file's and nothing else: no separator, no drive, no device, and an ending this knows how to run.
    if !hook_name(&name) || reserved(&name) {
        return Err(Fault::invalid("name"));
    }
    if script.trim().is_empty() {
        return Err(Fault::invalid("script"));
    }
    if !(SHORTEST_RUN_MS..=LONGEST_RUN_MS).contains(&within) {
        return Err(Fault::invalid("timeoutMs"));
    }
    if script.len() > SCRIPT_AT_MOST {
        return Err(Refused::TooBig.into());
    }
    if secret_in(script.as_bytes()).is_some() {
        return Err(Refused::For(Cause::Secret).into());
    }
    if breaks_unseen(&name, &script) {
        return Err(Refused::Unfit.into());
    }
    Ok(Asked {
        name,
        script,
        seconds: within.div_ceil(1_000),
        #[cfg(tisty_flag = "plugin_api_next")]
        more: more::More::of(input, output, place, vars)?,
    })
}

// Some programs end a line at these and the dialog does not: what follows would run while it reads as a comment.
fn breaks_unseen(name: &str, script: &str) -> bool {
    let shell = tisty_core::api::syncing::agents::extension(name) == Some("sh");
    (shell && script.contains('\r')) || ends_a_line_unseen(script)
}

/// What the window shows the person before it runs. Nothing is remembered: each run is asked for.
pub fn look(record: &Installed, asked: Asked) -> Result<Looked, Refused> {
    let with = runs_with(&asked)?;
    let looked = Looked {
        ticket: ulid::Ulid::generate().to_string(),
        print: print_of(&asked),
        name: asked.name.clone(),
        with,
        script: String::from_utf8_lossy(&plain_to_see(asked.script.as_bytes())).into_owned(),
        lines: asked.script.lines().count(),
        seconds: asked.seconds,
        #[cfg(tisty_flag = "plugin_api_next")]
        more: asked.more.shown(),
    };
    waiting().insert(record.id.clone(), (looked.ticket.clone(), asked));
    Ok(looked)
}

/// The same once what it names of this computer is found.
#[cfg_attr(not(tisty_flag = "plugin_api_next"), expect(unused_variables))]
pub fn look_here(record: &Installed, asked: Asked, paths: Option<&Paths>) -> Result<Looked, Fault> {
    #[cfg(tisty_flag = "plugin_api_next")]
    let asked = {
        let paths = paths.ok_or(Refused::Failed)?;
        more::placed(asked, record, &paths.private())?
    };
    Ok(look(record, asked)?)
}

fn runs_with(asked: &Asked) -> Result<String, Refused> {
    #[cfg(tisty_flag = "plugin_api_next")]
    if let Some(with) = asked.more.runs_with() {
        return Ok(with);
    }
    let (with, _) = interpreter(&asked.name)?;
    let with: PathBuf = with.components().collect();
    Ok(with.to_string_lossy().into_owned())
}

fn print_of(asked: &Asked) -> String {
    let said = [&*asked.name, &*asked.script];
    #[cfg(tisty_flag = "plugin_api_next")]
    if let Some(more) = asked.more.told_apart() {
        return printed([said[0], said[1], &more].join("\0").as_bytes());
    }
    printed(said.join("\0").as_bytes())
}

#[derive(Clone, Copy)]
pub struct Shown<'a> {
    pub runs: &'a Runs,
    pub tell: Tell<'a>,
}

pub(crate) fn leaving(plugin: &str, ticket: &str) -> Result<Script, Refused> {
    let asked = waiting()
        .get(plugin)
        .filter(|(one, _)| one == ticket)
        .map(|(_, asked)| asked.clone())
        .ok_or(Refused::Missing)?;
    Ok(Script {
        with: runs_with(&asked)?,
        #[cfg(tisty_flag = "plugin_api_next")]
        works: asked.more.works(),
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        works: Works::default(),
        #[cfg(tisty_flag = "plugin_api_next")]
        input: asked.more.input,
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        input: None,
        name: asked.name,
        said: asked.script,
        seconds: asked.seconds,
    })
}

/// What the person said yes to with that ticket. The yes comes later than the call, so it is asked again whether it may.
pub fn agreed(record: &Installed, ticket: &str) -> Result<Asked, Refused> {
    admitted(record, Method::ProcessesRun)?;
    let (_, asked) = waiting()
        .remove(&record.id)
        .filter(|(one, _)| one == ticket)
        .ok_or(Refused::Missing)?;
    Ok(asked)
}

/// The very script the person read runs, once.
pub fn run(
    record: &Installed,
    asked: Asked,
    scratch: &Path,
    shown: Shown<'_>,
    stopped: &dyn Fn() -> bool,
) -> Result<Ran, Refused> {
    let asked_at = Instant::now();
    let (program, args) = interpreter(&asked.name)?;
    // A folder of its own for this run, so no other file stands beside the script for it to pick up.
    swept(scratch);
    let room = scratch.join(ulid::Ulid::generate().to_string());
    let _away = Away::of(&room);
    let copy = room.join(&asked.name);
    std::fs::create_dir_all(&room).map_err(|_| Refused::Failed)?;
    let _ = tisty_core::paths::ours_alone(&room);
    std::fs::write(&copy, spelled(&asked)).map_err(|_| Refused::Failed)?;
    let mut command = std::process::Command::new(program);
    command
        .args(args)
        .arg(&copy)
        .current_dir(&room)
        .env(NAME_VAR, &record.id);
    // The call may have ended, or the plugin gone, while this waited for its turn.
    if stopped() {
        return Err(Refused::Cancelled);
    }
    let place = shown.runs.begin(record, &asked.name, shown.tell);
    let ran = processes::run_held(
        Started {
            command,
            heard: Vec::new(),
            timeout: Duration::from_secs(asked.seconds),
            asked_at,
        },
        Held {
            stopped: &|| stopped() || place.stopped(),
            tied: &|child| Current.tethered(child),
            lets_go: false,
        },
    )
    .map_err(|_| Refused::Failed)?;
    // One the person stopped did run, so the plugin is told so, as one cut with no code.
    if stopped() {
        return Err(Refused::Cancelled);
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    if record.speaks_next() {
        return Ok(more::ended(ran, None));
    }
    Ok(Ran {
        code: ran.code,
        error: told(ran.said, ran.said_more),
        timed_out: ran.timed_out,
        took_ms: millis(ran.took),
        #[cfg(tisty_flag = "plugin_api_next")]
        wrote: None,
    })
}

pub(crate) fn millis(took: Duration) -> u64 {
    u64::try_from(took.as_millis()).unwrap_or(u64::MAX)
}

/// What a script wrote, as a plugin hears it: never with a secret Tisty knows.
pub(crate) fn told(mut said: String, more: bool) -> Body {
    if more {
        without_the_last_word(&mut said);
    }
    match secret_in(said.as_bytes()) {
        Some(_) => Body {
            text: String::new(),
            cut: false,
        },
        None => Body {
            text: said,
            cut: more,
        },
    }
}

// The word a cut splits could be most of a secret, no longer in the shape it is known by.
pub(crate) fn without_the_last_word(said: &mut String) {
    said.truncate(said.rfind(char::is_whitespace).unwrap_or(0));
}

// Windows PowerShell reads a script with no mark in the system's own code page, where a dash or an accent can close a
// string, and Python in whichever one a comment of the script names, where a comment can hold code. With the mark both
// read the very text the person was shown, or refuse to.
fn spelled(asked: &Asked) -> Vec<u8> {
    let marked = asked.script.starts_with('\u{feff}');
    let misread = match tisty_core::api::syncing::agents::extension(&asked.name) {
        Some("ps1") => !asked.script.is_ascii(),
        Some("py") => true,
        _ => false,
    };
    match misread && !marked {
        true => ["\u{feff}", &*asked.script].concat().into_bytes(),
        false => asked.script.clone().into_bytes(),
    }
}

fn waiting() -> std::sync::MutexGuard<'static, BTreeMap<String, (String, Asked)>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn interpreter(name: &str) -> Result<(std::path::PathBuf, Vec<String>), Refused> {
    let ending = tisty_core::api::syncing::agents::extension(name).ok_or(Refused::Invalid)?;
    hook_run::interpreter(ending).map_err(|_| Refused::Missing)
}

/// The person said yes to the script that ticket showed them: it runs now, and the window may stop it.
#[tauri::command]
pub async fn plugin_process_yes(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    calls: tauri::State<'_, Calls>,
    id: String,
    ticket: String,
    call: String,
    apart: bool,
) -> Result<Ran, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let place = calls.begin(&id, &call)?;
    held_run(app, record, place, Method::ProcessesRun, move |run| {
        let what = || leaving(&run.record.id, &ticket);
        run.letting.unasked(apart).out_unless_asked(what)?;
        let asked = agreed(run.record, &ticket)?;
        let paths = held(run.session).paths.clone();
        #[cfg(tisty_flag = "plugin_api_next")]
        if asked.more.asks() {
            return Ok(more::run(
                run.record,
                asked,
                &paths,
                run.shown,
                run.stopped,
            )?);
        }
        let scratch = paths.plugin_runs();
        Ok(self::run(
            run.record,
            asked,
            &scratch,
            run.shown,
            run.stopped,
        )?)
    })
    .await
}

/// The person said yes to trying the hook that ticket showed them: it runs as a script of the plugin does.
#[tauri::command]
pub async fn plugin_agents_try(
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    calls: tauri::State<'_, Calls>,
    id: String,
    ticket: String,
    call: String,
    apart: bool,
) -> Result<Ended, Fault> {
    let record = approved.record(&id).ok_or(Refused::Stopped)?;
    let place = calls.begin(&id, &call)?;
    held_run(app, record, place, Method::AgentsRunHook, move |run| {
        let what = || trying::leaving(&run.record.id, &ticket);
        run.letting.unasked(apart).out_unless_asked(what)?;
        let Run {
            session,
            record,
            shown,
            stopped,
            ..
        } = run;
        Ok(trying::run(session, record, &ticket, shown, stopped)?)
    })
    .await
}

struct Run<'a> {
    session: &'a Mutex<Session>,
    record: &'a Installed,
    shown: Shown<'a>,
    stopped: &'a dyn Fn() -> bool,
    letting: Letting<'a>,
}

async fn held_run<T: Send + 'static>(
    app: tauri::AppHandle,
    record: Installed,
    place: Ticket,
    method: Method,
    run: impl FnOnce(Run<'_>) -> Result<T, Fault> + Send + 'static,
) -> Result<T, Fault> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let open = app.state::<Approved>();
        // Whatever ends the call ends what it runs: the window stopping it, the plugin gone or its permission taken back.
        let stopped = || place.stopped() || !open.stands(&record, method);
        let shown = Shown {
            runs: &app.state::<Runs>(),
            tell: &|going| {
                let _ = ToWindow::PluginRuns(going).to(&app, TOLD_IN);
            },
        };
        run(Run {
            session: &app.state::<Mutex<Session>>(),
            record: &record,
            shown,
            stopped: &stopped,
            letting: Letting::of(&app, &record, &stopped)?,
        })
    })
    .await
    .map_err(|_| Refused::Failed)?
}

#[cfg(test)]
#[path = "run_once_test.rs"]
mod tests;
