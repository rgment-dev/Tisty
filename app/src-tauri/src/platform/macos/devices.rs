use tauri::WebviewWindow;

use crate::platform::{Current, Devices};

impl Devices for Current {
    // WebKit asks every time, and what the person told the system stays with the system.
    fn asks_each_time(&self, _window: &WebviewWindow) {}
}
