use std::sync::Mutex;

use tisty_core::Error;
use tisty_core::api::documents::attach::{self, Brought, Via};
use tisty_plugin::record::Installed;

use super::attached::{Kept, LISTS_WITHIN};
use crate::plugins::kept::synced::whose;
use crate::{Session, held};

/// Keeps what a plugin brings and writes down whose it is. One not written down is set aside, so trying again
/// leaves no second copy of it.
pub fn bring_in(seen: &Kept<'_>, name: &str, bytes: &[u8]) -> tisty_core::Result<Brought> {
    let (state, root) = {
        let now = held(seen.session);
        (now.state.clone(), now.paths.data().to_path_buf())
    };
    let lent = seen.lent();
    let brought = attach::bring(bytes, name, &root, &state, &lent)?;
    let told = brought.kept.told(match whose(seen.record).loose {
        true => Via::LoosePlugin,
        false => Via::Plugin,
    });
    let plugin = seen.record.id.as_str();
    let wrote = match brought.new {
        true => held(seen.session).as_plugin(plugin, |now| now.commit(told)),
        false => Ok(()),
    };
    wrote.map_err(|why| {
        // Any other may come with it written already, and what the log keeps is not taken from under it.
        if matches!(why, Error::AlreadyRunning) {
            let now = jiff::Timestamp::now().as_second();
            let _ = attach::set_aside(&root, &brought.kept.at, now);
        }
        why
    })?;
    Ok(brought)
}

/// What a window of Tisty's made for a plugin, kept as what the plugin brings itself.
pub fn kept_from_window(
    session: &Mutex<Session>,
    record: &Installed,
    name: &str,
    bytes: &[u8],
) -> tisty_core::Result<Brought> {
    let seen = Kept {
        session,
        record,
        stopped: &|| false,
        within: LISTS_WITHIN,
    };
    bring_in(&seen, name, bytes)
}
