use tisty_core::model::Task;

use super::{
    CLOSED_RECORDS_WHEN_FINISHED, DIGEST_IN_INDEX, LINKED_AT_LEAST, LINKED_SHOWN,
    OPEN_RECORDS_AT_LEAST, OPEN_RECORDS_SHOWN, OPEN_STEPS_AT_LEAST, OPEN_STEPS_SHOWN,
    PART_KEYS_NARROW, PART_KEYS_SHOWN, PART_STATE_NARROW, PART_STATE_UP_TO,
};
use crate::mcp::tasks::reference_reading::Most;
use crate::mcp::tasks::task_reading::{self, ASKED_AT_MOST};

#[derive(Clone, Copy)]
pub(super) struct Shown {
    pub(super) done: bool,
    pub(super) discarded: bool,
    pub(super) closed_records: usize,
    pub(super) linked: usize,
    pub(super) referred: Most,
    pub(super) open_steps: usize,
    pub(super) open_records: usize,
    pub(super) open_parts: usize,
    pub(super) closed_parts: bool,
    pub(super) every_step: bool,
    pub(super) latest_note: bool,
    pub(super) digest_up_to: usize,
    pub(super) why: bool,
    pub(super) part_next: bool,
    pub(super) part_state_up_to: usize,
    // The budget of a full read, so what it leaves out says how to bring more; none on an index.
    pub(super) budget: Option<usize>,
    // The key notes of its parts the mother names, before the rest are counted.
    pub(super) part_keys: usize,
}

pub(super) const EVERYTHING: Shown = Shown {
    done: true,
    discarded: true,
    closed_records: usize::MAX,
    linked: usize::MAX,
    referred: Most::EVERY,
    open_steps: usize::MAX,
    open_records: usize::MAX,
    open_parts: usize::MAX,
    closed_parts: true,
    every_step: true,
    latest_note: true,
    digest_up_to: task_reading::DIGEST_SHOWN_UP_TO,
    why: true,
    part_next: true,
    part_state_up_to: PART_STATE_UP_TO,
    budget: None,
    part_keys: usize::MAX,
};

// Where what a read leaves out is listed: the full read on an index, more `chars` on a full one.
pub(super) fn listed_by(shown: Shown, them: &str) -> String {
    match shown.budget {
        None => format!("`full: true` lists {them}"),
        Some(at) if at < ASKED_AT_MOST => {
            format!("`full: true` with `chars` up to {ASKED_AT_MOST} lists more")
        }
        Some(_) => "past what one read holds".into(),
    }
}

// What the index can do without goes first, one arm at a time: what its own words already say, then
// what is finished, and last what is still open.
pub(super) fn narrower(shown: Shown) -> Option<Shown> {
    match shown {
        Shown { referred, .. } if referred.in_words > 0 => Some(Shown {
            referred: Most {
                in_words: 0,
                ..referred
            },
            ..shown
        }),
        Shown { done: true, .. } => Some(Shown {
            done: false,
            ..shown
        }),
        Shown {
            discarded: true, ..
        } => Some(Shown {
            discarded: false,
            ..shown
        }),
        Shown { closed_records, .. } if closed_records > 0 => Some(Shown {
            closed_records: 0,
            ..shown
        }),
        Shown {
            latest_note: true, ..
        } => Some(Shown {
            latest_note: false,
            ..shown
        }),
        Shown { digest_up_to, .. } if digest_up_to > DIGEST_IN_INDEX => Some(Shown {
            digest_up_to: DIGEST_IN_INDEX,
            ..shown
        }),
        Shown { linked, .. } if linked > LINKED_AT_LEAST => Some(Shown {
            linked: LINKED_AT_LEAST,
            ..shown
        }),
        Shown { referred, .. } if referred.put > 0 => Some(Shown {
            referred: Most { put: 0, ..referred },
            ..shown
        }),
        Shown {
            part_next: true, ..
        } => Some(Shown {
            part_next: false,
            ..shown
        }),
        Shown {
            part_state_up_to, ..
        } if part_state_up_to > PART_STATE_NARROW => Some(Shown {
            part_state_up_to: PART_STATE_NARROW,
            ..shown
        }),
        Shown {
            part_state_up_to, ..
        } if part_state_up_to > 0 => Some(Shown {
            part_state_up_to: 0,
            ..shown
        }),
        // The key notes of its parts go narrower before the quiet parts do.
        Shown { part_keys, .. } if part_keys > PART_KEYS_NARROW => Some(Shown {
            part_keys: PART_KEYS_NARROW,
            ..shown
        }),
        Shown { part_keys, .. } if part_keys > 0 => Some(Shown {
            part_keys: 0,
            ..shown
        }),
        Shown { open_parts, .. } if open_parts > 0 => Some(Shown {
            open_parts: open_parts.min(OPEN_STEPS_SHOWN).saturating_sub(5),
            ..shown
        }),
        Shown { open_steps, .. } if open_steps > OPEN_STEPS_AT_LEAST => Some(Shown {
            open_steps: open_steps
                .min(OPEN_STEPS_SHOWN)
                .saturating_sub(5)
                .max(OPEN_STEPS_AT_LEAST),
            ..shown
        }),
        Shown { open_records, .. } if open_records > OPEN_RECORDS_AT_LEAST => Some(Shown {
            open_records: open_records
                .min(OPEN_RECORDS_SHOWN)
                .saturating_sub(5)
                .max(OPEN_RECORDS_AT_LEAST),
            ..shown
        }),
        _ => None,
    }
}

pub(super) fn index_shown(task: &Task) -> Shown {
    let finished = !task.is_open();
    Shown {
        open_steps: OPEN_STEPS_SHOWN,
        open_records: OPEN_RECORDS_SHOWN,
        open_parts: OPEN_STEPS_SHOWN,
        closed_parts: finished,
        every_step: false,
        closed_records: match finished {
            true => CLOSED_RECORDS_WHEN_FINISHED,
            false => usize::MAX,
        },
        linked: LINKED_SHOWN,
        referred: Most::INDEX,
        why: false,
        part_keys: PART_KEYS_SHOWN,
        ..EVERYTHING
    }
}
