use std::collections::BTreeMap;

use jiff::Timestamp;
use tisty_core::api::mcp::hook_meter::{
    Advice, Meter, Score, ScoreKind, ScorePart as Part, SignalKind, Why, amiss,
};
use tisty_core::api::mcp::hook_runs::{Call as Run, Outcome};
use tisty_core::i18n::{t, t_count, t_with};
use tisty_plugin::calls::Fault;
use tisty_plugin::calls::activity::{ActivityNote, NoteTone, RunEnd, RunVersion, ScorePart};

use crate::answers::agent_docs;
use crate::plugins::kept::hands::hand_named;

// One of each so many.
const OFTEN_AMISS: u32 = 50;
const NEAR_THE_LIMIT: f64 = 0.8;
// Under it the share rounds to nothing.
const LEAST_SHARE: f64 = 0.005;

pub(super) struct Ended {
    pub of: u32,
    pub amiss: u32,
    pub late: u32,
    pub code: Option<(i32, u32)>,
}

impl Ended {
    pub(super) fn of_a_hook(meter: &Meter) -> Self {
        Self {
            of: meter.times.calls - meter.counts.not_allowed - meter.counts.turned_off,
            amiss: meter.times.unchecked,
            late: meter.counts.timed_out,
            code: None,
        }
    }

    pub(super) fn of_a_script(own: &[Run<'_>]) -> Self {
        let mut codes: BTreeMap<i32, u32> = BTreeMap::new();
        let wrong = own.iter().filter(|run| went_wrong(**run));
        for code in wrong.filter_map(|run| run.code()).filter(|one| *one != 0) {
            *codes.entry(code).or_default() += 1;
        }
        let many = |of: &dyn Fn(&Run) -> bool| {
            u32::try_from(own.iter().filter(|run| of(run)).count()).unwrap_or(u32::MAX)
        };
        Self {
            of: many(&|run| tried(run.outcome())),
            amiss: many(&|run| went_wrong(*run)),
            late: many(&|run| run.outcome() == Outcome::TimedOut),
            code: codes.into_iter().max_by_key(|(_, many)| *many),
        }
    }
}

fn tried(outcome: Outcome) -> bool {
    !matches!(outcome, Outcome::NotAllowed | Outcome::TurnedOff)
}

// A code its author wrote an answer for is no failure, and neither is one nobody can say that of.
pub(super) fn went_wrong(run: Run<'_>) -> bool {
    let unforeseen = run.foreseen() == Some(false);
    amiss(run.outcome()) || (unforeseen && run.code().is_some_and(|code| code != 0))
}

pub(super) fn end_of(outcome: Outcome) -> RunEnd {
    match outcome {
        Outcome::Ran => RunEnd::Ran,
        Outcome::Failed => RunEnd::Failed,
        Outcome::TimedOut => RunEnd::TimedOut,
        Outcome::CutByAgent => RunEnd::Cut,
        Outcome::NotStarted => RunEnd::NotStarted,
        Outcome::NoInterpreter => RunEnd::NoInterpreter,
        Outcome::DistroUnread => RunEnd::NoDistro,
        Outcome::Unregistered => RunEnd::NotSetUp,
        Outcome::NotAllowed => RunEnd::NotAllowed,
        Outcome::Changed => RunEnd::Changed,
        Outcome::TurnedOff => RunEnd::Off,
    }
}

pub(super) fn notes(lang: &str, meter: &Meter, ended: &Ended) -> Vec<ActivityNote> {
    let note = |said, tone| ActivityNote { said, tone };
    let mut notes = Vec::new();
    if ended.of > 0 {
        let good = ended.of.saturating_sub(ended.amiss).to_string();
        let tone = match ended.amiss {
            0 => NoteTone::Good,
            amiss if amiss.saturating_mul(OFTEN_AMISS) >= ended.of => NoteTone::Warning,
            _ => NoteTone::Plain,
        };
        let vars = [("good", good.as_str())];
        let said = t_count(lang, "core.activity.endedWell", ended.of.into(), &vars);
        notes.push(note(said, tone));
    }
    if let Some(said) = speed(lang, meter) {
        let near = meter.times.slow_share;
        let tone = match near.is_some_and(|one| one >= NEAR_THE_LIMIT) {
            true => NoteTone::Warning,
            false => NoteTone::Plain,
        };
        notes.push(note(said, tone));
    }
    if ended.late > 0 {
        let said = t_count(lang, "core.activity.late", ended.late.into(), &[]);
        notes.push(note(said, NoteTone::Warning));
    }
    if let Some((code, many)) = ended.code {
        let code = code.to_string();
        let vars = [("code", code.as_str())];
        let said = t_count(lang, "core.activity.code", many.into(), &vars);
        notes.push(note(said, NoteTone::Warning));
    }
    notes
}

fn speed(lang: &str, meter: &Meter) -> Option<String> {
    let typical = spent(lang, meter.times.typical_ms?);
    let slow = spent(lang, meter.times.slow_ms?);
    let vars = [("typical", typical.as_str()), ("slow", slow.as_str())];
    Some(t_with(lang, "core.activity.speed", &vars))
}

pub(super) fn spent(lang: &str, ms: u64) -> String {
    if ms < 1_000 {
        return format!("{ms} ms");
    }
    let tenths = ms.saturating_add(50) / 100;
    let (whole, tenth) = ((tenths / 10).to_string(), (tenths % 10).to_string());
    let vars = [("whole", whole.as_str()), ("tenth", tenth.as_str())];
    t_with(lang, "core.activity.seconds", &vars)
}

/// What Tisty saw in the script, which may hold the score down, and what is left before there is one.
pub(super) fn remarks(lang: &str, score: &Score) -> Vec<ActivityNote> {
    let seen = score.signals.iter().flatten().map(|signal| {
        let (key, tone) = match signal.kind {
            SignalKind::Secret => ("core.activity.signal.secret", NoteTone::Warning),
            SignalKind::Fetched => ("core.activity.signal.fetched", NoteTone::Warning),
            SignalKind::Network => ("core.activity.signal.network", NoteTone::Plain),
            SignalKind::Credentials => ("core.activity.signal.credentials", NoteTone::Plain),
            SignalKind::ThirdParty => ("core.activity.signal.thirdParty", NoteTone::Plain),
        };
        ActivityNote {
            said: t(lang, key).to_owned(),
            tone,
        }
    });
    let left = score.wait.map(|wait| {
        let short = wait.hours < wait.of_hours;
        let vars = [
            ("hours", wait.hours.to_string()),
            ("ofHours", wait.of_hours.to_string()),
            ("calls", wait.calls.to_string()),
            ("ofCalls", wait.of_calls.to_string()),
        ];
        let vars: Vec<(&str, &str)> = vars
            .iter()
            .map(|(one, said)| (*one, said.as_str()))
            .collect();
        let key = match short {
            true => "core.activity.waitHours",
            false => "core.activity.waitCalls",
        };
        ActivityNote {
            said: t_with(lang, key, &vars),
            tone: NoteTone::Plain,
        }
    });
    seen.chain(left).collect()
}

pub(super) fn parts(lang: &str, meter: &Meter, score: &Score) -> Vec<ScorePart> {
    let parts = score.parts.iter().filter_map(|part| {
        let name = match part.kind {
            ScoreKind::Reliable => "core.activity.partName.reliable",
            ScoreKind::Effect => "core.activity.partName.effect",
            ScoreKind::Fast => "core.activity.partName.fast",
            ScoreKind::Fits => "core.activity.partName.fits",
        };
        Some(ScorePart {
            name: t(lang, name).to_owned(),
            said: said(lang, meter, part)?,
            score: part.grade,
            advice: advice(lang, part),
        })
    });
    parts.collect()
}

/// The same of a script any program may call, where two of the parts are not seen and say why.
pub(super) fn parts_of_a_script(lang: &str, meter: &Meter, score: &Score) -> Vec<ScorePart> {
    let parts = score.parts.iter().filter_map(|part| {
        let (name, said) = match part.kind {
            ScoreKind::Reliable => ("reliable", ended_well(lang, part)?),
            ScoreKind::Fast => ("fast", of_its_limit(lang, meter, part)?),
            ScoreKind::Effect => ("effect", t(lang, "core.activity.script.effect").to_owned()),
            ScoreKind::Fits => ("fits", t(lang, "core.activity.script.fits").to_owned()),
        };
        let advice = part.advice.map(|one| match one {
            Advice::Verify => "core.activity.script.failing",
            _ => "core.activity.advice.deadline",
        });
        Some(ScorePart {
            name: t(lang, &format!("core.activity.partName.{name}")).to_owned(),
            said,
            score: part.grade,
            advice: advice.map(|key| t(lang, key).to_owned()),
        })
    });
    parts.collect()
}

fn ended_well(lang: &str, part: &Part) -> Option<String> {
    let of = part.of.filter(|of| *of > 0)?;
    let good = of.saturating_sub(part.count.unwrap_or(0)).to_string();
    let vars = [("good", good.as_str())];
    Some(t_count(lang, "core.activity.endedWell", of.into(), &vars))
}

fn of_its_limit(lang: &str, meter: &Meter, part: &Part) -> Option<String> {
    let share = format!("{:.0}", part.share? * 100.0);
    let share = t_with(lang, "core.activity.percent", &[("share", &share)]);
    let limit = spent(lang, u64::from(meter.times.timeout_s?) * 1_000);
    let vars = [("share", share.as_str()), ("limit", limit.as_str())];
    Some(t_with(lang, "core.activity.script.ofItsLimit", &vars))
}

fn said(lang: &str, meter: &Meter, part: &Part) -> Option<String> {
    let name = part.name.as_deref().unwrap_or_default();
    let count = u64::from(part.count.unwrap_or(0));
    let plain = |key| Some(t(lang, key).to_owned());
    let counted = |key| Some(t_count(lang, key, count, &[("name", name)]));
    let named = |key, name: &str| Some(t_with(lang, key, &[("name", name)]));
    match part.why {
        Why::Few => None,
        Why::All if part.kind == ScoreKind::Fits => plain("core.activity.part.asDeclared"),
        Why::All => plain("core.activity.part.allChecked"),
        Why::Some => {
            let of = part.of.unwrap_or(0).to_string();
            let vars = [("of", of.as_str())];
            Some(t_count(lang, "core.activity.part.unchecked", count, &vars))
        }
        Why::Published => counted("core.activity.part.published"),
        Why::On => {
            let on = match (&part.name, part.share) {
                (Some(_), _) => counted("core.activity.part.stoppedOn"),
                (None, Some(_)) => counted("core.activity.part.stopped"),
                (None, None) => counted("core.activity.part.handedBack"),
            }?;
            let elsewhere = part.share.filter(|share| *share >= LEAST_SHARE);
            Some(match elsewhere {
                Some(share) => format!("{on} {}", spread(lang, share)),
                None => on,
            })
        }
        Why::Spread => Some(spread(lang, part.share.unwrap_or(0.0))),
        Why::Never => counted("core.activity.part.never"),
        Why::Early => plain("core.activity.part.early"),
        Why::Unseen => plain("core.activity.part.unseen"),
        Why::Said => speed(lang, meter),
        Why::Narrow => named("core.activity.part.narrow", &tools(lang, name)),
        Why::Silent => named("core.activity.part.silent", &agent_docs::named(name)),
        Why::Unasked => named("core.activity.part.unasked", &hand_named(name)),
        Why::Deaf => counted("core.activity.part.deaf"),
        Why::Mute => counted("core.activity.part.mute"),
        Why::Speaks => plain("core.activity.part.speaks"),
        Why::Beside => plain("core.activity.part.beside"),
    }
}

fn spread(lang: &str, share: f64) -> String {
    let share = format!("{:.0}", share * 100.0);
    let share = t_with(lang, "core.activity.percent", &[("share", &share)]);
    t_with(lang, "core.activity.part.elsewhere", &[("share", &share)])
}

fn tools(lang: &str, family: &str) -> String {
    let key = match family {
        "shell" => "core.activity.tools.shell",
        "write" => "core.activity.tools.write",
        "mcp" => "core.activity.tools.mcp",
        other => return other.to_owned(),
    };
    t(lang, key).to_owned()
}

fn advice(lang: &str, part: &Part) -> Option<String> {
    let key = match part.advice? {
        Advice::Narrow => {
            let name = tools(lang, part.to?);
            let vars = [("name", name.as_str())];
            return Some(t_with(lang, "core.activity.advice.narrow", &vars));
        }
        Advice::Verify => "core.activity.advice.check",
        Advice::Faster => "core.activity.advice.faster",
        Advice::Deadline => "core.activity.advice.deadline",
        Advice::Reason => "core.activity.advice.reason",
        Advice::Leave => "core.activity.advice.leave",
    };
    Some(t(lang, key).to_owned())
}

/// Each version that ran, the latest first, as its history names it. A call keeps only the start of that name, one whose history says nothing is left out, and those it names the same are told as one.
pub(super) fn versions(
    own: &[Run<'_>],
    name_of: impl Fn(&str) -> Result<Option<String>, Fault>,
    score: Option<&Score>,
) -> Result<Vec<RunVersion>, Fault> {
    struct Ran {
        first: Timestamp,
        last: Timestamp,
        runs: u32,
    }
    let mut by: BTreeMap<&str, Ran> = BTreeMap::new();
    for run in own {
        let Some(version) = run.version() else {
            continue;
        };
        let at = run.at();
        let ran = by.entry(version).or_insert(Ran {
            first: at,
            last: at,
            runs: 0,
        });
        ran.first = ran.first.min(at);
        ran.last = ran.last.max(at);
        ran.runs += 1;
    }
    let alone = by.len() == 1;
    let graded = |short: &str| {
        let score = score?;
        let one = score.versions.iter().find(|one| one.version == short);
        one.map_or(score.grade.filter(|_| alone), |one| one.grade)
    };
    let mut all: Vec<(&str, Ran)> = by.into_iter().collect();
    all.sort_by_key(|(_, ran)| std::cmp::Reverse(ran.last));
    let mut named: Vec<(String, Ran, Option<u8>)> = Vec::new();
    for (short, ran) in all {
        let Some(name) = name_of(short)? else {
            continue;
        };
        match named.iter_mut().find(|(one, ..)| *one == name) {
            Some((_, whole, score)) => {
                whole.first = whole.first.min(ran.first);
                whole.runs += ran.runs;
                *score = score.or_else(|| graded(short));
            }
            None => named.push((name, ran, graded(short))),
        }
    }
    let told = named.into_iter().map(|(version, ran, score)| RunVersion {
        version,
        since: ran.first.to_string(),
        runs: ran.runs,
        score,
    });
    Ok(told.collect())
}
