use std::sync::mpsc::RecvTimeoutError;

use tauri::Manager;
use tisty_core::Config;
use tisty_core::config::Theme;
use tisty_core::witness::{self, Fact, channel};

use crate::Session;
use crate::to_window::ToWindow;

const BETWEEN: std::time::Duration = std::time::Duration::from_millis(150);

// Reading a history whole takes a second or so, and a notice that comes and goes in that time only flickers.
const SAID_AFTER: std::time::Duration = std::time::Duration::from_millis(1500);

#[derive(Clone, serde::Serialize)]
pub struct Along {
    done: u64,
    whole: u64,
}

/// What this start was asked for, kept until there is a session to answer it from.
pub struct Asked {
    pub viewing: bool,
    pub docs: Vec<String>,
    pub argv: Vec<String>,
}

#[derive(Clone, Copy)]
enum Notice {
    Moving,
    Reading,
}

/// How a notice stands: a start with the computer may have to say something, but never over what the person is doing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stands {
    Hidden,
    Shown,
    InFront,
}

impl Stands {
    fn of_moving(hushed: bool) -> Self {
        if hushed { Self::Shown } else { Self::InFront }
    }

    fn of_reading(seen: bool) -> Self {
        if seen { Self::InFront } else { Self::Hidden }
    }

    fn asked(self) -> &'static str {
        match self {
            Self::Hidden => "",
            Self::Shown => "&seen",
            Self::InFront => "&seen&front",
        }
    }
}

fn noticed(app: &tauri::AppHandle, notice: Notice, stands: Stands) {
    let mut page = crate::refusing::page(crate::native::own_lang());
    if matches!(notice, Notice::Reading) {
        page.push_str("&reading");
    }
    page.push_str(stands.asked());
    let shown = crate::engine::window(app, "moving", tauri::WebviewUrl::App(page.into()))
        .title("Tisty")
        .inner_size(440.0, 170.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .closable(false)
        // Its page shows it once drawn, so a history that is ready by then never leaves an empty box behind.
        .visible(false)
        .center()
        .build();
    match shown {
        Ok(_) if stands == Stands::Hidden => {}
        Ok(window) => crate::viewing::shown_late(&window, stands == Stands::InFront),
        Err(why) => witness::warn(
            channel::WINDOW,
            "the window that says why Tisty takes long to open would not open",
            &[("why", Fact::Why(why.to_string()))],
        ),
    }
}

/// The first start after the store's home changed copies it all, so the window says how far it is.
pub fn begin(app: tauri::AppHandle, asked: Asked) {
    noticed(
        &app,
        Notice::Moving,
        Stands::of_moving(crate::waking::hushed()),
    );
    std::thread::spawn(move || {
        let mut last: Option<std::time::Instant> = None;
        tisty_core::paths::settle_home_telling(&mut |done, whole| {
            if done < whole && last.is_some_and(|at| at.elapsed() < BETWEEN) {
                return;
            }
            last = Some(std::time::Instant::now());
            let _ = ToWindow::Moving(Along { done, whole }).to(&app, "moving");
        });
        settles(&app, Session::open(), asked);
    });
}

/// Opens the session apart from the window's thread. A history that takes long to read, as after an update that reads it
/// whole, is told in a window at once and ends the start by itself: then there is no session to give back.
pub fn read(
    app: &tauri::AppHandle,
    asked: Asked,
) -> Result<Option<Session>, Box<dyn std::error::Error>> {
    // A document asked for is found through the history too, so only a loose file opens without this notice.
    let (seen, theme) = seen_at_once(asked.viewing && asked.docs.is_empty());
    let (hand, taken) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = hand.send(Session::open());
    });
    match taken.recv_timeout(SAID_AFTER) {
        Ok(Ok(session)) => return Ok(Some(session)),
        Ok(Err(why)) => crate::refused(app, &why),
        Err(RecvTimeoutError::Disconnected) => return Err("the session broke as it opened".into()),
        Err(RecvTimeoutError::Timeout) => {}
    }
    app.state::<crate::starting::Starting>().takes_long();
    noticed(app, Notice::Reading, Stands::of_reading(seen));
    crate::answers::settings::appearance(app, theme);
    let app = app.clone();
    std::thread::spawn(move || match taken.recv() {
        Ok(session) => settles(&app, session, asked),
        Err(_) => app.exit(1),
    });
    Ok(None)
}

// Only the settings are read: they say whether an update brought Tisty back, long before the history does.
fn seen_at_once(viewing: bool) -> (bool, Option<Theme>) {
    let config = tisty_core::Paths::resolve()
        .and_then(|paths| Config::load(&paths.config_file()))
        .ok()
        .flatten();
    let found = config
        .as_ref()
        .and_then(|config| config.found_version.as_deref());
    let back = crate::waking::came_back(crate::update::route().route, found, crate::HERE);
    let seen = back || !(crate::waking::hushed() || viewing);
    (seen, config.and_then(|config| config.theme))
}

fn settles(app: &tauri::AppHandle, session: tisty_core::Result<Session>, asked: Asked) {
    match session {
        Ok(session) => {
            let back = app.clone();
            let _ = app.run_on_main_thread(move || settled_in(&back, session, asked));
        }
        Err(why) => crate::refused(app, &why),
    }
}

fn settled_in(app: &tauri::AppHandle, session: Session, asked: Asked) {
    if let Err(why) = crate::opened(app, session, asked.viewing) {
        witness::error(
            channel::WINDOW,
            "the window could not open after the store was ready",
            &[("why", Fact::Why(why.to_string()))],
        );
        app.exit(1);
        return;
    }
    if let Some(moving) = app.get_webview_window("moving") {
        let _ = moving.close();
    }
    crate::viewing::told_of_edits(app, &asked.argv);
    crate::viewing::told_of_tasks(app, &asked.argv);
    crate::viewing::to_docs(app, asked.docs);
    // Asked while there was nothing to answer from, and kept whole, so no page has to load again.
    crate::starting::answer(app);
}
