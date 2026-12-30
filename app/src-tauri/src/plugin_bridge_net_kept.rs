//! An answer in the form a plugin asked for, and what is left of a long one: the parts that follow come from here, and
//! nothing is asked of the site again.

use std::time::Instant;

use reqwest::header::CONTENT_ENCODING;
use tisty_plugin::calls::docs::Body;
use tisty_plugin::calls::files::FileContent;
use tisty_plugin::calls::network::AnswerForm;

use super::*;

/// The window takes 32 million characters, and one of these may be written as six.
const PART: usize = 5_000_000;
const LASTS: Duration = Duration::from_secs(300);
const MOST_EACH: usize = 2;
const MOST_KEPT: usize = 128 * 1024 * 1024;
/// One letter in so many that is none, and it is no text.
const FEW: usize = 100;

/// None when it does not come in that form.
pub async fn shaped(
    form: AnswerForm,
    headers: &HeaderMap,
    bytes: &[u8],
    hidden: Option<&Hidden>,
) -> Option<FileContent> {
    match form {
        AnswerForm::Text => {
            let said = read(headers, bytes).await?;
            let text = match hidden {
                Some(hidden) => hidden.out_of(said),
                None => said,
            };
            Some(FileContent::Text { text })
        }
        AnswerForm::Bytes => {
            let bytes = match hidden {
                // Nobody looks inside it, and whoever opens it would find the secret there.
                Some(_) if headers.contains_key(CONTENT_ENCODING) => return None,
                Some(hidden) => BASE64_STANDARD.encode(hidden.out_of_bytes(bytes.to_vec())),
                None => BASE64_STANDARD.encode(bytes),
            };
            Some(FileContent::Bytes { bytes })
        }
    }
}

/// Its words, by the letters the site says it is written in.
async fn read(headers: &HeaderMap, bytes: &[u8]) -> Option<String> {
    let mut again = tauri::http::Response::new(bytes.to_vec());
    if let Some(kind) = headers.get(reqwest::header::CONTENT_TYPE) {
        let to = again.headers_mut();
        to.insert(reqwest::header::CONTENT_TYPE, kind.clone());
    }
    let text = reqwest::Response::from(again).text().await.ok()?;
    let quiet = |one: char| one.is_control() && !"\t\n\r\x0c\x1b".contains(one);
    let none = |one: &char| quiet(*one) || *one == char::REPLACEMENT_CHARACTER;
    (text.chars().filter(none).count() * FEW <= text.chars().count()).then_some(text)
}

struct Long {
    id: String,
    plugin: String,
    url: Url,
    status: u16,
    headers: BTreeMap<String, String>,
    text: String,
    read: Instant,
}

#[derive(Default)]
struct Shelf(Vec<Long>);

static KEPT: Mutex<Shelf> = Mutex::new(Shelf(Vec::new()));

impl Shelf {
    fn lets_go(&mut self, now: Instant) {
        self.0.retain(|one| now.duration_since(one.read) < LASTS);
    }

    fn keep(&mut self, one: Long, now: Instant) {
        self.lets_go(now);
        while self.0.iter().filter(|it| it.plugin == one.plugin).count() >= MOST_EACH {
            self.drop_first(|it| it.plugin == one.plugin);
        }
        while !self.0.is_empty() && self.weighs() + one.text.len() > MOST_KEPT {
            self.drop_first(|_| true);
        }
        self.0.push(one);
    }

    fn weighs(&self) -> usize {
        self.0.iter().map(|one| one.text.len()).sum()
    }

    fn drop_first(&mut self, which: impl Fn(&Long) -> bool) {
        if let Some(at) = self.0.iter().position(which) {
            self.0.remove(at);
        }
    }

    /// The first part of a long text, and the rest of it kept.
    fn first(&mut self, plugin: &str, url: &Url, mut said: Fetched, now: Instant) -> Fetched {
        let text = match said.content.take() {
            Some(FileContent::Text { text }) if ends(&text) < text.len() => text,
            content => return Fetched { content, ..said },
        };
        let (id, ends) = (ulid::Ulid::generate().to_string(), ends(&text));
        said.next = Some(named(&id, ends));
        said.content = Some(FileContent::Text {
            text: text[..ends].to_owned(),
        });
        let long = Long {
            id,
            plugin: plugin.to_owned(),
            url: url.clone(),
            status: said.status,
            headers: said.headers.clone(),
            text,
            read: now,
        };
        self.keep(long, now);
        said
    }

    fn next(
        &mut self,
        plugin: &str,
        url: &Url,
        after: &str,
        now: Instant,
    ) -> Result<Fetched, Fault> {
        self.lets_go(now);
        let wrong = || Fault::invalid("after");
        let (id, from) = after.split_once('.').ok_or_else(wrong)?;
        let from: usize = from.parse().map_err(|_| wrong())?;
        let its = |one: &Long| one.id == id && one.plugin == plugin && one.url == *url;
        let at = self.0.iter().position(its).ok_or(Refused::Missing)?;
        let one = &mut self.0[at];
        let rest = one.text.get(from..).ok_or_else(wrong)?;
        let ends = ends(rest);
        let text = rest[..ends].to_owned();
        one.read = now;
        let said = Fetched {
            status: one.status,
            headers: one.headers.clone(),
            body: nothing(),
            content: Some(FileContent::Text { text }),
            next: (ends < rest.len()).then(|| named(id, from + ends)),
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

pub fn first(plugin: &str, url: &Url, said: Fetched) -> Fetched {
    shelf().first(plugin, url, said, Instant::now())
}

pub fn next(plugin: &str, url: &Url, after: &str) -> Result<Fetched, Fault> {
    shelf().next(plugin, url, after, Instant::now())
}

#[cfg(test)]
#[path = "plugin_bridge_net_kept_test.rs"]
mod tests;
