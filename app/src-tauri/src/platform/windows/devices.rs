use tauri::WebviewWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2PermissionRequestedEventArgs3;
use webview2_com::PermissionRequestedEventHandler;
use windows::core::Interface;

use crate::platform::{Current, Devices};

impl Devices for Current {
    #[allow(unsafe_code)]
    fn asks_each_time(&self, window: &WebviewWindow) {
        let _ = window.with_webview(|webview| {
            let forgets = PermissionRequestedEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let args: ICoreWebView2PermissionRequestedEventArgs3 = args.cast()?;
                // SAFETY: a live COM object, on the thread that handed it over.
                unsafe { args.SetSavesInProfile(false) }
            }));
            let mut token = 0;
            // SAFETY: the engine keeps the handler for as long as the window lives.
            let _ = unsafe {
                webview
                    .controller()
                    .CoreWebView2()
                    .and_then(|core| core.add_PermissionRequested(&forgets, &mut token))
            };
        });
    }
}
