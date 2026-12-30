use std::collections::BTreeMap;
use std::path::Path;

use jiff::civil::Date;
use tisty_core::event::Whose;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::store::SYNCED;
use tisty_plugin::record::Installed;
use tisty_plugin::trust::Provenance;

use crate::session::Session;

/// How the log names a plugin: one the person installed by hand can take any id, so it is never the one published.
pub fn whose(record: &Installed) -> Whose {
    Whose {
        plugin: record.id.clone(),
        loose: record.provenance == Provenance::Loose,
    }
}

/// The name of one installed by hand with this id. Published in its place, what that one sent is still there, out of its
/// sight; another computer may have there one by somebody else.
pub fn by_hand(record: &Installed) -> Option<Whose> {
    let now = whose(record);
    (!now.loose).then_some(Whose { loose: true, ..now })
}

/// What each plugin wrote for every computer since Tisty opened, by the drawer it is in and the day of this one's clock.
/// The log dates it after another computer's, and one that runs ahead would leave today's always empty.
#[derive(Debug, Default)]
pub struct Spent(BTreeMap<(Whose, &'static str), (Date, usize)>);

impl Spent {
    pub fn on(&self, whose: &Whose, drawer: &'static str, day: Date) -> usize {
        let of = (whose.clone(), drawer);
        let today = self.0.get(&of).filter(|(on, _)| *on == day);
        today.map_or(0, |(_, bytes)| *bytes)
    }

    pub fn more(&mut self, whose: Whose, drawer: &'static str, day: Date, bytes: usize) {
        let all = self.on(&whose, drawer, day).saturating_add(bytes);
        self.0.insert((whose, drawer), (day, all));
    }
}

/// Taken back, what the plugin sent to the other computers stays whole on this one, and there as it was. Given again, the
/// copy goes, or it would come back once it is deleted there.
pub fn turned(session: &Session, was: &Installed, now: &Installed) -> Result<(), Refused> {
    let private = session.paths.private();
    // Published where it was by hand, the log knows it as another, and what was sent as the first would be out of its sight.
    let same = whose(was) == whose(now);
    match (holds(was, SYNCED), holds(now, SYNCED) && same) {
        (true, false) => crate::plugin_aside::copied(&private, was, &session.state),
        (false, true) => crate::plugin_aside::joined(&private, now, &session.state),
        _ => Ok(()),
    }
}

/// The same for what changed with no person asking, as a version Tisty brings.
pub fn settled(session: &Session, before: &[Installed], cache: &Path) {
    for now in tisty_plugin::approved::installed(cache) {
        if let Some(was) = before.iter().find(|was| was.id == now.id) {
            let _ = turned(session, was, &now);
        }
    }
}
