use reqwest::header::{CONTENT_ENCODING, CONTENT_LANGUAGE, CONTENT_LOCATION, CONTENT_TYPE};

use super::*;
use crate::plugin_letting::{Letting, NO};
use crate::plugin_sends::{Item, Leaves, Leaving, Pass, To, What};

const OF_THE_BODY: [HeaderName; 4] = [
    CONTENT_TYPE,
    CONTENT_ENCODING,
    CONTENT_LANGUAGE,
    CONTENT_LOCATION,
];

/// One request as the person sees it and as it goes. Where a site sends it on, that is another.
#[derive(Debug, Clone)]
pub struct Going {
    asked: Asked,
    /// The site that sends it there, when it is not the one the plugin named.
    from: Option<String>,
    with_key: Option<String>,
}

impl Leaves for Going {
    fn leaving(&self) -> Leaving {
        let headers: String = self
            .asked
            .headers
            .iter()
            .map(|(name, value)| format!("{name}: {}\n", String::from_utf8_lossy(value.as_bytes())))
            .collect();
        let item = |what, said: &str| Item {
            what,
            name: String::new(),
            bytes: said.as_bytes().into(),
        };
        let headers = (!headers.is_empty()).then(|| item(What::Headers, &headers));
        let user = match self.asked.secret.as_ref().map(|sends| &sends.how) {
            Some(How::Basic(user)) if !user.is_empty() => Some(item(What::User, user)),
            _ => None,
        };
        let body = self.asked.body.as_ref().map(|body| item(What::Text, body));
        Leaving {
            to: To::site(
                &self.asked.url,
                self.asked.verb.as_str(),
                self.from.as_deref(),
            ),
            items: user.into_iter().chain(headers).chain(body).collect(),
            with_key: self.with_key.clone(),
        }
    }
}

pub fn call(
    app: &tauri::AppHandle,
    record: &Installed,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    use tauri::Manager;
    let asked = asked(record, args)?;
    let letting = Letting::of(app, record, stopped)?;
    let paths = crate::held(&app.state::<Mutex<crate::Session>>())
        .paths
        .clone();
    // Held while the person reads too: told busy after their yes, they would have read it for nothing.
    let _place = Place::taken(&SENDING, &asked.plugin)?;
    let out = |going| letting.out(going);
    let said = let_go(asked, letting.asks(), &paths, &out, stopped)?;
    Ok(super::super::json(&said)?)
}

/// The one way out of a request, wherever it goes: `out` is what lets each thing leave.
fn let_go(
    asked: Asked,
    asks: bool,
    paths: &Paths,
    out: &dyn Fn(Going) -> Result<Pass<Going>, Fault>,
    stopped: &dyn Fn() -> bool,
) -> Result<Fetched, Fault> {
    #[cfg(tisty_flag = "plugin_api_next")]
    if let Some(may) = asked.given {
        // Told before anyone is asked, and looked at again after the yes.
        given::open_to(&paths.private(), &asked, may)?;
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    let account = match &asked.account {
        Some(name) => Some(account::open_to(&paths.private(), &asked, name)?.service()),
        None => None,
    };
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    let account = None;
    let key = || keyed(&asked, Some(paths), stopped);
    if !asks {
        let key = key()?;
        let going = Going {
            asked: asked.clone(),
            from: None,
            with_key: None,
        };
        let Going { asked, .. } = out(going)?.spent();
        return Ok(reached(asked, key, paths, true, stopped)?.said);
    }
    let with_key = match &asked.secret {
        Some(sends) => {
            // Told before anyone is asked, and read again after the yes, which may come much later.
            drop(key()?);
            Some(named(paths, sends)?)
        }
        None => account,
    };
    let first = Going {
        asked: asked.clone(),
        from: None,
        with_key,
    };
    let send = |pass: Pass<Going>| {
        let Going { asked, .. } = pass.spent();
        let key = keyed(&asked, Some(paths), stopped)?;
        let Reached { said, to } = reached(asked.clone(), key, paths, false, stopped)?;
        let next = to.and_then(|to| sent_on(&asked, said.status, &to));
        Ok((said, next))
    };
    one_by_one(first, out, &send)
}

/// `follows`: whether it goes on by itself where it is sent, which it does only when nobody is asked.
#[cfg_attr(not(tisty_flag = "plugin_api_next"), allow(unused_variables))]
fn reached(
    asked: Asked,
    key: Option<Key>,
    paths: &Paths,
    follows: bool,
    stopped: &dyn Fn() -> bool,
) -> Result<Reached, Refused> {
    // No redirect takes the key of an account anywhere: it is the answer.
    #[cfg(tisty_flag = "plugin_api_next")]
    let follows = follows && asked.account.is_none();
    #[cfg(tisty_flag = "plugin_api_next")]
    if let Some(may) = asked.given {
        return given::reached(asked, may, &paths.private(), follows, stopped);
    }
    fetched(asked, key, follows, stopped)
}

fn named(paths: &Paths, sends: &Sends) -> Result<String, Refused> {
    crate::plugin_open::approved_manifest(&paths.plugins(), &sends.record)
        .and_then(|manifest| {
            let mut all = manifest.contributes.settings.into_iter();
            all.find(|one| one.id == sends.setting)
        })
        .map(|one| one.title)
        .ok_or(Refused::Failed)
}

type Sent = (Fetched, Option<Asked>);

// Each place it is sent on to is asked about by itself, and none is reached without its own yes. By then something did
// go out, so without one the answer is what sent it on, as with a host that is not approved.
fn one_by_one(
    first: Going,
    out: &dyn Fn(Going) -> Result<Pass<Going>, Fault>,
    send: &dyn Fn(Pass<Going>) -> Result<Sent, Fault>,
) -> Result<Fetched, Fault> {
    let mut from = first.asked.url.host_str().map(str::to_owned);
    let with_key = first.with_key.clone();
    let (mut said, mut next) = send(out(first)?)?;
    for _ in 0..afar::REDIRECTS {
        let Some(asked) = next.take() else { break };
        let host = asked.url.host_str().map(str::to_owned);
        let going = Going {
            asked,
            from,
            with_key: with_key.clone(),
        };
        from = host;
        let pass = match out(going) {
            Err(fault) if matches!(fault.why, NO | Refused::Busy) => break,
            pass => pass?,
        };
        (said, next) = send(pass)?;
    }
    Ok(said)
}

/// What a browser would ask next, if the place it is sent on to is one this request may reach.
fn sent_on(asked: &Asked, status: u16, to: &str) -> Option<Asked> {
    let as_it_was = match status {
        301 | 302 => asked.verb != reqwest::Method::POST,
        303 => matches!(asked.verb, reqwest::Method::GET | reqwest::Method::HEAD),
        307 | 308 => true,
        _ => return None,
    };
    #[cfg(tisty_flag = "plugin_api_next")]
    if asked.account.is_some() {
        return None;
    }
    let mut url = asked.url.join(to).ok()?;
    url.set_fragment(None);
    let its_own = asked.url.host_str()?;
    let hosts = match asked.secret {
        Some(_) => vec![its_own.to_owned()],
        None => asked.hosts.clone(),
    };
    #[cfg(tisty_flag = "plugin_api_next")]
    let reaches = match asked.given {
        Some(_) => {
            url.origin() == asked.url.origin()
                && url.username().is_empty()
                && url.password().is_none()
        }
        None => within(&hosts, &url),
    };
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    let reaches = within(&hosts, &url);
    if !reaches {
        return None;
    }
    let mut next = asked.clone();
    if url.host_str() != Some(its_own) {
        next.headers.remove(AUTHORIZATION);
    }
    if !as_it_was {
        next.verb = reqwest::Method::GET;
        next.body = None;
        for name in OF_THE_BODY {
            next.headers.remove(name);
        }
    }
    next.url = url;
    Some(next)
}

#[cfg(test)]
#[path = "plugin_bridge_net_going_test.rs"]
mod tests;
