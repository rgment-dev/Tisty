use super::*;

pub fn pass(record: &Installed, call: &str) -> Pass {
    let_in(record.clone(), Method::named(call).unwrap()).unwrap()
}

/// Of a call already let in, whichever it was: for what is judged after the door.
pub fn passing(record: &Installed) -> Pass {
    Pass {
        record: record.clone(),
        method: Method::DocsGet,
        used: Mutex::default(),
        whole: AtomicBool::new(false),
    }
}

/// Whether a call of that plugin goes on once the person takes that permission back.
pub fn stands_without(pass: &Pass, permission: &str) -> bool {
    let mut less = pass.record.clone();
    less.granted.retain(|one| one.id != permission);
    assert_ne!(less, pass.record, "{permission}");
    let approved = Approved::default();
    assert!(approved.open(less));
    pass.stands(&approved)
}

/// A session of its own where that plugin talked with an agent.
pub fn talked(room: &Path, plugin: &str) -> Mutex<Session> {
    let paths = tisty_core::Paths::new(room.join("data"), room.join("config"));
    crate::plugins::kept::talked::keep(&paths.private(), plugin).unwrap();
    Mutex::new(Session::at(paths).unwrap())
}
