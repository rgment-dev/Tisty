//! Scripts the person approves once: what they are shown of each, what their yes keeps, and how others call it.

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tauri::Manager;
use tisty_core::api::programs::scripts::answers::{Answer as Says, Of, On, Repeat, Row};
use tisty_core::api::programs::scripts::answers::{Table, Times, When};
use tisty_core::api::programs::scripts::{
    self, Distro, Kept, Line, Manner, Place, State as Stands, Unfit, Wanted,
};
use tisty_core::api::syncing::linked::printed;
use tisty_core::event;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::files::{PlaceKind, PlaceState};
use tisty_plugin::calls::scripts::{
    MOST_KEPT, ProcessesKeep, SCRIPTS_AT_MOST, SECONDS, ScriptAnswer, ScriptAsked, ScriptCalls,
    ScriptEnd, ScriptLine, ScriptOn, ScriptRow, ScriptSays, ScriptTimes, ScriptWhen, ScriptWhere,
};
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Maybe, Refused, json};
use tisty_plugin::record::Installed;

use crate::plugins::Pass;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::placed;
use crate::plugins::kept::placed::standing::{self, Here};
use crate::plugins::kept::plain::{ends_a_line_unseen, plain_to_see};
use crate::plugins::kept::scripts::{
    KEEP, calls, changed, known_secret, leads, left_without, runs_with, still_given, tells, told_at,
};
use crate::plugins::kept::why;
use crate::{Answer, Refusal, Session, held};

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
    /// All it asks is to resume what the person paused, with nothing new.
    resumes: bool,
    items: Vec<ScriptCalls>,
}

/// Where a place of the plugin's is, and the Linux distribution it is in.
pub type Giving<'a> = &'a dyn Fn(&str) -> Result<(Place, Option<Distro>), Refused>;

/// Whether the plugin may use a Linux distribution, asked only for a folder that is in one.
pub type InDistro<'a> = &'a dyn Fn() -> Result<(), Refused>;

/// The folder the person gave under that name, looked at right now: it is the one they are shown and the one it works in.
pub fn given(
    private: &Path,
    owner: &str,
    in_distro: InDistro<'_>,
    here: &Here<'_>,
    id: &str,
) -> Result<(Place, Option<Distro>), Refused> {
    let all = placed::lasting(private, owner)?;
    let one = all.get(id).ok_or(Refused::Missing)?;
    if one.distro.is_some() {
        in_distro()?;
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

/// What a script would hang from, with its name for the person.
pub type Hung<'a> = &'a dyn Fn(&Thing) -> Result<(event::Thing, String), Fault>;

/// The script a file holds, and where that file is.
pub type Filed<'a> = &'a dyn Fn(&Thing) -> Result<(String, String), Fault>;

/// Who tells what the plugin names where it stands.
pub struct Near<'a> {
    pub placed: Giving<'a>,
    pub hung: Hung<'a>,
    pub filed: Filed<'a>,
}

/// What the person is shown, which waits for their yes.
pub fn ask(
    home: &Path,
    pass: &Pass,
    window: &str,
    asked: ProcessesKeep,
    near: &Near<'_>,
) -> Result<Sheet, Fault> {
    let wanted = wanted(pass.id(), asked, near)?;
    let (question, sheet) = question(home, pass, window, wanted)?;
    asking().insert(pass.id().to_owned(), question);
    Ok(sheet)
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
        // Said of the new ones alone: one approved before goes on as it was.
        Ok(()) | Err(Unfit::Encoding(_)) => {}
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

fn question(
    home: &Path,
    pass: &Pass,
    window: &str,
    wanted: Vec<Taken>,
) -> Result<(Question, Sheet), Fault> {
    let owner = pass.id();
    let standing = scripts::standing(home, owner);
    let changed = |name: &str| {
        let one = standing.iter().find(|one| one.name == name);
        one.is_some_and(|one| matches!(one.state, Stands::Changed | Stands::NoInterpreter))
    };
    let names: Vec<String> = wanted.iter().map(|taken| taken.one.name.clone()).collect();
    let misnamed = |one: &Wanted| scripts::misnamed(&one.name, &one.script);
    let approved = |one: &Wanted| match scripts::kept(home, owner, &one.name) {
        Kept::Here(before) => {
            let same = before.covers(one)
                && !changed(&one.name)
                && before.rest != Some(scripts::Rest::PlaceTaken);
            same.then_some(before.rest)
        }
        Kept::Absent | Kept::Unread => None,
    };
    let paused = |one: &Wanted| approved(one) == Some(Some(scripts::Rest::Paused));
    // No yes could be kept to one that would be refused as new.
    let covered =
        |one: &Wanted| approved(one).is_some() && !(paused(one) && misnamed(one).is_none());
    let new: Vec<Taken> = wanted
        .into_iter()
        .filter(|taken| !covered(&taken.one))
        .collect();
    if let Some(line) = new.iter().find_map(|taken| misnamed(&taken.one)) {
        return Err(why::encoding(line));
    }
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
        resumes: !whole && new.iter().all(|taken| paused(&taken.one)),
        items: match whole {
            true => calls(home, owner, &names),
            false => Vec::new(),
        },
    };
    let question = Question {
        with: sheet.scripts.iter().map(|one| one.with.clone()).collect(),
        ticket,
        print: pass.print().to_owned(),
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
