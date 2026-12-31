//! Scripts the person approves once: what they are shown of each, what their yes keeps, and how others call it.

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde_json::Value;
use tauri::Manager;
use tisty_core::State;
use tisty_core::api::mcp::agent::secret_in;
use tisty_core::api::programs::scripts::answers::{Answer as Says, Of, On, Repeat, Row};
use tisty_core::api::programs::scripts::answers::{Table, Times, When};
use tisty_core::api::programs::scripts::{
    self, Approval, Distro, Kept, Line, Manner, Place, Standing, State as Stands, Unfit, Wanted,
};
use tisty_core::api::syncing::agents::{Ledger, extension, hook_run};
use tisty_core::api::syncing::linked::printed;
use tisty_core::event;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::files::{PlaceKind, PlaceState};
use tisty_plugin::calls::scripts::{
    MOST_KEPT, ProcessesDrop, ProcessesKeep, ProcessesList, SCRIPTS_AT_MOST, SECONDS, ScriptAnswer,
    ScriptAsked, ScriptCall, ScriptCalls, ScriptCard, ScriptEnd, ScriptLine, ScriptOn, ScriptRow,
    ScriptSays, ScriptState, ScriptTimes, ScriptWhen, ScriptWhere, ScriptWritten,
};
use tisty_plugin::calls::things::{Outcome, Settled, Thing};
use tisty_plugin::calls::{Fault, Listed, Maybe, Refused, json, read};
use tisty_plugin::placed::{Placed, Places};
use tisty_plugin::record::Installed;
use tisty_plugin::watching::PROCESSES;

use super::{Asked, live, store};
use crate::plugin_bridge::lacks;
use crate::plugin_bridge::process::ends_a_line_unseen;
use crate::plugin_mirroring;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::placed;
use crate::plugins::kept::placed::standing::{self, Here, on_this_computer};
use crate::plugins::kept::plain::plain_to_see;
use crate::plugins::running::setup;
use crate::{Answer, Refusal, Session, held};

const KEEP: &str = "processes.keep";
pub(super) const WSL: &str = "platform.wsl";

/// What the person is being asked, by plugin. A newer question of its own takes the place of the one before.
static ASKING: Mutex<BTreeMap<String, Question>> = Mutex::new(BTreeMap::new());

fn asking() -> MutexGuard<'static, BTreeMap<String, Question>> {
    ASKING.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone)]
struct Question {
    ticket: String,
    print: String,
    window: String,
    /// What the yes keeps, just as it was shown.
    shown: Vec<Wanted>,
    /// What runs each of those, as it was shown.
    with: Vec<String>,
    /// All it asked for, in its order, with what was approved before.
    names: Vec<String>,
}

/// A script asked for, and the words of its plugin on where it will be used, which no yes covers.
#[derive(Debug)]
struct Taken {
    one: Wanted,
    used: Option<String>,
    /// What it hangs from, by its name.
    hangs: Option<String>,
    /// The file it was read from, when its plugin named one.
    from: Option<String>,
}

/// One script as the person reads it before they say yes.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    name: String,
    script: String,
    /// The program that would run it.
    with: String,
    /// The folder it works in, or none when that is an empty one of Tisty's or its caller's.
    at: Option<String>,
    /// Where that leads, when a link is on the way.
    leads: Option<String>,
    caller: bool,
    distro: Option<String>,
    /// Whom it runs as in there, which may be root.
    user: Option<String>,
    seconds: u32,
    keeps: Vec<String>,
    lines: Vec<Line>,
    /// Whether the person approved another one of this name before.
    again: bool,
    /// Whether they had it paused, also if the plugin dropped it since.
    paused: bool,
    /// Where and when it will be used, as its plugin says it.
    used: Option<String>,
    /// The name of what it hangs from, and is taken back with.
    hangs: Option<String>,
    /// The file it was read from. What runs is what they read, whatever that file says later.
    from: Option<String>,
    /// Whether its lines end as in Windows and are changed to run it.
    changes_line_ends: bool,
    /// Whether it holds a password or a key Tisty knows, and whether its lines do. The plugin is not told.
    secret: bool,
    secret_in_lines: bool,
}

/// What the window draws. The plugin is told `items` alone.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sheet {
    ticket: String,
    /// The same for the same question, so the window knows one the person already said no to.
    print: String,
    scripts: Vec<Shown>,
    /// All of it was approved before, so there is nothing to ask.
    whole: bool,
    items: Vec<ScriptCalls>,
}

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    let session = asked.app.state::<Mutex<Session>>();
    if held(&session).behind() {
        let _ = crate::plugins::kept::found::caught_up(&session);
    }
    let paths = held(&session).paths.clone();
    let home = paths.plugins();
    let owner = &asked.record.id;
    match asked.door.name {
        "processes.keep" => {
            let near = Near {
                placed: &|id| {
                    on_this_computer(|here| given(&paths.private(), asked.record, here, id))
                        .ok_or(Refused::Failed)?
                },
                hung: &|of| {
                    let state = &held(&session).state;
                    Ok(hanging(state, store::hung(state, asked.record, of)?))
                },
                filed: &|of| {
                    let (said, at) = crate::plugin_files::script(asked, of)?;
                    Ok((said, standing::shown(&at)))
                },
            };
            let wanted = wanted(owner, read::<ProcessesKeep>(asked.args)?, &near)?;
            let (question, sheet) = question(&home, asked.record, asked.label, wanted)?;
            asking().insert(owner.clone(), question);
            Ok(json(&sheet)?)
        }
        "processes.list" => {
            let one = read::<ProcessesList>(asked.args)?.script.0;
            let one = one.as_ref().map(|name| name.as_str());
            let told = |of: &event::Thing| store::told(&held(&session).state, asked.record, of);
            Ok(json(&Listed::whole(cards(&home, owner, one, &told)?))?)
        }
        "processes.drop" => {
            let one = read::<ProcessesDrop>(asked.args)?.script;
            match scripts::dropped(&home, owner, one.as_str()) {
                Ok(true) => Ok(json(&Settled {
                    answer: Outcome::Done,
                    things: Vec::new(),
                    print: None,
                    review: None,
                })?),
                Ok(false) => Err(Refused::Missing.into()),
                Err(_) => Err(Refused::Failed.into()),
            }
        }
        _ => Err(Refused::Unknown.into()),
    }
}

/// Where a place of the plugin's is, and the Linux distribution it is in.
type Giving<'a> = &'a dyn Fn(&str) -> Result<(Place, Option<Distro>), Refused>;

/// The folder the person gave under that name, looked at right now: it is the one they are shown and the one it works in.
pub(super) fn given(
    private: &Path,
    record: &Installed,
    here: &Here<'_>,
    id: &str,
) -> Result<(Place, Option<Distro>), Refused> {
    let all = placed::lasting(private, &record.id)?;
    let one = all.get(id).ok_or(Refused::Missing)?;
    if one.distro.is_some() && !holds(record, WSL) {
        return Err(lacks::of(record, WSL));
    }
    if one.kind != PlaceKind::Folder {
        return Err(Refused::Unfit);
    }
    match here.stands(one).state {
        PlaceState::Ready => {}
        PlaceState::Missing | PlaceState::Unset => return Err(Refused::Missing),
        PlaceState::Barred => return Err(Refused::Barred),
        PlaceState::Moved => return Err(Refused::Changed),
        PlaceState::Stopped => return Err(Refused::NotRunning),
    }
    let looked = |why: std::io::Error| match why.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => Refused::Missing,
        ErrorKind::PermissionDenied => Refused::Barred,
        _ => Refused::Failed,
    };
    if let Some(distro) = &one.distro {
        let distro = Distro::of(&distro.id).map_err(looked)?;
        let at = standing::shown(&one.real);
        let place = Place::within(id, &distro, Path::new(&at)).map_err(looked)?;
        return Ok((place, Some(distro)));
    }
    let place = Place::of(id, &one.at).map_err(looked)?;
    // It led somewhere else between the two looks.
    match standing::same(place.real(), &one.real) {
        true => Ok((place, None)),
        false => Err(Refused::Changed),
    }
}

// By the folder itself and never by how it is written: a link may lead elsewhere since, and one folder has many names.
pub(super) fn still_given(all: &Places, place: &Place, distro: Option<&Distro>) -> bool {
    let is = |one: &Placed| match (distro, &one.distro) {
        (None, None) => standing::same(place.real(), &one.real),
        (Some(its), Some(given)) => {
            Ledger::distro_key(&given.id).as_ref() == Some(&its.id)
                && place.is_reached_at(&one.real)
        }
        _ => false,
    };
    all.get(&place.id).is_some_and(is)
}

/// Every change to what `processes.list` answers that no call of its plugin made goes through here: that plugin alone is
/// told, also when it failed, for it may have written a part.
fn changed<T>(tells: &dyn Fn(&str), id: &str, change: impl FnOnce() -> Answer<T>) -> Answer<T> {
    let done = change();
    tells(id);
    done
}

fn tells(app: &tauri::AppHandle) -> impl Fn(&str) + '_ {
    |id| {
        live::moved(app, PROCESSES, Some(id));
        // A mirror may name one, and goes or waits by the yes it has.
        plugin_mirroring::wake(app, plugin_mirroring::Wake::Look);
    }
}

/// The person gave a folder to this plugin or took one back: what ran in one that is not its any more stops.
pub fn places_changed(app: &tauri::AppHandle, id: &str) -> Answer<()> {
    let paths = held(&app.state::<Mutex<Session>>()).paths.clone();
    changed(&tells(app), id, || {
        left_without(&paths.plugins(), &paths.private(), id)
    })
}

// Places that cannot be read now say nothing of what the person took back.
fn left_without(home: &Path, private: &Path, id: &str) -> Answer<()> {
    let Ok(all) = placed::lasting(private, id) else {
        return Ok(());
    };
    let given = |place: &Place, distro: Option<&Distro>| still_given(&all, place, distro);
    scripts::places_left(home, id, &given).map_err(|_| Refusal::of("unwritable"))
}

/// What a script would hang from, with its name for the person.
type Hung<'a> = &'a dyn Fn(&Thing) -> Result<(event::Thing, String), Fault>;

/// The script a file holds, and where that file is.
type Filed<'a> = &'a dyn Fn(&Thing) -> Result<(String, String), Fault>;

/// What it hangs from as its plugin may name it, or none once it may not.
type Told<'a> = &'a dyn Fn(&event::Thing) -> Option<Thing>;

/// Who tells what the plugin names where it stands.
struct Near<'a> {
    placed: Giving<'a>,
    hung: Hung<'a>,
    filed: Filed<'a>,
}

fn hanging(state: &State, of: event::Thing) -> (event::Thing, String) {
    let named = match &of {
        event::Thing::Task(id) => state.tasks.get(id).map(|task| task.title.clone()),
        event::Thing::Doc(id) | event::Thing::Entry(id, _) => {
            state.docs.get(id).and_then(|doc| doc.title.clone())
        }
        event::Thing::Folder(id) => state.folders.get(id).map(|folder| folder.name.clone()),
        event::Thing::Unknown(_) => None,
    };
    (of, named.unwrap_or_default())
}

fn wanted(owner: &str, asked: ProcessesKeep, near: &Near<'_>) -> Result<Vec<Taken>, Fault> {
    let all: Vec<Taken> = asked
        .scripts
        .into_iter()
        .map(|one| taken(owner, one, near))
        .collect::<Result<_, _>>()?;
    let scripts = || all.iter().map(|taken| &taken.one);
    let names: BTreeSet<&str> = scripts().map(|one| one.name.as_str()).collect();
    if all.is_empty() {
        return Err(Fault::invalid("scripts"));
    }
    if names.len() != all.len() {
        return Err(Fault::invalid("name"));
    }
    if scripts().map(|one| one.script.len()).sum::<usize>() > SCRIPTS_AT_MOST {
        return Err(Refused::TooBig.into());
    }
    scripts().try_for_each(judged)?;
    Ok(all)
}

fn taken(owner: &str, asked: ScriptAsked, near: &Near<'_>) -> Result<Taken, Fault> {
    let (script, from) = match (asked.script.0, asked.from.0) {
        (Some(script), None) => (script, None),
        (None, Some(from)) => {
            let (script, at) = (near.filed)(&from)?;
            (script, Some(at))
        }
        (Some(_), Some(_)) => return Err(Fault::invalid("from")),
        (None, None) => return Err(Fault::invalid("script")),
    };
    let caller = asked.works.0.unwrap_or_default() == ScriptWhere::Caller;
    let (place, distro) = match asked.place.0 {
        Some(place) => {
            let (at, distro) = (near.placed)(place.as_str())?;
            (Some(at), distro)
        }
        None => (None, None),
    };
    // Of a place where the caller says the folder, only the distribution counts, and here there is none.
    if caller && place.is_some() && distro.is_none() {
        return Err(Fault::invalid("where"));
    }
    let seconds = asked.seconds.0.map_or(SECONDS, |one| one.0);
    let keeps = asked.keeps.0.into_iter().flatten();
    let lines = asked.lines.0.into_iter().flatten();
    let (of, hangs) = asked.of.0.map(|of| (near.hung)(&of)).transpose()?.unzip();
    let one = Wanted {
        owner: owner.to_owned(),
        name: asked.name.as_str().to_owned(),
        script,
        place: place.filter(|_| !caller),
        distro,
        seconds: u32::try_from(seconds).map_err(|_| Fault::invalid("seconds"))?,
        manner: Manner {
            where_called: caller,
            keeps: keeps.map(|one| one.as_str().to_owned()).collect(),
            lines: lines.map(line).collect(),
            of,
        },
    };
    let used = asked.used.0.map(|said| said.as_str().to_owned());
    Ok(Taken {
        one,
        used,
        hangs,
        from,
    })
}

fn line(asked: ScriptLine) -> Line {
    let vars = asked.vars.0.map(|all| all.0).unwrap_or_default();
    let answers = asked.answers.0.into_iter().flatten();
    Line {
        name: asked.line.as_str().to_owned(),
        vars: vars
            .into_iter()
            .map(|(name, said)| (name, said.into_string()))
            .collect(),
        answers: answers.map(table).collect(),
        about: asked.about.0.map(|one| one.as_str().to_owned()),
    }
}

fn table(asked: ScriptAnswer) -> Table {
    let when = asked.when.0.into_iter().flatten();
    Table {
        when: when
            .map(|one| match one {
                ScriptWhen::Field { field, there } => When {
                    of: Of::Field(field.as_str().to_owned()),
                    there,
                },
                ScriptWhen::Var { var, there } => When {
                    of: Of::Var(var.as_str().to_owned()),
                    there,
                },
            })
            .collect(),
        rows: asked.rows.0.map(|all| all.into_iter().map(row).collect()),
    }
}

fn row(asked: ScriptRow) -> Row {
    Row {
        on: match asked.on {
            ScriptOn::Code(code) => On::Code(code),
            ScriptOn::End(ScriptEnd::AnyOther) => On::AnyOther,
            ScriptOn::End(ScriptEnd::Late) => On::Late,
            ScriptOn::End(ScriptEnd::NotRun) => On::NotRun,
        },
        output: says(asked.output),
        errors: says(asked.errors),
        code: asked.code.0,
        repeat: asked.repeat.0.map(|one| Repeat {
            times: match one.times {
                ScriptTimes::Once => Times::Once,
                ScriptTimes::NotTwice => Times::NotTwice,
            },
            by: one
                .by
                .into_iter()
                .map(|field| field.as_str().to_owned())
                .collect(),
            told: one.told.0.map(|field| field.as_str().to_owned()),
        }),
        stops: asked.stops,
    }
}

fn says(asked: Maybe<ScriptSays>) -> Says {
    let Some(asked) = asked.0 else {
        return Says::AsIs;
    };
    match asked.text.into_string() {
        text if text.is_empty() => Says::Nothing,
        text => Says::Text {
            text,
            silent: asked
                .silent
                .0
                .map(|one| one.into_string())
                .unwrap_or_default(),
            trim: asked.trim,
        },
    }
}

// Everything that would stop it later is said now, before the person is asked.
fn judged(one: &Wanted) -> Result<(), Fault> {
    if let Some(field) = one.manner.amiss() {
        return Err(Fault::invalid(field));
    }
    match scripts::fits(one) {
        Ok(()) => {}
        Err(Unfit::Name | Unfit::Owner) => return Err(Fault::invalid("name")),
        Err(Unfit::Script) => return Err(Fault::invalid("script")),
        Err(Unfit::Seconds) => return Err(Fault::invalid("seconds")),
        Err(Unfit::Distro | Unfit::Place) => return Err(Fault::invalid("place")),
        Err(Unfit::Manner) => return Err(Refused::TooBig.into()),
        Err(Unfit::Io(_)) => return Err(Refused::Failed.into()),
    }
    if ends_a_line_unseen(&one.script) {
        return Err(Refused::Unfit.into());
    }
    Ok(())
}

pub(super) fn known_secret(said: &str) -> bool {
    secret_in(said.as_bytes()).is_some()
}

// Each by itself: among others, a secret is not in the shape it is known by.
fn texts(line: &Line) -> Vec<String> {
    let vars = line
        .vars
        .iter()
        .flat_map(|(name, said)| [said.clone(), format!("{name}={said}")]);
    let when = line.answers.iter().flat_map(|one| &one.when);
    let named = when.map(|one| match &one.of {
        Of::Field(name) | Of::Var(name) => name.clone(),
    });
    let rows = || line.answers.iter().flat_map(|one| &one.rows).flatten();
    let rounds = rows()
        .filter_map(|row| row.repeat.as_ref())
        .flat_map(|one| one.by.iter().chain(&one.told).cloned());
    let said = rows()
        .flat_map(|row| [&row.output, &row.errors])
        .filter_map(|one| match one {
            Says::Text { text, silent, .. } => Some([text.clone(), silent.clone()]),
            Says::AsIs | Says::Nothing => None,
        });
    vars.chain(named)
        .chain(line.about.clone())
        .chain(rounds)
        .chain(said.flatten())
        .collect()
}

pub(super) fn runs_with(one: &Wanted) -> Result<String, Refused> {
    let ending = extension(&one.name).ok_or(Refused::Unfit)?;
    if one.distro.is_some() {
        let inside = hook_run::linux_interpreter(ending).ok_or(Refused::Unfit)?;
        return Ok(inside.0.to_owned());
    }
    let runner = scripts::Runner::of(&one.name, None).ok_or(Refused::Unfit)?;
    Ok(plain(&runner.program))
}

pub(super) fn plain(at: &Path) -> String {
    at.components()
        .collect::<std::path::PathBuf>()
        .to_string_lossy()
        .into_owned()
}

fn question(
    home: &Path,
    record: &Installed,
    window: &str,
    wanted: Vec<Taken>,
) -> Result<(Question, Sheet), Fault> {
    let owner = &record.id;
    let standing = scripts::standing(home, owner);
    let changed = |name: &str| {
        let one = standing.iter().find(|one| one.name == name);
        one.is_some_and(|one| matches!(one.state, Stands::Changed | Stands::NoInterpreter))
    };
    let names: Vec<String> = wanted.iter().map(|taken| taken.one.name.clone()).collect();
    let covered = |one: &Wanted| match scripts::kept(home, owner, &one.name) {
        Kept::Here(before) => {
            before.covers(one)
                && !changed(&one.name)
                && before.rest != Some(scripts::Rest::PlaceTaken)
        }
        Kept::Absent | Kept::Unread => false,
    };
    let new: Vec<Taken> = wanted
        .into_iter()
        .filter(|taken| !covered(&taken.one))
        .collect();
    let known = |name: &str| standing.iter().any(|one| one.name == name);
    let more = new.iter().filter(|taken| !known(&taken.one.name)).count();
    if standing.len() + more > MOST_KEPT {
        return Err(Refused::Full.into());
    }
    let scripts = new
        .iter()
        .map(|taken| {
            let name = &taken.one.name;
            let paused = scripts::was_paused(home, owner, name);
            shown(taken, known(name), paused)
        })
        .collect::<Result<Vec<_>, _>>()?;
    // Other words do not make another question of one the person said no to, and another thing of the same name does.
    let bare: Vec<Shown> = scripts
        .iter()
        .zip(&new)
        .map(|(one, taken)| Shown {
            used: None,
            hangs: taken.one.manner.of.clone().map(String::from),
            from: None,
            ..one.clone()
        })
        .collect();
    let whole = new.is_empty();
    let ticket = ulid::Ulid::generate().to_string();
    let sheet = Sheet {
        ticket: ticket.clone(),
        print: printed(json(&bare)?.to_string().as_bytes()),
        scripts,
        whole,
        items: match whole {
            true => calls(home, owner, &names),
            false => Vec::new(),
        },
    };
    let question = Question {
        with: sheet.scripts.iter().map(|one| one.with.clone()).collect(),
        ticket,
        print: record.print.clone(),
        window: window.to_owned(),
        shown: new.into_iter().map(|taken| taken.one).collect(),
        names,
    };
    Ok((question, sheet))
}

fn shown(taken: &Taken, again: bool, paused: bool) -> Result<Shown, Refused> {
    let one = &taken.one;
    let mut said = one.manner.lines.iter().flat_map(texts);
    Ok(Shown {
        name: one.name.clone(),
        script: String::from_utf8_lossy(&plain_to_see(one.script.as_bytes())).into_owned(),
        with: runs_with(one)?,
        at: one.place.as_ref().map(told_at),
        leads: one.place.as_ref().and_then(leads),
        caller: one.manner.where_called,
        distro: one.distro.as_ref().map(|distro| distro.name.clone()),
        user: one.distro.as_ref().map(|distro| distro.user.clone()),
        seconds: one.seconds,
        keeps: one.manner.keeps.iter().cloned().collect(),
        lines: one.manner.lines.clone(),
        again,
        paused,
        used: taken.used.clone(),
        hangs: taken.hangs.clone(),
        from: taken.from.clone(),
        changes_line_ends: scripts::changes_line_ends(one),
        secret: known_secret(&one.script),
        secret_in_lines: said.any(|text| known_secret(&text)),
    })
}

// A folder of a distro is written as Linux does, on Windows too.
pub(super) fn told_at(place: &Place) -> String {
    match place.is_in_a_distro() {
        true => place.at.to_string_lossy().into_owned(),
        false => plain(&place.at),
    }
}

// Told only when it is not where the person was told it is.
pub(super) fn leads(place: &Place) -> Option<String> {
    let (real, at) = (standing::shown(place.real()), standing::shown(&place.at));
    (!standing::same(Path::new(&real), Path::new(&at))).then_some(real)
}

fn calls(home: &Path, owner: &str, names: &[String]) -> Vec<ScriptCalls> {
    let program = crate::command::calling();
    names
        .iter()
        .filter_map(|name| match scripts::kept(home, owner, name) {
            Kept::Here(one) => Some(ScriptCalls {
                script: name.clone(),
                lines: called(&one, &program),
            }),
            Kept::Absent | Kept::Unread => None,
        })
        .collect()
}

fn called(one: &Approval, program: &str) -> Vec<ScriptCall> {
    let named = one.manner.lines.iter().map(|line| Some(line.name.clone()));
    let named: Vec<Option<String>> = match one.manner.lines.is_empty() {
        true => vec![None],
        false => named.collect(),
    };
    let call = |(line, key): (Option<String>, String)| {
        let written = scripts::written_for_shells(program, &key);
        ScriptCall {
            line,
            program: program.to_owned(),
            args: vec![scripts::RUNS.to_owned(), "--name".to_owned(), key],
            written: ScriptWritten {
                cmd: written.cmd,
                powershell: written.powershell,
                sh: written.sh,
            },
        }
    };
    named.into_iter().zip(one.keys()).map(call).collect()
}

fn cards(
    home: &Path,
    owner: &str,
    only: Option<&str>,
    told: Told<'_>,
) -> Result<Vec<ScriptCard>, Refused> {
    let program = crate::command::calling();
    let all: Vec<ScriptCard> = scripts::standing(home, owner)
        .into_iter()
        .filter(|one| only.is_none_or(|name| name == one.name))
        .map(|one| card(home, owner, one, &program, told))
        .collect();
    match only.is_some() && all.is_empty() {
        true => Err(Refused::Missing),
        false => Ok(all),
    }
}

pub(super) fn state_of(one: Stands) -> ScriptState {
    match one {
        Stands::Runs => ScriptState::Ready,
        Stands::Paused => ScriptState::Paused,
        Stands::Away => ScriptState::Away,
        Stands::PlaceTaken | Stands::PlaceGone => ScriptState::PlaceMissing,
        Stands::DistroGone => ScriptState::DistroMissing,
        Stands::Changed => ScriptState::Changed,
        Stands::NoInterpreter => ScriptState::NoProgram,
        Stands::Unread => ScriptState::Unreadable,
    }
}

fn card(home: &Path, owner: &str, one: Standing, program: &str, told: Told<'_>) -> ScriptCard {
    let kept = match scripts::kept(home, owner, &one.name) {
        Kept::Here(kept) => Some(kept),
        Kept::Absent | Kept::Unread => None,
    };
    ScriptCard {
        lines: kept
            .as_ref()
            .map(|kept| called(kept, program))
            .unwrap_or_default(),
        of: kept
            .as_ref()
            .and_then(|kept| told(kept.manner.of.as_ref()?)),
        place: one.place.map(|place| place.id),
        works: kept.map(|kept| match kept.manner.where_called {
            true => ScriptWhere::Caller,
            false => ScriptWhere::Place,
        }),
        seconds: one.seconds,
        at: one.at.map(|at| at.to_string()),
        state: state_of(one.state),
        script: one.name,
    }
}

/// A script the person approved, as they see it in Settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Seen {
    name: String,
    at: Option<String>,
    distro: Option<String>,
    state: ScriptState,
    /// The person took back the folder it works in.
    taken: bool,
    /// Whether the plugin still has the permission. Without it none runs.
    allowed: bool,
}

fn seen(home: &Path, owner: &str) -> Vec<Seen> {
    let record = tisty_plugin::approved::record(home, owner);
    let allowed = record.is_some_and(|one| holds(&one, KEEP));
    scripts::standing(home, owner)
        .into_iter()
        .map(|one| Seen {
            taken: one.state == Stands::PlaceTaken,
            state: state_of(one.state),
            at: one.place.as_ref().map(told_at),
            distro: one.distro,
            name: one.name,
            allowed,
        })
        .collect()
}

#[tauri::command(async)]
pub fn plugin_scripts(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
) -> Answer<Vec<Seen>> {
    setup::main_or_its_own(&window, &id)?;
    let home = held(&session).paths.plugins();
    Ok(seen(&home, &id))
}

/// The person stops with the plugin they turned off all that would go on without it.
#[tauri::command(async)]
pub fn plugin_scripts_off(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
) -> Answer<()> {
    setup::main_or_its_own(&window, &id)?;
    let home = held(&session).paths.plugins();
    changed(&tells(window.app_handle()), &id, || {
        scripts::off_all(&home, &id, true).map_err(|_| Refusal::of("unwritable"))
    })
}

#[tauri::command(async)]
pub fn plugin_script_pause(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    name: String,
    paused: bool,
) -> Answer<()> {
    setup::main_or_its_own(&window, &id)?;
    let home = held(&session).paths.plugins();
    changed(&tells(window.app_handle()), &id, || {
        pause(&home, (&id, &name), paused)
    })
}

fn pause(home: &Path, (id, name): (&str, &str), paused: bool) -> Answer<()> {
    match scripts::pause(home, id, name, paused) {
        Ok(true) => Ok(()),
        Ok(false) => Err(Refusal::of("gone")),
        Err(_) => Err(Refusal::of("unwritable")),
    }
}

#[tauri::command(async)]
pub fn plugin_script_forget(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    name: String,
) -> Answer<()> {
    setup::main_or_its_own(&window, &id)?;
    let home = held(&session).paths.plugins();
    changed(&tells(window.app_handle()), &id, || {
        let gone = scripts::forget(&home, &id, &name);
        gone.map(|_| ()).map_err(|_| Refusal::of("unwritable"))
    })
}

/// The person's yes: only to what that question showed them, and to all of it.
#[tauri::command(async)]
pub fn plugin_scripts_yes(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    id: String,
    ticket: String,
) -> Answer<Vec<ScriptCalls>> {
    // From the yes on, leaving waits for it.
    let _asked = crate::UNFINISHED.after();
    let paths = held(&session).paths.clone();
    let homes = (paths.plugins(), paths.private());
    changed(&tells(window.app_handle()), &id, || {
        agreed(&homes, approved.record(&id), (&id, &ticket, window.label()))
    })
}

fn agreed(
    (home, private): &(PathBuf, PathBuf),
    now: Option<Installed>,
    (id, ticket, window): (&str, &str, &str),
) -> Answer<Vec<ScriptCalls>> {
    // Held until it is kept, so the same question is never answered twice.
    let mut asking = asking();
    let question = asking
        .get(id)
        .filter(|one| one.ticket == ticket && one.window == window)
        .filter(|one| {
            let same = |record: &Installed| record.print == one.print && holds(record, KEEP);
            now.as_ref().is_some_and(same)
        })
        .ok_or_else(|| Refusal::of("stopped"))?;
    let places = placed::lasting(private, id).map_err(|_| Refusal::of("unwritable"))?;
    let given = |one: &Wanted| {
        let its = |place| still_given(&places, place, one.distro.as_ref());
        one.place.as_ref().is_none_or(its)
    };
    // What runs each is found again to be kept, and has to be the one the person read.
    let same = |(one, with): (&Wanted, &String)| runs_with(one).is_ok_and(|now| now == *with);
    let mut shown = question.shown.iter().zip(&question.with);
    if !question.shown.iter().all(given) || !shown.all(same) {
        return Err(Refusal::of("stopped"));
    }
    scripts::approve_all(home, &question.shown, jiff::Timestamp::now())
        .map_err(|_| Refusal::of("unwritable"))?;
    // One taken back while it was being written is stopped here, or by whoever took it back.
    left_without(home, private, id)?;
    let items = calls(home, id, &question.names);
    asking.remove(id);
    Ok(items)
}

#[cfg(test)]
#[path = "scripts_test.rs"]
mod tests;
