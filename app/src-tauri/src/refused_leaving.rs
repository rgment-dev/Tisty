use std::cell::Cell;
use std::sync::{Mutex, PoisonError};

/// The window whose change was refused after the person asked to leave, and before anyone could read why.
static BY: Mutex<Option<String>> = Mutex::new(None);

thread_local! {
    static REFUSED: Cell<bool> = const { Cell::new(false) };
}

/// The store did not take what this thread was asked to write.
pub fn noted() {
    REFUSED.set(true);
}

/// What was refused is kept for the next start, so nobody has to stay for it.
pub fn kept() {
    REFUSED.set(false);
}

pub fn asked_by<T>(window: &str, work: impl FnOnce() -> T) -> T {
    REFUSED.set(false);
    let out = work();
    if REFUSED.take() && crate::unfiled::leaving() {
        *BY.lock().unwrap_or_else(PoisonError::into_inner) = Some(window.to_owned());
    }
    out
}

/// Once for each: leaving again goes on.
pub fn who_stays() -> Option<String> {
    BY.lock().unwrap_or_else(PoisonError::into_inner).take()
}

#[cfg(test)]
#[path = "refused_leaving_test.rs"]
mod tests;
