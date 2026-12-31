use std::collections::BTreeMap;

use tisty_core::Paths;
use tisty_core::event::Event;

use crate::mcp::kept::hands::my_hand;

const LOOKED: &str = "looked";

/// A retry, a subagent or a second window asking within this long hears the same news again.
const SAID_AGAIN_WITHIN: i64 = 60;

pub(in crate::mcp) type Seen = BTreeMap<String, (jiff::Timestamp, u64)>;

/// Items an earlier page already listed, each with how far the log was read when it was.
pub(in crate::mcp) type Heard = BTreeMap<String, Seen>;

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Looked {
    pub(super) seen: Seen,
    #[serde(default)]
    pub(super) at: Option<jiff::Timestamp>,
    #[serde(default)]
    pub(super) was: Option<Seen>,
    #[serde(default)]
    pub(super) was_at: Option<jiff::Timestamp>,
    #[serde(default)]
    pub(super) whole: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) heard: Heard,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) was_heard: Heard,
}

impl Looked {
    pub(super) fn saying_again(&self, now: jiff::Timestamp) -> bool {
        self.whole
            && self.was.is_some()
            && self
                .at
                .is_some_and(|at| now.as_second() - at.as_second() < SAID_AGAIN_WITHIN)
    }
}

fn looked_at(paths: &Paths) -> std::path::PathBuf {
    let named: String = my_hand()
        .unwrap_or_else(|| "unnamed".to_string())
        .chars()
        .map(
            |one| match one.is_ascii_alphanumeric() || one == '-' || one == '_' {
                true => one,
                false => '-',
            },
        )
        .take(64)
        .collect();
    paths.private().join(LOOKED).join(format!("{named}.json"))
}

pub(super) fn looked(paths: &Paths) -> Option<Looked> {
    let raw = std::fs::read(looked_at(paths)).ok()?;
    serde_json::from_slice::<Looked>(&raw).ok().or_else(|| {
        serde_json::from_slice::<Seen>(&raw)
            .ok()
            .map(|seen| Looked {
                seen,
                at: None,
                was: None,
                was_at: None,
                whole: false,
                heard: Heard::new(),
                was_heard: Heard::new(),
            })
    })
}

pub(in crate::mcp) fn looks_now(paths: &Paths, seen: &Seen, heard: Heard, whole: bool) {
    let now = jiff::Timestamp::now();
    let next = match looked(paths) {
        Some(was) if was.saying_again(now) => Looked {
            seen: seen.clone(),
            at: was.at,
            was: was.was,
            was_at: was.was_at,
            whole,
            heard,
            was_heard: was.was_heard,
        },
        Some(was) => Looked {
            seen: seen.clone(),
            at: Some(now),
            was: Some(was.seen),
            was_at: was.at,
            whole,
            heard,
            was_heard: was.heard,
        },
        None => Looked {
            seen: seen.clone(),
            at: Some(now),
            was: None,
            was_at: None,
            whole,
            heard,
            was_heard: Heard::new(),
        },
    };
    let at = looked_at(paths);
    if let Some(folder) = at.parent()
        && std::fs::create_dir_all(folder).is_ok()
        && let Ok(said) = serde_json::to_vec(&next)
    {
        let _ = tisty_core::store::write_atomic(&at, &said);
    }
}

pub(in crate::mcp) fn seen_whole(log: &[Event]) -> Seen {
    let mut seen = Seen::new();
    for one in log {
        bump(&mut seen, one);
    }
    seen
}

pub(super) fn bump(seen: &mut Seen, event: &Event) {
    let now = (event.timestamp, event.seq);
    seen.entry(event.device.0.clone())
        .and_modify(|was| *was = (*was).max(now))
        .or_insert(now);
}
