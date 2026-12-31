//! What Tisty asks a service for a person's account: the key once they came back from the browser, and a new one when
//! that ends. Nothing a service says of it is ever told: only how it went.

use std::path::Path;
use std::time::Duration;

use reqwest::Url;
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use serde::Deserialize;
use serde_json::Value;
use zeroize::Zeroizing;

use super::accounts::{self as accounts, Account, Keyless, Keys};
use super::secrets::{LONGEST_HIDDEN, SHORTEST_HIDDEN};
use crate::afar::{self, Ended, until};

const PATIENCE: Duration = Duration::from_secs(8);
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

fn ended(why: Ended) -> Keyless {
    match why {
        Ended::Stopped => Keyless::Stopped,
        Ended::Failed => Keyless::Failed,
    }
}

// Read whole or not at all.
async fn heard(request: reqwest::RequestBuilder) -> Result<(u16, Zeroizing<Vec<u8>>), Ended> {
    let mut answer = request
        .header(ACCEPT, "application/json")
        .send()
        .await
        .map_err(|_| Ended::Failed)?;
    let status = answer.status().as_u16();
    let mut said = Zeroizing::new(Vec::new());
    while let Some(more) = answer.chunk().await.map_err(|_| Ended::Failed)? {
        if said.len() + more.len() > MOST_SAID {
            return Err(Ended::Failed);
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

/// The key of an account, renewed first when it is about to end.
pub fn key(private: &Path, plugin: &str, name: &str) -> Result<Zeroizing<String>, Keyless> {
    accounts::told(private, plugin, name, now(), &renewed)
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

#[cfg(test)]
#[path = "trade_test.rs"]
pub(crate) mod tests;
