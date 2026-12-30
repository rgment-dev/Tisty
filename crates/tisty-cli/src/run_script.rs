use std::cell::Cell;
use std::io::{Cursor, IsTerminal, Read, Write};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use tisty_core::Paths;
use tisty_core::api::mcp::hook_runs::{self, Outcome, Run};
use tisty_core::api::programs::scripts::answers::{self, Asked, Reply, Row};
use tisty_core::api::programs::scripts::{self, Approval, Kept, Line, NotRun, Ready};
use tisty_core::processes::{Ends, Held, Ran};
use tisty_core::witness::{self, Fact, channel};
use tisty_platform::{Current, Permissions, Processes, Tether};
use tisty_plugin::approved;
use tisty_plugin::health::Marks;

use crate::hook::Settings;
use crate::i18n::Lang;
use crate::mcp::plugin_guides::community_on;

const PERMISSION: &str = "processes.keep";
const HEARD_AT_MOST: u64 = 16 * 1024 * 1024;
const RUNS: &str = "script-calls";
const BY_A_PROGRAM: &str = "program";
/// Never 2, which some callers read as «stop what you were doing».
const NOT_RUN: u8 = 1;
/// How often a script that runs is looked at: the person may take back what lets it.
const LOOKED_EVERY: Duration = Duration::from_secs(1);
const LATE: i32 = 124;
/// How long the caller has to send in all that a table goes by.
const SENT_WITHIN: Duration = Duration::from_secs(10);
const TOLD_WITHIN: Duration = Duration::from_secs(1);
const DRAINED_WITHIN: Duration = Duration::from_secs(1);

/// What the caller is told when the script itself has nothing to answer.
enum Ended {
    By(i32),
    /// By what its author wrote for that end, which the person approved with it.
    Answered(Reply),
    Late,
    /// Something other than Tisty ended it halfway.
    Cut,
    /// Nothing to run and nothing amiss: the plugin is gone or withdrawn, or the person paused it.
    Quiet,
    /// Refused by a choice of the person's, which the caller did nothing wrong by meeting.
    Refused(&'static str),
    Failed(Outcome, String),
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
    let (ended, seconds) = ended(&paths, &said, called, asked_at);
    match ended {
        Ended::By(code) => std::process::exit(code),
        Ended::Answered(reply) => {
            given(&reply);
            std::process::exit(reply.code.unwrap_or_default())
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
            witness::warn(
                channel::HOOK,
                "an approved script did not run",
                &[("why", Fact::Code(outcome.word()))],
            );
            ExitCode::from(NOT_RUN)
        }
    }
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
) -> (Ended, u32) {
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
    // lent what this process may do and they may not.
    if Current.outreaches(&paths.plugins()) {
        let why = said.why("script-why-reach");
        return (Ended::Failed(Outcome::NotAllowed, why), approval.seconds);
    }
    match stands(paths, plugin) {
        Some(true) => {}
        Some(false) => return (Ended::Quiet, 0),
        None => return unread(),
    }
    if let Some(agent) = shut_to(paths) {
        return (Ended::Refused(agent), approval.seconds);
    }
    witness::opens(paths, witness::mark::HOOK);
    witness::catches(channel::HOOK);
    let (heard, way) = match chosen(paths, said, &line) {
        Some(chosen) => chosen,
        None => return (Ended::Quiet, approval.seconds),
    };
    // The caller may have taken its time, which is not the script's, and the person may have said no meanwhile.
    let begins = Instant::now();
    if taken_back(paths, plugin, name) {
        return (Ended::Quiet, approval.seconds);
    }
    let ready = prepared(paths, &mut approval, &line);
    let cache = paths.cache().join(RUNS);
    let mut call = Run::asked(jiff::Timestamp::now(), &said.key, BY_A_PROGRAM, "");
    call.timeout_s = approval.seconds;
    call.version = hook_runs::version_of(&approval.print);
    let open = hook_runs::begin(&cache, &call);
    let looked = Cell::new(Instant::now());
    let taken = Cell::new(false);
    let stopped = || {
        if !taken.get() && looked.get().elapsed() >= LOOKED_EVERY {
            looked.set(Instant::now());
            taken.set(taken_back(paths, plugin, name));
        }
        taken.get()
    };
    let (ran, reply) = match way {
        None => {
            let ends = Ends {
                input: heard,
                ..caller()
            };
            let ran = ready.and_then(|ready| ready.through(begins, held(&stopped), ends));
            (ran, None)
        }
        Some((asked, rows)) => {
            let asked = asked.with(&present, paths.cache());
            let done = answers::settled(ready, &rows, &asked, heard, begins, held(&stopped));
            answers::swept(paths.cache(), std::time::SystemTime::now());
            if !done.answered && !taken.get() {
                given(&done.reply);
            }
            (done.ran, done.answered.then_some(done.reply))
        }
    };
    if ran.is_err() && taken_back(paths, plugin, name) {
        taken.set(true);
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
        Ended::By(_) | Ended::Answered(_) => Outcome::Ran,
        Ended::Late => Outcome::TimedOut,
        Ended::Cut => Outcome::Failed,
        Ended::Quiet | Ended::Refused(_) => Outcome::TurnedOff,
        Ended::Failed(outcome, _) => *outcome,
    };
    call.took_ms = u64::try_from(asked_at.elapsed().as_millis()).ok();
    hook_runs::end(&cache, open, &call);
    hook_runs::swept(&cache, jiff::Timestamp::now());
    let reply = reply.filter(|_| !taken.get());
    (reply.map_or(ended, Ended::Answered), approval.seconds)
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

// None when the table that answers says not to run. No table at all, and it goes on as it comes.
fn chosen(paths: &Paths, said: &Said, line: &Line) -> Option<(Heard, Way)> {
    if line.answers.is_empty() {
        return Some((Box::new(std::io::stdin()), None));
    }
    let (heard, fields): (Heard, _) = match answers::reads(&line.answers) {
        true => {
            let whole = whole(SENT_WITHIN);
            let fields = serde_json::from_slice(&whole).unwrap_or_default();
            (Box::new(Cursor::new(whole)), fields)
        }
        false => (Box::new(std::io::stdin()), serde_json::Value::Null),
    };
    let sent = Sent {
        line: said.key.clone(),
        fields,
    };
    let table = sent
        .with(&present, paths.cache())
        .table(&line.answers)
        .cloned();
    match table {
        None => Some((heard, None)),
        Some(table) => Some((heard, Some((sent, table.rows?)))),
    }
}

fn whole(at_most: Duration) -> Vec<u8> {
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut whole = Vec::new();
        let _ = std::io::stdin().take(HEARD_AT_MOST).read_to_end(&mut whole);
        let _ = tell.send(whole);
    });
    told.recv_timeout(at_most).unwrap_or_default()
}

// Its caller may be gone or read nothing, and neither changes how it ended.
fn given(reply: &Reply) {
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

// What the person took back while it ran. What cannot be read now is not a no.
fn taken_back(paths: &Paths, plugin: &str, name: &str) -> bool {
    let gone = match scripts::kept(&paths.plugins(), plugin, name) {
        Kept::Absent => true,
        Kept::Here(approval) => approval.rest.is_some(),
        Kept::Unread => false,
    };
    gone || stands(paths, plugin) == Some(false) || shut_to(paths).is_some()
}

fn held(stopped: &dyn Fn() -> bool) -> Held<'_> {
    Held {
        stopped,
        tied: &|child| Current.tethered(child),
        lets_go: false,
    }
}

fn prepared(paths: &Paths, approval: &mut Approval, line: &Line) -> Result<Ready, NotRun> {
    let home = paths.plugins();
    match scripts::ready(&home, paths.cache(), approval, line) {
        // A new yes given meanwhile takes the earlier copy away: the one that stands now is the one to run.
        Err(NotRun::Changed) => match scripts::kept(&home, &approval.owner, &approval.name) {
            // With another line, what was chosen for this call is not what the person approved with it.
            Kept::Here(now) if *now != *approval && has(&now, line) => {
                *approval = *now;
                scripts::ready(&home, paths.cache(), approval, line)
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
// the marks do not read, which could hide a withdrawal.
fn stands(paths: &Paths, plugin: &str) -> Option<bool> {
    let home = paths.plugins();
    let Some(record) = approved::record(&home, plugin) else {
        return Some(false);
    };
    let allowed = record.granted.iter().any(|one| one.id == PERMISSION)
        && (record.is_official() || community_on(paths));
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
    let mut stdin = std::io::stdin();
    if stdin.is_terminal() {
        return;
    }
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        while let Ok(1..) = stdin.read(&mut chunk) {}
        let _ = tell.send(());
    });
    let _ = told.recv_timeout(DRAINED_WITHIN);
}

#[cfg(test)]
#[path = "run_script_test.rs"]
mod tests;
