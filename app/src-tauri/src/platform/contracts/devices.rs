use tauri::WebviewWindow;

/// The microphone and the camera, which the engine asks for by window.
pub trait Devices {
    /// The engine keeps no yes given in this window for the others, which share its place.
    fn asks_each_time(&self, window: &WebviewWindow);
}
