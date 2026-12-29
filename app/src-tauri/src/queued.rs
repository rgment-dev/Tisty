use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

use tauri::{Wry, ipc::Invoke};

use crate::surviving::caught;
use crate::unfinished::{Asked, UNFINISHED, only_reads};

// They ran one after another on the window's thread, so two writes sent unawaited still land in that order.
pub const IN_LINE: &[&str] = &[
    "add_part",
    "agent_asks",
    "agent_hooks",
    "agent_turn",
    "agents_empty",
    "archive_shape",
    "capture",
    "cloud_pause",
    "complete",
    "discard",
    "doc_address",
    "doc_adopt",
    "doc_away",
    "doc_dated",
    "doc_dress",
    "doc_drop",
    "doc_file",
    "doc_keep_compacted",
    "doc_let_go",
    "doc_lock",
    "doc_new",
    "doc_page",
    "doc_tongue",
    "doc_translate",
    "doc_unflag",
    "door_done",
    "door_heard",
    "erase",
    "fold",
    "folder_add",
    "folder_away",
    "folder_drop",
    "folder_file",
    "folder_look",
    "folder_rename",
    "folio_terms_accept",
    "give_to_agent",
    "guide",
    "hang",
    "keep_calendar",
    "keep_closing",
    "keep_history_days",
    "keep_locale",
    "keep_settings",
    "keep_shortcut",
    "keep_theme",
    "keep_translucent",
    "leave_closed",
    "list_add",
    "list_archive",
    "list_drop",
    "list_look",
    "list_rename",
    "list_unarchive",
    "move_dropped",
    "move_pending",
    "news_seen",
    "note_break",
    "note_trouble",
    "owed",
    "owner_seen",
    "patch",
    "piece_save",
    "place_raised_told",
    "plugin_answered",
    "plugin_failed",
    "plugin_linked_withdraw",
    "plugin_remove",
    "plugin_turn_off",
    "plugin_turn_on",
    "plugin_worked",
    "plugins_community",
    "read",
    "read_as",
    "relay_hand_over",
    "relay_kept",
    "relay_leave_out",
    "relay_let_in",
    "relay_send",
    "relay_turn",
    "relay_wipe_all",
    "reopen",
    "repeated_lists",
    "routines",
    "settings",
    "sign",
    "sign_name",
    "sign_the_rest",
    "signed",
    "sow_lists",
    "star_done",
    "star_due",
    "steps_said",
    "still_open",
    "task_reference_change",
    "task_reference_move",
    "task_reference_put",
    "task_reference_remove",
    "tidy_merged",
    "tip_done",
    "tip_shown",
    "tip_used",
    "tips_again",
    "torn_told",
    "undo_close",
    "unmark",
    "update_alone_due",
    "update_automatic",
    "update_candidates",
    "update_look",
    "update_source",
    "view_facts",
    "wake_asked",
    "wsl_distros",
];

// Never behind a write that waits, nor on the shared threads, which may all be waiting for the session.
pub const DRAFTS: &[&str] = &["draft_drop", "draft_edits", "draft_keep", "drafts_kept"];

// Each reads every document of AGENTS and is asked again at every change: on the shared threads a few of them
// leave none for whatever the person presses.
pub const AGENTS: &[&str] = &[
    "agent_hook_meters",
    "agent_skill_meters",
    "agents_look",
    "agents_round",
    "agents_rows",
    "agents_skill_readers",
    "agents_tisty_round",
    "agents_tisty_skills",
];

// Of those in a line, the ones that only ask or keep a trace: leaving Tisty waits for all the others. The drafts are not
// waited for here either: the page gives them two seconds, so a disk that hangs never keeps Tisty open.
const ASKS: &[&str] = &[
    "agent_hook_meters",
    "agent_skill_meters",
    "agents_rows",
    "agents_skill_readers",
    "agents_tisty_skills",
    "archive_shape",
    "note_trouble",
    "owed",
    "repeated_lists",
    "routines",
    "settings",
    "signed",
    "view_facts",
    "wsl_distros",
];

pub struct Line<T: Send + 'static>(Sender<T>);

impl<T: Send + 'static> Line<T> {
    pub fn new(name: &str, work: impl Fn(T) + Send + 'static) -> Self {
        let (hand, taken) = channel::<T>();
        let started = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                for one in taken {
                    work(one);
                }
            });
        if let Err(why) = started {
            tisty_core::witness::error(
                tisty_core::witness::channel::WINDOW,
                "the line for the window's commands could not start",
                &[("why", tisty_core::witness::Fact::Why(why.to_string()))],
            );
        }
        Self(hand)
    }

    pub fn hand(&self, one: T) -> Result<(), T> {
        self.0.send(one).map_err(|lost| lost.0)
    }
}

pub fn in_line<H>(handler: H) -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static
where
    H: Fn(Invoke<Wry>) -> bool + Send + Sync + 'static,
{
    let handler = Arc::new(handler);
    let writes = line_of("tisty-in-line", &handler);
    let drafts = line_of("tisty-drafts", &handler);
    let agents = line_of("tisty-agents", &handler);
    move |invoke: Invoke<Wry>| {
        let command = invoke.message.command();
        let line = if drafts_named(command) {
            &drafts
        } else if in_line_named(command) {
            &writes
        } else if agents_named(command) {
            &agents
        } else {
            return handler(invoke);
        };
        let asked = waited_for(command).then(|| UNFINISHED.asked());
        match line.hand((invoke, asked)) {
            Ok(()) => true,
            Err((back, _asked)) => handler(back),
        }
    }
}

fn waited_for(command: &str) -> bool {
    !ASKS.contains(&command) && !drafts_named(command)
}

fn line_of<H>(name: &str, handler: &Arc<H>) -> Line<(Invoke<Wry>, Option<Asked<'static>>)>
where
    H: Fn(Invoke<Wry>) -> bool + Send + Sync + 'static,
{
    let worker = Arc::clone(handler);
    Line::new(
        name,
        move |(invoke, asked): (Invoke<Wry>, Option<Asked>)| {
            let resolver = invoke.resolver.clone();
            let command = invoke.message.command().to_string();
            let window = invoke.message.webview_ref().label().to_string();
            let work = || match asked.is_some() {
                true => crate::refused_leaving::asked_by(&window, || worker(invoke)),
                false => only_reads(|| worker(invoke)),
            };
            match caught("in_line", work) {
                Ok(true) => {}
                Ok(false) => resolver.reject(format!("command {command} not found")),
                Err(refused) => resolver.reject(refused),
            }
        },
    )
}

pub fn in_line_named(command: &str) -> bool {
    IN_LINE.contains(&command)
}

pub fn drafts_named(command: &str) -> bool {
    DRAFTS.contains(&command)
}

pub fn agents_named(command: &str) -> bool {
    AGENTS.contains(&command)
}

#[cfg(test)]
#[path = "queued_test.rs"]
mod tests;
