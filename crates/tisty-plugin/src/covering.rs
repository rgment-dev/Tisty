use semver::Version;

use crate::manifest::{Reach, Root};
use crate::permission::{Narrowing, rule_of};
use crate::record::{Grant, Installed};

/// A permission of 1.0 and those of 1.1 that only name apart what it already gave.
#[derive(Debug, Clone, Copy)]
struct Covering {
    was: &'static str,
    /// The folder of Tisty's own it was held to: what may be narrowed is covered there and nowhere else.
    root: Option<Root>,
    now: &'static [&'static str],
}

#[cfg(tisty_flag = "plugin_api_next")]
const COVERINGS: &[Covering] = {
    const fn of_agents(was: &'static str, now: &'static [&'static str]) -> Covering {
        Covering {
            was,
            root: Some(Root::Agents),
            now,
        }
    }
    &[
        of_agents("agents.read", &["activity.read", "store.own"]),
        of_agents(
            "agents.resolve",
            &["history.read", "history.restore", "reviews.read"],
        ),
        of_agents(
            "agents.write",
            &["docs.add", "docs.organize", "mirror.out", "mirror.obeyed"],
        ),
        of_agents("agents.hooks", &["processes.keep", "mirror.runnable"]),
        of_agents("agents.import", &["mirror.in", "files.read"]),
        Covering {
            was: "links.read",
            root: None,
            now: &["files.attached"],
        },
    ]
};
#[cfg(not(tisty_flag = "plugin_api_next"))]
const COVERINGS: &[Covering] = &[];

/// What the person already answered of a permission the new version names for the first time, by the older ones it comes from.
/// Only once, as a plugin goes from 1.0 to 1.1: from then on, what it asks for is asked of the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answered {
    Given,
    Refused,
    Never,
}

pub(crate) fn answered(installed: &Installed, api: &Version, asked: &Grant) -> Answered {
    let named_before = installed.declared.iter().any(|one| one.id == asked.id);
    if named_before || !crosses(installed, api) {
        return Answered::Never;
    }
    let among = |all: &[Grant], needed: bool| {
        let mut all = all.iter();
        all.any(|one| (one.required || !needed) && covers(one, asked))
    };
    if among(&installed.granted, false) {
        Answered::Given
    } else if among(&installed.declared, asked.required) {
        Answered::Refused
    } else {
        Answered::Never
    }
}

/// Whether one it had may cover that id, which only the package tells for sure.
pub(crate) fn may_cover(installed: &Installed, asked: &str) -> bool {
    let had = |was: &str| installed.declared.iter().any(|one| one.id == was);
    let covers = |one: &Covering| one.now.contains(&asked) && had(one.was);
    COVERINGS.iter().any(covers)
}

fn crosses(installed: &Installed, api: &Version) -> bool {
    let next = |one: &Version| (one.major, one.minor) >= (1, 1);
    Version::parse(&installed.api).is_ok_and(|was| was.major == 1 && !next(&was)) && next(api)
}

fn covers(was: &Grant, asked: &Grant) -> bool {
    let holds = |reach: Option<Root>| match (&asked.reach, reach) {
        (Reach::Root(one), Some(root)) => *one == root,
        (Reach::Everything, _) => {
            rule_of(&asked.id).is_some_and(|rule| rule.narrowing == Narrowing::Nothing)
        }
        _ => false,
    };
    COVERINGS
        .iter()
        .any(|one| one.was == was.id && one.now.contains(&asked.id.as_str()) && holds(one.root))
}

#[cfg(all(test, tisty_flag = "plugin_api_next"))]
#[path = "covering_test.rs"]
mod tests;
