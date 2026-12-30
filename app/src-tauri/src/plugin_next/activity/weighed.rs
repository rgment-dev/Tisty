use std::collections::BTreeMap;

use tisty_core::api::mcp::hook_meter::{
    Advice, Cap, Graded, Meter, Score, ScoreKind, ScorePart as Part, Why, amiss,
};
use tisty_core::api::mcp::hook_runs::{Call as Run, Outcome, version_of};
use tisty_core::i18n::{t, t_count, t_with};
use tisty_plugin::calls::activity::{ActivityNote, NoteTone, RunEnd, ScorePart, VersionScore};

use crate::answers::agent_docs;
use crate::plugin_journal::hand_named;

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
        for code in own
            .iter()
            .filter_map(|run| run.code())
            .filter(|one| *one != 0)
        {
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

pub(super) fn went_wrong(run: Run<'_>) -> bool {
    amiss(run.outcome()) || run.code().is_some_and(|code| code != 0)
}

pub(super) fn end_of(outcome: Outcome) -> RunEnd {
    match outcome {
        Outcome::Ran => RunEnd::Ran,
        Outcome::Failed => RunEnd::Failed,
        Outcome::TimedOut => RunEnd::TimedOut,
        Outcome::CutByAgent => RunEnd::Cut,
        Outcome::NoInterpreter | Outcome::NotStarted | Outcome::DistroUnread => RunEnd::NotStarted,
        Outcome::NotAllowed | Outcome::Unregistered => RunEnd::NotAllowed,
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

/// What a score is made of, and first what holds all of it down, or a low one over good parts would have no reason.
pub(super) fn parts(lang: &str, meter: &Meter, score: &Score) -> Vec<ScorePart> {
    let held = match score.cap {
        Some(Cap::Secret) => Some("core.activity.part.secret"),
        Some(Cap::Fetched) => Some("core.activity.part.fetched"),
        Some(Cap::Weakest) | None => None,
    };
    let held = held.map(|key| ScorePart {
        said: t(lang, key).to_owned(),
        score: score.grade,
        advice: None,
    });
    let parts = score.parts.iter().filter_map(|part| {
        Some(ScorePart {
            said: said(lang, meter, part)?,
            score: part.grade,
            advice: advice(lang, part),
        })
    });
    held.into_iter().chain(parts).collect()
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

/// Each version as its history names it. A call keeps only the start of that name, and one whose history says nothing is left out.
pub(super) fn versions<'a>(
    graded: &[Graded],
    prints: impl Iterator<Item = &'a str> + Clone,
) -> Vec<VersionScore> {
    let named = |short: &str| {
        let mut prints = prints.clone();
        prints.find(|print| version_of(print).as_deref() == Some(short))
    };
    let told = graded.iter().filter_map(|one| {
        Some(VersionScore {
            version: named(&one.version)?.to_owned(),
            score: one.grade,
        })
    });
    told.collect()
}
