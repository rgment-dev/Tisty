//! What a person is asked before a plugin connects to a site of theirs: where the address leads, and their yes to it.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tauri::Manager;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::network::{LOCAL, LONGEST_ADDRESS, NetworkAskSite, SITE, SiteGiven};
use tisty_plugin::calls::things::Outcome;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::manifest::at_home;
use tisty_plugin::record::Installed;
use ulid::Ulid;
use url::{Host, Url};

use crate::afar::home::{self, Found, Greeted, Look, Side};
use crate::plugin_letting::Letting;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::given_sites::{Given, changed, given, is_tistys, keep, site_of};
use crate::{Answer, Refusal, Session, held};

fn locked<T>(one: &Mutex<T>) -> MutexGuard<'_, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

fn permission(local: bool) -> &'static str {
    match local {
        true => LOCAL,
        false => SITE,
    }
}

/// An address as it is typed, or none when Tisty connects to nothing of the kind. Without a scheme, one at home is taken for http.
fn address(said: &str) -> Option<Url> {
    let said = said.trim();
    if said.is_empty() || said.len() > LONGEST_ADDRESS {
        return None;
    }
    let mut read = match said.contains("://") {
        true => Url::parse(said).ok()?,
        false => {
            let plain = Url::parse(&format!("http://{said}")).ok()?;
            match sounds_home(&plain) {
                true => plain,
                false => Url::parse(&format!("https://{said}")).ok()?,
            }
        }
    };
    let named = match read.host()? {
        Host::Domain(name) => !name.ends_with('.') && !name.ends_with(".localhost"),
        _ => true,
    };
    let fits = named
        && matches!(read.scheme(), "http" | "https")
        && read.username().is_empty()
        && read.password().is_none()
        && read.port() != Some(0);
    read.set_fragment(None);
    fits.then_some(read)
}

fn sounds_home(at: &Url) -> bool {
    match at.host() {
        Some(Host::Domain(name)) => !name.contains('.') || at_home(name),
        Some(_) => home::says(at) == Some(Side::Home),
        None => false,
    }
}

/// Whether others on the way could read what goes there. What stays in this computer goes by no network.
fn uncovered(at: &Url) -> bool {
    let here = match at.host() {
        Some(Host::Domain(name)) => name == "localhost",
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    };
    at.scheme() == "http" && !here
}

/// What the person is being asked, by plugin.
#[derive(Default)]
pub struct Giving(Mutex<BTreeMap<String, Sheet>>);

#[derive(Debug, Clone)]
struct Sheet {
    ticket: String,
    print: String,
    window: String,
    /// The last address the person had looked up, under the ticket a yes names.
    looked: Option<(String, Url, Given)>,
}

/// What the window draws, or what the plugin is told at once when it had it already.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    sheet: String,
    address: String,
    why: String,
    had: Option<SiteGiven>,
    /// Tisty asks the person for each thing this plugin sends, for it may be what an agent told it.
    asks: bool,
}

fn told(address: &Url, local: bool) -> SiteGiven {
    SiteGiven {
        answer: Outcome::Done,
        address: Some(address.to_string()),
        local,
    }
}

pub fn ask(
    app: &tauri::AppHandle,
    window: &str,
    record: &Installed,
    asked: NetworkAskSite,
    stopped: &dyn Fn() -> bool,
) -> Result<Shown, Fault> {
    // One that may send nothing is told so, and nobody is asked for a site it could not use.
    let asks = Letting::of(app, record, stopped)?.asks();
    let private = held(&app.state::<Mutex<Session>>()).paths.private();
    let proposed = asked
        .address
        .0
        .map(|said| address(said.as_str()).ok_or(Refused::Unfit))
        .transpose()?;
    let had = proposed
        .as_ref()
        .filter(|_| !asks)
        .and_then(|at| had(&private, record, at, stopped));
    let ticket = Ulid::generate().to_string();
    let shown = Shown {
        sheet: ticket.clone(),
        address: proposed.as_ref().map(Url::to_string).unwrap_or_default(),
        why: asked.why.into_string(),
        had,
        asks,
    };
    if shown.had.is_none() {
        let sheet = Sheet {
            ticket,
            print: record.print.clone(),
            window: window.to_owned(),
            looked: None,
        };
        locked(&app.state::<Giving>().0).insert(record.id.clone(), sheet);
    }
    Ok(shown)
}

/// The site it has already. Looking it up lets its name out, so never for a plugin that may say what an agent told it.
fn had(
    private: &Path,
    record: &Installed,
    at: &Url,
    stopped: &dyn Fn() -> bool,
) -> Option<SiteGiven> {
    let one = given(private, &record.id, at)?;
    let has = holds(record, permission(one.local)) && stands(at, &one, stopped);
    has.then(|| told(at, one.local))
}

// It was given, so it may be asked. One that is nowhere or does not answer now is still theirs.
fn stands(at: &Url, one: &Given, stopped: &dyn Fn() -> bool) -> bool {
    let look = Look::new(stopped);
    let Some(found) = look.leads(at) else {
        return true;
    };
    let same = (found.side == Side::Home) == one.local
        && (!one.local || {
            let mut now = found.addresses.iter();
            now.any(|ip| home::may_be_at(at.domain(), *ip, one.only.as_deref()))
        });
    let greets = same && one.local && at.scheme() == "https";
    same && !(greets
        && matches!(
            look.greets(at, &found, one.certificate.as_deref()),
            Greeted::Own(_)
        ))
}

/// Where an address leads, for the person to say yes to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Looked {
    ticket: String,
    address: String,
    site: String,
    local: bool,
    /// Where at home it leads, when that is not what the address itself says.
    leads: Vec<IpAddr>,
    certificate: Option<String>,
    silent: bool,
    uncovered: bool,
}

fn asked_now(
    giving: &Giving,
    approved: &Approved,
    (id, ticket, window): (&str, &str, &str),
) -> Answer<(Installed, Sheet)> {
    let stopped = || Refusal::of("stopped");
    let record = approved.record(id).ok_or_else(stopped)?;
    let sheet = locked(&giving.0)
        .get(id)
        .filter(|one| one.ticket == ticket && one.window == window && one.print == record.print)
        .cloned()
        .ok_or_else(stopped)?;
    Ok((record, sheet))
}

/// Whether a plugin may be given it, told before anything at home is greeted.
fn judged(record: &Installed, at: &Url, side: Side) -> Answer<()> {
    let local = side == Side::Home;
    if !holds(record, permission(local)) {
        return Err(Refusal::of(match local {
            true => "siteAtHome",
            false => "siteOutside",
        }));
    }
    if !local && at.scheme() != "https" {
        return Err(Refusal::of("siteNotSecure"));
    }
    if local && is_tistys(at) {
        return Err(Refusal::of("siteTistys"));
    }
    Ok(())
}

/// Whether it stays at the very addresses the person sees: whoever holds a name of the internet could point it elsewhere,
/// and one that leads to this computer is not to lead anywhere else.
fn is_held(at: &Url, found: &Found) -> bool {
    let here = at.domain().is_some_and(|name| name != "localhost")
        && found.addresses.iter().any(|ip| home::is_here(*ip));
    !sounds_home(at) || here
}

fn looked_at(record: &Installed, at: &Url, look: &Look<'_>) -> Answer<(Given, Found, bool)> {
    let found = look.leads(at).ok_or_else(|| Refusal::of("siteNowhere"))?;
    judged(record, at, found.side)?;
    let local = found.side == Side::Home;
    let greeted = match local && at.scheme() == "https" {
        true => look.greets(at, &found, None),
        false => Greeted::Known,
    };
    let given = Given {
        site: site_of(at),
        local,
        only: (local && is_held(at, &found)).then(|| found.addresses.clone()),
        certificate: match &greeted {
            Greeted::Own(mark) => Some(mark.clone()),
            _ => None,
        },
    };
    Ok((given, found, greeted == Greeted::Silent))
}

/// Looks up where the address the person wrote leads. Nothing of it is asked of the network before they press.
#[tauri::command]
pub async fn plugin_site_look(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    sheet: String,
    address: String,
) -> Answer<Looked> {
    let at = self::address(&address).ok_or_else(|| Refusal::of("siteUnfit"))?;
    let label = window.label().to_owned();
    let (record, _) = asked_now(&app.state::<Giving>(), &app.state(), (&id, &sheet, &label))?;
    // A slow lookup holds no thread the window needs.
    let looking = at.clone();
    let (given, found, silent) = tauri::async_runtime::spawn_blocking(move || {
        looked_at(&record, &looking, &Look::new(&|| false))
    })
    .await
    .map_err(|_| Refusal::of("siteNowhere"))??;
    let ticket = Ulid::generate().to_string();
    let looked = Looked {
        ticket: ticket.clone(),
        address: at.to_string(),
        site: given.site.clone(),
        local: given.local,
        leads: match at.host() {
            Some(Host::Domain(_)) => found.addresses,
            _ => Vec::new(),
        },
        certificate: given.certificate.clone(),
        silent,
        uncovered: uncovered(&at),
    };
    let giving = app.state::<Giving>();
    let mut sheets = locked(&giving.0);
    let now = sheets
        .get_mut(&id)
        .filter(|one| one.ticket == sheet)
        .ok_or_else(|| Refusal::of("stopped"))?;
    now.looked = Some((ticket, at, given));
    Ok(looked)
}

/// The person's yes, to the very address they were shown last.
#[tauri::command(async)]
pub fn plugin_site_yes(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    giving: tauri::State<'_, Giving>,
    id: String,
    sheet: String,
    ticket: String,
) -> Answer<SiteGiven> {
    let _asked = crate::UNFINISHED.after();
    let (_, asked) = asked_now(&giving, &approved, (&id, &sheet, window.label()))?;
    let (_, at, given) = asked
        .looked
        .filter(|(one, ..)| *one == ticket)
        .ok_or_else(|| Refusal::of("stopped"))?;
    let paths = held(&app.state::<Mutex<Session>>()).paths.clone();
    let (private, plugins) = (paths.private(), paths.plugins());
    let local = given.local;
    changed(&private, &id, |all| {
        // Removed, changed or held back since it was asked, it would find this waiting for it when it came back.
        approved
            .record(&id)
            .filter(|now| now.print == asked.print && holds(now, permission(local)))
            .and_then(|_| tisty_plugin::approved::record(&plugins, &id))
            .filter(|kept| kept.print == asked.print)
            .ok_or_else(|| Refusal::of("stopped"))?;
        keep(all, given)
    })?;
    locked(&giving.0).remove(&id);
    Ok(told(&at, local))
}

#[cfg(test)]
#[path = "plugin_site_sheet_test.rs"]
mod tests;
