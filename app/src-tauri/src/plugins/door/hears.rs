use tisty_plugin::bridge::{PRIVATE, holds};
use tisty_plugin::manifest::Reach;
use tisty_plugin::permission::{EVENTS, told_by};
use tisty_plugin::record::Installed;

pub(crate) const HEAR: &str = "events.hear";

// To hear that something changed, and nothing else of it, would still tell when the person writes.
fn hearable(record: &Installed, kind: &str) -> bool {
    EVENTS.contains(&kind) || (record.speaks_next() && told_by(kind).is_some())
}

fn may_read(record: &Installed, kind: &str) -> bool {
    if let Some(door) = told_by(kind).and_then(tisty_plugin::family::door) {
        return door.any.is_empty() || door.any.iter().any(|one| holds(record, one));
    }
    let reads: &[&str] = match kind {
        "tasks" => &["tasks.read"],
        "docs" => &["docs.read", PRIVATE],
        "links" => &["links.read"],
        _ => &[
            "tasks.read",
            "docs.read",
            PRIVATE,
            "links.read",
            "agents.read",
            "sync.read",
        ],
    };
    reads.iter().any(|one| holds(record, one))
}

pub(crate) fn heard(record: &Installed) -> Vec<String> {
    let mut kinds: Vec<String> = record
        .granted
        .iter()
        .filter(|grant| grant.id == HEAR && record.within_ceiling(grant))
        .filter_map(|grant| match &grant.reach {
            Reach::Event(kind) if hearable(record, kind) && may_read(record, kind) => {
                Some(kind.clone())
            }
            _ => None,
        })
        .collect();
    kinds.sort();
    kinds.dedup();
    kinds
}
