//! What is left of a long answer: the parts that follow come from here, and nothing is asked of the site again.

use std::time::Instant;

use tisty_plugin::calls::docs::Body;
use tisty_plugin::calls::files::FileContent;

use super::*;

/// The window takes 32 million characters, and one of these may be written as six.
const PART: usize = 5_000_000;
const LASTS: Duration = Duration::from_secs(300);
const MOST_EACH: usize = 2;
const MOST_KEPT: usize = 128 * 1024 * 1024;

/// What an answer was asked with, which the parts that follow are asked with too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Whose {
    plugin: String,
    url: Url,
    account: Option<String>,
    secret: Option<String>,
}

impl Whose {
    pub fn of(asked: &Asked) -> Self {
        Self {
            plugin: asked.plugin.clone(),
            url: asked.url.clone(),
            account: asked.account.as_ref().map(|one| one.name.clone()),
            secret: asked.secret.as_ref().map(|one| one.setting.clone()),
        }
    }
}

/// A part of a text, in the form it was asked for.
type Made = fn(String) -> FileContent;

struct Long {
    id: String,
    whose: Whose,
    status: u16,
    headers: BTreeMap<String, String>,
    text: String,
    made: Made,
    since: Instant,
}

#[derive(Default)]
struct Shelf(Vec<Long>);

static KEPT: Mutex<Shelf> = Mutex::new(Shelf(Vec::new()));

impl Shelf {
    fn lets_go(&mut self, now: Instant) {
        self.0.retain(|one| now.duration_since(one.since) < LASTS);
    }

    fn keep(&mut self, one: Long, now: Instant) {
        self.lets_go(now);
        let its = |it: &&Long| it.whose.plugin == one.whose.plugin;
        while self.0.iter().filter(its).count() >= MOST_EACH {
            self.drop_first(&one.whose.plugin);
        }
        self.0.push(one);
        while self.weighs(None) > MOST_KEPT
            && let Some(most) = self.fullest()
        {
            self.drop_first(&most);
        }
    }

    fn weighs(&self, plugin: Option<&str>) -> usize {
        let its = |one: &&Long| plugin.is_none_or(|plugin| one.whose.plugin == plugin);
        self.0.iter().filter(its).map(|one| one.text.len()).sum()
    }

    /// Whoever keeps the most makes room, so no plugin takes what another has with answers of its own. Of two alike, the one before.
    fn fullest(&self) -> Option<String> {
        let all = self.0.iter().rev().map(|one| &one.whose.plugin);
        all.max_by_key(|one| self.weighs(Some(one))).cloned()
    }

    fn drop_first(&mut self, plugin: &str) {
        let first = self.0.iter().position(|one| one.whose.plugin == plugin);
        if let Some(at) = first {
            self.0.remove(at);
        }
    }

    /// The first part of a long text, and the rest of it kept.
    fn first(&mut self, whose: Whose, mut said: Fetched, now: Instant) -> Fetched {
        let (text, made): (String, Made) = match said.content.take() {
            Some(FileContent::Text { text }) => (text, |text| FileContent::Text { text }),
            Some(FileContent::Markdown { text }) => (text, |text| FileContent::Markdown { text }),
            content => return Fetched { content, ..said },
        };
        if ends(&text) == text.len() {
            let content = Some(made(text));
            return Fetched { content, ..said };
        }
        let (id, ends) = (ulid::Ulid::generate().to_string(), ends(&text));
        said.next = Some(named(&id, ends));
        said.content = Some(made(text[..ends].to_owned()));
        let long = Long {
            id,
            whose,
            status: said.status,
            headers: said.headers.clone(),
            text,
            made,
            since: now,
        };
        self.keep(long, now);
        said
    }

    fn next(&mut self, whose: &Whose, after: &str, now: Instant) -> Result<Fetched, Fault> {
        self.lets_go(now);
        let wrong = || Fault::invalid("after");
        let (id, from) = after.split_once('.').ok_or_else(wrong)?;
        let from: usize = from.parse().map_err(|_| wrong())?;
        let its = |one: &Long| one.id == id && one.whose == *whose;
        let at = self.0.iter().position(its).ok_or(Refused::Missing)?;
        let one = &self.0[at];
        let rest = one.text.get(from..).ok_or_else(wrong)?;
        let ends = ends(rest);
        let text = rest[..ends].to_owned();
        let said = Fetched {
            status: one.status,
            headers: one.headers.clone(),
            body: nothing(),
            content: Some((one.made)(text)),
            next: (ends < rest.len()).then(|| named(id, from + ends)),
            veiled: 0,
        };
        if said.next.is_none() {
            self.0.remove(at);
        }
        Ok(said)
    }
}

pub fn nothing() -> Body {
    Body {
        text: String::new(),
        cut: false,
    }
}

fn named(id: &str, at: usize) -> String {
    format!("{id}.{at}")
}

/// Where its first part ends, at the end of a line when there is one.
fn ends(text: &str) -> usize {
    if text.len() <= PART {
        return text.len();
    }
    let most = text.floor_char_boundary(PART);
    text[..most].rfind('\n').map_or(most, |at| at + 1)
}

fn shelf() -> std::sync::MutexGuard<'static, Shelf> {
    KEPT.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn first(whose: Whose, said: Fetched) -> Fetched {
    let said = shelf().first(whose, said, Instant::now());
    if said.next.is_some() {
        // Nobody may ever ask for the rest, nor for another that would let go of it.
        tauri::async_runtime::spawn(async {
            tokio::time::sleep(LASTS).await;
            shelf().lets_go(Instant::now());
        });
    }
    said
}

pub fn next(whose: &Whose, after: &str) -> Result<Fetched, Fault> {
    shelf().next(whose, after, Instant::now())
}

/// All that is kept for a plugin that is removed.
pub fn forget(plugin: &str) {
    shelf().0.retain(|one| one.whose.plugin != plugin);
}

#[cfg(test)]
#[path = "plugin_bridge_net_kept_test.rs"]
mod tests;
