use semver::Version;

use crate::api::is_next;
use crate::manifest::{Reach, Root};
use crate::record::{Grant, Installed};

/// A permission of 1.0 and those of 1.1 that only name apart what it already gave, never more than that.
#[derive(Debug, Clone, Copy)]
struct Covering {
    was: &'static str,
    /// Reaching what is of the person's: given only to who asks for it in the folder of the agents, the one it was held to.
    #[cfg_attr(not(tisty_flag = "plugin_api_next"), allow(dead_code))]
    in_agents: &'static [&'static str],
    /// With no folder to hold it to. Each reaches nothing until the person chooses a place or reads what is to run, or no
    /// more than the older one did.
    whole: &'static [&'static str],
}

#[cfg(tisty_flag = "plugin_api_next")]
const COVERINGS: &[Covering] = &[
    Covering {
        was: "agents.read",
        in_agents: &["activity.read"],
        whole: &["store.own"],
    },
    Covering {
        was: "agents.resolve",
        in_agents: &[
            "history.read",
            "history.restore",
            "reviews.read",
            "mirror.in",
        ],
        whole: &[],
    },
    Covering {
        was: "agents.write",
        in_agents: &["docs.add", "docs.organize", "mirror.out"],
        whole: &["mirror.obeyed"],
    },
    Covering {
        was: "agents.hooks",
        in_agents: &[],
        whole: &["processes.keep", "mirror.runnable"],
    },
    Covering {
        was: "agents.import",
        in_agents: &["mirror.in"],
        whole: &["files.read"],
    },
    Covering {
        was: "links.read",
        in_agents: &[],
        whole: &["files.attached"],
    },
];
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
    came_from(asked).any(|was| installed.declared.iter().any(|one| one.id == was))
}

/// The permissions of 1.0 that already gave what that one names.
pub(crate) fn came_from(asked: &str) -> impl Iterator<Item = &str> {
    COVERINGS
        .iter()
        .filter(move |one| one.in_agents.contains(&asked) || one.whole.contains(&asked))
        .map(|one| one.was)
}

fn crosses(installed: &Installed, api: &Version) -> bool {
    // Once some version of it was of 1.1, whichever is installed now, it was answered then.
    let went_over = of_the_next(installed) || installed.stated.answers.is_some();
    !went_over && installed.api.starts_with("1.") && is_next(api)
}

/// One whose version nobody can read is taken for one, so nothing comes given over it.
pub(crate) fn of_the_next(installed: &Installed) -> bool {
    !Version::parse(&installed.api).is_ok_and(|was| !is_next(&was))
}

fn covers(was: &Grant, asked: &Grant) -> bool {
    let id = asked.id.as_str();
    COVERINGS.iter().any(|one| {
        one.was == was.id
            && match asked.reach {
                Reach::Root(Root::Agents) => one.in_agents.contains(&id),
                Reach::Everything => one.whole.contains(&id),
                _ => false,
            }
    })
}

#[cfg(all(test, tisty_flag = "plugin_api_next"))]
#[path = "covering_test.rs"]
mod tests;
