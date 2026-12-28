use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::ThreadId;
use tauri::{Manager, Wry, ipc::Invoke};

pub type Call = Box<dyn FnOnce() + Send>;

// Known once the start is over: until then nothing else has the session, so the window's thread may take it.
static WINDOWS_THREAD: OnceLock<ThreadId> = OnceLock::new();

fn over_on_the_windows_thread() {
    let _ = WINDOWS_THREAD.set(std::thread::current().id());
}

/// The start is over: what the pages asked meanwhile is answered. Only on the window's thread, and outside setup.
pub fn answer(app: &tauri::AppHandle) {
    app.state::<Starting>().finish();
    over_on_the_windows_thread();
}

pub fn on_the_windows_thread() -> bool {
    WINDOWS_THREAD.get() == Some(&std::thread::current().id())
}

// Tauri builds the configured windows before the app's own setup, so a page can ask before the store is open.
pub struct Starting {
    open: AtomicBool,
    long: AtomicBool,
    called: AtomicBool,
    kept: Mutex<Option<Vec<Call>>>,
}

impl Default for Starting {
    fn default() -> Self {
        Self {
            open: AtomicBool::new(false),
            long: AtomicBool::new(false),
            called: AtomicBool::new(false),
            kept: Mutex::new(Some(Vec::new())),
        }
    }
}

impl Starting {
    pub fn over(&self) -> bool {
        self.open.load(Ordering::Acquire)
    }

    /// The store is on its way to its new home, or a long history is being read: that may take minutes.
    pub fn takes_long(&self) {
        self.long.store(true, Ordering::Release);
    }

    /// The person asked for the window meanwhile, so it shows even in a start that keeps out of sight.
    pub fn call(&self) {
        self.called.store(true, Ordering::Release);
    }

    pub fn called(&self) -> bool {
        self.called.load(Ordering::Acquire)
    }

    // A file opened on its own is read with no store, so it is not made to wait for either.
    fn holds(&self, window: &str) -> bool {
        let apart = window.starts_with(crate::viewing::VIEWER);
        !self.over() && !(apart && self.long.load(Ordering::Acquire))
    }

    pub fn keep(&self, call: Call) -> Option<Call> {
        match self
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
        {
            Some(kept) => {
                kept.push(call);
                None
            }
            None => Some(call),
        }
    }

    pub fn finish(&self) {
        loop {
            let calls = {
                let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
                match kept.as_mut() {
                    Some(calls) if !calls.is_empty() => std::mem::take(calls),
                    _ => {
                        *kept = None;
                        self.open.store(true, Ordering::Release);
                        return;
                    }
                }
            };
            for call in calls {
                call();
            }
        }
    }
}

pub fn waiting<H>(handler: H) -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static
where
    H: Fn(Invoke<Wry>) -> bool + Send + Sync + 'static,
{
    let handler = Arc::new(handler);
    move |invoke: Invoke<Wry>| {
        let app = invoke.message.webview().app_handle().clone();
        let starting = app.state::<Starting>();
        // Closing a window or bringing it forward asks nothing of the session, so neither waits for the start.
        if !starting.holds(invoke.message.webview().label())
            || matches!(invoke.message.command(), "window_closes" | "view_fronted")
        {
            return handler(invoke);
        }
        let later = Arc::clone(&handler);
        let resolver = invoke.resolver.clone();
        let command = invoke.message.command().to_string();
        let call: Call = Box::new(move || {
            if !later(invoke) {
                resolver.reject(format!("command {command} not found"));
            }
        });
        if let Some(now) = starting.keep(call) {
            now();
        }
        true
    }
}

#[cfg(test)]
#[path = "starting_test.rs"]
mod tests;
