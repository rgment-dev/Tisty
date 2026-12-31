//! What goes to a site the person gave: that one alone, on its port, and only while it still leads where they said.

use std::path::Path;

use tisty_plugin::bridge::holds;
use tisty_plugin::calls::network::{LOCAL, SITE};

use super::*;
use crate::afar::home;
use crate::plugins::kept::given_sites::{self as sites, Given};

/// On which side a plugin may be given sites at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct May {
    world: bool,
    home: bool,
}

pub fn may(record: &Installed) -> Option<May> {
    let may = May {
        world: holds(record, SITE),
        home: holds(record, LOCAL),
    };
    (may.world || may.home).then_some(may)
}

/// The site it was given, or that it was not.
pub fn open_to(private: &Path, asked: &Asked, may: May) -> Result<Given, Refused> {
    let given = sites::given(private, &asked.plugin, &asked.url)
        .filter(|one| if one.local { may.home } else { may.world })
        .ok_or(Refused::Lacks(lacks::Lacks::host()))?;
    let plain = asked.url.username().is_empty() && asked.url.password().is_none();
    let (side, fits) = match given.local {
        true => (home::Side::Home, !sites::is_tistys(&asked.url)),
        false => (home::Side::World, asked.url.scheme() == "https"),
    };
    let named = matches!(asked.url.host(), Some(url::Host::Domain(_)));
    match plain && fits && (named || home::says(&asked.url) == Some(side)) {
        true => Ok(given),
        false => Err(Refused::Lacks(lacks::Lacks::host())),
    }
}

/// `follows`: whether it goes on by itself where the site sends it, which is never out of it.
pub fn reached(
    asked: Asked,
    may: May,
    private: &Path,
    follows: bool,
    stopped: &dyn Fn() -> bool,
) -> Result<Reached, Refused> {
    let turn = std::cell::Cell::new(sites::turn());
    let given = open_to(private, &asked, may)?;
    let (plugin, at) = (asked.plugin.clone(), asked.url.clone());
    let patience = asked.patience;
    let taken_back = || {
        let now = sites::turn();
        turn.replace(now) != now && sites::given(private, &plugin, &at).as_ref() != Some(&given)
    };
    let gone = std::cell::Cell::new(false);
    let stopped = || {
        gone.set(gone.get() || taken_back());
        gone.get() || stopped()
    };
    let site = given.site.clone();
    let same = move |to: &Url| follows && sites::site_of(to) == site;
    if !given.local {
        let client = afar::client_kept_to(same).map_err(|_| Refused::Failed)?;
        // Why it was not reached stays untold: it would say which names of the person's network there are.
        return until(patience, &stopped, sent(client, asked, None)).map_err(|why| match why {
            Refused::Unfit => Refused::Failed,
            why => why,
        });
    }
    let (client, turning) =
        home::client_kept_to(same, given.certificate.as_deref(), given.only.clone())
            .ok_or(Refused::Failed)?;
    match until(patience, &stopped, sent(client, asked, None)) {
        Err(Refused::Failed) if turning.turned_down() => Err(Refused::Unfit),
        said => said,
    }
}

/// The site is not on the side it was given on any more, which only the lookup of the connection tells.
pub fn moved(why: &reqwest::Error) -> bool {
    let mut under = std::error::Error::source(why);
    while let Some(one) = under {
        if one
            .downcast_ref::<std::io::Error>()
            .is_some_and(|one| one.kind() == std::io::ErrorKind::PermissionDenied)
        {
            return why.is_connect();
        }
        under = one.source();
    }
    false
}

#[cfg(test)]
#[path = "plugin_bridge_net_given_test.rs"]
mod tests;
