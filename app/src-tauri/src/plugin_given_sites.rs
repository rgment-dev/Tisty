//! The sites a person gave a plugin to connect to, each by its exact scheme, name and port: what they are asked, what
//! they said yes to and what is kept of it on this computer.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tauri::Manager;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::network::{LOCAL, LONGEST_ADDRESS, NetworkAskSite, SITE, SiteGiven};
use tisty_plugin::calls::things::Outcome;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::record::Installed;
use ulid::Ulid;
use url::{Host, Url};

use crate::afar::home::{self, Found, Greeted, Look, Side};
use crate::plugin_bridge::Approved;
use crate::plugin_letting::Letting;
use crate::{Answer, Refusal, Session, held};

/// As `Paths::plugin_given_sites` has it.
const KEPT: &str = "addon-given-sites";
const MOST: usize = 50;
/// Names a router or this computer gives, which mean nothing out on the internet.
const AT_HOME: &[&str] = &[".local", ".lan", ".home.arpa", ".internal"];

fn locked<T>(one: &Mutex<T>) -> MutexGuard<'_, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Given {
    /// Its scheme, its name and its port, and nothing after them.
    pub site: String,
    pub local: bool,
    /// The mark of the one certificate the person took for it.
    #[serde(default)]
    pub certificate: Option<String>,
    /// Where at home a name of the internet led when the person gave it. Whoever holds that name could point it at another device.
    #[serde(default)]
    pub only: Option<Vec<IpAddr>>,
}

fn file(private: &Path, id: &str) -> PathBuf {
    private.join(KEPT).join(format!("{id}.json"))
}

static WRITING: Mutex<()> = Mutex::new(());
static TAKEN_BACK: AtomicU64 = AtomicU64::new(0);

/// It moves each time a site may have been taken back, so whoever is sending looks again.
pub fn turn() -> u64 {
    TAKEN_BACK.load(Ordering::SeqCst)
}

// One that is there and cannot be read is never taken for an empty one: what the person gave would be written over.
fn read(private: &Path, id: &str) -> std::io::Result<Vec<Given>> {
    match std::fs::read(file(private, id)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(Into::into),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(why) => Err(why),
    }
}

fn changed<T>(
    private: &Path,
    id: &str,
    change: impl FnOnce(&mut Vec<Given>) -> Answer<T>,
) -> Answer<T> {
    let _one = locked(&WRITING);
    let unwritable = || Refusal::of("unwritable");
    let mut all = read(private, id).map_err(|_| unwritable())?;
    let told = change(&mut all)?;
    std::fs::create_dir_all(private.join(KEPT)).map_err(|_| unwritable())?;
    let said = serde_json::to_vec(&all).map_err(|_| unwritable())?;
    tisty_core::store::write_atomic(&file(private, id), &said).map_err(|_| unwritable())?;
    Ok(told)
}

fn keep(all: &mut Vec<Given>, new: Given) -> Answer<()> {
    all.retain(|one| one.site != new.site);
    if all.len() >= MOST {
        return Err(Refusal::of("sitesFull"));
    }
    all.push(new);
    all.sort_by(|one, other| one.site.cmp(&other.site));
    Ok(())
}

pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    let _one = locked(&WRITING);
    let gone = match std::fs::remove_file(file(private, id)) {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    };
    // Only now, or whoever is sending would look while it is still there and never again.
    TAKEN_BACK.fetch_add(1, Ordering::SeqCst);
    gone
}

/// The names of those sites. With a list nobody can read there is none to name.
pub fn sites(private: &Path, id: &str) -> Vec<String> {
    let all = read(private, id).unwrap_or_default();
    all.into_iter().map(|one| one.site).collect()
}

pub fn site_of(address: &Url) -> String {
    address.origin().ascii_serialization()
}

/// What the person gave of the site of that address, if they did.
pub fn given(private: &Path, id: &str, address: &Url) -> Option<Given> {
    let site = site_of(address);
    let all = read(private, id).ok()?;
    all.into_iter().find(|one| one.site == site)
}

pub fn permission(local: bool) -> &'static str {
    match local {
        true => LOCAL,
        false => SITE,
    }
}

/// An address as it is typed, or none when Tisty connects to nothing of the kind. Without a scheme, one at home is taken for http.
pub fn address(said: &str) -> Option<Url> {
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
        Some(Host::Domain(name)) => {
            !name.contains('.') || AT_HOME.iter().any(|end| name.ends_with(end))
        }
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

/// A port Tisty itself listens at now, which no plugin reaches.
pub fn is_tistys(at: &Url) -> bool {
    at.port_or_known_default()
        .is_some_and(tisty_carrier::loopback::listens_at)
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

// One that is gone has nothing here, and nothing is written anew for it.
pub(crate) fn private_of(session: &Mutex<Session>, id: &str) -> Answer<PathBuf> {
    let paths = held(session).paths.clone();
    tisty_plugin::approved::record(&paths.plugins(), id)
        .map(|_| paths.private())
        .ok_or_else(|| Refusal::of("gone"))
}

/// The sites the person gave that plugin, for its settings.
#[tauri::command(async)]
pub fn plugin_given_sites(
    id: String,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Vec<Given>> {
    let private = private_of(&session, &id)?;
    read(&private, &id).map_err(|_| Refusal::of("unwritable"))
}

/// Taken back from the next send on, and from one under way.
#[tauri::command(async)]
pub fn plugin_given_site_forget(
    window: tauri::WebviewWindow,
    id: String,
    site: String,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    crate::viewing::plugin_setup::main_or_its_own(&window, &id)?;
    let private = private_of(&session, &id)?;
    changed(&private, &id, |all| {
        all.retain(|one| one.site != site);
        Ok(())
    })?;
    TAKEN_BACK.fetch_add(1, Ordering::SeqCst);
    Ok(())
}

#[cfg(test)]
#[path = "plugin_given_sites_test.rs"]
mod tests;
