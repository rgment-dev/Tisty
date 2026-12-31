use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tisty_plugin::calls::Refused;

use crate::plugins::kept::from_window::only;
use crate::to_window::ToWindow;
use crate::{Answer, Refusal};

#[path = "plugin_sends_keys.rs"]
mod keys;
#[path = "plugin_sends_seen.rs"]
mod seen;

use seen::{KEYS_NAMED, Kind, Piece, Seen};

const ASKED_IN: &str = "main";
const GLANCE: Duration = Duration::from_millis(100);
const BEGINS: usize = 80;
pub const MOST_AT_ONCE: usize = 100 * 1024 * 1024;
const MOST_ITEMS: usize = 1000;
const LONGEST_NAME: usize = 4 * 1024;
const LONGEST_ADDRESS: usize = 64 * 1024;
/// So many noes in a row say it all: past them the plugin asks for nothing more until Tisty opens again.
pub const NOES_IN_A_ROW: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum To {
    /// Made by `To::site`. `from` is the site that sent it there, when it is not the one the plugin named.
    Site {
        host: String,
        address: String,
        verb: String,
        from: Option<String>,
    },
    /// Made by `To::browser`.
    Browser {
        host: String,
        address: String,
    },
    /// `with`: the program that would run it here.
    Script {
        name: String,
        with: String,
        seconds: u64,
        #[serde(flatten)]
        works: Works,
    },
    Folder {
        at: String,
    },
}

/// Where a script works, when it is not an empty folder of Tisty's, whether its plugin reads what it writes and what it is given.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Works {
    pub at: Option<String>,
    /// Where that leads, when a link is on the way.
    pub leads: Option<String>,
    pub distro: Option<String>,
    /// Whom it runs as in there, which may be root.
    pub user: Option<String>,
    pub output: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub vars: BTreeMap<String, String>,
}

impl To {
    /// The site is read from the very address that is reached, so the title cannot name another.
    pub fn site(address: &url::Url, verb: &str, from: Option<&str>) -> Self {
        Self::Site {
            host: host_of(address),
            address: address.to_string(),
            verb: verb.to_owned(),
            from: from.map(str::to_owned),
        }
    }

    pub fn browser(address: &url::Url) -> Self {
        Self::Browser {
            host: host_of(address),
            address: address.to_string(),
        }
    }

    fn longest(&self) -> usize {
        match self {
            Self::Site { address, .. } | Self::Browser { address, .. } => address.len(),
            Self::Script {
                name, with, works, ..
            } => {
                let at = [&works.at, &works.leads].into_iter().flatten();
                at.map(String::len)
                    .fold(name.len().max(with.len()), usize::max)
            }
            Self::Folder { at } => at.len(),
        }
    }

    // A key may travel in the address itself, written in a way no detector reads.
    fn decoded(&self) -> Vec<String> {
        let (Self::Site { address, .. } | Self::Browser { address, .. }) = self else {
            return Vec::new();
        };
        let once = percent(address);
        let twice = percent(&once);
        [address.clone(), once, twice]
            .iter()
            .flat_map(|one| {
                [
                    one.replace(['?', '&', '#'], "\n"),
                    one.replace(['?', '&', '#', '/'], "\n"),
                ]
            })
            .collect()
    }
}

// Empty for what has no site, such as a mail to write.
fn host_of(address: &url::Url) -> String {
    address.host_str().unwrap_or_default().to_owned()
}

fn percent(said: &str) -> String {
    percent_encoding::percent_decode_str(said)
        .decode_utf8_lossy()
        .into_owned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum What {
    File,
    Text,
    Headers,
    /// The name that goes with a key of the person's: the plugin writes it.
    User,
    Script,
    /// What a script reads from its standard input.
    #[cfg(tisty_flag = "plugin_api_next")]
    Input,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub what: What,
    pub name: String,
    pub bytes: Arc<[u8]>,
}

#[derive(Debug, Clone)]
pub struct Leaving {
    pub to: To,
    pub items: Vec<Item>,
    /// The setting whose secret goes along, by the name the person knows it by.
    pub with_key: Option<String>,
}

impl Leaving {
    fn fits(&self) -> bool {
        let weighs: usize = self.items.iter().map(|one| one.bytes.len()).sum();
        weighs <= MOST_AT_ONCE
            && self.items.len() <= MOST_ITEMS
            && self.items.iter().all(|one| one.name.len() <= LONGEST_NAME)
            && self.to.longest() <= LONGEST_ADDRESS
    }
}

/// What a plugin would send. It says of itself everything that leaves with it, so what is shown is what goes.
pub trait Leaves {
    fn leaving(&self) -> Leaving;

    /// The link the person pressed, if this only opens one: a no to it is about that link, and tires nobody of the plugin.
    fn link(&self) -> Option<Link> {
        None
    }
}

#[derive(Debug, Clone, Default)]
pub struct Link {
    /// The site the person may let it open from now on.
    pub site: Option<String>,
    /// It is in words the plugin gave, and in no document.
    pub own_words: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Word {
    No,
    Yes,
    /// Taken as a yes where no site was offered.
    Always,
}

/// The person let this very thing out, once. Only this door makes one.
#[derive(Debug)]
pub struct Yes<T>(T, Word);

impl<T> Yes<T> {
    pub fn always(&self) -> bool {
        self.1 == Word::Always
    }

    pub fn spent(self) -> T {
        self.0
    }
}

#[derive(Debug)]
pub enum Answered<T> {
    Let(Yes<T>),
    Declined,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Who {
    pub id: String,
    pub name: String,
    /// Where it came from, in the words the window already takes it in.
    pub provenance: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemShown {
    what: What,
    name: String,
    weighs: usize,
    kind: Kind,
    label: Option<&'static str>,
    misnamed: bool,
    lines: usize,
    begins: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyShown {
    /// The item that holds it, or none when it is in the address.
    item: Option<usize>,
    line: Option<usize>,
    named: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub(crate) ticket: String,
    plugin: Who,
    withdrawn: bool,
    to: To,
    items: Vec<ItemShown>,
    /// The first ones, with how many more there are.
    keys: Vec<KeyShown>,
    keys_more: usize,
    with_key: Option<String>,
    /// Whether it opens a link the person pressed, and the site they may let through from now on.
    link: bool,
    own_words: bool,
    site: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Waiting,
    /// The call that asked ended, and only the person closes what it left up.
    Withdrawn,
    Said(Word),
}

struct Asked {
    shown: Shown,
    held: Arc<Vec<Seen>>,
    stage: Stage,
}

#[derive(Default)]
struct Kept {
    asked: Option<Asked>,
    /// One is being gone through, to be asked next: no other is read meanwhile.
    preparing: bool,
    noes: BTreeMap<String, usize>,
}

impl Kept {
    fn enough(&self, plugin: &str) -> bool {
        self.noes.get(plugin).copied().unwrap_or(0) >= NOES_IN_A_ROW
    }

    fn of(&mut self, ticket: &str) -> Option<&mut Asked> {
        self.asked.as_mut().filter(|one| one.shown.ticket == ticket)
    }
}

#[derive(Clone, Copy)]
pub struct Heard<'a> {
    /// The question came up, changed or went: whoever draws it reads it again.
    pub tell: &'a dyn Fn(),
    pub stopped: &'a dyn Fn() -> bool,
}

struct Preparing<'a>(&'a Door);

impl Drop for Preparing<'_> {
    fn drop(&mut self) {
        self.0.kept().preparing = false;
    }
}

/// The one door for what a plugin that talked with an agent sends off this computer.
#[derive(Default)]
pub struct Door {
    kept: Mutex<Kept>,
    said: Condvar,
}

impl Door {
    /// `talked`: whether the plugin ever talked with an agent. One that never did goes by its own permissions, unasked.
    pub fn out<T: Leaves>(
        &self,
        who: Who,
        talked: bool,
        what: T,
        heard: Heard<'_>,
    ) -> Result<Answered<T>, Refused> {
        if !talked {
            return Ok(Answered::Let(Yes(what, Word::Yes)));
        }
        let link = what.link();
        let preparing = {
            let mut kept = self.kept();
            if link.is_none() && kept.enough(&who.id) {
                return Ok(Answered::Declined);
            }
            if kept.asked.is_some() || kept.preparing {
                return Err(Refused::Busy);
            }
            kept.preparing = true;
            Preparing(self)
        };
        let leaving = what.leaving();
        if !leaving.fits() {
            return Err(Refused::TooBig);
        }
        let asked = asked(who, leaving, link);
        let ticket = asked.shown.ticket.clone();
        if (heard.stopped)() {
            return Err(Refused::Cancelled);
        }
        self.kept().asked = Some(asked);
        drop(preparing);
        (heard.tell)();
        match self.waited(&ticket, heard)? {
            Word::No => Ok(Answered::Declined),
            word => Ok(Answered::Let(Yes(what, word))),
        }
    }

    pub fn now(&self) -> Option<Shown> {
        self.kept()
            .asked
            .as_ref()
            .filter(|one| !matches!(one.stage, Stage::Said(_)))
            .map(|one| one.shown.clone())
    }

    /// Whether it still counted. Closing one that was withdrawn is a no as well: asking and taking it back over and
    /// over would otherwise never tire the plugin.
    pub fn answer(&self, ticket: &str, word: Word) -> bool {
        let mut kept = self.kept();
        let Some(asked) = kept.of(ticket) else {
            return false;
        };
        let plugin = asked.shown.plugin.id.clone();
        let link = asked.shown.link;
        let word = match word {
            Word::Always if asked.shown.site.is_none() => Word::Yes,
            word => word,
        };
        let counted = match asked.stage {
            Stage::Waiting => {
                asked.stage = Stage::Said(word);
                true
            }
            Stage::Withdrawn if word == Word::No => {
                kept.asked = None;
                true
            }
            Stage::Withdrawn | Stage::Said(_) => false,
        };
        if counted && !link {
            match word {
                Word::Yes | Word::Always => drop(kept.noes.remove(&plugin)),
                Word::No => *kept.noes.entry(plugin).or_default() += 1,
            }
        }
        drop(kept);
        self.said.notify_all();
        counted
    }

    fn held(&self, ticket: &str) -> Option<Arc<Vec<Seen>>> {
        self.kept().of(ticket).map(|one| Arc::clone(&one.held))
    }

    fn waited(&self, ticket: &str, heard: Heard<'_>) -> Result<Word, Refused> {
        let mut kept = self.kept();
        loop {
            // Asked without the lock: whoever says it may be looking at the question too.
            drop(kept);
            let stopped = (heard.stopped)();
            kept = self.kept();
            let Some(asked) = kept.of(ticket) else {
                return Err(Refused::Cancelled);
            };
            if let Stage::Said(word) = asked.stage {
                kept.asked = None;
                drop(kept);
                (heard.tell)();
                return match stopped {
                    true => Err(Refused::Cancelled),
                    false => Ok(word),
                };
            }
            if stopped {
                asked.stage = Stage::Withdrawn;
                asked.shown.withdrawn = true;
                asked.shown.items.clear();
                asked.shown.keys.clear();
                asked.shown.keys_more = 0;
                asked.held = Arc::default();
                drop(kept);
                (heard.tell)();
                return Err(Refused::Cancelled);
            }
            kept = self
                .said
                .wait_timeout(kept, GLANCE)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn asked(who: Who, leaving: Leaving, link: Option<Link>) -> Asked {
    let Leaving {
        to,
        items,
        with_key,
    } = leaving;
    let mut keys: Vec<KeyShown> = to
        .decoded()
        .iter()
        .find_map(|one| keys::told(one.as_bytes()).keys.into_values().next())
        .map(|named| KeyShown {
            item: None,
            line: None,
            named,
        })
        .into_iter()
        .collect();
    let mut in_all = keys.len();
    let mut shown = Vec::with_capacity(items.len());
    let mut held = Vec::with_capacity(items.len());
    for (n, Item { what, name, bytes }) in items.into_iter().enumerate() {
        let seen = match what {
            What::File => Seen::of(&name, bytes),
            _ => Seen::words(bytes),
        };
        let in_its_name = keys::told(name.as_bytes()).keys.into_values().next();
        in_all += seen.keys_in_all + usize::from(in_its_name.is_some());
        keys.extend(in_its_name.map(|named| KeyShown {
            item: Some(n),
            line: None,
            named,
        }));
        keys.extend(seen.keys.iter().map(|one| KeyShown {
            item: Some(n),
            line: one.line,
            named: one.named.clone(),
        }));
        keys.truncate(KEYS_NAMED);
        shown.push(ItemShown {
            what,
            name,
            weighs: seen.weighs(),
            kind: seen.kind,
            label: seen.label,
            misnamed: what == What::File && seen.misnamed,
            lines: seen.lines,
            begins: seen.begins(BEGINS),
        });
        held.push(match what {
            What::Script => seen.bare(),
            _ => seen,
        });
    }
    Asked {
        shown: Shown {
            ticket: ulid::Ulid::generate().to_string(),
            plugin: who,
            withdrawn: false,
            to,
            items: shown,
            keys_more: in_all - keys.len(),
            // What looks like a key is shown every time, wherever it goes.
            site: match keys.is_empty() {
                true => link.as_ref().and_then(|one| one.site.clone()),
                false => None,
            },
            keys,
            with_key,
            link: link.is_some(),
            own_words: link.is_some_and(|one| one.own_words),
        },
        held: Arc::new(held),
        stage: Stage::Waiting,
    }
}

/// The question is the main window's, brought to the front: the page that asked may live in another.
pub fn tell(app: &tauri::AppHandle) {
    use tauri::Manager;
    let _ = ToWindow::PluginSend.to(app, ASKED_IN);
    let waits = app.state::<Door>().now().is_some_and(|one| !one.withdrawn);
    if let Some(window) = app.get_webview_window(ASKED_IN).filter(|_| waits) {
        crate::viewing::fronted(&window);
    }
}

pub fn holds_a_key(to: &To) -> bool {
    to.decoded()
        .iter()
        .any(|one| !keys::told(one.as_bytes()).keys.is_empty())
}

fn gone() -> Refusal {
    Refusal::of("gone")
}

#[tauri::command]
pub fn plugin_send(
    window: tauri::WebviewWindow,
    door: tauri::State<'_, Door>,
) -> Answer<Option<Shown>> {
    only(&window, ASKED_IN)?;
    Ok(door.now())
}

#[tauri::command]
pub fn plugin_send_answer(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    door: tauri::State<'_, Door>,
    ticket: String,
    word: Word,
) -> Answer<()> {
    only(&window, ASKED_IN)?;
    let counted = door.answer(&ticket, word);
    // Counted or not, what the window shows is no longer what stands.
    tell(&app);
    counted.then_some(()).ok_or_else(gone)
}

#[tauri::command(async)]
pub fn plugin_send_piece(
    window: tauri::WebviewWindow,
    door: tauri::State<'_, Door>,
    ticket: String,
    item: usize,
    page: usize,
) -> Answer<Piece> {
    only(&window, ASKED_IN)?;
    let held = door.held(&ticket).ok_or_else(gone)?;
    held.get(item)
        .and_then(|one| one.piece(page))
        .ok_or_else(gone)
}

/// The page where a line begins, or the next one past `after` that holds those words.
#[tauri::command(async)]
pub fn plugin_send_find(
    window: tauri::WebviewWindow,
    door: tauri::State<'_, Door>,
    ticket: String,
    item: usize,
    line: Option<usize>,
    words: Option<String>,
    after: Option<usize>,
) -> Answer<Option<usize>> {
    only(&window, ASKED_IN)?;
    let held = door.held(&ticket).ok_or_else(gone)?;
    let one = held.get(item).ok_or_else(gone)?;
    Ok(match (line, words) {
        (Some(line), _) => Some(one.page_of(line)),
        (None, Some(words)) => one.found(&words, after),
        (None, None) => None,
    })
}

#[tauri::command(async)]
pub fn plugin_send_picture(
    window: tauri::WebviewWindow,
    door: tauri::State<'_, Door>,
    ticket: String,
    item: usize,
) -> Answer<Option<String>> {
    only(&window, ASKED_IN)?;
    let held = door.held(&ticket).ok_or_else(gone)?;
    Ok(held.get(item).ok_or_else(gone)?.picture())
}

#[cfg(test)]
#[path = "plugin_sends_test.rs"]
mod tests;
