use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::Value;
use tisty_core::model::{Hand, Kept};
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::fault::Fault;
use tisty_plugin::record::Installed;
use url::Url;

use crate::plugin_bridge::calls::{Calls, until_free};
use crate::plugins::Pass;
use crate::plugins::asking::letting;
use crate::plugins::asking::sends::{self, Answered, Door, Heard, Leaves, Leaving, Link, To};
use crate::plugins::kept::{sites, why};
use crate::{Session, held};

/// Whose words the link stands in, as far as the plugin that asks is told apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// In a text of its own.
    InItsText,
    /// In a document it wrote in and the person did not approve since, or in the page of a task or a step: it opens with
    /// words of theirs, which may be the plugin's.
    ItMayHaveWritten,
    InADocument,
}

impl Stands {
    pub fn of(kept: &Kept, plugin: &str) -> Self {
        let its = |hand: &Hand| matches!(hand, Hand::Plugin(id) | Hand::Sheet(id) if id == plugin);
        let of_a_task = kept.task_of.is_some() || kept.step_of.is_some();
        match of_a_task || kept.hands.iter().any(its) {
            true => Self::ItMayHaveWritten,
            false => Self::InADocument,
        }
    }

    /// An address the plugin may have made is seen each time: no site of it is let through.
    fn every_time(self) -> bool {
        self != Self::InADocument
    }
}

/// `always`: whether the person may let every link to that site through. One that talked with an agent never gets it, nor
/// does a link in words of the plugin.
struct Opening {
    to: Url,
    own_words: bool,
    always: bool,
}

impl Leaves for Opening {
    fn leaving(&self) -> Leaving {
        Leaving {
            to: To::browser(&self.to),
            items: Vec::new(),
            with_key: None,
        }
    }

    fn link(&self) -> Option<Link> {
        Some(Link {
            site: sites::plain(&self.to).filter(|_| self.always),
            own_words: self.own_words,
        })
    }
}

/// What the person already let through, or the address they are to see first. With `seen`, each one is: a plugin that
/// talked with an agent, or that wrote the words, may have made the address.
fn let_through(private: &Path, id: &str, to: &Url, seen: bool) -> bool {
    !seen
        && sites::plain(to).is_some_and(|site| sites::always(private, id).contains(&site))
        && !sends::holds_a_key(&To::browser(to))
}

/// What the person is shown before an address opens, or nothing where they let it through.
fn to_show(private: &Path, id: &str, (to, stands): (&Url, Stands), talks: bool) -> Option<Opening> {
    let seen = talks || stands.every_time();
    (!let_through(private, id, to, seen)).then(|| Opening {
        to: to.clone(),
        own_words: stands == Stands::InItsText,
        always: !seen,
    })
}

/// Opens an address once the person saw it whole, or at once where they let that site through. Whether it opened.
/// One that talked with an agent has each one shown, and so has one in words of the plugin, whatever they let through before.
pub fn shown_first(
    app: &tauri::AppHandle,
    record: &Installed,
    (to, stands): (Url, Stands),
    stopped: &dyn Fn() -> bool,
) -> Result<bool, Fault> {
    use tauri::Manager;
    let session = app.state::<Mutex<Session>>();
    let private = held(&session).paths.private();
    let talks = letting::allowed_now(&session, record)?;
    if let Some(opening) = to_show(&private, &record.id, (&to, stands), talks) {
        let who = crate::plugins::kept::who::who(record);
        let heard = Heard {
            tell: &|| sends::tell(app),
            stopped: &|| stopped() || letting::allowed_now(&session, record).is_err(),
        };
        let door = app.state::<Door>();
        let Answered::Let(pass) = door.out(who, true, opening, heard)? else {
            return Ok(false);
        };
        let always = pass.always();
        let Opening { to, .. } = pass.spent();
        if let Some(site) = sites::plain(&to).filter(|_| always)
            && let Err(why) = sites::keep(&private, &record.id, &site)
        {
            log::warn!("a site a plugin may always open could not be kept: {why}");
        }
    }
    crate::linking::sent_out(to.as_str())
        .map(|()| true)
        .map_err(|_| Refused::Failed.into())
}

/// What a link asks for, and whether whoever asked is still there to hear it.
pub type Follows<T> = fn(&tauri::AppHandle, &Pass, &Value, &dyn Fn() -> bool) -> Result<T, Fault>;

/// The person takes the time they need, so it holds no thread the window needs.
pub async fn at_ease<T: Send + 'static>(
    app: tauri::AppHandle,
    calls: &Calls,
    call: &str,
    (pass, args): (Pass, Value),
    follows: Follows<T>,
) -> Result<T, Fault> {
    let id = pass.id().to_owned();
    let asked = Arc::new((pass, args));
    until_free(calls, (&id, call), None, |ticket| {
        let (app, asked) = (app.clone(), Arc::clone(&asked));
        let work = tauri::async_runtime::spawn_blocking(move || {
            let (pass, args) = &*asked;
            follows(&app, pass, args, &|| ticket.stopped()).map_err(why::told_out)
        });
        async { work.await.map_err(|_| Refused::Failed)? }
    })
    .await
}

#[cfg(test)]
#[path = "opening_test.rs"]
mod tests;
