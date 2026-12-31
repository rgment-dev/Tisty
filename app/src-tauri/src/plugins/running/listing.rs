use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use tisty_plugin::api::SERVED;
use tisty_plugin::approved::{self, is_turned_off};
use tisty_plugin::backing::Backs;
use tisty_plugin::directory::Directory;
use tisty_plugin::locale::{FALLBACK, Locales, keywords, read};
use tisty_plugin::record::{Installed, Standing};

use crate::answers::directory::by_an_account;
use crate::answers::plugins::asked::{Asked, granted, offered};
use crate::plugins::kept::community::community_on;
use crate::plugins::kept::record::{installed, record_of};
use crate::plugins::kept::who::provenance_name;
use crate::plugins::running::bundled::backs_at;
use crate::plugins::running::open::as_said;
use crate::plugins::running::refusals::{UNBACKED, code};
use crate::{Answer, Session, held};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) provenance: &'static str,
    pub(crate) official: bool,
    pub(crate) standing: &'static str,
    pub(crate) why: Option<&'static str>,
    pub(crate) about: Option<String>,
    pub(crate) repository: Option<String>,
    pub(crate) failed: bool,
    pub(crate) stopped: bool,
    pub(crate) turned_off: bool,
    pub(crate) withdrawn: Option<Withdrawn>,
    /// What its package says of it; none when the package is no longer the one approved.
    pub(crate) says: Option<Says>,
    pub(crate) granted: Vec<Asked>,
    pub(crate) off: Vec<Asked>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Says {
    pub(crate) description: String,
    pub(crate) author: String,
    /// Whose it is in the signed directory, when it came from there.
    pub(crate) account: Option<String>,
    pub(crate) icon: Option<String>,
    pub(crate) categories: Vec<String>,
    pub(crate) keywords: Vec<String>,
}

/// What the directory said when it withdrew the version installed.
#[derive(Serialize)]
pub struct Withdrawn {
    reason: tisty_plugin::directory::Reason,
    why: String,
}

pub(crate) fn standing(
    record: &Installed,
    community: bool,
    left_out: bool,
    backed: bool,
) -> (&'static str, Option<&'static str>, Option<String>) {
    let own = record.standing(SERVED);
    if let Standing::Disabled(why) = own {
        let (why, about) = code(&why);
        return ("disabled", Some(why), about);
    }
    if !backed {
        return ("disabled", Some(UNBACKED), None);
    }
    if !record.is_official() && !community {
        return ("off", Some("communityOff"), None);
    }
    if left_out {
        return ("safe", Some("safeStart"), None);
    }
    if let Standing::Short(_) = own {
        return ("short", None, None);
    }
    ("ready", None, None)
}

pub(crate) fn row_of(
    cache: &Path,
    record: &Installed,
    community: bool,
    launches: &tisty_plugin::safe::Launches,
    health: &tisty_plugin::health::Marks,
    backed: bool,
    locales: &Locales,
) -> Row {
    let left_out = launches
        .safe()
        .is_some_and(|safe| safe.leaves_out(record.came_with_tisty()));
    let (standing, why, about) = match standing(record, community, left_out, backed) {
        // Nothing backs what this Tisty cannot read either, and then nobody touched it: its author has to catch up.
        said @ (_, Some(UNBACKED), _) => approved::refused(cache, record).map_or(said, |refused| {
            let (why, about) = code(&refused);
            ("disabled", Some(why), about)
        }),
        said => said,
    };
    let wont_open = standing == "disabled" && why != Some(UNBACKED) && !record.is_official();
    Row {
        id: record.id.clone(),
        name: record.name.clone(),
        version: record.version.clone(),
        provenance: provenance_name(record.provenance),
        official: record.is_official() && backed,
        standing,
        why,
        about,
        repository: wont_open
            .then(|| approved::repository(cache, record))
            .flatten(),
        failed: launches.failed(&record.id),
        stopped: health.stopped(&record.id).is_some(),
        turned_off: is_turned_off(cache, &record.id),
        says: None,
        withdrawn: health.withdrawn(record).map(|one| Withdrawn {
            reason: one.reason,
            why: one.why.clone(),
        }),
        granted: record
            .granted
            .iter()
            .map(|one| granted(one, record))
            .collect(),
        off: record
            .off()
            .into_iter()
            .map(|one| offered(one, record, locales))
            .collect(),
    }
}

pub(crate) fn says_of(
    cache: &Path,
    record: &Installed,
    directory: Option<&Directory>,
    tongue: &str,
) -> Option<Says> {
    let (manifest, package) = approved::package(cache, record)?;
    let locales = read(&manifest, &package).unwrap_or_default();
    let said = [tongue, FALLBACK]
        .into_iter()
        .find_map(|one| locales.get(one)?.description.clone());
    let keywords = keywords(&locales, &manifest.keywords, tongue).to_vec();
    let contributes = manifest.contributes;
    let mut views = contributes.views.into_iter().map(|view| view.icon);
    let mut bars = contributes.bars.into_iter().filter_map(|bar| bar.icon);
    let icon = manifest
        .icon
        .or_else(|| views.next())
        .or_else(|| bars.next());
    Some(Says {
        description: said.unwrap_or(manifest.description),
        author: manifest.author.name,
        account: directory
            .filter(|_| by_an_account(record))
            .and_then(|one| one.account_of(&record.id)),
        icon,
        categories: manifest.categories,
        keywords,
    })
}

/// Two starts in a row failed and community plugins wait, or ended with the window held and all do; the one it is laid on
/// goes by its name.
#[derive(Serialize)]
pub struct SafeStart {
    all: bool,
    suspect: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    community: bool,
    safe: Option<SafeStart>,
    mermaid: Option<String>,
    plugins: Vec<Row>,
}

#[tauri::command(async)]
pub fn plugins_listed(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Listed> {
    let (cache, community, mermaid) = {
        let now = held(&session);
        let mermaid = now.config.plugins_mermaid.clone();
        (now.paths.plugins(), community_on(&now), mermaid)
    };
    let tongue = crate::native::lang(held(&session).locale.as_deref());
    let launches = crate::plugins::running::launch::read(&cache);
    let safe = launches.safe();
    let health = crate::plugins::running::health::marks(&cache);
    let backs = backs_at(&cache);
    let all = installed(&cache);
    let directory = crate::answers::directory::for_accounts(&cache, &all);
    let mut plugins: Vec<Row> = all
        .into_iter()
        .filter_map(|record| {
            let waits = |id: &str| waits_for_an_answer(&app, &cache, id);
            let (record, backed) = judged_now(&cache, record, &backs, waits).ok()?;
            Some(Row {
                name: name_of(&app, &session, &record),
                says: backed
                    .then(|| says_of(&cache, &record, directory.as_ref(), tongue))
                    .flatten(),
                ..row_of(
                    &cache,
                    &record,
                    community,
                    &launches,
                    &health,
                    backed,
                    &Locales::new(),
                )
            })
        })
        .collect();
    plugins.sort_by_cached_key(|row| row.name.to_lowercase());
    let safe = safe.map(|safe| SafeStart {
        all: safe.all,
        suspect: safe
            .suspect
            .as_ref()
            .and_then(|id| plugins.iter().find(|row| row.id == *id))
            .map(|row| row.name.clone()),
    });
    Ok(Listed {
        community,
        safe,
        mermaid,
        plugins,
    })
}

// Whether it is still what its record says. A doubted one is read again once whoever writes a plugin is done, and an
// official whose new version waits for an answer keeps a package this Tisty carries no print of: that is no doubt.
pub(crate) fn judged_now(
    cache: &Path,
    record: Installed,
    backs: Backs<'_>,
    waits: impl FnOnce(&str) -> bool,
) -> Answer<(Installed, bool)> {
    if as_said(cache, &record, backs) || waits(&record.id) {
        return Ok((record, true));
    }
    let _alone = crate::plugins::running::bundled::alone();
    let now = record_of(cache, &record.id)?;
    let backed = as_said(cache, &now, backs);
    Ok((now, backed))
}

pub(crate) fn name_of(
    app: &tauri::AppHandle,
    session: &Mutex<Session>,
    record: &Installed,
) -> String {
    use tauri::Manager;
    let (cache, tongue) = {
        let now = held(session);
        (
            now.paths.plugins(),
            crate::native::lang(now.locale.as_deref()),
        )
    };
    let resources = app.path().resource_dir().ok();
    crate::plugins::running::bundled::named(resources.as_deref(), &cache, record, tongue)
}

pub(crate) fn waits_for_an_answer(app: &tauri::AppHandle, cache: &Path, id: &str) -> bool {
    use tauri::Manager;
    app.path().resource_dir().is_ok_and(|resources| {
        crate::plugins::running::bundled::paused(&resources, cache)
            .iter()
            .any(|one| one.record.id == id)
    })
}
