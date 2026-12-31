//! What Tisty asks a service for a person's account: the key once they came back from the browser, and a new one when
//! that ends. Nothing a service says of it is ever told: only how it went.

use reqwest::header::{ACCEPT, CONTENT_TYPE};
use serde::Deserialize;
use tisty_plugin::accounts::{SIGN_IN, Service};

use super::*;
use crate::plugins::kept::accounts::{self as accounts, Account, Keyless, Keys};

const MOST_SAID: usize = 64 * 1024;
/// The person waits for it before they are shown anything.
const SOON: Duration = Duration::from_secs(2);
/// Twice as long once quoted at most, so an answer that is cut never keeps the beginning of one.
const LONGEST_KEY: usize = LONGEST_HIDDEN / 2;
const PUBLISHED: [&str; 2] = [
    "/.well-known/oauth-authorization-server",
    "/.well-known/openid-configuration",
];

#[derive(Deserialize)]
struct Said {
    access_token: String,
    token_type: Option<String>,
    expires_in: Option<Value>,
    refresh_token: Option<String>,
}

/// What a service answers when it will never take that key again. Anything else may be a page on the way, or pass.
const FOR_GOOD: [&str; 3] = ["invalid_grant", "invalid_client", "unauthorized_client"];

#[derive(Deserialize)]
struct No {
    error: String,
}

#[derive(Deserialize)]
struct Card {
    authorization_endpoint: Url,
    token_endpoint: Url,
}

fn asking() -> Result<reqwest::Client, Keyless> {
    afar::client_kept_to(|_| false).map_err(|_| Keyless::Failed)
}

fn ended(why: Refused) -> Keyless {
    match why {
        Refused::Cancelled => Keyless::Stopped,
        _ => Keyless::Failed,
    }
}

// Read whole or not at all.
async fn heard(request: reqwest::RequestBuilder) -> Result<(u16, Zeroizing<Vec<u8>>), Refused> {
    let mut answer = request
        .header(ACCEPT, "application/json")
        .send()
        .await
        .map_err(|_| Refused::Failed)?;
    let status = answer.status().as_u16();
    let mut said = Zeroizing::new(Vec::new());
    while let Some(more) = answer.chunk().await.map_err(|_| Refused::Failed)? {
        if said.len() + more.len() > MOST_SAID {
            return Err(Refused::Failed);
        }
        said.extend_from_slice(&more);
    }
    Ok((status, said))
}

fn lasts(said: &Value) -> Option<i64> {
    said.as_i64()
        .or_else(|| said.as_str()?.parse().ok())
        .filter(|secs| *secs >= 0)
}

// A shorter one could not be hidden from the plugin where an answer repeats it.
fn sendable(key: &str) -> bool {
    (SHORTEST_HIDDEN..=LONGEST_KEY).contains(&key.len())
        && key.bytes().all(|one| one.is_ascii_graphic())
}

fn keys(said: &[u8], now: i64) -> Option<Keys> {
    let said: Said = serde_json::from_slice(said).ok()?;
    let bearer = said
        .token_type
        .as_deref()
        .is_none_or(|kind| kind.eq_ignore_ascii_case("bearer"));
    let keys = Keys {
        access: said.access_token,
        refresh: said.refresh_token.filter(|one| !one.is_empty()),
        until: said
            .expires_in
            .as_ref()
            .and_then(lasts)
            .map(|secs| now.saturating_add(secs)),
    };
    (bearer && sendable(&keys.access)).then_some(keys)
}

fn posted(
    client: reqwest::Client,
    key_from: &Url,
    fields: &[(&str, &str)],
    now: i64,
    stopped: &dyn Fn() -> bool,
) -> Result<Keys, Keyless> {
    let form = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish();
    let request = client
        .post(key_from.clone())
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(form);
    let (status, said) = until(PATIENCE, stopped, heard(request)).map_err(ended)?;
    if serde_json::from_slice::<No>(&said).is_ok_and(|no| FOR_GOOD.contains(&no.error.as_str())) {
        return Err(Keyless::Gone);
    }
    match status {
        200 => keys(&said, now).ok_or(Keyless::Unfit),
        _ => Err(Keyless::Failed),
    }
}

/// The key for the code the browser came back with.
pub fn traded(
    client_id: &str,
    key_from: &Url,
    (code, verifier, redirect): (&str, &str, &str),
    stopped: &dyn Fn() -> bool,
) -> Result<Keys, Keyless> {
    let fields = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect),
        ("client_id", client_id),
        ("code_verifier", verifier),
    ];
    posted(asking()?, key_from, &fields, now(), stopped)
}

// Whoever asked for it may be gone: once sent it ends, or a service that changes the key that renews would have the new one
// alone.
fn renewed(account: &Account, refresh: &str) -> Result<Keys, Keyless> {
    let fields = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh),
        ("client_id", account.client.as_str()),
    ];
    posted(asking()?, &account.key_from, &fields, now(), &|| false)
}

fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// Whether the service itself says, where it publishes how to sign in, that its keys come from there. Without a clear
/// answer soon, it does not.
pub fn published(at: &Url, key_from: &Url, stopped: &dyn Fn() -> bool) -> bool {
    asking().is_ok_and(|client| says_so(&client, at, key_from, stopped))
}

fn says_so(client: &reqwest::Client, at: &Url, key_from: &Url, stopped: &dyn Fn() -> bool) -> bool {
    PUBLISHED.iter().any(|path| {
        let mut page = at.clone();
        page.set_path(path);
        let said = until(SOON, stopped, heard(client.get(page)));
        let card = match said {
            Ok((200, said)) => serde_json::from_slice::<Card>(&said).ok(),
            _ => None,
        };
        card.is_some_and(|card| {
            card.authorization_endpoint == *at && card.token_endpoint == *key_from
        })
    })
}

fn refused(why: Keyless) -> Refused {
    match why {
        Keyless::Gone => Refused::Unfit,
        Keyless::Failed | Keyless::Unfit => Refused::Failed,
        Keyless::Stopped => Refused::Cancelled,
    }
}

/// The account a request names, by what the plugin knows it by, and the services the person gives it now.
#[derive(Debug, Clone)]
pub struct Named {
    pub name: String,
    pub given: Vec<Service>,
}

impl Named {
    /// The hosts any of its accounts may go to. Which ones that account has is looked at once it is found.
    pub fn hosts(&self, record: &Installed) -> Result<Vec<String>, Fault> {
        if !tisty_plugin::bridge::holds(record, SIGN_IN) {
            return Err(lacks::of(record, SIGN_IN).into());
        }
        let all = self.given.iter().flat_map(|one| one.hosts.iter().cloned());
        Ok(all.collect())
    }
}

/// A key of the plugin's own, or half an answer, never goes beside the key of an account.
pub fn alone(secret: bool, headers: &HeaderMap) -> Result<(), Fault> {
    if secret || headers.contains_key(AUTHORIZATION) {
        return Err(Fault::invalid("account"));
    }
    let beside = NEVER_BESIDE_A_SECRET.iter();
    match beside.clone().any(|one| headers.contains_key(*one)) {
        true => Err(Fault::invalid("headers")),
        false => Ok(()),
    }
}

/// The account a request names, if its key goes to that address: only where the person saw it would when they signed in,
/// and only while what they give the plugin still says the same.
pub fn open_to(private: &Path, asked: &Asked, named: &Named) -> Result<Account, Refused> {
    let account = accounts::named(private, &asked.plugin, &named.name).map_err(refused)?;
    let mut given = named.given.iter();
    let service = given
        .find(|one| one.is(&account.at, &account.key_from))
        .ok_or(Refused::Unfit)?;
    if !within(&service.hosts, &asked.url) {
        return Err(Refused::Lacks(lacks::Lacks::host()));
    }
    match within(&account.sites, &asked.url) {
        true => Ok(account),
        // Added since: they sign in again, and see it then.
        false => Err(Refused::Unfit),
    }
}

/// Its key, for the one host of that request.
pub fn keyed(private: &Path, asked: &Asked, named: &Named) -> Result<Key, Refused> {
    open_to(private, asked, named)?;
    let key =
        accounts::told(private, &asked.plugin, &named.name, now(), &renewed).map_err(refused)?;
    Ok(Key {
        header: AUTHORIZATION,
        value: header_of(&How::Bearer, &key).ok_or(Refused::Failed)?,
        host: asked.url.host_str().ok_or(Refused::Failed)?.to_owned(),
        hidden: Hidden::of(&How::Bearer, &key),
    })
}

#[cfg(test)]
#[path = "plugin_bridge_net_account_test.rs"]
mod tests;
