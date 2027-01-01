use std::time::Instant;

use serde_json::json;
use tisty_core::Op;
use tisty_core::api::tasks::capture::Plan;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::tasks::TasksCreate;
use tisty_plugin::calls::{Fault, Id};
use tisty_plugin::record::Installed;

use super::{Planned, let_in, list_for, written, written_here};
use crate::plugin_bridge::{Refused, lacks};
use crate::plugin_docs::Made;
use crate::plugins::kept::why::because;
use crate::{Refusal, Session};

pub(crate) fn writes(record: &Installed) -> Result<(), Fault> {
    match lacks::person(record, Method::TasksCreate) {
        Some(lacks) => Err(Refused::Lacks(lacks).into()),
        None => Ok(()),
    }
}

pub(crate) fn from_an_entry(
    now: &mut Session,
    record: &Installed,
    text: &str,
    file: &str,
    list: Option<&str>,
    persons: bool,
) -> Result<Made, Fault> {
    let list = list
        .map(|at| at.parse().map(Id).map_err(|_| Fault::invalid("to")))
        .transpose()?;
    let there = list_for(&now.state, record, list).map_err(|fault| match fault.why {
        Refused::Invalid => Fault::invalid("to"),
        _ => fault,
    })?;
    let at = Instant::now();
    now.paced.asked(record, at)?;
    let spoken = tisty_core::model::spoken(now.locale.as_deref());
    let unmade = |why: Refusal| -> Fault {
        match why.code {
            "untitled" | "pastDeadline" | "pastEnd" => because(Refused::Unfit, why),
            "storeBusy" => Refused::Busy.into(),
            _ => Refused::Failed.into(),
        }
    };
    // What the task's page reads to say where it was born, and to open it.
    let born = crate::answers::born::born_under(file, "");
    if persons {
        return crate::answers::tasks::from_an_idea(now, text, &spoken, there, born)
            .map_err(unmade);
    }
    let agent = now.seated_agent().cloned();
    let plan =
        crate::answers::tasks::planned_from_an_idea(&now.state, text, &spoken, there, born, false)
            .map_err(unmade)?;
    let (planned, title) = signed_by_a_plugin(plan)?;
    let planned = let_in(&now.state, record, agent.as_ref(), planned)?;
    let made = Made {
        id: planned.about,
        title,
    };
    match agent {
        Some(agent) => written(&now.paths, &agent, record, planned),
        None => written_here(now, record, planned),
    }
    .inspect_err(|fault| {
        if fault.why == Refused::Busy {
            now.paced.give_back(record, at);
        }
    })?;
    Ok(made)
}

pub(crate) fn signed_by_a_plugin(plan: Plan) -> Result<(Planned, String), Fault> {
    let Plan { task, mut ops } = plan;
    let added = ops.iter_mut().find_map(|op| match op {
        Op::TaskAdd { d, .. } => Some(d),
        _ => None,
    });
    let added = added.ok_or(Refused::Failed)?;
    added.for_person = true;
    // An idea may be several lines long, and a task says it in one.
    added.title = tisty_core::text::one_line(&added.title);
    let title = added.title.clone();
    tisty_plugin::calls::read::<TasksCreate>(&json!({ "title": title }))?;
    Ok((Planned::on(task, ops), title))
}
