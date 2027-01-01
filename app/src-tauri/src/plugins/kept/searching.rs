//! Looks for words among what a plugin may read, for whoever works out what that is.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;
use tisty_core::api::documents::docs::{Corpus, SAID_AT_MOST, cut_around};
use tisty_core::api::links::search::{Asked as Query, Listed, Order, search};
use tisty_core::api::tasks::view::{Scope, mentioned_where};
use tisty_core::{State, TaskId};
use tisty_plugin::bridge::Method;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::calls::docs::DocAbove;
use tisty_plugin::calls::docs::DocCard;
use tisty_plugin::calls::search::{DocFound, TaskFound};
use tisty_plugin::calls::tasks::TaskCard;
use tisty_plugin::calls::{Partly, Refused, json};

// Enough to search as someone types, far too few to learn anything by timing one call after another.
const MOST_AT_A_TIME: usize = 20;
const A_WHILE: Duration = Duration::from_secs(10);
// The words of the last plugin that searched, so one searching as someone types reads each file once.
const ROOM: usize = 16 * 1024 * 1024;

pub const fn paced(method: Method) -> bool {
    matches!(
        method,
        Method::TasksSearch | Method::DocsSearch | Method::DocsListBlocks
    )
}

const fn kind(method: Method) -> &'static str {
    match method {
        Method::DocsListBlocks => "docs.listBlocks",
        _ => method.permission(),
    }
}

#[derive(Debug)]
pub struct Asked {
    pub plugin: String,
    pub method: Method,
    pub query: String,
    pub most: usize,
    // Holds what the plugin may read and nothing else, so what it may not cannot change the answer nor its time.
    pub readable: State,
    pub cards: Cards,
    /// The document each is a page of, by its file. Only the next minor is told of it.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub above: BTreeMap<String, DocAbove>,
}

#[derive(Debug)]
pub enum Cards {
    Tasks(BTreeMap<TaskId, TaskCard>),
    Docs(BTreeMap<String, DocCard>),
}

pub fn found(asked: &Asked, docs: &Path, stopped: &dyn Fn() -> bool) -> Result<Value, Refused> {
    let Asked {
        plugin,
        method,
        query,
        most,
        readable,
        cards,
        ..
    } = asked;
    let files: BTreeSet<String> = readable
        .docs
        .values()
        .map(|kept| kept.file.clone())
        .collect();
    let mut corpus = words_of(plugin, *method);
    let mut pages = Listed {
        root: docs,
        corpus: &mut corpus,
        files: &files,
        stopped,
    };
    let papers = *method == Method::DocsSearch;
    let sought = search(
        readable,
        &mut pages,
        &Query {
            query,
            scope: Scope::Either,
            // Tasks come as the window orders them; documents by how well they match, as few of them are told,
            // and never one that holds only some of the words, as nothing here would say so.
            order: match papers {
                true => Order::Whole,
                false => Order::Window,
            },
            papers_most: if papers { most + 1 } else { 0 },
            task_readable: &|_| true,
            doc_readable: &|_| papers,
        },
    );
    let terms = tisty_core::text::terms(query);
    let told = |line: String| (!line.is_empty()).then(|| cut_around(line, &terms, SAID_AT_MOST));
    let said = match cards {
        Cards::Docs(cards) => json(&first(*most, sought.papers.into_iter(), |one| DocFound {
            card: cards[&one.id].clone(),
            #[cfg(tisty_flag = "plugin_api_next")]
            above: asked.above.get(&one.id).cloned(),
            line: told(one.line),
        })),
        Cards::Tasks(cards) => json(&first(*most, sought.tasks.iter(), |task| TaskFound {
            card: cards[&task.id].clone(),
            line: sought
                .lined
                .get(&task.id)
                .cloned()
                .or_else(|| mentioned_where(task, query).map(|(_, line)| line))
                .and_then(told),
        })),
    };
    keep_words(plugin, *method, corpus);
    said
}

pub fn first<A, T>(most: usize, all: impl Iterator<Item = A>, hit: impl Fn(A) -> T) -> Partly<T> {
    let mut all = all;
    let items = all.by_ref().take(most).map(hit).collect();
    Partly {
        items,
        more: all.next().is_some(),
    }
}

type Words = BTreeMap<&'static str, (String, Corpus)>;

static WORDS: Mutex<Words> = Mutex::new(BTreeMap::new());

// Taken out while a search runs, so no plugin waits for another's.
fn words_of(plugin: &str, method: Method) -> Corpus {
    let mut kept = WORDS.lock().unwrap_or_else(PoisonError::into_inner);
    match kept.remove(method.permission()) {
        Some((whose, words)) if whose == plugin => words,
        _ => Corpus::holding(ROOM),
    }
}

fn keep_words(plugin: &str, method: Method, words: Corpus) {
    let mut kept = WORDS.lock().unwrap_or_else(PoisonError::into_inner);
    kept.insert(method.permission(), (plugin.to_owned(), words));
}

#[derive(Default)]
struct Pace {
    begun: VecDeque<Instant>,
    running: bool,
}

type Paces = BTreeMap<(String, &'static str), Pace>;

static PACES: Mutex<Paces> = Mutex::new(BTreeMap::new());

/// A plugin's place to search, one at a time for each kind of search, given back however it ends.
#[derive(Debug)]
pub struct Turn((String, &'static str));

pub fn turn(plugin: &str, method: Method, now: Instant) -> Result<Turn, Refused> {
    let key = (plugin.to_owned(), kind(method));
    let mut paces = PACES.lock().unwrap_or_else(PoisonError::into_inner);
    let pace = paces.entry(key.clone()).or_default();
    pace.begun
        .retain(|at| now.saturating_duration_since(*at) < A_WHILE);
    if pace.running || pace.begun.len() >= MOST_AT_A_TIME {
        return Err(Refused::Busy);
    }
    pace.begun.push_back(now);
    pace.running = true;
    Ok(Turn(key))
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut paces = PACES.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(pace) = paces.get_mut(&self.0) {
            pace.running = false;
        }
    }
}

#[cfg(test)]
#[path = "searching_test.rs"]
mod tests;
