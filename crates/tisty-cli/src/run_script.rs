use std::cell::Cell;
use std::io::{Cursor, IsTerminal, Read, Write};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tisty_core::Paths;
use tisty_core::api::mcp::hook_runs::{self, Outcome, Run};
use tisty_core::api::programs::scripts::answers::{self, Asked, On, Reply, Row};
use tisty_core::api::programs::scripts::{self, Approval, Kept, Line, NotRun, Ready, Rest, heard};
use tisty_core::api::syncing::agents::hook_script;
use tisty_core::processes::{Ends, Held, Ran};
use tisty_core::witness::{self, Fact, channel};
use tisty_platform::{Current, Permissions, Processes, Tether};
use tisty_plugin::approved;
use tisty_plugin::health::Marks;

use crate::hook::Settings;
use crate::i18n::Lang;
use crate::mcp::plugin_guides::community_said;

const PERMISSION: &str = "processes.keep";
const IN_A_DISTRO: &str = "platform.wsl";
const HEARD_AT_MOST: usize = 16 * 1024 * 1024;
const RUNS: &str = scripts::CALLS;
const BY_A_PROGRAM: &str = "program";
/// Never 2, which some callers read as «stop what you were doing».
const NOT_RUN: u8 = 1;
/// How often a script that runs is looked at: the person may take back what lets it.
const LOOKED_EVERY: Duration = Duration::from_secs(1);
const LATE: i32 = 124;
/// How long the caller has to send in all that a table goes by.
const SENT_WITHIN: Duration = Duration::from_secs(10);
/// What the person chose to stop, which is nothing amiss.
const STOPPED: [Rest; 2] = [Rest::Paused, Rest::Off];
/// All that ends one that is running. A folder taken back before it starts is told instead.
const RUNS_NO_MORE: [Rest; 3] = [Rest::Paused, Rest::Off, Rest::PlaceTaken];
/// How long an answer waits for a caller that reads nothing until this ends.
const GIVEN_WITHIN: Duration = Duration::from_secs(30);
const TOLD_WITHIN: Duration = Duration::from_secs(1);
const DRAINED_WITHIN: Duration = Duration::from_secs(1);

/// What the caller is told when the script itself has nothing to answer.
enum Ended {
    By(i32),
    /// By what its author wrote for that end, which the person approved with it.
    Answered(Reply, Option<Unrun>),
    Late,
    /// Something other than Tisty ended it halfway.
    Cut,
    /// Nothing to run and nothing amiss: the plugin is gone or withdrawn, or the person paused it.
    Quiet,
    /// Refused by a choice of the person's, which the caller did nothing wrong by meeting.
    Refused(&'static str),
    Failed(Outcome, String),
}

/// It answered for one that did not run.
struct Unrun;

/// What the hook it was had for each call.
pub(crate) struct Hook {
    /// What its assistant sent, read already.
    pub sent: Vec<u8>,
    /// Its time counts from here at the latest: its assistant waits no longer.
    pub starts_by: Instant,
}

struct Said {
    lang: Lang,
    key: String,
}

impl Said {
    fn why(&self, key: &str) -> String {
        self.lang.get(key).to_string()
    }

    fn not_run(&self, why: &str) {
        let args = [("name", self.key.as_str()), ("why", why)];
        told(self.lang.fill("script-not-run", &args));
    }
}

pub fn run(args: &[String]) -> ExitCode {
    let asked_at = Instant::now();
    let lang = crate::spoken();
    let named = match args {
        [flag, key] if flag == "--name" => scripts::called(key).map(|named| (key, named)),
        _ => None,
    };
    let Some((key, called)) = named else {
        told(lang.get("script-usage").to_string());
        return ExitCode::from(NOT_RUN);
    };
    let said = Said {
        lang,
        key: key.clone(),
    };
    let Ok(paths) = Paths::resolve() else {
        said.not_run(&said.why("script-why-home"));
        return ExitCode::from(NOT_RUN);
    };
    let (ended, seconds) = ended(&paths, &said, called, asked_at, None);
    match ended {
        Ended::By(code) => std::process::exit(code),
        Ended::Answered(reply, _) => {
            let code = reply.code.unwrap_or_default();
            given(reply);
            std::process::exit(code)
        }
        Ended::Late => {
            let args = [("name", key.as_str()), ("seconds", &seconds.to_string())];
            told(lang.fill("script-late", &args));
            std::process::exit(LATE)
        }
        Ended::Cut => {
            told(lang.fill("script-cut", &[("name", key)]));
            ExitCode::from(NOT_RUN)
        }
        Ended::Quiet => {
            drained();
            ExitCode::SUCCESS
        }
        Ended::Refused(agent) => {
            said.not_run(&lang.fill("script-why-agent", &[("agent", agent)]));
            drained();
            ExitCode::SUCCESS
        }
        Ended::Failed(outcome, why) => {
            said.not_run(&why);
            not_run(outcome);
            ExitCode::from(NOT_RUN)
        }
    }
}

/// Called as the hook it was, with what its assistant sent: it is always told when it did not run, and what it leaves
/// running goes on. Why, when nothing was told of it.
pub(crate) fn for_a_hook(paths: &Paths, key: &str, hook: Hook) -> Option<String> {
    let called = scripts::called(key)?;
    let said = Said {
        lang: crate::spoken(),
        key: key.to_owned(),
    };
    match ended(paths, &said, called, Instant::now(), Some(hook)).0 {
        Ended::Answered(mut reply, unrun) => {
            if unrun.is_some() && reply.errors.is_empty() {
                reply.errors = hook_script::unstarted(called.1).into_bytes();
            }
            given(reply);
            None
        }
        Ended::Failed(outcome, why) => {
            not_run(outcome);
            Some(why)
        }
        // What its rows answer for, or what the person chose.
        Ended::By(_) | Ended::Late | Ended::Cut | Ended::Quiet | Ended::Refused(_) => None,
    }
}

fn not_run(outcome: Outcome) {
    witness::warn(
        channel::HOOK,
        "an approved script did not run",
        &[("why", Fact::Code(outcome.word()))],
    );
}

// What the script wrote may still wait for a caller that reads nothing, and this must not wait behind it.
fn told(what: String) {
    let (tell, done) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        eprintln!("{what}");
        let _ = tell.send(());
    });
    let _ = done.recv_timeout(TOLD_WITHIN);
}

fn ended(
    paths: &Paths,
    said: &Said,
    (plugin, name, line): (&str, &str, Option<&str>),
    asked_at: Instant,
    hook: Option<Hook>,
) -> (Ended, u32) {
    let of_a_hook = hook.is_some();
    let starts_by = hook.as_ref().map(|hook| hook.starts_by);
    let unread = || {
        let why = said.why("script-why-unread");
        (Ended::Failed(Outcome::Unregistered, why), 0)
    };
    let mut approval = match scripts::kept(&paths.plugins(), plugin, name) {
        Kept::Absent => return (Ended::Quiet, 0),
        Kept::Unread => return unread(),
        Kept::Here(approval) => *approval,
    };
    // One the yes no longer has is as one never approved.
    let Some(line) = approval.line(line) else {
        return (Ended::Quiet, 0);
    };
    // Before anything that may write, which the person could not touch later. Whoever can write in their folders would be
    // lent what this process may do and they may not. A hook was approved with no such limit, and stopping it would leave
    // what it guards open.
    if !of_a_hook && Current.outreaches(&paths.plugins()) {
        let why = said.why("script-why-reach");
        return (Ended::Failed(Outcome::NotAllowed, why), approval.seconds);
    }
    match stands(paths, plugin, approval.distro.is_some()) {
        Some(true) => {}
        Some(false) => return (Ended::Quiet, 0),
        None => return unread(),
    }
    if let Some(agent) = shut_to(paths) {
        return (Ended::Refused(agent), approval.seconds);
    }
    witness::opens(paths, witness::mark::HOOK);
    witness::catches(channel::HOOK);
    let sending = Instant::now();
    let (heard, way, about) = match chosen(paths, said, &line, hook.map(|hook| hook.sent)) {
        Chosen::Runs(heard, way, about) => (heard, way, about),
        Chosen::Skips => return (Ended::Quiet, approval.seconds),
        Chosen::Unheard => {
            let why = said.why("script-why-unheard");
            return (Ended::Failed(Outcome::Failed, why), approval.seconds);
        }
    };
    // The caller may have taken its time, which is not the script's, and the person may have said no meanwhile.
    let begins = Instant::now();
    let sent_in = begins.duration_since(sending);
    let counts_from = starts_by.map_or(begins, |latest| begins.min(latest));
    if taken_back(paths, plugin, name, None, &STOPPED) {
        return (Ended::Quiet, approval.seconds);
    }
    match scripts::kept(&paths.plugins(), plugin, name) {
        Kept::Here(now) if has(&now, &line) => approval = *now,
        // What was chosen for this call is of a line the person has replaced.
        Kept::Here(_) => return (failed(&NotRun::Changed, said), approval.seconds),
        Kept::Absent => return (Ended::Quiet, approval.seconds),
        Kept::Unread => return unread(),
    }
    let ready = prepared(paths, &mut approval, &line, of_a_hook);
    let cache = paths.cache().join(RUNS);
    let mut call = Run::asked(jiff::Timestamp::now(), &said.key, BY_A_PROGRAM, "");
    call.timeout_s = approval.seconds;
    call.version = hook_runs::version_of(&approval.print);
    call.line = (!line.name.is_empty()).then(|| line.name.clone());
    call.of = approval.manner.of.clone();
    call = call.with_tool(about.as_deref());
    let open = hook_runs::begin(&cache, &call);
    let looked = Cell::new(Instant::now());
    let taken = Cell::new(false);
    let stopped = || {
        if !taken.get() && looked.get().elapsed() >= LOOKED_EVERY {
            looked.set(Instant::now());
            taken.set(taken_back(
                paths,
                plugin,
                name,
                Some(&approval),
                &RUNS_NO_MORE,
            ));
        }
        taken.get()
    };
    let (ran, reply) = match way {
        None => {
            let ends = Ends {
                input: heard,
                ..caller()
            };
            let ran =
                ready.and_then(|ready| ready.through(counts_from, held(&stopped, of_a_hook), ends));
            let code = ran.as_ref().ok().and_then(|ran| ran.code);
            call.foreseen = code.map(|_| false);
            (ran, None)
        }
        Some((asked, rows)) => {
            let asked = asked.with(&present, paths.cache());
            let done = answers::settled(
                ready,
                &rows,
                &asked,
                heard,
                counts_from,
                held(&stopped, of_a_hook),
            );
            answers::swept(paths.cache(), std::time::SystemTime::now());
            let reply = match done.answered {
                true => Some(done.reply),
                false => {
                    if !taken.get() {
                        given(done.reply);
                    }
                    None
                }
            };
            call.acted = reply.as_ref().map(|reply| reply.stops);
            let code = done.ran.as_ref().ok().and_then(|ran| ran.code);
            call.foreseen = code.map(|code| rows.iter().any(|row| row.on == On::Code(code)));
            (done.ran, reply)
        }
    };
    let rests = match ran.is_ok() {
        true => &RUNS_NO_MORE[..],
        false => &STOPPED,
    };
    if taken_back(paths, plugin, name, Some(&approval), rests) {
        taken.set(true);
    }
    if taken.get() {
        call.acted = None;
    }
    let ended = match ran {
        _ if taken.get() => Ended::Quiet,
        Ok(ran) => {
            call.code = ran.code;
            call.script_ms = u64::try_from(ran.took.as_millis()).ok();
            of_a_run(&ran)
        }
        Err(NotRun::Paused) => Ended::Quiet,
        Err(why) => failed(&why, said),
    };
    call.outcome = match &ended {
        Ended::By(_) | Ended::Answered(..) => Outcome::Ran,
        Ended::Late => Outcome::TimedOut,
        Ended::Cut => Outcome::Failed,
        Ended::Quiet | Ended::Refused(_) => Outcome::TurnedOff,
        Ended::Failed(outcome, _) => *outcome,
    };
    let took = asked_at.elapsed().saturating_sub(sent_in);
    call.took_ms = u64::try_from(took.as_millis()).ok();
    hook_runs::end(&cache, open, &call);
    hook_runs::swept(&cache, jiff::Timestamp::now());
    let reply = reply.filter(|_| !taken.get());
    let unrun = matches!(ended, Ended::Failed(..)).then_some(Unrun);
    let ended = match reply {
        Some(reply) => Ended::Answered(reply, unrun),
        None => ended,
    };
    (ended, approval.seconds)
}

type Heard = Box<dyn Read + Send>;
/// The rows that answer, and what they go by.
type Way = Option<(Sent, Vec<Row>)>;

/// What the caller sent in, read whole, and the line it called.
struct Sent {
    line: String,
    fields: serde_json::Value,
}

impl Sent {
    fn with<'a>(&'a self, var: &'a dyn Fn(&str) -> bool, cache: &'a std::path::Path) -> Asked<'a> {
        Asked {
            line: &self.line,
            fields: self.fields.clone(),
            var,
            cache,
        }
    }
}

fn present(named: &str) -> bool {
    std::env::var_os(named).is_some_and(|said| !said.is_empty())
}

enum Chosen {
    /// With no table that holds, all goes on as it comes.
    Runs(Heard, Way, Option<String>),
    /// The table that holds says not to run it.
    Skips,
    /// What tells the tables apart did not come whole.
    Unheard,
}

fn chosen(paths: &Paths, said: &Said, line: &Line, sent: Option<Vec<u8>>) -> Chosen {
    let reads = line.about.is_some() || answers::reads(&line.answers);
    let (heard, fields): (Heard, serde_json::Value) = match sent {
        // A hook runs whatever its assistant sent, and gets it as it came.
        Some(sent) => {
            let fields = heard::fields(&sent).unwrap_or_default();
            (Box::new(Cursor::new(sent)), fields)
        }
        None if reads => {
            let Some((whole, fields)) = whole(SENT_WITHIN) else {
                return Chosen::Unheard;
            };
            (Box::new(Cursor::new(whole)), fields)
        }
        None => (Box::new(std::io::stdin()), serde_json::Value::Null),
    };
    if line.answers.is_empty() && !reads {
        return Chosen::Runs(heard, None, None);
    }
    let about = line
        .about
        .as_ref()
        .and_then(|name| fields.get(name)?.as_str());
    let about = about.map(str::to_owned);
    let sent = Sent {
        line: said.key.clone(),
        fields,
    };
    let table = sent
        .with(&present, paths.cache())
        .table(&line.answers)
        .cloned();
    match table.map(|table| table.rows) {
        None => Chosen::Runs(heard, None, about),
        Some(None) => Chosen::Skips,
        Some(Some(rows)) => Chosen::Runs(heard, Some((sent, rows)), about),
    }
}

// None when it is too long, stops halfway or is no JSON, where no field could be looked for. One that sent all it had
// and never closes counts as whole, and one that sent nothing by then does not.
fn whole(at_most: Duration) -> Option<(Vec<u8>, serde_json::Value)> {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let (tell, told) = std::sync::mpsc::channel();
    let into = sent.clone();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        let mut chunk = [0; 8 * 1024];
        while let Ok(read @ 1..) = stdin.read(&mut chunk) {
            let mut heard = into.lock().unwrap_or_else(PoisonError::into_inner);
            heard.extend_from_slice(&chunk[..read]);
            if heard.len() > HEARD_AT_MOST {
                break;
            }
        }
        let _ = tell.send(());
    });
    let closed = told.recv_timeout(at_most).is_ok();
    let whole = std::mem::take(&mut *sent.lock().unwrap_or_else(PoisonError::into_inner));
    if whole.len() > HEARD_AT_MOST {
        return None;
    }
    let fields = heard::fields(&whole)?;
    (closed || !fields.is_null()).then_some((whole, fields))
}

// Its caller may be gone or read nothing, and neither changes how it ended.
fn given(reply: Reply) {
    let (tell, done) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let Ends {
            mut output,
            mut errors,
            ..
        } = caller();
        let _ = output
            .write_all(&reply.output)
            .and_then(|()| output.flush());
        let _ = errors
            .write_all(&reply.errors)
            .and_then(|()| errors.flush());
        let _ = tell.send(());
    });
    let _ = done.recv_timeout(GIVEN_WITHIN);
}

fn caller() -> Ends {
    let (output, errors) = (std::io::stdout(), std::io::stderr());
    Ends {
        input: Box::new(std::io::stdin()),
        output: match output.is_terminal() {
            true => Box::new(Legible::on(output)),
            false => Box::new(output),
        },
        errors: match errors.is_terminal() {
            true => Box::new(Legible::on(errors)),
            false => Box::new(errors),
        },
    }
}

/// A terminal may refuse bytes that are no text, and all that came after them would be lost: those show as a mark.
struct Legible<W> {
    to: W,
    /// The start of a letter whose end has not come yet.
    begun: Vec<u8>,
}

impl<W: Write> Legible<W> {
    fn on(to: W) -> Self {
        Self {
            to,
            begun: Vec::new(),
        }
    }
}

impl<W: Write> Write for Legible<W> {
    fn write(&mut self, said: &[u8]) -> std::io::Result<usize> {
        let whole = [&self.begun, said].concat();
        self.begun.clear();
        let mut at = 0;
        while let Err(why) = std::str::from_utf8(&whole[at..]) {
            let good = at + why.valid_up_to();
            self.to.write_all(&whole[at..good])?;
            let Some(bad) = why.error_len() else {
                self.begun = whole[good..].to_vec();
                return Ok(said.len());
            };
            self.to.write_all("\u{fffd}".as_bytes())?;
            at = good + bad;
        }
        self.to.write_all(&whole[at..])?;
        Ok(said.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.to.flush()
    }
}

// What the person took back while it ran, or approved for another folder. What cannot be read now is not a no.
fn taken_back(
    paths: &Paths,
    plugin: &str,
    name: &str,
    runs: Option<&Approval>,
    rests: &[Rest],
) -> bool {
    let elsewhere = |now: &Approval| {
        runs.is_some_and(|runs| (&runs.place, &runs.distro) != (&now.place, &now.distro))
    };
    let mut distro = runs.is_some_and(|runs| runs.distro.is_some());
    let gone = match scripts::kept(&paths.plugins(), plugin, name) {
        Kept::Absent => true,
        Kept::Here(now) => {
            distro |= now.distro.is_some();
            let rests = now.rest.is_some_and(|rest| rests.contains(&rest));
            now.away || rests || elsewhere(&now)
        }
        Kept::Unread => false,
    };
    gone || stands(paths, plugin, distro) == Some(false) || shut_to(paths).is_some()
}

fn held(stopped: &dyn Fn() -> bool, lets_go: bool) -> Held<'_> {
    Held {
        stopped,
        tied: &|child| Current.tethered(child),
        lets_go,
    }
}

fn prepared(
    paths: &Paths,
    approval: &mut Approval,
    line: &Line,
    of_a_hook: bool,
) -> Result<Ready, NotRun> {
    let home = paths.plugins();
    let ready = |approval: &Approval| match of_a_hook {
        true => scripts::ready(
            &home,
            paths.cache(),
            &approval.with_what_runs_it_now(),
            line,
        ),
        false => scripts::ready(&home, paths.cache(), approval, line),
    };
    match ready(approval) {
        // A new yes given meanwhile takes the earlier copy away: the one that stands now is the one to run.
        Err(NotRun::Changed) => match scripts::kept(&home, &approval.owner, &approval.name) {
            // With another line, what was chosen for this call is not what the person approved with it.
            Kept::Here(now) if *now != *approval && has(&now, line) => {
                *approval = *now;
                ready(approval)
            }
            _ => Err(NotRun::Changed),
        },
        ready => ready,
    }
}

fn has(approval: &Approval, line: &Line) -> bool {
    let name = (!line.name.is_empty()).then_some(line.name.as_str());
    approval.line(name).as_ref() == Some(line)
}

fn of_a_run(ran: &Ran) -> Ended {
    match (ran.timed_out, ran.code) {
        (true, _) => Ended::Late,
        (false, Some(code)) => Ended::By(code),
        (false, None) => Ended::Cut,
    }
}

fn failed(why: &NotRun, said: &Said) -> Ended {
    let (outcome, key) = match why {
        NotRun::Place => (Outcome::NotStarted, "script-why-place"),
        NotRun::Distro => (Outcome::DistroUnread, "script-why-distro"),
        NotRun::Changed => (Outcome::Changed, "script-why-changed"),
        NotRun::NoInterpreter => (Outcome::NoInterpreter, "script-why-interpreter"),
        NotRun::Within => (Outcome::NotStarted, "script-why-within"),
        NotRun::Io(why) => {
            let why = said.lang.fill("script-why-start", &[("why", why)]);
            return Ended::Failed(Outcome::NotStarted, why);
        }
        NotRun::Paused => return Ended::Quiet,
    };
    Ended::Failed(outcome, said.why(key))
}

// The person's yes was to the script, so it goes on while its plugin is off, failed or waits for them: one that guards
// something never stops unsaid. It ends with the plugin removed or withdrawn, or its permission taken back. None when
// what says any of these does not read.
fn stands(paths: &Paths, plugin: &str, distro: bool) -> Option<bool> {
    let home = paths.plugins();
    let Some(record) = approved::looked_for(&home, plugin).ok()? else {
        return Some(false);
    };
    let has = |id: &str| record.granted.iter().any(|one| one.id == id);
    let allowed = has(PERMISSION)
        && (!distro || has(IN_A_DISTRO))
        && (record.is_official() || community_said(paths)?);
    match allowed {
        true => Some(Marks::under(&home)?.withdrawn(&record).is_none()),
        false => Some(false),
    }
}

// The system may not say who called. It runs then: refusing would leave whoever never had an agent without it.
fn shut_to(paths: &Paths) -> Option<&'static str> {
    if Settings::of(paths).door_open() {
        return None;
    }
    scripts::marked_agent(|named| std::env::var(named).ok())
        .or_else(|| scripts::known_agent(&Current.started_by()?))
}

// Whoever pipes into this must not break for finding nobody reading, nor wait on one that never closes.
fn drained() {
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // On Windows even asking what it is waits, while something else still reads from it.
        let mut stdin = std::io::stdin();
        let mut chunk = [0u8; 4096];
        while !stdin.is_terminal() && matches!(stdin.read(&mut chunk), Ok(1..)) {}
        let _ = tell.send(());
    });
    let _ = told.recv_timeout(DRAINED_WITHIN);
}

#[cfg(test)]
#[path = "run_script_test.rs"]
mod tests;
