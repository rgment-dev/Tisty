use tisty_core::Paths;
use tisty_core::api::documents::docs;
use tisty_core::api::tasks::assistant_notes;
use tisty_core::api::tasks::task_state;

pub(in crate::mcp) fn left_as_assistant(paths: &Paths, file: &str, was: &str, now: &str) {
    let Some(words) = task_state::section(now) else {
        return;
    };
    let known = docs::read_state_left(paths.data(), file);
    let left =
        assistant_notes::kept_by_assistants(task_state::section(was), words, known.as_deref());
    kept_left(paths, file, &left);
}

fn kept_left(paths: &Paths, file: &str, words: &str) {
    if let Err(e) = docs::keep_state_left(paths.data(), file, words) {
        tisty_core::witness::warn(
            tisty_core::witness::channel::DOOR,
            "the state an assistant left could not be kept aside",
            &[("code", tisty_core::witness::Fact::Code(e.coded()))],
        );
    }
}
