//! What a script run once has beside its own words: what it is sent and given, the folder it works in and what of it comes back.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;
use tisty_core::api::mcp::agent::veils_in;
use tisty_core::api::programs::scripts::{self, Distro, Manner, NotRun, Place, Runner, Wanted};
use tisty_core::paths::Paths;
use tisty_core::processes::{self, Held, Output};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::asks::{ProcessOutput, RUN_CARRIES, RunVars};
use tisty_plugin::calls::docs::Body;
use tisty_plugin::calls::things::LONGEST_PLACE;
use tisty_plugin::calls::{Cause, Fault, Maybe, Refused, Text};
use tisty_plugin::record::Installed;

use super::{self as process, Asked, Ran, without_the_last_word};
use crate::platform::{Current, Tether};
use crate::plugin_bridge::lacks;
use crate::plugins::Pass;
use crate::plugins::asking::scripts::given;
use crate::plugins::asking::sends::Works;
use crate::plugins::kept::placed;
use crate::plugins::kept::placed::standing::on_this_computer;
use crate::plugins::kept::scripts::{WSL, known_secret, leads, runs_with, still_given, told_at};

const LOOKED_EVERY: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct More {
    pub input: Option<String>,
    output: bool,
    place: Option<String>,
    vars: Option<BTreeMap<String, String>>,
    at: Option<At>,
}

/// The folder as the person was told it, and what runs the script there.
#[derive(Debug, Clone, PartialEq, Eq)]
struct At {
    wanted: Wanted,
    with: String,
}

/// What the person reads beside the script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    #[serde(flatten)]
    works: Works,
    input: Option<String>,
    /// Whether it holds a password or a key Tisty knows. The plugin is not told.
    secret_in_input: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Wrote {
    output: Option<ProcessOutput>,
    veiled: u32,
}

impl More {
    pub fn of(
        input: Maybe<String>,
        output: Maybe<bool>,
        place: Maybe<Text<LONGEST_PLACE>>,
        vars: Maybe<RunVars>,
    ) -> Result<Self, Fault> {
        if input.0.as_ref().is_some_and(|one| one.len() > RUN_CARRIES) {
            return Err(Refused::TooBig.into());
        }
        Ok(Self {
            input: input.0,
            output: output.0.unwrap_or_default(),
            place: place.0.map(|one| one.as_str().to_owned()),
            vars: vars.0.map(given_to).transpose()?,
            at: None,
        })
    }

    pub fn asks(&self) -> bool {
        self.asked_for().is_some()
    }

    fn asked_for(&self) -> Option<&'static str> {
        let all = [
            (self.input.is_some(), "input"),
            (self.output, "output"),
            (self.place.is_some(), "place"),
            (self.vars.is_some(), "vars"),
        ];
        all.into_iter().find(|(asked, _)| *asked).map(|one| one.1)
    }

    /// The program that runs it in its distribution, or none when it is this computer's own.
    pub fn runs_with(&self) -> Option<String> {
        self.at.as_ref().map(|at| at.with.clone())
    }

    /// What makes another question of one with the same script.
    pub fn told_apart(&self) -> Option<String> {
        self.asked_for()?;
        let at = self.at.as_ref().map(|at| &at.wanted);
        let place = at.and_then(|one| one.place.as_ref()).map(told_at);
        let distro = at.and_then(|one| one.distro.as_ref()).map(|one| &one.id);
        Some(serde_json::json!([self.input, self.output, place, distro, self.vars]).to_string())
    }

    pub fn works(&self) -> Works {
        let at = self.at.as_ref().map(|at| &at.wanted);
        let place = at.and_then(|one| one.place.as_ref());
        let distro = at.and_then(|one| one.distro.as_ref());
        Works {
            at: place.map(told_at),
            leads: place.and_then(leads),
            distro: distro.map(|one| one.name.clone()),
            user: distro.map(|one| one.user.clone()),
            output: self.output,
            vars: self.vars.clone().unwrap_or_default(),
        }
    }

    pub fn shown(&self) -> Shown {
        Shown {
            works: self.works(),
            input: self.input.clone(),
            secret_in_input: self.input.as_deref().is_some_and(known_secret),
        }
    }
}

fn given_to(vars: RunVars) -> Result<BTreeMap<String, String>, Fault> {
    let vars: BTreeMap<_, _> = vars
        .0
        .into_iter()
        .map(|(name, said)| (name, said.into_string()))
        .collect();
    let fits = |(name, said): (&String, &String)| scripts::may_be_given(name) && seen_whole(said);
    if !vars.iter().all(fits) {
        return Err(Fault::invalid("vars"));
    }
    // Each by itself and all as a script would write them: short ones are known only by being several.
    let lines: Vec<_> = vars
        .iter()
        .map(|(name, said)| format!("{name}={said}"))
        .collect();
    let mut each = vars.values().chain(&lines);
    match each.any(|one| known_secret(one)) || known_secret(&lines.join("\n")) {
        true => Err(Refused::For(Cause::Secret).into()),
        false => Ok(vars),
    }
}

fn seen_whole(said: &str) -> bool {
    let breaks = |one: char| one.is_control() || matches!(one, '\u{2028}' | '\u{2029}');
    !said.is_empty() && said.trim() == said && !said.contains(breaks)
}

/// The same script, in the folder the person gave under the name it asks for.
pub fn placed(mut asked: Asked, record: &Installed, private: &Path) -> Result<Asked, Fault> {
    let Some(field) = asked.more.asked_for() else {
        return Ok(asked);
    };
    // One made for 1.0 asks for what 1.0 has.
    if !record.speaks_next() {
        return Err(Fault::invalid(field));
    }
    let Some(id) = &asked.more.place else {
        return Ok(asked);
    };
    let in_distro = || may_use_a_distro(record);
    let found = on_this_computer(|here| given(private, &record.id, &in_distro, here, id));
    let (place, distro) = found.ok_or(Refused::Failed)??;
    let wanted = wanted(record, &asked, Some((place, distro)))?;
    let with = runs_with(&wanted)?;
    asked.more.at = Some(At { wanted, with });
    Ok(asked)
}

fn may_use_a_distro(record: &Installed) -> Result<(), Refused> {
    match holds(record, WSL) {
        true => Ok(()),
        false => Err(lacks::of(record, WSL)),
    }
}

fn wanted(
    record: &Installed,
    asked: &Asked,
    at: Option<(Place, Option<Distro>)>,
) -> Result<Wanted, Refused> {
    let (place, distro) = at.map_or((None, None), |(place, distro)| (Some(place), distro));
    Ok(Wanted {
        owner: record.id.clone(),
        name: asked.name.clone(),
        script: asked.script.clone(),
        place,
        distro,
        seconds: u32::try_from(asked.seconds).map_err(|_| Refused::Invalid)?,
        manner: Manner::default(),
    })
}

pub fn run(
    pass: &Pass,
    asked: Asked,
    paths: &Paths,
    shown: process::Shown<'_>,
    stopped: &dyn Fn() -> bool,
) -> Result<Ran, Refused> {
    let asked_at = Instant::now();
    let wanted = match &asked.more.at {
        Some(at) => at.wanted.clone(),
        None => wanted(pass.whole(), &asked, None)?,
    };
    // The person may have taken the folder back, or the leave to work in a distribution, while they were asked.
    if wanted.distro.is_some() {
        pass.needs(WSL)?;
    }
    let private = paths.private();
    if !folder_stays(&private, pass.id(), &wanted)? {
        return Err(Refused::Changed);
    }
    let looked = Cell::new((Instant::now(), true));
    let stopped = || {
        let (at, stays) = looked.get();
        if stays && at.elapsed() >= LOOKED_EVERY {
            // What cannot be read now is not a no.
            let stays = folder_stays(&private, pass.id(), &wanted).unwrap_or(true);
            looked.set((Instant::now(), stays));
        }
        !looked.get().1 || stopped()
    };
    let vars = asked.more.vars.clone().unwrap_or_default();
    let runner = Runner::of(&wanted.name, wanted.distro.as_ref());
    let ready = scripts::once(paths.cache(), &wanted, runner, vars).map_err(|why| not_run(&why))?;
    if stopped() {
        return Err(Refused::Cancelled);
    }
    let going = shown.runs.begin(pass.whole(), &asked.name, shown.tell);
    let held = Held {
        stopped: &|| stopped() || going.stopped(),
        tied: &|child| Current.tethered(child),
        lets_go: false,
    };
    let output = asked.more.output;
    let (ran, said) = ready
        .read(
            asked.more.input.unwrap_or_default().into_bytes(),
            if output { RUN_CARRIES } else { 0 },
            asked_at,
            held,
        )
        .map_err(|why| not_run(&why))?;
    if stopped() {
        return Err(Refused::Cancelled);
    }
    Ok(ended(ran, output.then_some(said)))
}

fn folder_stays(private: &Path, id: &str, wanted: &Wanted) -> Result<bool, Refused> {
    let Some(place) = &wanted.place else {
        return Ok(true);
    };
    let all = placed::lasting(private, id)?;
    Ok(still_given(&all, place, wanted.distro.as_ref()))
}

fn not_run(why: &NotRun) -> Refused {
    match why {
        NotRun::Place => Refused::Changed,
        NotRun::NoInterpreter => Refused::Missing,
        NotRun::Distro => Refused::NotRunning,
        NotRun::Paused | NotRun::Changed | NotRun::Within | NotRun::Io(_) => Refused::Failed,
    }
}

/// How it ended, as its plugin hears it: each line that holds a secret Tisty knows comes covered.
pub fn ended(ran: processes::Ran, output: Option<Output>) -> Ran {
    let (error, in_error) = told(ran.said, ran.said_more);
    let output = output.map(|one| {
        let said = String::from_utf8_lossy(&one.bytes).into_owned();
        (told(said, one.more), one.more)
    });
    let veiled = in_error + output.as_ref().map_or(0, |((_, veiled), _)| *veiled);
    Ran {
        code: ran.code,
        error: Body {
            text: error,
            cut: ran.said_more,
        },
        timed_out: ran.timed_out,
        took_ms: process::millis(ran.took),
        wrote: Some(Wrote {
            output: output.map(|((text, _), cut)| ProcessOutput { text, cut }),
            veiled,
        }),
    }
}

fn covered(text: &str) -> (String, u32) {
    let veils = veils_in(text);
    let mut many = 0;
    let lines = text.split('\n').map(|line| {
        let bare = line.strip_suffix('\r').unwrap_or(line);
        veils.get(bare).map_or(line, |veil| {
            many += 1;
            veil.as_str()
        })
    });
    let whole = lines.collect::<Vec<_>>().join("\n");
    (whole, many)
}

fn told(mut said: String, more: bool) -> (String, u32) {
    if more {
        without_the_last_word(&mut said);
    }
    let (said, veiled) = covered(&said);
    // One that no line of it alone gives away.
    match known_secret(&said) {
        true => (String::new(), veiled.max(1)),
        false => (said, veiled),
    }
}

#[cfg(test)]
#[path = "more_test.rs"]
mod tests;
