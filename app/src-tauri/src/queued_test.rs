use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use super::{AGENTS, DRAFTS, IN_LINE, Line, agents_named, drafts_named, in_line_named};

// Once let go, the line ends when its last write does, so nothing here waits by the clock.
fn landed(work: impl Fn(u32, &Sender<u32>) + Send + 'static, writes: u32) -> Vec<u32> {
    let (tell, told) = channel();
    let line = Line::new("tisty-test", move |one: u32| work(one, &tell));
    for one in 0..writes {
        line.hand(one).unwrap();
    }
    drop(line);
    told.iter().collect()
}

#[test]
fn two_writes_sent_without_waiting_land_in_the_order_they_were_sent() {
    let slow_first = |one: u32, tell: &Sender<u32>| {
        if one == 0 {
            std::thread::sleep(Duration::from_millis(60));
        }
        tell.send(one).unwrap();
    };

    assert_eq!(landed(slow_first, 2), vec![0, 1]);
}

#[test]
fn a_long_run_of_writes_keeps_its_order() {
    let uneven = |one: u32, tell: &Sender<u32>| {
        std::thread::sleep(Duration::from_micros(u64::from(one % 7) * 100));
        tell.send(one).unwrap();
    };

    assert_eq!(landed(uneven, 200), (0..200).collect::<Vec<_>>());
}

#[test]
fn a_write_that_breaks_leaves_the_line_to_the_next_one() {
    let breaks = |one: u32, tell: &Sender<u32>| {
        let _ = crate::surviving::caught("in_line", || {
            assert_ne!(one, 1, "the second write breaks");
            tell.send(one).unwrap();
        });
    };

    assert_eq!(landed(breaks, 3), vec![0, 2]);
}

#[test]
fn leaving_waits_for_everything_in_line_but_what_only_asks() {
    for asks in super::ASKS {
        assert!(in_line_named(asks) || agents_named(asks), "{asks}");
        assert!(!super::waited_for(asks), "{asks}");
    }
    for write in [
        "capture",
        "complete",
        "patch",
        "keep_settings",
        "agents_round",
    ] {
        assert!(super::waited_for(write), "{write}");
    }
}

#[test]
fn a_draft_the_disk_never_takes_does_not_keep_tisty_open() {
    for draft in super::DRAFTS {
        assert!(!super::waited_for(draft), "{draft}");
    }
}

#[test]
fn the_writes_a_tick_makes_go_in_line_and_the_reads_that_never_waited_do_not() {
    for write in [
        "complete",
        "owed",
        "patch",
        "capture",
        "discard",
        "reopen",
        "steps_said",
        "keep_locale",
        "keep_shortcut",
        "plugin_answered",
        "plugin_failed",
        "plugin_turn_off",
        "plugin_turn_on",
    ] {
        assert!(in_line_named(write), "{write}");
    }
    for apart in [
        "snapshot",
        "doc_write",
        "docs",
        "menu_pasted",
        "plugin_places",
        "officials_went",
    ] {
        assert!(!in_line_named(apart), "{apart}");
    }
}

#[test]
fn every_command_in_line_is_one_the_window_can_call_and_none_is_named_twice() {
    let handled = include_str!("handlers.rs");
    let lines = [IN_LINE, DRAFTS, AGENTS].concat();
    for one in &lines {
        let handled_here = [",", "\n"]
            .iter()
            .any(|after| handled.contains(&format!("::{one}{after}")));
        assert!(handled_here, "{one} is not handled");
    }
    let mut named = lines.clone();
    named.sort_unstable();
    named.dedup();
    assert_eq!(named.len(), lines.len());
}

// The threads the other commands share may all be waiting for the session, and a draft is what outlives that.
#[test]
fn every_command_of_a_draft_goes_in_a_line_of_its_own_and_runs_there() {
    let drafting = include_str!("answers/drafting.rs");
    let commands: Vec<_> = drafting
        .split("#[tauri::command")
        .skip(1)
        .map(|one| {
            let (_, named) = one.split_once("pub fn ").unwrap();
            (one, named.split_once('(').unwrap().0)
        })
        .collect();

    assert_eq!(commands.len(), DRAFTS.len());
    for (written, named) in commands {
        assert!(drafts_named(named) && !in_line_named(named), "{named}");
        assert!(
            written.starts_with(']'),
            "{named} would leave its line for a shared thread"
        );
    }
}

// Four of them at once took every shared thread, and turning a plugin off waited 48 s for one to be free.
#[test]
fn what_reads_every_document_of_the_agents_never_takes_a_shared_thread() {
    let mut all = Vec::new();
    sources(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut all,
    );
    for one in AGENTS {
        let plain = format!("\n#[tauri::command]\npub fn {one}(");
        assert!(
            all.iter().any(|source| source.contains(&plain)),
            "{one} would leave its line for a shared thread"
        );
        assert!(!in_line_named(one) && !drafts_named(one), "{one}");
    }
}

// What the window's thread answers itself, and why it may: nothing here waits for the session.
const ON_THE_WINDOW: &[(&str, &[&str])] = &[
    (
        "what the program carries or works out, with no lock and no disk",
        &[
            "families",
            "help_page",
            "help_pages",
            "help_reference_here",
            "icons",
            "licences",
            "notices",
            "places_rules",
            "plugins_run",
            "roomy",
            "spelled",
        ],
    ),
    (
        "a lock of its own, held only to read or note one thing in memory",
        &[
            "admitting_uninvite",
            "cloud_connect_cancel",
            "finishing_answered",
            "piece_answers",
            "ics_waiting",
            "kept_for_the_end",
            "let_go",
            "link_question_answered",
            "link_question_standing",
            "material_laid",
            "news",
            "parted",
            "parting_stays",
            "plugin_cancel",
            "plugin_captured",
            "plugin_forget",
            "plugin_items",
            "plugin_items_forget",
            "plugin_items_unlabel",
            "plugin_placed_page_gone",
            "plugin_round",
            "plugin_round_held",
            "plugin_run_stop",
            "plugin_runs",
            "plugin_send",
            "plugin_send_answer",
            "plugins_hear",
            "quick_asked",
            "recording_asked",
            "stop_freeing",
            "task_waiting",
        ],
    ),
    (
        "a window, the clipboard or a system setting, which the system answers on this thread",
        &[
            "material_covered",
            "material_offered",
            "menu_pasted",
            "open_files_settings",
            "open_link",
            "open_notice_settings",
            "parting_waits",
            "pasted_plainly",
            "quick_ready",
            "reachable",
            "sow",
            "urgent_offered",
            "wake_for",
            "waking",
            "window_closes",
        ],
    ),
    (
        "named on disk in turn before the next plugin starts, in a file of its own",
        &[
            "plugin_loaded",
            "plugin_loading",
            "plugins_opened",
            "plugins_resume",
        ],
    ),
];

struct Command {
    name: String,
    written: String,
}

fn sources(under: &std::path::Path, into: &mut Vec<String>) {
    for entry in std::fs::read_dir(under).unwrap() {
        let at = entry.unwrap().path();
        let named = at.file_name().unwrap().to_string_lossy().into_owned();
        if at.is_dir() {
            sources(&at, into);
        } else if named.ends_with(".rs")
            && !named.ends_with("_test.rs")
            && !named.ends_with("_probe.rs")
            && !named.starts_with("lib_")
        {
            into.push(std::fs::read_to_string(at).unwrap().replace("\r\n", "\n"));
        }
    }
}

fn run_on_the_window(source: &str) -> Vec<Command> {
    source
        .split("\n#[tauri::command]\n")
        .skip(1)
        .filter_map(|after| {
            let written = after.split("\n}\n").next().unwrap();
            let (before, named) = written.split_once("fn ").unwrap();
            let name = named.split(['(', '<']).next().unwrap().to_owned();
            let apart = before.contains("async")
                || in_line_named(&name)
                || drafts_named(&name)
                || agents_named(&name);
            (!apart).then(|| Command {
                name,
                written: written.to_owned(),
            })
        })
        .collect()
}

#[test]
fn no_command_keeps_the_window_waiting_for_the_session() {
    let mut all = Vec::new();
    sources(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut all,
    );
    let found: Vec<Command> = all.iter().flat_map(|one| run_on_the_window(one)).collect();
    let allowed: Vec<&str> = ON_THE_WINDOW
        .iter()
        .flat_map(|(_, names)| names.iter().copied())
        .collect();

    for one in &found {
        assert!(
            allowed.contains(&one.name.as_str()),
            "`{}` runs on the window's thread: make it `#[tauri::command(async)]`, add it to `IN_LINE` if its order \
             matters, or name it in `ON_THE_WINDOW` under why the window may answer it",
            one.name
        );
        assert!(
            !one.written.contains("Session") && !one.written.contains("held(&"),
            "`{}` takes the session on the window's thread, which stops drawing until it is free",
            one.name
        );
    }
    for one in allowed {
        assert!(
            found.iter().any(|kept| kept.name == one),
            "`{one}` no longer runs on the window's thread: take it out of `ON_THE_WINDOW`"
        );
    }
}

// Closing a window and leaving are no commands: the system says them on the window's thread.
#[test]
fn closing_a_window_or_leaving_never_waits_for_the_session() {
    for (source, names) in [
        (
            include_str!("plugins/running/unsaved.rs"),
            &["holds_back", "any_holds_back", "asks_first"][..],
        ),
        (include_str!("desktop.rs"), &["parting", "closed_as"][..]),
        (include_str!("lib.rs"), &["window_event"][..]),
        (include_str!("tray.rs"), &["withdraw", "surface"][..]),
    ] {
        let source = source.replace("\r\n", "\n");
        for name in names {
            let (_, after) = source
                .split_once(&format!("fn {name}<"))
                .unwrap_or_else(|| {
                    source
                        .split_once(&format!("fn {name}("))
                        .unwrap_or_else(|| panic!("`{name}` is not there any more"))
                });
            let body = after.split("\n}\n").next().unwrap();
            let on_the_window = body.split("thread::spawn").next().unwrap();
            for waits in ["Session", "held(&app", "lang_of(", "open_one("] {
                assert!(
                    !on_the_window.contains(waits),
                    "`{name}` waits for the session on the window's thread: {waits}"
                );
            }
        }
    }
}

fn sent_to_the_window(source: &str) -> Vec<&str> {
    source
        .split("run_on_main_thread(")
        .skip(1)
        .map(|after| {
            let mut open = 1;
            let end = after.find(|one| {
                open += match one {
                    '(' => 1,
                    ')' => -1,
                    _ => 0,
                };
                open == 0
            });
            &after[..end.unwrap_or(after.len())]
        })
        .collect()
}

// The shortcuts have a lock that is held while the window's thread takes a key: waited for there, neither goes on.
#[test]
fn nothing_sent_to_the_windows_thread_waits_there_for_the_session_or_the_shortcuts() {
    let mut all = Vec::new();
    sources(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut all,
    );
    let sent: Vec<&str> = all.iter().flat_map(|one| sent_to_the_window(one)).collect();

    assert!(sent.len() > 5, "nothing was looked at");
    for one in sent {
        for waits in ["held(&", "Mutex<Session>", "Bound>"] {
            assert!(
                !one.contains(waits),
                "waits on the window's thread for {waits}: {one}"
            );
        }
    }
    let keys = include_str!("quick_keys.rs").replace("\r\n", "\n");
    for one in run_on_the_window(&keys) {
        assert!(
            !one.written.contains("Bound>"),
            "`{}` waits for the shortcuts",
            one.name
        );
    }
}

#[test]
fn a_command_that_would_wait_is_told_from_one_that_would_not() {
    let source = "x\n#[tauri::command]\npub fn waits(session: State<'_, Mutex<Session>>) {\n    held(&session);\n}\n\
                  \n#[tauri::command(async)]\npub fn apart(session: State<'_, Mutex<Session>>) {\n}\n\
                  \n#[tauri::command]\npub async fn later() {\n}\n\
                  \n#[tauri::command]\npub fn complete(session: State<'_, Mutex<Session>>) {\n}\n";
    let found = run_on_the_window(source);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "waits");
    assert!(found[0].written.contains("Session"));
}
