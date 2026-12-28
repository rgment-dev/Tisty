use std::sync::mpsc::channel;
use std::time::Duration;

use objc2_app_kit::NSEventModifierFlags as Held;

use super::{SILENT_LOOKS, is_quit, left_to_webkit, on_red, silent};

const LOOK: Duration = Duration::from_millis(50);

#[test]
fn only_a_page_that_says_so_leaves_select_all_to_webkit() {
    assert!(left_to_webkit("true"));
    for said in ["false", "", "null", "\"true\"", "1"] {
        assert!(!left_to_webkit(said), "{said:?} left it to WebKit");
    }
}

#[test]
fn cmd_q_is_known_on_any_keyboard_and_with_caps_lock() {
    assert!(is_quit(Held::Command, "q", "q"));
    assert!(is_quit(Held::Command, "q", "й"));
    assert!(is_quit(Held::Command | Held::CapsLock, "Q", "Q"));
}

#[test]
fn no_other_key_is_taken_for_cmd_q() {
    for held in [
        Held::empty(),
        Held::Shift,
        Held::Command | Held::Shift,
        Held::Command | Held::Control,
        Held::Command | Held::Option,
    ] {
        assert!(!is_quit(held, "q", "q"), "{held:?}");
    }
    assert!(!is_quit(Held::Command, "w", "w"));
    assert!(!is_quit(Held::Command, "", ""));
}

#[test]
fn only_a_page_that_never_answers_is_silent() {
    let (answer, answers) = channel();
    assert!(silent(&answers, LOOK, || true));

    answer.send(()).unwrap();
    assert!(!silent(&answers, LOOK, || true));
}

#[test]
fn a_page_that_went_away_or_an_app_already_leaving_is_not_silent() {
    let (answer, answers) = channel::<()>();
    assert!(!silent(&answers, LOOK, || false));

    drop(answer);
    assert!(!silent(&answers, LOOK, || true));
}

#[test]
fn an_answer_kept_behind_a_busy_main_thread_is_still_waited_for() {
    let (answer, answers) = channel();
    let mut looks = 0;
    let silent = silent(&answers, LOOK, || {
        looks += 1;
        if looks == SILENT_LOOKS {
            std::thread::sleep(LOOK * 2);
        }
        if looks == SILENT_LOOKS + 1 {
            answer.send(()).unwrap();
        }
        true
    });
    assert!(!silent);
}

#[test]
fn the_red_button_is_heard_and_its_neighbours_are_not() {
    assert!(on_red(19.0, 18.0));
    for (across, down) in [(39.0, 18.0), (59.0, 18.0), (19.0, 40.0), (4.0, 4.0)] {
        assert!(!on_red(across, down), "{across}, {down}");
    }
}

#[test]
fn the_red_button_is_where_the_page_draws_it() {
    let chrome = include_str!("../../../../src/ui/WindowChrome.tsx");
    for drawn in [
        "fixed top-0 left-0 z-[60] flex h-strip items-center gap-2 pl-[13px]",
        "grid h-3 w-3 place-items-center",
    ] {
        assert!(chrome.contains(drawn), "{drawn}");
    }
    let first = |key: &str| chrome.find(&format!("{{ key: \"{key}\", lit:"));
    assert!(first("close").is_some() && first("close") < first("minimise"));
    assert!(include_str!("../../../../src/index.css").contains("--strip: 36px;"));
}
