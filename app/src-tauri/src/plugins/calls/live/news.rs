//! What a page is told of what it watches: only what it has not heard.

use std::io::Write;
use std::sync::{MutexGuard, PoisonError};

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tisty_plugin::calls::live::LiveKind;

use crate::plugins::kept::watches::{Heard, Print, Watch};

#[derive(Debug, Serialize, PartialEq)]
pub struct Told {
    pub kind: LiveKind,
    pub value: Value,
}

struct Weighed {
    print: Sha256,
    long: usize,
}

impl Write for Weighed {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.print.update(bytes);
        self.long += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn weighed(said: &Value) -> Weighed {
    let mut all = Weighed {
        print: Sha256::new(),
        long: 0,
    };
    // Nothing it writes to can fail, and what a value holds is always JSON.
    let _ = serde_json::to_writer(&mut all, said);
    all
}

pub(super) fn length(said: &Value) -> usize {
    weighed(said).long
}

fn print_of(said: &Value) -> Print {
    weighed(said).print.finalize().into()
}

impl Watch {
    fn told(&self) -> MutexGuard<'_, Option<Heard>> {
        self.heard.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn news(&self, mut value: Value, afresh: bool) -> Option<Told> {
        let items = value["items"].as_array().filter(|_| self.grows);
        let now = Heard {
            whole: print_of(&value),
            items: items.map(|all| all.iter().map(print_of).collect()),
        };
        let was = self.told().take().filter(|_| !afresh);
        let same = was.as_ref().is_some_and(|was| was.whole == now.whole);
        let since = was.and_then(|was| was.items).zip(now.items.as_ref());
        let fresh: Option<Vec<bool>> =
            since
                .filter(|(was, now)| was.len() <= now.len())
                .map(|(was, now)| {
                    let each = now.iter().enumerate();
                    each.map(|(nth, one)| was.get(nth) != Some(one)).collect()
                });
        *self.told() = Some(now);
        if same {
            return None;
        }
        let Some(fresh) = fresh else {
            return Some(Told {
                kind: LiveKind::Whole,
                value,
            });
        };
        if let Some(items) = value["items"].as_array_mut() {
            let mut nth = fresh.into_iter();
            items.retain(|_| nth.next().unwrap_or(true));
        }
        Some(Told {
            kind: LiveKind::More,
            value,
        })
    }
}

#[cfg(test)]
#[path = "news_test.rs"]
mod tests;
