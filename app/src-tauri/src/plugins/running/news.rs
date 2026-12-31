use std::path::Path;

use semver::Version;
use tisty_plugin::approved;
use tisty_plugin::bundled::giving_way;
use tisty_plugin::manifest::Permission;
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::update::{Incoming, incoming};
use tisty_plugin::{Admission, Refusal as Refused};

use crate::plugins::kept::asked::asked;
use crate::plugins::running::bundled::{backs_at, opens};
use crate::plugins::running::looking::{Card, Looked, card_of, refused, spoken, typed, warning};
use crate::plugins::running::refusals::UNBACKED;

pub(crate) fn weighed(
    cache: &Path,
    was: &Installed,
    admission: &Admission,
) -> Result<Incoming, Looked> {
    // The copy of the installer is Tisty's whatever became of the one here, so a damaged one never keeps it out.
    let by = match admission.came_with_tisty() {
        true => admission.manifest().author.name.clone(),
        false => approved::author(cache, was).ok_or_else(|| spoken(UNBACKED))?,
    };
    // As at each start: the installer's copy also takes the place of a newer one that no longer opens.
    let gives_way = admission.came_with_tisty()
        && admission.sealed_by().is_none()
        && was.sealed_by.is_some()
        && !opens(cache, was, &backs_at(cache));
    let over = gives_way.then(|| giving_way(was));
    incoming(over.as_ref().unwrap_or(was), &by, admission).map_err(|why| {
        let same =
            Version::parse(&was.version).ok().as_ref() == Some(&admission.manifest().version);
        match why {
            Refused::NotNewer(_) if same => refused(&Refused::AlreadyInstalled(was.name.clone())),
            why => refused(&why),
        }
    })
}

/// What is shown of an update: only what the version installed neither asked for nor said.
pub(crate) fn card(cache: &Path, was: &Installed, admission: &Admission) -> Result<Card, Looked> {
    let news = weighed(cache, was, admission)?;
    let before = approved::package(cache, was).map(|(manifest, _)| manifest);
    let manifest = admission.manifest();
    let among = |all: &[Grant]| {
        let offered = admission.offered().iter();
        let news = |one: &&Permission| all.iter().any(|it| it.same_reach(&Grant::of(one)));
        offered.filter(news).collect::<Vec<_>>()
    };
    let (asks, offers) = (among(&news.asks), among(&news.offers));
    let shown = |one: &&Permission| asked(one, manifest, admission.locales());
    let linked = |one: &&String| before.as_ref().is_none_or(|it| !it.linked.contains(one));
    let documents = before.iter().flat_map(|one| &one.documents);
    let documents: Vec<_> = documents.map(typed).collect();
    Ok(Card {
        required: asks.iter().map(shown).collect(),
        optional: offers.iter().map(shown).collect(),
        withheld: Vec::new(),
        warned_required: warning(admission.came_with_tisty(), asks.iter().copied()),
        linked: manifest.linked.iter().filter(linked).cloned().collect(),
        documents: manifest
            .documents
            .iter()
            .map(typed)
            .filter(|one| !documents.contains(one))
            .collect(),
        replaces: Some(was.version.clone()),
        ..card_of(admission)
    })
}
