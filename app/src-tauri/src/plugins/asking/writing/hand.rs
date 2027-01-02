use std::sync::Mutex;

use tisty_plugin::keeping::Chosen;

use crate::Session;
use crate::plugins::Pass;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::captured::Captured;
use crate::plugins::kept::sheets::Sheets;

/// Where the person did it, as the window saw it: the type of the sheet, and the document it had in view.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct HandAt {
    pub kind: String,
    #[serde(default)]
    pub doc: Option<String>,
}

/// What the person did right before a write, as the window saw it: it tells whose words they are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hand {
    /// The type of the sheet they pressed or typed in, once for each write.
    pub sheet: Option<String>,
    /// The document that sheet had in view: a press there says nothing of any other.
    pub doc: Option<String>,
    /// Whether the plugin is the one they chose for that type.
    pub chosen: bool,
    /// What they last wrote in the quick capture for this plugin.
    pub captured: Option<String>,
    /// Whether an agent might have told the plugin these words before it lost the permission to talk with one.
    pub talked: bool,
}

impl Hand {
    /// Whether these are the words of the capture, whatever blanks go around them.
    pub fn wrote(&self, said: &str) -> bool {
        self.captured.as_deref().map(str::trim) == Some(said.trim())
    }
}

pub fn handed(app: &tauri::AppHandle, pass: &Pass, at: Option<&HandAt>) -> Hand {
    use tauri::Manager;
    let chosen = at.is_some_and(|at| {
        let private = crate::held(&app.state::<Mutex<Session>>()).paths.private();
        let (sheets, approved) = (app.state::<Sheets>(), app.state::<Approved>());
        pass.chosen_for((&sheets, &approved), &Chosen::read(&private), &at.kind)
    });
    Hand {
        sheet: at.map(|at| at.kind.clone()),
        doc: at.and_then(|at| at.doc.clone()),
        chosen,
        captured: app.state::<Captured>().last(pass.id()),
        talked: false,
    }
}
