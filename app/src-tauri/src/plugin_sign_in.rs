//! How a person signs in to an account of a service for a plugin: what they are shown, their browser, and its way back.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::Manager;
use tisty_carrier::Hitch;
use tisty_carrier::loopback::{Asking, Ended, tell_browser};
use tisty_plugin::accounts::{self as accounts_of, SIGN_IN, Service};
use tisty_plugin::calls::network::{NetworkSignIn, SignedIn};
use tisty_plugin::calls::things::Outcome;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::manifest::hidden_or_reordering;
use tisty_plugin::record::Installed;
use ulid::Ulid;
use url::Url;

use crate::plugin_bridge::lacks;
use crate::plugin_letting::Letting;
use crate::plugin_sends::{Leaves, Leaving, To};
use crate::plugins::calls::network::fetch::account as trade;
use crate::plugins::kept::accounts::{self as accounts, Account, Keyless};
use crate::plugins::kept::approved::Approved;
use crate::{Answer, Refusal, Session, held};

const FINISHED_WITHIN: Duration = Duration::from_secs(5 * 60);
const GLANCE: Duration = Duration::from_millis(300);

fn locked<T>(one: &Mutex<T>) -> MutexGuard<'_, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Wanted {
    service: Service,
    client: String,
    scopes: Vec<String>,
}

impl Wanted {
    /// One of the accounts the person gives the plugin now: nothing of the call says where a key goes.
    fn of(record: &Installed, asked: NetworkSignIn) -> Result<Self, Fault> {
        let at = accounts_of::address(asked.sign_in_at.as_str());
        let at = at.ok_or_else(|| Fault::invalid("signInAt"))?;
        let there = |all: Vec<Service>| all.into_iter().find(|one| one.sign_in_at == at);
        let service = match there(accounts_of::given(record)) {
            Some(service) => service,
            None if there(accounts_of::declared(record)).is_some() => {
                return Err(lacks::of(record, SIGN_IN).into());
            }
            None => return Err(Fault::invalid("signInAt")),
        };
        let scopes = asked.scopes.0.unwrap_or_default().into_iter();
        Ok(Self {
            service,
            client: asked.client.into_string(),
            scopes: scopes.map(|one| one.into_string()).collect(),
        })
    }

    fn at(&self) -> &str {
        self.service.sign_in_at.host_str().unwrap_or_default()
    }
}

/// How a site the key goes to stands to the one the person signs in at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Standing {
    Same,
    /// Another, and the service itself says its keys come from there.
    Published,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Site {
    host: String,
    /// The same name in its own letters, when it is written in others.
    named: Option<String>,
    is: Standing,
}

fn in_its_letters(host: &str) -> Option<String> {
    let (named, fit) = idna::domain_to_unicode(host);
    let told = fit.is_ok() && named != host && !named.chars().any(hidden_or_reordering);
    told.then_some(named)
}

/// Every site the key goes to, with the one it comes from.
fn sites(wanted: &Wanted, published: bool) -> Vec<Site> {
    let from = wanted.service.key_from.host_str().unwrap_or_default();
    let mut all = vec![from];
    for host in &wanted.service.hosts {
        if !all.contains(&host.as_str()) {
            all.push(host);
        }
    }
    let is = |host: &str| match host {
        host if host == wanted.at() => Standing::Same,
        host if host == from && published => Standing::Published,
        _ => Standing::Other,
    };
    let told = |host: &str| Site {
        host: host.to_owned(),
        named: in_its_letters(host),
        is: is(host),
    };
    all.into_iter().map(told).collect()
}

/// What the person is being asked, by plugin.
#[derive(Default)]
pub struct Signing(Mutex<BTreeMap<String, Sheet>>);

#[derive(Debug, Clone)]
struct Sheet {
    ticket: String,
    print: String,
    window: String,
    wanted: Wanted,
    /// The person gave it up, in the window rather than in the browser.
    left: Arc<AtomicBool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    sheet: String,
    service: String,
    sites: Vec<Site>,
    scopes: Vec<String>,
    /// Tisty asks the person for each thing this plugin sends, for it may be what an agent told it.
    asks: bool,
}

const DECLINED: SignedIn = SignedIn {
    answer: Outcome::Declined,
    account: None,
};

pub fn ask(
    app: &tauri::AppHandle,
    window: &str,
    record: &Installed,
    asked: NetworkSignIn,
    stopped: &dyn Fn() -> bool,
) -> Result<Shown, Fault> {
    let wanted = Wanted::of(record, asked)?;
    let asks = Letting::of(app, record, stopped)?.asks();
    let private = held(&app.state::<Mutex<Session>>()).paths.private();
    let has = accounts::all(&private, &record.id).map_err(|_| Refused::Failed)?;
    if has.len() >= accounts::MOST {
        return Err(Refused::Full.into());
    }
    let Service {
        sign_in_at,
        key_from,
        ..
    } = &wanted.service;
    // Nothing leaves before the yes for a plugin that may say what an agent told it: then it is told as any other.
    let published = !asks
        && sign_in_at.host_str() != key_from.host_str()
        && trade::published(sign_in_at, key_from, stopped);
    let shown = Shown {
        sheet: Ulid::generate().to_string(),
        service: wanted.at().to_owned(),
        sites: sites(&wanted, published),
        scopes: wanted.scopes.clone(),
        asks,
    };
    let sheet = Sheet {
        ticket: shown.sheet.clone(),
        print: record.print.clone(),
        window: window.to_owned(),
        wanted,
        left: Arc::default(),
    };
    locked(&app.state::<Signing>().0).insert(record.id.clone(), sheet);
    Ok(shown)
}

/// The page of the service, as the person's browser opens it.
struct Page(Url);

impl Leaves for Page {
    fn leaving(&self) -> Leaving {
        Leaving {
            to: To::browser(&self.0),
            items: Vec::new(),
            with_key: None,
        }
    }
}

fn asked_now(signing: &Signing, id: &str, sheet: &str, window: &str) -> Answer<Sheet> {
    locked(&signing.0)
        .get(id)
        .filter(|one| one.ticket == sheet && one.window == window)
        .cloned()
        .ok_or_else(|| Refusal::of("stopped"))
}

fn said_of(why: Keyless) -> Refusal {
    Refusal::of(match why {
        Keyless::Gone | Keyless::Unfit => "accountUnfit",
        Keyless::Failed => "accountFailed",
        Keyless::Stopped => "stopped",
    })
}

/// How the browser came back.
#[derive(Debug, PartialEq, Eq)]
enum Back<T> {
    With(T),
    /// The person said no there, or gave it up here.
    Declined,
    Late,
    Failed,
}

fn waited<T>(
    within: Duration,
    left: &dyn Fn() -> bool,
    answered: &dyn Fn(Duration) -> Result<T, Ended>,
) -> Back<T> {
    let until = Instant::now() + within;
    loop {
        if left() {
            return Back::Declined;
        }
        match answered(GLANCE) {
            Ok(said) => return Back::With(said),
            Err(Ended::NoAnswer) if Instant::now() < until => {}
            Err(Ended::NoAnswer) => return Back::Late,
            Err(Ended::Dropped | Ended::Failed(Hitch::Lost)) => return Back::Declined,
            Err(Ended::Failed(_)) => return Back::Failed,
        }
    }
}

fn signed_in(app: &tauri::AppHandle, record: &Installed, sheet: &Sheet) -> Answer<SignedIn> {
    let approved = app.state::<Approved>();
    let left = || {
        let now = approved.record(&record.id);
        sheet.left.load(Ordering::SeqCst)
            || !now.is_some_and(|now| {
                now.print == record.print
                    && accounts_of::given(&now).contains(&sheet.wanted.service)
            })
    };
    let failed = |_| Refusal::of("accountFailed");
    let wanted = &sheet.wanted;
    let scope = wanted.scopes.join(" ");
    let asking = Asking::begin(
        "the service",
        wanted.service.sign_in_at.as_str(),
        false,
        &wanted.client,
        &scope,
        &[],
    )
    .map_err(failed)?
    .given_by(wanted.at());
    let page = Url::parse(&asking.url).map_err(|_| Refusal::of("accountFailed"))?;
    let page = match Letting::of(app, record, &left).map(|way| way.out(Page(page))) {
        Ok(Ok(pass)) => pass.spent().0,
        _ => return Ok(DECLINED),
    };
    crate::linking::sent_out(page.as_str())?;
    let (code, mut browser) =
        match waited(FINISHED_WITHIN, &left, &|within| asking.answered(within)) {
            Back::With(said) => said,
            Back::Declined => return Ok(DECLINED),
            Back::Late => return Err(Refusal::of("accountLate")),
            Back::Failed => return Err(Refusal::of("accountUnfit")),
        };
    // The code opens once: a key it was traded for and nobody kept would be lost.
    let _asked = crate::UNFINISHED.after();
    let came = (
        code.as_str(),
        asking.verifier.as_str(),
        asking.redirect.as_str(),
    );
    let kept = trade::traded(&wanted.client, &wanted.service.key_from, came, &left)
        .map_err(said_of)
        .and_then(|keys| kept(app, record, wanted, &keys, &left));
    tell_browser(&mut browser, kept.is_ok());
    Ok(SignedIn {
        answer: Outcome::Done,
        account: Some(kept?),
    })
}

fn kept(
    app: &tauri::AppHandle,
    record: &Installed,
    wanted: &Wanted,
    keys: &accounts::Keys,
    left: &dyn Fn() -> bool,
) -> Answer<String> {
    let paths = held(&app.state::<Mutex<Session>>()).paths.clone();
    if left() {
        return Err(Refusal::of("stopped"));
    }
    let account = Account {
        at: wanted.service.sign_in_at.clone(),
        client: wanted.client.clone(),
        key_from: wanted.service.key_from.clone(),
        sites: wanted.service.hosts.clone(),
    };
    let name = accounts::keep(&paths.private(), &record.id, account.clone(), keys)
        .map_err(|_| Refusal::of("accountFailed"))?;
    // Removed while it was kept, there is no one left to let go of it.
    let there = tisty_plugin::approved::record(&paths.plugins(), &record.id);
    if there.is_none_or(|now| now.print != record.print) {
        let _ = accounts::let_go(&paths.private(), &record.id, &name);
        return Err(Refusal::of("stopped"));
    }
    // Left behind they are still told in Settings, each with its way out.
    let _ = accounts::outgrown(&paths.private(), &record.id, &account);
    Ok(name)
}

/// The person's yes: their browser opens, and it ends when they are done there, when they give it up or after a while.
#[tauri::command]
pub async fn plugin_account_open(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    sheet: String,
) -> Answer<SignedIn> {
    let asked = asked_now(&app.state::<Signing>(), &id, &sheet, window.label())?;
    let record = app
        .state::<Approved>()
        .record(&id)
        .filter(|now| now.print == asked.print)
        .ok_or_else(|| Refusal::of("stopped"))?;
    let here = app.clone();
    // Of its own: it waits for a person, and holds no thread the window needs.
    let said = tauri::async_runtime::spawn_blocking(move || signed_in(&here, &record, &asked))
        .await
        .map_err(|_| Refusal::of("accountFailed"))?;
    if said.is_ok() {
        let signing = app.state::<Signing>();
        let mut all = locked(&signing.0);
        if all.get(&id).is_some_and(|one| one.ticket == sheet) {
            all.remove(&id);
        }
    }
    said
}

/// The person gives it up while their browser is open.
#[tauri::command(async)]
pub fn plugin_account_leave(
    window: tauri::WebviewWindow,
    signing: tauri::State<'_, Signing>,
    id: String,
    sheet: String,
) -> Answer<()> {
    let asked = asked_now(&signing, &id, &sheet, window.label())?;
    asked.left.store(true, Ordering::SeqCst);
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct Told {
    name: String,
    service: String,
    sites: Vec<String>,
}

/// The accounts the person signed in to for that plugin, for its settings.
#[tauri::command(async)]
pub fn plugin_accounts(id: String, session: tauri::State<'_, Mutex<Session>>) -> Answer<Vec<Told>> {
    let private = crate::plugins::kept::given_sites::private_of(&session, &id)?;
    let all = accounts::all(&private, &id).map_err(|_| Refusal::of("unwritable"))?;
    Ok(all
        .into_iter()
        .map(|(name, one)| Told {
            name,
            service: one.service(),
            sites: one.sites,
        })
        .collect())
}

/// Its key is erased from this computer, and from then on nothing goes with it.
#[tauri::command(async)]
pub fn plugin_account_forget(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    name: String,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    crate::plugins::running::setup::main_or_its_own(&window, &id)?;
    let private = crate::plugins::kept::given_sites::private_of(&session, &id)?;
    accounts::let_go(&private, &id, &name).map_err(|_| Refusal::of("unwritable"))?;
    crate::plugins::running::setup::tell(
        &app,
        window.label(),
        crate::plugins::running::setup::Changed::of(&id),
    );
    Ok(())
}

#[cfg(test)]
#[path = "plugin_sign_in_test.rs"]
mod tests;
